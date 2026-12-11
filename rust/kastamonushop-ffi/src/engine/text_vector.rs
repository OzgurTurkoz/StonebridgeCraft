use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::{Rect, Size};
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError, LayerBounds, LayerThumbnail, TextLayerStyle, TextProExtras};
use super::helpers::{collapse_history_since, exact_layer_bounds_locked, history_past_len, render_layer_thumbnail_from_region, rollback_history_to, sync_color_blindness_gpu_locked, unlock_initial_background_layer};
use super::proxy::{ensure_proxy_preview_locked, ensure_proxy_preview_sized_locked, execute_filter_cmd_with_target};

pub(super) fn active_vector_target_is_shape_layer(session: &Session) -> bool {
    session
        .active()
        .and_then(|ds| {
            let aid = ds.active_layer()?;
            let layer = ds.doc().layers.iter().find(|l| l.id == aid)?;
            Some(matches!(layer.content, LayerContent::Shape(_)))
        })
        .unwrap_or(false)
}

pub(super) fn path_to_svg_d(path: &photocraft_doc::Path) -> String {
    use std::fmt::Write;
    let mut d = String::new();
    for sp in &path.subpaths {
        if sp.knots.is_empty() {
            continue;
        }
        let k0 = sp.knots[0];
        let _ = write!(d, "M {:.2} {:.2}", k0.anchor.x, k0.anchor.y);
        let n = sp.knots.len();
        let seg_count = if sp.closed { n } else { n.saturating_sub(1) };
        for i in 0..seg_count {
            let a = sp.knots[i];
            let b = sp.knots[(i + 1) % n];
            let is_line = (a.out_ctrl.x - a.anchor.x).abs() < 0.01
                && (a.out_ctrl.y - a.anchor.y).abs() < 0.01
                && (b.in_ctrl.x - b.anchor.x).abs() < 0.01
                && (b.in_ctrl.y - b.anchor.y).abs() < 0.01;
            if is_line {
                let _ = write!(d, " L {:.2} {:.2}", b.anchor.x, b.anchor.y);
            } else {
                let _ = write!(
                    d,
                    " C {:.2} {:.2}, {:.2} {:.2}, {:.2} {:.2}",
                    a.out_ctrl.x, a.out_ctrl.y, b.in_ctrl.x, b.in_ctrl.y, b.anchor.x, b.anchor.y
                );
            }
        }
        if sp.closed {
            d.push_str(" Z");
        }
        d.push(' ');
    }
    d.trim().to_string()
}

pub(super) fn offset_path_knots(path: &photocraft_doc::Path, offset_px: f64) -> photocraft_doc::Path {
    let mut out = path.clone();
    for sp in &mut out.subpaths {
        let n = sp.knots.len();
        if n < 2 {
            continue;
        }
        // Compute signed area for winding sign (so positive offset expands outward)
        let mut area2 = 0.0f64;
        for i in 0..n {
            let p0 = sp.knots[i].anchor;
            let p1 = sp.knots[(i + 1) % n].anchor;
            area2 += p0.x * p1.y - p1.x * p0.y;
        }
        let wind_sign = if area2 >= 0.0 { 1.0 } else { -1.0 };
        let orig_knots = sp.knots.clone();
        for i in 0..n {
            let prev = if i == 0 {
                if sp.closed { orig_knots[n - 1].anchor } else { orig_knots[0].anchor }
            } else {
                orig_knots[i - 1].anchor
            };
            let cur = orig_knots[i].anchor;
            let next = if i + 1 == n {
                if sp.closed { orig_knots[0].anchor } else { orig_knots[n - 1].anchor }
            } else {
                orig_knots[i + 1].anchor
            };
            let (e1x, e1y) = (cur.x - prev.x, cur.y - prev.y);
            let (e2x, e2y) = (next.x - cur.x, next.y - cur.y);
            let l1 = (e1x * e1x + e1y * e1y).sqrt();
            let l2 = (e2x * e2x + e2y * e2y).sqrt();
            let n1 = if l1 > 1e-4 { (e1y / l1 * wind_sign, -e1x / l1 * wind_sign) } else { (0.0, 0.0) };
            let n2 = if l2 > 1e-4 { (e2y / l2 * wind_sign, -e2x / l2 * wind_sign) } else { (0.0, 0.0) };
            let (mut nx, mut ny) = (n1.0 + n2.0, n1.1 + n2.1);
            let nl = (nx * nx + ny * ny).sqrt();
            if nl > 1e-4 {
                nx /= nl;
                ny /= nl;
            } else if l1 > 1e-4 {
                nx = n1.0;
                ny = n1.1;
            } else if l2 > 1e-4 {
                nx = n2.0;
                ny = n2.1;
            }
            let dot = (nx * n1.0 + ny * n1.1).abs().max(0.35);
            let scale = (offset_px / dot).clamp(-offset_px.abs() * 3.0, offset_px.abs() * 3.0);
            let dx = nx * scale;
            let dy = ny * scale;
            sp.knots[i].anchor.x += dx;
            sp.knots[i].anchor.y += dy;
            sp.knots[i].in_ctrl.x += dx;
            sp.knots[i].in_ctrl.y += dy;
            sp.knots[i].out_ctrl.x += dx;
            sp.knots[i].out_ctrl.y += dy;
        }
    }
    out
}

pub(super) fn normalize_text_align(align: &str) -> &'static str {
    match align {
        "left" => "left",
        "right" => "right",
        "center" => "center",
        "justify" => "justify",
        "justifyCenter" => "justifyCenter",
        "justifyRight" => "justifyRight",
        "justifyAll" => "justifyAll",
        _ => "center",
    }
}

pub(super) fn apply_text_paragraph_and_runs_locked(
    session: &mut Session,
    layer_id: u64,
    doc_w: f32,
    doc_h: f32,
    anchor_x: f32,
    anchor_y: f32,
    align: &str,
    base_size_pt: f32,
    scale: f32,
    extras: &TextProExtras,
) -> Result<(), EngineError> {
    let sc = scale.max(0.05);
    // 1. Real upstream Paragraph Box when box_width_norm >= 0.05, or revert Box -> Point when < 0.05
    if extras.box_width_norm >= 0.05 {
        let box_w = (doc_w * extras.box_width_norm.clamp(0.05, 0.98)).max(24.0);
        let box_h = (doc_h * 0.85).max(48.0);
        let bx = match align {
            "left" | "justify" => anchor_x,
            "right" | "justifyRight" => anchor_x - box_w,
            _ => anchor_x - box_w * 0.5,
        };
        let by = (anchor_y - base_size_pt * 1.1).max(0.0);
        session
            .execute(
                "type.edit",
                json!({
                    "layer": layer_id,
                    "box": [bx as f64, by as f64, box_w as f64, box_h as f64]
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    } else {
        let is_box = session
            .active()
            .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
            .map(|l| matches!(&l.content, LayerContent::Text(t) if matches!(t.shape, photocraft_doc::text::TextShape::Box { .. })))
            .unwrap_or(false);
        if is_box {
            session
                .execute("type.convertToPointText", json!({ "layer": layer_id }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
    }

    // 2. ParagraphStyle via upstream type.setStyle
    let dir_str = match extras.direction.as_str() {
        "ltr" => "ltr",
        "rtl" => "rtl",
        _ => "auto",
    };
    let has_para = extras.first_line_indent > 0.05
        || extras.start_indent > 0.05
        || extras.end_indent > 0.05
        || extras.space_before > 0.05
        || extras.space_after > 0.05
        || dir_str != "auto"
        || extras.hyphenate
        || matches!(align, "justify" | "justifyCenter" | "justifyRight" | "justifyAll");
    if has_para {
        session
            .execute(
                "type.setStyle",
                json!({
                    "layer": layer_id,
                    "align": normalize_text_align(align),
                    "firstLineIndent": (extras.first_line_indent * sc).clamp(0.0, 200.0) as f64,
                    "startIndent": (extras.start_indent * sc).clamp(0.0, 200.0) as f64,
                    "endIndent": (extras.end_indent * sc).clamp(0.0, 200.0) as f64,
                    "spaceBefore": (extras.space_before * sc).clamp(0.0, 200.0) as f64,
                    "spaceAfter": (extras.space_after * sc).clamp(0.0, 200.0) as f64,
                    "direction": dir_str,
                    "hyphenate": extras.hyphenate
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    }

    // 3. Per-range Rich Text Runs via upstream type.edit {"runs": [...]}
    let trimmed_runs = extras.runs_json.trim();
    if trimmed_runs.starts_with('[') && trimmed_runs.len() > 2 {
        if let Ok(Value::Array(raw_runs)) = serde_json::from_str::<Value>(trimmed_runs) {
            let char_len = session
                .active()
                .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
                .and_then(|l| match &l.content {
                    LayerContent::Text(t) => Some(t.text.chars().count()),
                    _ => None,
                })
                .unwrap_or(0);
            if char_len > 0 {
                let mut out_runs: Vec<Value> = Vec::new();
                for r in raw_runs {
                    let Some(obj) = r.as_object() else { continue };
                    let s_idx = obj.get("start").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let e_idx = obj.get("end").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let s_clamped = s_idx.min(char_len);
                    let e_clamped = e_idx.min(char_len);
                    if e_clamped <= s_clamped {
                        continue;
                    }
                    let mut entry = serde_json::Map::new();
                    entry.insert("start".into(), json!(s_clamped as u64));
                    entry.insert("end".into(), json!(e_clamped as u64));
                    if let Some(c) = obj.get("color").and_then(Value::as_str).filter(|c| !c.is_empty()) {
                        entry.insert("color".into(), json!(c));
                    }
                    if let Some(sz) = obj.get("size").and_then(Value::as_f64) {
                        entry.insert("size".into(), json!((sz * sc as f64).clamp(1.0, 1296.0)));
                    } else if let Some(sz_sc) = obj.get("sizeScale").and_then(Value::as_f64) {
                        let pt = (base_size_pt as f64 * sz_sc.clamp(0.4, 3.0)).clamp(1.0, 1296.0);
                        entry.insert("size".into(), json!(pt));
                    }
                    if let Some(fnt) = obj.get("font").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                        entry.insert("font".into(), json!(fnt));
                    }
                    if let Some(w) = obj.get("weight").and_then(Value::as_u64) {
                        entry.insert("weight".into(), json!(w.clamp(100, 900)));
                        entry.insert("fauxBold".into(), json!(w >= 600));
                    } else if let Some(b) = obj.get("bold").and_then(Value::as_bool) {
                        entry.insert("weight".into(), json!(if b { 700 } else { 400 }));
                        entry.insert("fauxBold".into(), json!(b));
                    }
                    if let Some(it) = obj.get("italic").and_then(Value::as_bool) {
                        entry.insert("italic".into(), json!(it));
                        entry.insert("fauxItalic".into(), json!(it));
                    }
                    if let Some(ul) = obj.get("underline").and_then(Value::as_bool) {
                        entry.insert("underline".into(), json!(ul));
                    }
                    if let Some(st) = obj.get("strikethrough").and_then(Value::as_bool) {
                        entry.insert("strikethrough".into(), json!(st));
                    }
                    if entry.len() > 2 {
                        out_runs.push(Value::Object(entry));
                    }
                }
                if !out_runs.is_empty() {
                    session
                        .execute(
                            "type.edit",
                            json!({
                                "layer": layer_id,
                                "runs": out_runs
                            }),
                        )
                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                }
            }
        }
    }

    // 4. Pro Character Typography (weight, fauxBold/Italic, baseline, kerning, Variable Font axes)
    let is_text_layer = session
        .active()
        .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
        .map(|l| matches!(l.content, LayerContent::Text(_)))
        .unwrap_or(false);
    if is_text_layer {
        let mut char_map = serde_json::Map::new();
        char_map.insert("layer".into(), json!(layer_id));
        let mut has_char_pro = false;
        if extras.weight >= 100 && extras.weight <= 900 {
            char_map.insert("weight".into(), json!(extras.weight));
            has_char_pro = true;
        }
        let (cur_faux_bold, cur_faux_italic) = session
            .active()
            .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
            .and_then(|l| match &l.content {
                LayerContent::Text(t) => t.char_runs().first().map(|r| (r.style.faux_bold, r.style.faux_italic)),
                _ => None,
            })
            .unwrap_or((false, false));
        if extras.faux_bold {
            char_map.insert("fauxBold".into(), json!(true));
            has_char_pro = true;
        } else if cur_faux_bold {
            char_map.insert("fauxBold".into(), json!(false));
            has_char_pro = true;
        }
        if extras.faux_italic {
            char_map.insert("fauxItalic".into(), json!(true));
            has_char_pro = true;
        } else if cur_faux_italic {
            char_map.insert("fauxItalic".into(), json!(false));
            has_char_pro = true;
        }
        let bl_str = match extras.baseline_mode.as_str() {
            "superscript" => "superscript",
            "subscript" => "subscript",
            _ => "normal",
        };
        if bl_str != "normal" {
            char_map.insert("baseline".into(), json!(bl_str));
            has_char_pro = true;
        } else {
            let cur_non_normal = session
                .active()
                .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
                .and_then(|l| match &l.content {
                    LayerContent::Text(t) => t.char_runs().first().map(|r| r.style.baseline != photocraft_doc::text::FontBaseline::Normal),
                    _ => None,
                })
                .unwrap_or(false);
            if cur_non_normal {
                char_map.insert("baseline".into(), json!("normal"));
                has_char_pro = true;
            }
        }
        let kern_str = match extras.kerning_mode.as_str() {
            "optical" => "optical",
            "off" => "off",
            _ => "metrics",
        };
        if kern_str != "metrics" {
            char_map.insert("kerning".into(), json!(kern_str));
            has_char_pro = true;
        } else {
            let cur_non_metrics = session
                .active()
                .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
                .and_then(|l| match &l.content {
                    LayerContent::Text(t) => t.char_runs().first().map(|r| r.style.kerning != photocraft_doc::text::Kerning::Metrics),
                    _ => None,
                })
                .unwrap_or(false);
            if cur_non_metrics {
                char_map.insert("kerning".into(), json!("metrics"));
                has_char_pro = true;
            }
        }
        let trimmed_var = extras.variations_json.trim();
        if trimmed_var.starts_with('{') && trimmed_var.len() > 2 {
            if let Ok(Value::Object(raw_vars)) = serde_json::from_str::<Value>(trimmed_var) {
                let mut clean_vars = serde_json::Map::new();
                for (k, v) in raw_vars {
                    if let Some(num) = v.as_f64().filter(|x| x.is_finite()) {
                        clean_vars.insert(k, json!(num));
                    }
                }
                if !clean_vars.is_empty() {
                    char_map.insert("variations".into(), Value::Object(clean_vars));
                    has_char_pro = true;
                }
            }
        }
        if has_char_pro {
            session
                .execute("type.setStyle", Value::Object(char_map))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }

        // 5. Upstream Anti-Alias mode (type.antiAlias.*)
        let aa_cmd = match extras.anti_alias.as_str() {
            "none" => "type.antiAlias.none",
            "sharp" => "type.antiAlias.sharp",
            "crisp" => "type.antiAlias.crisp",
            "strong" => "type.antiAlias.strong",
            "windowsLcd" => "type.antiAlias.windowsLcd",
            "windows" => "type.antiAlias.windows",
            _ => "type.antiAlias.smooth",
        };
        let aa_is_default = aa_cmd == "type.antiAlias.smooth";
        let cur_non_smooth = session
            .active()
            .and_then(|ds| ds.doc().layer(LayerId(layer_id)))
            .and_then(|l| match &l.content {
                LayerContent::Text(t) => Some(t.antialias != photocraft_doc::text::AntiAlias::Smooth),
                _ => None,
            })
            .unwrap_or(false);
        if !aa_is_default || cur_non_smooth {
            session
                .execute(aa_cmd, json!({ "layer": layer_id }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
    }
    Ok(())
}

pub(super) fn build_shape_params(
    kind: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    fill_hex: &str,
    stroke_hex: &str,
    stroke_width: f32,
    corner_radius: f32,
    sides: u32,
) -> Value {
    let min_x = x0.min(x1) as f64;
    let min_y = y0.min(y1) as f64;
    let w = (x1 - x0).abs().max(4.0) as f64;
    let h = (y1 - y0).abs().max(4.0) as f64;
    let mut obj = serde_json::Map::new();
    obj.insert("kind".into(), json!(kind));
    if kind == "line" {
        obj.insert("from".into(), json!([x0 as f64, y0 as f64]));
        obj.insert("to".into(), json!([x1 as f64, y1 as f64]));
        obj.insert("weight".into(), json!(stroke_width.clamp(1.0, 200.0) as f64));
        let col = if !stroke_hex.trim().is_empty() { stroke_hex } else if !fill_hex.trim().is_empty() { fill_hex } else { "#FFFFFF" };
        obj.insert("fill".into(), json!(col));
        obj.insert("stroke".into(), json!({ "color": col, "width": stroke_width.clamp(1.0, 200.0) as f64, "opacity": 100.0 }));
    } else {
        obj.insert("rect".into(), json!([min_x, min_y, w, h]));
        if kind == "roundedRect" {
            obj.insert("radius".into(), json!(corner_radius.clamp(0.0, 400.0) as f64));
        }
        if kind == "polygon" || kind == "star" {
            obj.insert("sides".into(), json!(sides.clamp(3, 12)));
        }
        if fill_hex.trim().is_empty() {
            obj.insert("fill".into(), Value::Null);
        } else {
            obj.insert("fill".into(), json!(fill_hex));
        }
        if stroke_width > 0.5 && !stroke_hex.trim().is_empty() {
            obj.insert(
                "stroke".into(),
                json!({
                    "color": stroke_hex,
                    "width": stroke_width.clamp(1.0, 200.0) as f64,
                    "opacity": 100.0
                }),
            );
        } else {
            obj.insert("stroke".into(), Value::Null);
        }
    }
    Value::Object(obj)
}

pub(super) fn center_align_point_text_layer_if_needed(
    session: &mut Session,
    lid: u64,
    target_cx: f32,
    target_cy: f32,
    align_str: &str,
) {
    if align_str != "center" {
        return;
    }
    let delta_opt = session.active().and_then(|ds| {
        let layer = ds.doc().layer(LayerId(lid))?;
        let is_point = matches!(
            &layer.content,
            LayerContent::Text(t) if matches!(t.shape, photocraft_doc::text::TextShape::Point)
        );
        if !is_point {
            return None;
        }
        let b = exact_layer_bounds_locked(ds.doc(), layer)?;
        if b.is_empty() {
            return None;
        }
        let real_cx = ((b.x0 + b.x1) as f32) * 0.5;
        let real_cy = ((b.y0 + b.y1) as f32) * 0.5;
        let dx = target_cx - real_cx;
        let dy = target_cy - real_cy;
        if dx.abs() > 1.0 || dy.abs() > 1.0 { Some((dx, dy)) } else { None }
    });
    if let Some((dx, dy)) = delta_opt {
        session.set_active_layer(Some(LayerId(lid)));
        let _ = session.execute(
            "edit.transform",
            json!({
                "dx": dx as f64,
                "dy": dy as f64,
                "scaleX": 100.0,
                "scaleY": 100.0,
                "rotate": 0.0,
                "interpolation": "bicubic"
            }),
        );
    }
}

impl KastamonuEngine {
    pub(super) fn open_document_bytes_impl(&self, file_name: String, bytes: Vec<u8>) -> Result<DocumentInfo, EngineError> {
        let imported = photocraft_io::import(&file_name, &bytes)
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        let mut doc = imported.document;
        let lower_name = file_name.to_ascii_lowercase();
        let is_project_file = lower_name.ends_with(".pcraft")
            || lower_name.ends_with(".sbcp")
            || lower_name.ends_with(".psd")
            || lower_name.ends_with(".psb");
        if !is_project_file && doc.layers.len() == 1 {
            if let Some(bg) = doc.layers.first_mut() {
                bg.locks = Default::default();
            }
        }
        if doc.name.is_empty() {
            doc.name = file_name;
        }
        let top_id = doc.layers.last().map(|l| l.id);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
        while guard.session.close(0).is_some() {}
        let idx = guard.session.add_document(doc, None);
        guard.session.set_active(idx);
        if let Some(tid) = top_id {
            guard.session.set_active_layer(Some(tid));
        }
        guard.capture_original_snapshot();
        sync_color_blindness_gpu_locked(&guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Fast zero-reencode path for Android hardware-decoded RGBA8 bitmaps.
    /// Closes any previous document first so RAM never accumulates across opens.
    pub(super) fn open_rgba_bytes_impl(
        &self,
        file_name: String,
        width: u32,
        height: u32,
        rgba_bytes: Vec<u8>,
    ) -> Result<DocumentInfo, EngineError> {
        let w = width.max(1);
        let h = height.max(1);
        let expected = (w as usize).saturating_mul(h as usize).saturating_mul(4);
        if rgba_bytes.len() < expected {
            return Err(EngineError::InvalidParams {
                detail: format!("RGBA buffer size mismatch: got {}, expected {}", rgba_bytes.len(), expected),
            });
        }
        let rect = Rect::new(0, 0, w as i32, h as i32);
        let surf = Surface::from_interleaved(PixelFormat::RGBA8, rect, &rgba_bytes[..expected]);
        let mut doc = Document::new(file_name, Size::new(w, h), ColorMode::Rgb, SampleType::U8);
        let bg = Layer::new("Background", LayerContent::Raster(surf));
        let bg_id = bg.id;
        doc.layers.push(bg);

        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
        while guard.session.close(0).is_some() {}
        let idx = guard.session.add_document(doc, None);
        guard.session.set_active(idx);
        guard.session.set_active_layer(Some(bg_id));
        unlock_initial_background_layer(&mut guard.session);
        guard.capture_original_snapshot();
        sync_color_blindness_gpu_locked(&guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Creates a real PhotoCraft text layer using Android system fonts (`/system/fonts`).
    /// Converts desired pixel height `size_px` into exact document points via `doc.resolution_dpi`.
    /// Registers an in-memory TrueType/OpenType font (e.g. bundled APK studio fonts)
    /// into PhotoCraft's global text engine and returns the discovered font family names.
    pub(super) fn register_font_bytes_impl(&self, bytes: Vec<u8>) -> Vec<String> {
        if bytes.is_empty() {
            return Vec::new();
        }
        let mut text_eng = photocraft_text::shared().lock().unwrap_or_else(|e| e.into_inner());
        text_eng.fonts.register_font_data(bytes)
    }

    /// Returns all available font family names (bundled studio fonts + Android system fonts).
    pub(super) fn list_available_fonts_impl(&self) -> Vec<String> {
        let mut text_eng = photocraft_text::shared().lock().unwrap_or_else(|e| e.into_inner());
        let mut families = text_eng.fonts.families();
        families.sort();
        families.dedup();
        families
    }

    /// If the currently active layer is a PhotoCraft Text layer, returns its full typography properties
    /// so the Typography Studio opens in `type.edit` mode automatically.
    pub(super) fn get_active_text_layer_style_impl(&self) -> Option<TextLayerStyle> {
        let guard = self.core.lock();
        let ds = guard.session.active()?;
        let active_id = ds.active_layer()?;
        let doc = ds.doc();
        let layer = doc.layer(active_id)?;
        let LayerContent::Text(t) = &layer.content else {
            return None;
        };
        let doc_w = doc.size.width.max(1) as f32;
        let doc_h = doc.size.height.max(1) as f32;
        let dpi = doc.resolution_dpi.max(1.0);

        let char_runs = t.char_runs();
        let st = char_runs.first().map(|r| &r.style);
        let para_runs = t.paragraph_runs();
        let p_align = para_runs.first().map(|p| p.style.align).unwrap_or(photocraft_doc::text::TextAlign::Center);

        let font_family = st
            .map(|s| s.font_family.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Montserrat".to_string());
        let size_pt = st.map(|s| s.size_pt).unwrap_or(48.0).max(0.5);
        let size_px = (size_pt * dpi / 72.0).clamp(6.0, 600.0);
        let bold = st.map(|s| s.weight >= 600 || s.faux_bold).unwrap_or(false);
        let italic = st.map(|s| s.italic || s.faux_italic).unwrap_or(false);
        let underline = st.map(|s| s.underline).unwrap_or(false);
        let strikethrough = st.map(|s| s.strikethrough).unwrap_or(false);
        let caps = st
            .and_then(|s| serde_json::to_value(s.caps).ok())
            .and_then(|v| v.as_str().map(str::to_string))
            .map(|s| match s.to_lowercase().as_str() {
                "all" | "allcaps" => "all".to_string(),
                "small" | "smallcaps" => "small".to_string(),
                _ => "normal".to_string(),
            })
            .unwrap_or_else(|| "normal".to_string());
        let h_scale = st.map(|s| if s.horizontal_scale <= 5.0 { s.horizontal_scale * 100.0 } else { s.horizontal_scale }).unwrap_or(100.0).clamp(10.0, 1000.0);
        let v_scale = st.map(|s| if s.vertical_scale <= 5.0 { s.vertical_scale * 100.0 } else { s.vertical_scale }).unwrap_or(100.0).clamp(10.0, 1000.0);
        let tracking = st.map(|s| s.tracking).unwrap_or(0.0);
        let line_height = st
            .and_then(|s| s.leading_pt)
            .map(|lpt| (lpt / size_pt).clamp(0.7, 2.8))
            .unwrap_or(1.2);
        let color_hex = st
            .map(|s| {
                let r = (s.color.c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                let g = (s.color.c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                let b = (s.color.c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                format!("#{r:02X}{g:02X}{b:02X}")
            })
            .unwrap_or_else(|| "#FFFFFF".to_string());
        let align = match p_align {
            photocraft_doc::text::TextAlign::Left | photocraft_doc::text::TextAlign::JustifyLeft => "left",
            photocraft_doc::text::TextAlign::Right | photocraft_doc::text::TextAlign::JustifyRight => "right",
            _ => "center",
        }
        .to_string();
        let vertical = t.orientation == photocraft_doc::text::Orientation::Vertical;
        let (warp_style, warp_bend, warp_h_dist, warp_v_dist) = match &t.warp {
            Some(w) => (
                photocraft_text::warp::short_style(&w.style).unwrap_or("none").to_string(),
                w.value.clamp(-100.0, 100.0),
                w.horizontal_distortion.clamp(-100.0, 100.0),
                w.vertical_distortion.clamp(-100.0, 100.0),
            ),
            None => ("none".to_string(), 50.0, 0.0, 0.0),
        };
        let norm_x = (t.transform.m[4] as f32 / doc_w).clamp(0.05, 0.95);
        let norm_y = (t.transform.m[5] as f32 / doc_h).clamp(0.05, 0.95);

        let color_to_hex = |c: &photocraft_doc::Color| -> String {
            let r = (c.c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            let g = (c.c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            let b = (c.c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            format!("#{r:02X}{g:02X}{b:02X}")
        };

        let mut extras = TextProExtras::default();
        extras.opacity = layer.opacity.clamp(0.05, 1.0);
        extras.blend_mode = format!("{:?}", layer.blend);
        let raw_rot = (t.transform.m[1].atan2(t.transform.m[0])).to_degrees() as f32;
        extras.rotation_deg = if raw_rot.abs() < 0.05 { 0.0 } else { raw_rot.clamp(-180.0, 180.0) };

        if layer.effects.enabled {
            for eff in &layer.effects.items {
                match eff {
                    photocraft_doc::effects::Effect::Stroke(st_fx) if st_fx.common.enabled => {
                        extras.stroke_width = st_fx.size;
                        if let photocraft_doc::effects::FxPaint::Color(c) = &st_fx.paint {
                            extras.stroke_color = color_to_hex(c);
                        }
                    }
                    photocraft_doc::effects::Effect::DropShadow(sh) if sh.common.enabled => {
                        extras.shadow_enabled = true;
                        extras.shadow_distance = sh.distance;
                        extras.shadow_blur = sh.size;
                        extras.shadow_angle = sh.angle;
                        extras.shadow_color = color_to_hex(&sh.color);
                    }
                    photocraft_doc::effects::Effect::OuterGlow(gl) if gl.common.enabled => {
                        extras.glow_size = gl.size;
                        if let photocraft_doc::effects::FxPaint::Color(c) = &gl.paint {
                            extras.glow_color = color_to_hex(c);
                        }
                    }
                    photocraft_doc::effects::Effect::GradientOverlay { common, gradient, .. } if common.enabled => {
                        extras.gradient_enabled = true;
                        extras.gradient_angle = gradient.angle;
                        if let Some((_, last_col)) = gradient.stops.last() {
                            extras.gradient_end_color = color_to_hex(last_col);
                        }
                    }
                    _ => {}
                }
            }
        }

        let bg_tag = format!("Metin Arka Planı #{}", active_id.0);
        if let Some((_, _, bg_layer)) = doc.walk().into_iter().find(|(_, _, l)| l.name == bg_tag) {
            if let LayerContent::Shape(shape) = &bg_layer.content {
                extras.bg_enabled = true;
                extras.bg_opacity = bg_layer.opacity.clamp(0.05, 1.0);
                if let Some(photocraft_doc::Fill::Solid(c)) = &shape.fill {
                    extras.bg_color = color_to_hex(c);
                }
                let text_bounds = exact_layer_bounds_locked(doc, layer);
                let tw = text_bounds.as_ref().map(|b| (b.x1 - b.x0) as f32).unwrap_or(0.0);
                if let Some(photocraft_doc::vector::LiveShape::Rect { rect, radii }) = &shape.live {
                    extras.bg_radius = (radii[0] as f32).clamp(0.0, 80.0);
                    if tw > 1.0 {
                        extras.bg_padding = ((rect[2] as f32 - tw) * 0.5).clamp(4.0, 120.0);
                    }
                } else {
                    // Rotated shape loses LiveShape::Rect; recover padding from AABB delta & radius by un-rotating knots
                    if let (Some(tb), Some(bb)) = (text_bounds.as_ref(), exact_layer_bounds_locked(doc, bg_layer)) {
                        let rad = (extras.rotation_deg as f64).to_radians();
                        let denom = (2.0 * rad.cos().abs() + 1.4 * rad.sin().abs()).max(1.0);
                        let bg_w = (bb.x1 - bb.x0) as f64;
                        let txt_w = (tb.x1 - tb.x0) as f64;
                        if bg_w > txt_w {
                            extras.bg_padding = (((bg_w - txt_w) / denom) as f32).clamp(4.0, 120.0);
                        }
                    }
                    if let Some(sp) = shape.path.subpaths.first() {
                        if !sp.knots.is_empty() {
                            let rad = -(extras.rotation_deg as f64).to_radians();
                            let (cs, sn) = (rad.cos(), rad.sin());
                            let pts: Vec<(f64, f64)> = sp
                                .knots
                                .iter()
                                .map(|k| {
                                    let x = k.anchor.x;
                                    let y = k.anchor.y;
                                    (x * cs - y * sn, x * sn + y * cs)
                                })
                                .collect();
                            let min_x = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                            let min_y = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
                            let top_min_x = pts
                                .iter()
                                .filter(|p| (p.1 - min_y).abs() < 1.5)
                                .map(|p| p.0)
                                .fold(f64::INFINITY, f64::min);
                            if top_min_x.is_finite() && min_x.is_finite() {
                                extras.bg_radius = ((top_min_x - min_x).max(0.0) as f32).clamp(0.0, 80.0);
                            }
                        }
                    }
                }
            }
        }

        if let Some(s) = st {
            extras.weight = s.weight as u32;
            extras.faux_bold = s.faux_bold;
            extras.faux_italic = s.faux_italic;
            extras.baseline_shift = s.baseline_shift_pt;
        }
        if let Some(p) = para_runs.first() {
            extras.first_line_indent = p.style.first_line_indent_pt;
            extras.start_indent = p.style.start_indent_pt;
            extras.end_indent = p.style.end_indent_pt;
            extras.space_before = p.style.space_before_pt;
            extras.space_after = p.style.space_after_pt;
            extras.hyphenate = p.style.hyphenate;
        }
        if let photocraft_doc::text::TextShape::Box { width, .. } = t.shape {
            if width > 1.0 {
                extras.box_width_norm = (width / doc_w).clamp(0.0, 1.0);
            }
        }

        Some(TextLayerStyle {
            layer_id: active_id.0,
            text: t.text.clone(),
            font_family,
            size_px,
            color_hex,
            align,
            bold,
            italic,
            underline,
            strikethrough,
            caps,
            h_scale,
            v_scale,
            tracking,
            line_height,
            vertical,
            warp_style,
            warp_bend,
            warp_h_dist,
            warp_v_dist,
            norm_x,
            norm_y,
            extras,
        })
    }

    /// Creates a new PhotoCraft text layer (`type.create`) or edits an existing text layer in-place
    /// (`type.edit` + `type.setStyle`) + optional curved text warp (`type.warpText`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn add_or_edit_text_layer_impl(
        &self,
        edit_layer_id: Option<u64>,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Metin boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.live_text_bounds_doc = None;
        guard.live_text_preview_thumb = None;
        guard.live_text_proxy_layer_id = None;
        guard.live_text_bg_proxy_layer_id = None;
        guard.live_text_hidden_in_proxy = false;

        let dpi = guard
            .session
            .active()
            .map(|ds| ds.doc().resolution_dpi.max(1.0))
            .unwrap_or(72.0);
        let size_pt = (size_px.max(4.0) * 72.0 / dpi).clamp(0.5, 1296.0);
        let weight: u32 = if bold { 700 } else { 400 };
        let tracking_clamped = tracking.clamp(-100.0, 600.0);
        let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
            json!("auto")
        } else {
            json!((size_pt * line_height.clamp(0.7, 2.8)).clamp(2.0, 2000.0))
        };
        let align_str = normalize_text_align(align.as_str());
        let caps_str = match caps.as_str() {
            "all" | "small" => caps.as_str(),
            _ => "normal",
        };
        let hs = h_scale.clamp(10.0, 1000.0);
        let vs = v_scale.clamp(10.0, 1000.0);
        let orient_str = if vertical { "vertical" } else { "horizontal" };
        let chosen_font = font_family.trim().to_string();

        let before_past = history_past_len(&guard.session);
        let can_edit_existing = edit_layer_id.and_then(|lid| {
            let ds = guard.session.active()?;
            let l = ds.doc().layer(LayerId(lid))?;
            if matches!(l.content, LayerContent::Text(_)) { Some(lid) } else { None }
        });

        let target_layer_id = if let Some(lid) = can_edit_existing {
            let _ = guard.session.execute(
                "type.edit",
                json!({
                    "layer": lid,
                    "text": text,
                    "point": [x, y],
                }),
            );
            let mut style_params = json!({
                "layer": lid,
                "size": size_pt,
                "weight": weight,
                "fauxBold": bold,
                "italic": italic,
                "fauxItalic": italic,
                "underline": underline,
                "strikethrough": strikethrough,
                "caps": caps_str,
                "horizontalScale": hs,
                "verticalScale": vs,
                "color": color_hex,
                "align": align_str,
                "tracking": tracking_clamped,
                "leading": leading_val,
            });
            if !chosen_font.is_empty() {
                style_params["font"] = json!(chosen_font);
            }
            if let Err(e) = guard.session.execute("type.setStyle", style_params) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            let orient_cmd = if vertical { "type.orientation.vertical" } else { "type.orientation.horizontal" };
            let _ = guard.session.execute(orient_cmd, json!({ "layer": lid }));
            Some(lid)
        } else {
            let mut params = json!({
                "text": text,
                "x": x,
                "y": y,
                "size": size_pt,
                "weight": weight,
                "fauxBold": bold,
                "italic": italic,
                "fauxItalic": italic,
                "underline": underline,
                "strikethrough": strikethrough,
                "caps": caps_str,
                "horizontalScale": hs,
                "verticalScale": vs,
                "color": color_hex,
                "align": align_str,
                "tracking": tracking_clamped,
                "leading": leading_val,
                "orientation": orient_str,
            });
            if !chosen_font.is_empty() {
                params["font"] = json!(chosen_font);
            }
            let res = match guard.session.execute("type.create", params) {
                Ok(v) => v,
                Err(e) => {
                    rollback_history_to(&mut guard.session, before_past);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
            };
            res.get("layer").and_then(Value::as_u64)
        };

        // Apply or clear curved Text Warp via type.warpText
        let ws = warp_style.trim();
        let valid_warp = matches!(
            ws,
            "arc" | "arch" | "flag" | "wave" | "bulge" | "fish" | "rise" | "twist" | "inflate" | "squeeze"
        );
        if let Some(lid) = target_layer_id {
            if valid_warp {
                let _ = guard.session.execute(
                    "type.warpText",
                    json!({
                        "layer": lid,
                        "style": ws,
                        "bend": warp_bend.clamp(-100.0, 100.0),
                        "horizontalDistortion": warp_h_dist.clamp(-100.0, 100.0),
                        "verticalDistortion": warp_v_dist.clamp(-100.0, 100.0),
                        "orientation": orient_str,
                    }),
                );
            } else if can_edit_existing.is_some() {
                let _ = guard.session.execute("type.warpText", json!({ "layer": lid, "style": "none" }));
            }
            center_align_point_text_layer_if_needed(&mut guard.session, lid, x, y, align_str);
        }

        collapse_history_since(
            &mut guard.session,
            before_past,
            Some(if can_edit_existing.is_some() { "Metin Düzenle" } else { "Metin Ekle" }),
        );
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Live 60 FPS proxy preview for Typography Studio (especially curved Text Warp `type.warpText`).
    /// Renders the exact PhotoCraft text + warp directly on the 512px proxy document so the user sees
    /// real-time bending, distortion, font, and alignment while dragging sliders.
    #[allow(clippy::too_many_arguments)]
    /// v2.2.0 Parça 1: Applies Text Pro non-destructive extras (Stroke, Drop Shadow, Outer Glow,
    /// Gradient Overlay, Opacity, Blend Mode, Rotation & optional Background Pill Box) to the active text layer.
    pub(super) fn apply_text_pro_extras_impl(
        &self,
        primary_color: String,
        extras: TextProExtras,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;

        let before_past = history_past_len(&guard.session);
        let (aid, doc_w, doc_h, text_bounds) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let id = ds.active_layer().ok_or_else(|| EngineError::InvalidParams { detail: "Aktif katman bulunamadı".into() })?;
            let d = ds.doc();
            let dpi = d.resolution_dpi.max(1.0);
            let b = d.layer(id).map(|l| match &l.content {
                LayerContent::Raster(surf) => surf.content_bounds(),
                LayerContent::Text(t) => {
                    let runs = t.char_runs();
                    let st = runs.first().map(|r| &r.style);
                    let size_pt = st.map(|s| s.size_pt).unwrap_or(48.0).max(0.5);
                    let spx = (size_pt * dpi / 72.0).clamp(8.0, 600.0);
                    let hs = st.map(|s| if s.horizontal_scale <= 5.0 { s.horizontal_scale } else { s.horizontal_scale / 100.0 }).unwrap_or(1.0).clamp(0.5, 2.0);
                    let vs = st.map(|s| if s.vertical_scale <= 5.0 { s.vertical_scale } else { s.vertical_scale / 100.0 }).unwrap_or(1.0).clamp(0.5, 2.0);
                    let lines: Vec<&str> = t.text.split('\n').collect();
                    let max_chars = lines.iter().map(|ln| ln.chars().count()).max().unwrap_or(1).max(1) as f32;
                    let est_w = (max_chars * spx * 0.62 * hs).max(spx * 1.4);
                    let est_h = (lines.len() as f32 * spx * 1.25 * vs).max(spx * 1.1);
                    let cx = t.transform.m[4] as f32;
                    let cy = t.transform.m[5] as f32;
                    Rect {
                        x0: (cx - est_w * 0.5).floor() as i32,
                        y0: (cy - est_h * 0.5).floor() as i32,
                        x1: (cx + est_w * 0.5).ceil() as i32,
                        y1: (cy + est_h * 0.5).ceil() as i32,
                    }
                }
                _ => d.bounds(),
            });
            (id, d.size.width.max(1) as f32, d.size.height.max(1) as f32, b)
        };

        // 0. Real Upstream Paragraph Box, ParagraphStyle & Rich Character Runs (v2.9.58)
        let (base_pt, anchor_x, anchor_y, cur_align) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            if let Some(LayerContent::Text(t)) = ds.doc().layer(aid).map(|l| &l.content) {
                let pt = t.char_runs().first().map(|r| r.style.size_pt).unwrap_or(t.size_pt).max(1.0);
                let ax = t.transform.m[4] as f32;
                let ay = t.transform.m[5] as f32;
                let al = match t.paragraph_runs().first().map(|p| p.style.align) {
                    Some(photocraft_doc::text::TextAlign::Left) => "left",
                    Some(photocraft_doc::text::TextAlign::Right) => "right",
                    Some(photocraft_doc::text::TextAlign::JustifyLeft) => "justify",
                    Some(photocraft_doc::text::TextAlign::JustifyCenter) => "justifyCenter",
                    Some(photocraft_doc::text::TextAlign::JustifyRight) => "justifyRight",
                    Some(photocraft_doc::text::TextAlign::JustifyAll) => "justifyAll",
                    _ => "center",
                };
                (pt, ax, ay, al.to_string())
            } else {
                (24.0, doc_w * 0.5, doc_h * 0.5, "center".to_string())
            }
        };
        apply_text_paragraph_and_runs_locked(
            &mut guard.session,
            aid.0,
            doc_w,
            doc_h,
            anchor_x,
            anchor_y,
            &cur_align,
            base_pt,
            1.0,
            &extras,
        )?;

        // 1. Opacity & Blend Mode
        let op = extras.opacity.clamp(0.05, 1.0);
        let blend = match extras.blend_mode.as_str() {
            "Normal" | "Multiply" | "Screen" | "Overlay" | "SoftLight" | "HardLight" | "Darken" | "Lighten" => extras.blend_mode.as_str(),
            _ => "Normal",
        };
        let _ = guard.session.execute(
            "layer.setProps",
            json!({
                "layer": aid.0,
                "opacity": op as f64,
                "blend": blend
            }),
        );

        // 2. Non-destructive Layer FX (Stroke, Drop Shadow, Outer Glow, Gradient Fill)
        let mut effects: Vec<Value> = Vec::new();
        if extras.gradient_enabled {
            effects.push(json!({
                "kind": "gradientOverlay",
                "params": {
                    "from": primary_color,
                    "to": extras.gradient_end_color,
                    "opacity": 100.0,
                    "angle": extras.gradient_angle.clamp(-180.0, 180.0) as f64,
                    "style": "linear",
                    "blend": "Normal"
                }
            }));
        }
        if extras.stroke_width > 0.4 {
            effects.push(json!({
                "kind": "stroke",
                "params": {
                    "color": extras.stroke_color,
                    "size": extras.stroke_width.clamp(1.0, 60.0) as f64,
                    "opacity": 100.0,
                    "position": "outside",
                    "blend": "Normal"
                }
            }));
        }
        if extras.glow_size > 0.4 {
            effects.push(json!({
                "kind": "outerGlow",
                "params": {
                    "color": extras.glow_color,
                    "size": extras.glow_size.clamp(1.0, 80.0) as f64,
                    "opacity": 85.0,
                    "blend": "Screen"
                }
            }));
        }
        if extras.shadow_enabled {
            effects.push(json!({
                "kind": "dropShadow",
                "params": {
                    "color": extras.shadow_color,
                    "size": extras.shadow_blur.clamp(0.0, 60.0) as f64,
                    "distance": extras.shadow_distance.clamp(0.0, 80.0) as f64,
                    "angle": extras.shadow_angle.clamp(-180.0, 180.0) as f64,
                    "opacity": 82.0,
                    "blend": "Multiply"
                }
            }));
        }
        if effects.is_empty() {
            let _ = guard.session.execute("layer.layerStyle.clear", json!({ "layer": aid.0 }));
        } else {
            let _ = guard.session.execute(
                "layer.layerStyle.replace",
                json!({ "layer": aid.0, "effects": effects }),
            );
        }

        // 3. Measure current rotation; if already rotated, temporarily unrotate to 0 deg before measuring
        // exact_layer_bounds_locked so re-applying never inflates the rotated AABB background box.
        let current_rot_deg = guard
            .session
            .active()
            .and_then(|ds| ds.doc().layer(aid))
            .and_then(|l| match &l.content {
                LayerContent::Text(t) => Some((t.transform.m[1].atan2(t.transform.m[0])).to_degrees() as f32),
                _ => None,
            })
            .unwrap_or(0.0);
        let target_rot_deg = extras.rotation_deg.clamp(-180.0, 180.0);
        let unrotated_for_measure = if current_rot_deg.abs() > 0.05 && (extras.bg_enabled || (target_rot_deg - current_rot_deg).abs() > 0.05) {
            let _ = guard.session.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": (-current_rot_deg) as f64,
                    "interpolation": "bicubic"
                }),
            );
            true
        } else {
            false
        };

        let fresh_text_bounds = guard
            .session
            .active()
            .and_then(|ds| ds.doc().layer(aid).and_then(|l| exact_layer_bounds_locked(ds.doc(), l)))
            .or(text_bounds);

        let mut apply_rot = if unrotated_for_measure {
            target_rot_deg
        } else {
            target_rot_deg - current_rot_deg
        };
        while apply_rot > 180.0 {
            apply_rot -= 360.0;
        }
        while apply_rot < -180.0 {
            apply_rot += 360.0;
        }
        if apply_rot.abs() > 0.05 {
            let _ = guard.session.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": apply_rot as f64,
                    "interpolation": "bicubic"
                }),
            );
        }

        // 4. Optional Background Pill Box placed directly behind text layer (deterministic dedup)
        let bg_tag = format!("Metin Arka Planı #{}", aid.0);
        let existing_bg_ids: Vec<u64> = guard
            .session
            .active()
            .map(|ds| {
                ds.doc()
                    .walk()
                    .into_iter()
                    .filter(|(_, _, l)| l.name == bg_tag)
                    .map(|(_, _, l)| l.id.0)
                    .collect()
            })
            .unwrap_or_default();
        for old_bg_id in existing_bg_ids {
            let _ = guard.session.execute("layer.delete", json!({ "layer": old_bg_id }));
        }
        if let Some(ds) = guard.session.active_mut() {
            let _ = ds.set_active_layer(Some(aid));
        }

        if extras.bg_enabled {
            if let Some(b) = fresh_text_bounds {
                let pad = extras.bg_padding.clamp(4.0, 120.0);
                let x0 = (b.x0 as f32 - pad).clamp(0.0, doc_w);
                let y0 = (b.y0 as f32 - pad * 0.7).clamp(0.0, doc_h);
                let x1 = (b.x1 as f32 + pad).clamp(x0 + 8.0, doc_w);
                let y1 = (b.y1 as f32 + pad * 0.7).clamp(y0 + 8.0, doc_h);
                let bg_params = build_shape_params(
                    "roundedRect",
                    x0,
                    y0,
                    x1,
                    y1,
                    &extras.bg_color,
                    "",
                    0.0,
                    extras.bg_radius.clamp(0.0, 80.0),
                    4,
                );
                if let Err(e) = guard.session.execute("shape.create", bg_params) {
                    rollback_history_to(&mut guard.session, before_past);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
                if let Some(bg_id) = guard.session.active().and_then(|ds| ds.active_layer()) {
                    if let Err(e) = guard.session.execute(
                        "layer.setProps",
                        json!({
                            "layer": bg_id.0,
                            "name": bg_tag,
                            "opacity": extras.bg_opacity.clamp(0.05, 1.0) as f64
                        }),
                    ) {
                        rollback_history_to(&mut guard.session, before_past);
                        return Err(EngineError::CommandFailed { detail: e.to_string() });
                    }
                    if extras.rotation_deg.abs() > 0.05 {
                        if let Err(e) = guard.session.execute(
                            "edit.transform",
                            json!({
                                "dx": 0.0,
                                "dy": 0.0,
                                "scaleX": 100.0,
                                "scaleY": 100.0,
                                "rotate": extras.rotation_deg.clamp(-180.0, 180.0) as f64,
                                "interpolation": "bicubic"
                            }),
                        ) {
                            rollback_history_to(&mut guard.session, before_past);
                            return Err(EngineError::CommandFailed { detail: e.to_string() });
                        }
                    }
                    if let Err(e) = guard.session.execute("layer.arrange.sendBackward", json!({})) {
                        rollback_history_to(&mut guard.session, before_past);
                        return Err(EngineError::CommandFailed { detail: e.to_string() });
                    }
                }
                if let Some(ds) = guard.session.active_mut() {
                    let _ = ds.set_active_layer(Some(aid));
                }
            }
        }

        collapse_history_since(&mut guard.session, before_past, Some("Metin Stili"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_text_preview_impl(
        &self,
        edit_layer_id: Option<u64>,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
    ) -> Result<(), EngineError> {
        self.update_proxy_text_pro_preview(
            edit_layer_id,
            text,
            x,
            y,
            size_px,
            color_hex,
            align,
            font_family,
            bold,
            italic,
            underline,
            strikethrough,
            caps,
            h_scale,
            v_scale,
            tracking,
            line_height,
            vertical,
            warp_style,
            warp_bend,
            warp_h_dist,
            warp_v_dist,
            TextProExtras::default(),
        )
    }

    /// v2.9.58 — Converts the active text layer between Point Text and Paragraph Text
    /// (`type.convertToParagraphText` / `type.convertToPointText`).
    pub(super) fn convert_text_shape_pro_impl(&self, to_paragraph: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let cmd = if to_paragraph {
            "type.convertToParagraphText"
        } else {
            "type.convertToPointText"
        };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn apply_text_kern_pair_pro_impl(
        &self,
        caret_char: u32,
        delta_em_1000: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let aid = guard
            .session
            .active()
            .and_then(|ds| ds.active_layer())
            .ok_or_else(|| EngineError::InvalidParams { detail: "Aktif metin katmanı bulunamadı".into() })?;
        let delta = if delta_em_1000.is_finite() {
            delta_em_1000.clamp(-1000.0, 10000.0) as f64
        } else {
            0.0
        };
        guard
            .session
            .execute(
                "type.edit",
                json!({
                    "layer": aid.0,
                    "kernPair": { "at": caret_char as u64, "by": delta }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Harf Çifti Kerning"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_text_pro_preview_impl(
        &self,
        edit_layer_id: Option<u64>,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
        extras: TextProExtras,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let sc = proxy.scale;
        let mut computed_text_bounds: Option<LayerBounds> = None;
        let mut computed_text_thumb: Option<LayerThumbnail> = None;
        let mut computed_text_lid: Option<u64> = None;
        let mut computed_bg_lid: Option<u64> = None;
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }

        if let Some(eid) = edit_layer_id {
            if let Some(ds) = ps.active_mut() {
                let old_bg_name = format!("Metin Arka Planı #{eid}");
                let doc = Arc::make_mut(ds.doc_mut());
                fn hide_matching_layers(layers: &mut [photocraft_doc::Layer], eid: u64, old_bg_name: &str) {
                    for l in layers.iter_mut() {
                        if l.id.0 == eid || l.name == old_bg_name {
                            l.visible = false;
                        }
                        if let Some(children) = l.children_mut() {
                            hide_matching_layers(children, eid, old_bg_name);
                        }
                    }
                }
                hide_matching_layers(&mut doc.layers, eid, &old_bg_name);
            }
        }

        if !text.trim().is_empty() {
            let dpi = ps.active().map(|ds| ds.doc().resolution_dpi.max(1.0)).unwrap_or(72.0);
            let scaled_px = (size_px.max(4.0) * sc).max(2.0);
            let size_pt = (scaled_px * 72.0 / dpi).clamp(0.5, 1296.0);
            let weight: u32 = if bold { 700 } else { 400 };
            let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
                json!("auto")
            } else {
                json!((size_pt * line_height.clamp(0.7, 2.8)).clamp(1.0, 2000.0))
            };
            let align_str = normalize_text_align(align.as_str());
            let caps_str = match caps.as_str() {
                "all" | "small" => caps.as_str(),
                _ => "normal",
            };
            let orient_str = if vertical { "vertical" } else { "horizontal" };
            let px_x = x * sc;
            let px_y = (y - extras.baseline_shift) * sc;
            let mut params = json!({
                "text": text,
                "x": px_x,
                "y": px_y,
                "size": size_pt,
                "weight": weight,
                "fauxBold": bold,
                "italic": italic,
                "fauxItalic": italic,
                "underline": underline,
                "strikethrough": strikethrough,
                "caps": caps_str,
                "horizontalScale": h_scale.clamp(10.0, 1000.0),
                "verticalScale": v_scale.clamp(10.0, 1000.0),
                "color": color_hex,
                "align": align_str,
                "tracking": tracking.clamp(-100.0, 600.0),
                "leading": leading_val,
                "orientation": orient_str,
            });
            let chosen_font = font_family.trim();
            if !chosen_font.is_empty() {
                params["font"] = json!(chosen_font);
            }
            if let Ok(res) = ps.execute("type.create", params) {
                if let Some(lid) = res.get("layer").and_then(Value::as_u64) {
                    let (pw, ph) = ps.active().map(|d| (d.doc().size.width.max(1) as f32, d.doc().size.height.max(1) as f32)).unwrap_or((512.0, 512.0));
                    let _ = apply_text_paragraph_and_runs_locked(
                        &mut ps,
                        lid,
                        pw,
                        ph,
                        px_x,
                        px_y,
                        align_str,
                        size_pt,
                        sc,
                        &extras,
                    );
                    let ws = warp_style.trim();
                    if !ws.is_empty() && ws != "none" {
                        let _ = ps.execute(
                            "type.warpText",
                            json!({
                                "layer": lid,
                                "style": ws,
                                "bend": warp_bend.clamp(-100.0, 100.0),
                                "horizontalDistortion": warp_h_dist.clamp(-100.0, 100.0),
                                "verticalDistortion": warp_v_dist.clamp(-100.0, 100.0),
                                "orientation": orient_str,
                            }),
                        );
                    }
                    let op = extras.opacity.clamp(0.05, 1.0);
                    let blend = match extras.blend_mode.as_str() {
                        "Normal" | "Multiply" | "Screen" | "Overlay" | "SoftLight" | "HardLight" | "Darken" | "Lighten" => extras.blend_mode.as_str(),
                        _ => "Normal",
                    };
                    let _ = ps.execute("layer.setProps", json!({ "layer": lid, "opacity": op as f64, "blend": blend }));

                    let mut effects: Vec<Value> = Vec::new();
                    if extras.gradient_enabled {
                        effects.push(json!({
                            "kind": "gradientOverlay",
                            "params": {
                                "from": color_hex,
                                "to": extras.gradient_end_color,
                                "opacity": 100.0,
                                "angle": extras.gradient_angle.clamp(-180.0, 180.0) as f64,
                                "style": "linear",
                                "blend": "Normal"
                            }
                        }));
                    }
                    if extras.stroke_width > 0.4 {
                        effects.push(json!({
                            "kind": "stroke",
                            "params": {
                                "color": extras.stroke_color,
                                "size": (extras.stroke_width * sc).clamp(1.0, 60.0) as f64,
                                "opacity": 100.0,
                                "position": "outside",
                                "blend": "Normal"
                            }
                        }));
                    }
                    if extras.glow_size > 0.4 {
                        effects.push(json!({
                            "kind": "outerGlow",
                            "params": {
                                "color": extras.glow_color,
                                "size": (extras.glow_size * sc).clamp(1.0, 80.0) as f64,
                                "opacity": 85.0,
                                "blend": "Screen"
                            }
                        }));
                    }
                    if extras.shadow_enabled {
                        effects.push(json!({
                            "kind": "dropShadow",
                            "params": {
                                "color": extras.shadow_color,
                                "size": (extras.shadow_blur * sc).clamp(0.0, 60.0) as f64,
                                "distance": (extras.shadow_distance * sc).clamp(0.0, 80.0) as f64,
                                "angle": extras.shadow_angle.clamp(-180.0, 180.0) as f64,
                                "opacity": 82.0,
                                "blend": "Multiply"
                            }
                        }));
                    }
                    if !effects.is_empty() {
                        let _ = ps.execute("layer.layerStyle.replace", json!({ "layer": lid, "effects": effects }));
                    }

                    if extras.box_width_norm < 0.05 {
                        center_align_point_text_layer_if_needed(&mut ps, lid, px_x, px_y, align_str);
                    }
                    computed_text_lid = Some(lid);
                    let mut computed_proxy_bounds: Option<photocraft_geom::Rect> = None;
                    // Measure exact unrotated bounds & render transparent unrotated bitmap BEFORE edit.transform rotation
                    if let Some(ds) = ps.active() {
                        if let Some(layer) = ds.doc().layer(LayerId(lid)) {
                            if let Some(b) = exact_layer_bounds_locked(ds.doc(), layer) {
                                if !b.is_empty() {
                                    computed_proxy_bounds = Some(b);
                                    let inv_sc = if sc > 0.001 { 1.0 / sc } else { 1.0 };
                                    computed_text_bounds = Some(LayerBounds {
                                        x0: (b.x0 as f32) * inv_sc,
                                        y0: (b.y0 as f32) * inv_sc,
                                        x1: (b.x1 as f32) * inv_sc,
                                        y1: (b.y1 as f32) * inv_sc,
                                    });
                                    let bw = b.width().max(1) as u32;
                                    let bh = b.height().max(1) as u32;
                                    let max_dim = 768u32;
                                    let t_scale = (max_dim as f32 / bw.max(bh) as f32).min(1.0);
                                    let tw = ((bw as f32 * t_scale).round() as u32).clamp(1, max_dim);
                                    let th = ((bh as f32 * t_scale).round() as u32).clamp(1, max_dim);
                                    let rgba = render_layer_thumbnail_from_region(ds.doc(), layer, b, tw, th, false);
                                    computed_text_thumb = Some(LayerThumbnail { width: tw, height: th, rgba });
                                }
                            }
                        }
                    }

                    if extras.rotation_deg.abs() > 0.05 {
                        let _ = ps.execute(
                            "edit.transform",
                            json!({
                                "dx": 0.0, "dy": 0.0,
                                "scaleX": 100.0, "scaleY": 100.0,
                                "rotate": extras.rotation_deg.clamp(-180.0, 180.0) as f64,
                                "interpolation": "bicubic"
                            }),
                        );
                    }

                    if extras.bg_enabled {
                        if let Some(b) = computed_proxy_bounds {
                            let pw = ps.active().map(|ds| ds.doc().size.width.max(1) as f32).unwrap_or(512.0);
                            let ph = ps.active().map(|ds| ds.doc().size.height.max(1) as f32).unwrap_or(512.0);
                            let pad = (extras.bg_padding * sc).clamp(3.0, 80.0);
                            let x0 = (b.x0 as f32 - pad).clamp(0.0, pw - 8.0);
                            let y0 = (b.y0 as f32 - pad * 0.7).clamp(0.0, ph - 8.0);
                            let x1 = (b.x1 as f32 + pad).clamp(x0 + 8.0, pw);
                            let y1 = (b.y1 as f32 + pad * 0.7).clamp(y0 + 8.0, ph);
                            let bg_params = build_shape_params(
                                "roundedRect",
                                x0,
                                y0,
                                x1,
                                y1,
                                &extras.bg_color,
                                "",
                                0.0,
                                (extras.bg_radius * sc).clamp(0.0, 60.0),
                                4,
                            );
                            let _ = ps.execute("shape.create", bg_params);
                            if let Some(ds) = ps.active() {
                                if let Some(bg_id) = ds.active_layer() {
                                    computed_bg_lid = Some(bg_id.0);
                                    let _ = ps.execute("layer.setProps", json!({ "layer": bg_id.0, "opacity": extras.bg_opacity.clamp(0.05, 1.0) as f64 }));
                                    if extras.rotation_deg.abs() > 0.05 {
                                        let _ = ps.execute(
                                            "edit.transform",
                                            json!({
                                                "dx": 0.0, "dy": 0.0,
                                                "scaleX": 100.0, "scaleY": 100.0,
                                                "rotate": extras.rotation_deg.clamp(-180.0, 180.0) as f64,
                                                "interpolation": "bicubic"
                                            }),
                                        );
                                    }
                                    let _ = ps.execute("layer.arrange.sendBackward", json!({}));
                                }
                            }
                        }
                    }
                }
            }
        }
        proxy.selection_only = false;
        proxy.session = ps;
        guard.live_text_bounds_doc = computed_text_bounds;
        guard.live_text_preview_thumb = computed_text_thumb;
        guard.live_text_proxy_layer_id = computed_text_lid;
        guard.live_text_bg_proxy_layer_id = computed_bg_lid;
        guard.live_text_hidden_in_proxy = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn get_live_text_bounds_doc_impl(&self) -> Option<LayerBounds> {
        self.core.lock().live_text_bounds_doc.clone()
    }

    pub(super) fn get_live_text_preview_thumb_impl(&self) -> Option<LayerThumbnail> {
        self.core.lock().live_text_preview_thumb.clone()
    }

    pub(super) fn set_live_text_hidden_in_proxy_impl(&self, hidden: bool) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_text_hidden_in_proxy = hidden;
        let lid_opt = guard.live_text_proxy_layer_id;
        let bg_lid_opt = guard.live_text_bg_proxy_layer_id;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut changed = false;
            if let Some(lid) = lid_opt {
                let _ = proxy.session.execute(
                    "layer.setProps",
                    json!({ "layer": lid, "visible": !hidden }),
                );
                changed = true;
            }
            if let Some(bg_lid) = bg_lid_opt {
                let _ = proxy.session.execute(
                    "layer.setProps",
                    json!({ "layer": bg_lid, "visible": !hidden }),
                );
                changed = true;
            }
            if changed {
                guard.mark_full_dirty();
            }
        }
        Ok(())
    }

    /// Creates an anti-aliased glyph-shaped selection mask (`type.createSelection`) without leaving a text layer behind.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn create_text_selection_mask_impl(
        &self,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        align: String,
        font_family: String,
        bold: bool,
        italic: bool,
        caps: String,
        h_scale: f32,
        v_scale: f32,
        tracking: f32,
        line_height: f32,
        vertical: bool,
        warp_style: String,
        warp_bend: f32,
        warp_h_dist: f32,
        warp_v_dist: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Metin boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.live_text_bounds_doc = None;
        guard.live_text_preview_thumb = None;
        guard.live_text_proxy_layer_id = None;
        guard.live_text_bg_proxy_layer_id = None;
        guard.live_text_hidden_in_proxy = false;

        let dpi = guard
            .session
            .active()
            .map(|ds| ds.doc().resolution_dpi.max(1.0))
            .unwrap_or(72.0);
        let size_pt = (size_px.max(4.0) * 72.0 / dpi).clamp(0.5, 1296.0);
        let weight: u32 = if bold { 700 } else { 400 };
        let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
            json!("auto")
        } else {
            json!((size_pt * line_height.clamp(0.7, 2.8)).clamp(2.0, 2000.0))
        };
        let align_str = normalize_text_align(align.as_str());
        let caps_str = match caps.as_str() {
            "all" | "small" => caps.as_str(),
            _ => "normal",
        };
        let orient_str = if vertical { "vertical" } else { "horizontal" };
        let mut params = json!({
            "text": text,
            "x": x,
            "y": y,
            "size": size_pt,
            "weight": weight,
            "fauxBold": bold,
            "italic": italic,
            "fauxItalic": italic,
            "caps": caps_str,
            "horizontalScale": h_scale.clamp(10.0, 1000.0),
            "verticalScale": v_scale.clamp(10.0, 1000.0),
            "align": align_str,
            "tracking": tracking.clamp(-100.0, 600.0),
            "leading": leading_val,
            "orientation": orient_str,
        });
        let chosen_font = font_family.trim();
        if !chosen_font.is_empty() {
            params["font"] = json!(chosen_font);
        }
        let ws = warp_style.trim();
        let valid_warp = matches!(
            ws,
            "arc" | "arch" | "flag" | "wave" | "bulge" | "fish" | "rise" | "twist" | "inflate" | "squeeze"
        );
        if valid_warp {
            let res = guard
                .session
                .execute("type.create", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            if let Some(lid) = res.get("layer").and_then(Value::as_u64) {
                let _ = guard.session.execute(
                    "type.warpText",
                    json!({
                        "layer": lid,
                        "style": ws,
                        "bend": warp_bend.clamp(-100.0, 100.0),
                        "horizontalDistortion": warp_h_dist.clamp(-100.0, 100.0),
                        "verticalDistortion": warp_v_dist.clamp(-100.0, 100.0),
                        "orientation": orient_str,
                    }),
                );
                guard
                    .session
                    .execute("type.createSelection", json!({ "layer": lid, "removeLayer": true }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        } else {
            guard
                .session
                .execute("type.createSelection", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// Rasterizes the currently active Text layer into a normal editable pixel layer (`type.rasterize`).
    pub(super) fn rasterize_active_text_layer_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard
            .session
            .execute("type.rasterize", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn add_text_layer_impl(
        &self,
        text: String,
        x: f32,
        y: f32,
        size_px: f32,
        color_hex: String,
        align: String,
    ) -> Result<DocumentInfo, EngineError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Metin boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        let dpi = guard
            .session
            .active()
            .map(|ds| ds.doc().resolution_dpi.max(1.0))
            .unwrap_or(72.0);
        let size_pt = (size_px.max(8.0) * 72.0 / dpi).clamp(6.0, 1296.0);

        // Pick Roboto if available in /system/fonts, else first discovered font family
        let mut chosen_font: Option<String> = None;
        if let Ok(fonts_val) = guard.session.execute("type.fonts", json!({})) {
            let list = fonts_val
                .get("fonts")
                .and_then(Value::as_array)
                .or_else(|| fonts_val.as_array());
            if let Some(arr) = list {
                let mut first_name: Option<String> = None;
                for item in arr {
                    let name = item
                        .as_str()
                        .or_else(|| item.get("family").and_then(Value::as_str))
                        .or_else(|| item.get("name").and_then(Value::as_str));
                    if let Some(n) = name {
                        if first_name.is_none() {
                            first_name = Some(n.to_string());
                        }
                        if n.eq_ignore_ascii_case("Roboto") || n.eq_ignore_ascii_case("Noto Sans") {
                            chosen_font = Some(n.to_string());
                            break;
                        }
                    }
                }
                if chosen_font.is_none() {
                    chosen_font = first_name;
                }
            }
        }

        let mut params = json!({
            "x": x as f64,
            "y": y as f64,
            "text": trimmed,
            "size": size_pt,
            "color": color_hex,
            "align": align,
        });
        if let Some(f) = chosen_font {
            params["font"] = json!(f);
        }

        guard
            .session
            .execute("type.create", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Tiled upstream Unsharp Mask sharpen (`filter.sharpen.unsharpMask`) with transparency, lock & selection parity.
    pub(super) fn apply_sharpen_fast_impl(&self, amount: f32) -> Result<DocumentInfo, EngineError> {
        let amt = amount.clamp(0.0, 250.0);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        if amt >= 1.0 {
            execute_filter_cmd_with_target(
                &mut guard.session,
                all_layers,
                "filter.sharpen.unsharpMask",
                json!({ "amount": amt as f64, "radius": 1.5, "threshold": 0 }),
                Some("Keskinleştirme"),
            )?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for Vector Shapes (`shape.create`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn update_proxy_shape_impl(
        &self,
        kind: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        corner_radius: f32,
        sides: u32,
        rotation_deg: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let sc = proxy.scale;
        let params = build_shape_params(
            &kind,
            x0 * sc,
            y0 * sc,
            x1 * sc,
            y1 * sc,
            &fill_hex,
            &stroke_hex,
            stroke_width * sc,
            corner_radius * sc,
            sides,
        );
        let _ = ps.execute("shape.create", params);
        if rotation_deg.is_finite() && rotation_deg.abs() > 0.05 {
            let _ = ps.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": rotation_deg as f64,
                    "interpolation": "bilinear"
                }),
            );
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits a native Vector Shape layer (`shape.create`) — movable, scalable, rotatable & compatible with Layer FX.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn create_shape_layer_impl(
        &self,
        kind: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        corner_radius: f32,
        sides: u32,
        rotation_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let before_past = history_past_len(&guard.session);
        let params = build_shape_params(
            &kind,
            x0,
            y0,
            x1,
            y1,
            &fill_hex,
            &stroke_hex,
            stroke_width,
            corner_radius,
            sides,
        );
        guard
            .session
            .execute("shape.create", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if rotation_deg.is_finite() && rotation_deg.abs() > 0.05 {
            if let Err(e) = guard.session.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": rotation_deg as f64,
                    "interpolation": "bicubic"
                }),
            ) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            collapse_history_since(&mut guard.session, before_past, Some("Vektör Şekil"));
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn artboard_new_pro_impl(
        &self,
        name: String,
        width: u32,
        height: u32,
        bg_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let w = width.clamp(64, 4096) as f64;
        let h = height.clamp(64, 4096) as f64;
        let bg = match bg_mode.as_str() {
            "black" => "black",
            "transparent" => "transparent",
            _ => "white",
        };
        let has_artboard = guard
            .session
            .active()
            .map(|ds| ds.doc().layers.iter().any(|l| l.artboard().is_some()))
            .unwrap_or(false);
        let mut ab_params = json!({
            "name": if name.trim().is_empty() { "Tasarım Yüzeyi".to_string() } else { name.trim().to_string() },
            "rect": [0.0, 0.0, w, h],
            "background": bg
        });
        if !has_artboard {
            ab_params["takeBackground"] = json!(true);
        }
        guard
            .session
            .execute("layer.new.artboard", ab_params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn artboard_add_beside_pro_impl(
        &self,
        side: String,
        duplicate: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let s = match side.as_str() {
            "left" | "top" | "bottom" => side,
            _ => "right".to_string(),
        };
        guard
            .session
            .execute("layer.artboard.addBeside", json!({ "side": s, "duplicate": duplicate }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn artboard_from_layers_pro_impl(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute(
                "layer.new.artboardFromLayers",
                json!({ "name": if name.trim().is_empty() { "Artboard".to_string() } else { name.trim().to_string() } }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn export_artboards_pdf_bytes_impl(
        &self,
        include_bg: bool,
        include_name: bool,
    ) -> Result<Vec<u8>, EngineError> {
        let mut guard = self.core.lock();
        let tmp = std::env::temp_dir().join(format!(
            "stonebridge_artboards_{}.pdf",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        let path_str = tmp.to_string_lossy().to_string();
        let res = guard.session.execute(
            "file.export.artboardsToPdf",
            json!({
                "path": path_str,
                "includeBackground": include_bg,
                "includeName": include_name
            }),
        );
        match res {
            Ok(_) => {
                let bytes = std::fs::read(&tmp)
                    .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
                let _ = std::fs::remove_file(&tmp);
                Ok(bytes)
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                Err(EngineError::CommandFailed { detail: e.to_string() })
            }
        }
    }

    pub(super) fn slice_list_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("slice.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn slice_action_pro_impl(
        &self,
        action: String,
        rows: u32,
        cols: u32,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let before_past = history_past_len(&guard.session);
        let res = match action.as_str() {
            "fromLayer" => guard.session.execute("layer.newLayerBasedSlice", json!({})),
            "fromGuides" => guard.session.execute("slice.fromGuides", json!({})),
            "divide" => {
                let r = rows.clamp(1, 12);
                let c = cols.clamp(1, 12);
                // Best-effort: if the layer already has a slice, proceed directly to slice.divide.
                let _ = guard.session.execute("layer.newLayerBasedSlice", json!({}));
                guard.session.execute(
                    "slice.divide",
                    json!({ "number": 1, "horizontal": r, "vertical": c })
                )
            }
            "clear" => guard.session.execute("view.clearSlices", json!({})),
            _ => guard.session.execute("slice.list", json!({})),
        };
        let val = match res {
            Ok(v) => v,
            Err(e) => {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };
        if matches!(action.as_str(), "fromLayer" | "fromGuides" | "divide" | "clear") {
            collapse_history_since(&mut guard.session, before_past, Some("Dilimleme"));
        }
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub(super) fn type_opentype_toggle_pro_impl(
        &self,
        feature: String,
        enabled: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let cmd = match feature.as_str() {
            "standardLigatures" => "type.openType.standardLigatures",
            "discretionaryLigatures" => "type.openType.discretionaryLigatures",
            "swash" => "type.openType.swash",
            "stylisticAlternates" => "type.openType.stylisticAlternates",
            "contextualAlternates" => "type.openType.contextualAlternates",
            "titlingAlternates" => "type.openType.titlingAlternates",
            "fractions" => "type.openType.fractions",
            "oldstyle" => "type.openType.oldstyle",
            "ordinals" => "type.openType.ordinals",
            "ornaments" => "type.openType.ornaments",
            "set1" => "type.openType.stylisticSets.set1",
            "set2" => "type.openType.stylisticSets.set2",
            "set3" => "type.openType.stylisticSets.set3",
            "set4" => "type.openType.stylisticSets.set4",
            "set5" => "type.openType.stylisticSets.set5",
            "set6" => "type.openType.stylisticSets.set6",
            "set7" => "type.openType.stylisticSets.set7",
            "set8" => "type.openType.stylisticSets.set8",
            "set9" => "type.openType.stylisticSets.set9",
            "set10" => "type.openType.stylisticSets.set10",
            "set11" => "type.openType.stylisticSets.set11",
            "set12" => "type.openType.stylisticSets.set12",
            "set13" => "type.openType.stylisticSets.set13",
            "set14" => "type.openType.stylisticSets.set14",
            "set15" => "type.openType.stylisticSets.set15",
            "set16" => "type.openType.stylisticSets.set16",
            "set17" => "type.openType.stylisticSets.set17",
            "set18" => "type.openType.stylisticSets.set18",
            "set19" => "type.openType.stylisticSets.set19",
            "set20" => "type.openType.stylisticSets.set20",
            _ => return Err(EngineError::InvalidParams { detail: format!("Bilinmeyen OpenType özelliği: {feature}") }),
        };
        guard
            .session
            .execute(cmd, json!({ "on": enabled }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("OpenType Özelliği"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn set_text_numerals_pro_impl(&self, style: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let cmd = match style.as_str() {
            "default" => "type.openType.numerals.default",
            "lining" => "type.openType.numerals.lining",
            "oldstyle" => "type.openType.numerals.oldstyle",
            "proportional" => "type.openType.numerals.proportional",
            "tabular" => "type.openType.numerals.tabular",
            "proportionalLining" => "type.openType.numerals.proportionalLining",
            "tabularLining" => "type.openType.numerals.tabularLining",
            "proportionalOldstyle" => "type.openType.numerals.proportionalOldstyle",
            "tabularOldstyle" => "type.openType.numerals.tabularOldstyle",
            _ => return Err(EngineError::InvalidParams { detail: format!("Bilinmeyen rakam stili: {style}") }),
        };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Rakam Biçimi"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn list_text_styles_json_impl(&self, paragraph: bool) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let cmd = if paragraph { "type.paragraphStyle.list" } else { "type.characterStyle.list" };
        let res = guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(res.to_string())
    }

    pub(super) fn create_text_style_pro_impl(&self, paragraph: bool, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let before_past = history_past_len(&guard.session);
        let cmd = if paragraph { "type.paragraphStyle.new" } else { "type.characterStyle.new" };
        let trimmed = name.trim();
        let params = if trimmed.is_empty() {
            json!({ "fromSelection": true })
        } else {
            json!({ "name": trimmed, "fromSelection": true })
        };
        let res = guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Metin Stili Kaydet"));
        Ok(res.to_string())
    }

    pub(super) fn apply_text_style_pro_impl(&self, paragraph: bool, style_id: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let cmd = if paragraph { "type.paragraphStyle.apply" } else { "type.characterStyle.apply" };
        guard
            .session
            .execute(cmd, json!({ "id": style_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Metin Stili Uygula"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn delete_text_style_pro_impl(&self, paragraph: bool, style_id: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let before_past = history_past_len(&guard.session);
        let cmd = if paragraph { "type.paragraphStyle.delete" } else { "type.characterStyle.delete" };
        let res = guard
            .session
            .execute(cmd, json!({ "id": style_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Metin Stili Sil"));
        Ok(res.to_string())
    }

    pub(super) fn save_or_load_default_type_styles_pro_impl(&self, save: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let cmd = if save { "type.saveDefaultTypeStyles" } else { "type.loadDefaultTypeStyles" };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(
            &mut guard.session,
            before_past,
            Some(if save { "Varsayılan Stil Kaydet" } else { "Varsayılan Stil Yükle" }),
        );
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn hit_test_text_pro_impl(&self, doc_x: f32, doc_y: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = json!({
            "x": if doc_x.is_finite() { doc_x as f64 } else { 0.0 },
            "y": if doc_y.is_finite() { doc_y as f64 } else { 0.0 }
        });
        if let Some(aid) = guard.session.active().and_then(|ds| {
            let id = ds.active_layer()?;
            if matches!(ds.doc().layer(id).map(|l| &l.content), Some(LayerContent::Text(_))) {
                Some(id.0)
            } else {
                None
            }
        }) {
            params["layer"] = json!(aid);
        }
        let res = guard
            .session
            .execute("type.hitTest", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(res.to_string())
    }

    pub(super) fn replace_all_missing_fonts_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        guard
            .session
            .execute("type.replaceAllMissingFonts", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Eksik Fontları Düzelt"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_all_text_layers_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        guard
            .session
            .execute("type.updateAllTextLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Metin Katmanlarını Güncelle"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn type_orientation_pro_impl(&self, vertical: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = if vertical { "type.orientation.vertical" } else { "type.orientation.horizontal" };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn type_path_or_convert_pro_impl(&self, action: String) -> Result<DocumentInfo, EngineError> {
        if action == "fillPath" {
            return self.fill_text_in_path_pro();
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let cmd = match action.as_str() {
            "attachToPath" => "type.attachToPath",
            "detachFromPath" => "type.detachFromPath",
            "convertToShape" => "type.convertToShape",
            "createWorkPath" => "type.createWorkPath",
            _ => return Err(EngineError::InvalidParams { detail: format!("Bilinmeyen metin eylemi: {action}") }),
        };
        let mut params = json!({});
        if action == "attachToPath" {
            let shape_id_opt = guard.session.active().and_then(|ds| {
                let doc = ds.doc();
                if doc.work_path.is_some() {
                    return None;
                }
                doc.layers
                    .iter()
                    .rev()
                    .find(|l| matches!(l.content, LayerContent::Shape(_)))
                    .map(|l| l.id.0)
            });
            if let Some(sid) = shape_id_opt {
                params["shape"] = json!(sid);
            }
        }
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn set_text_path_placement_pro_impl(
        &self,
        start_px: f32,
        end_px: Option<f32>,
        flip: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let aid = guard
            .session
            .active()
            .and_then(|ds| ds.active_layer())
            .ok_or_else(|| EngineError::InvalidParams { detail: "Aktif metin katmanı bulunamadı".into() })?;
        let start_val = if start_px.is_finite() { start_px.max(0.0) as f64 } else { 0.0 };
        let end_val = match end_px {
            Some(e) if e.is_finite() => json!(e.max(start_px.max(0.0)) as f64),
            _ => Value::Null,
        };
        guard
            .session
            .execute(
                "type.setPathPlacement",
                json!({
                    "layer": aid.0,
                    "start": start_val,
                    "end": end_val,
                    "flip": flip
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Yol Metni Yerleşimi"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn fill_text_in_path_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let (has_work_path, shape_id_opt) = guard
            .session
            .active()
            .map(|ds| {
                let doc = ds.doc();
                let wp = doc.work_path.is_some();
                let sid = if wp {
                    None
                } else {
                    doc.layers
                        .iter()
                        .rev()
                        .find(|l| matches!(l.content, LayerContent::Shape(_)))
                        .map(|l| l.id.0)
                };
                (wp, sid)
            })
            .ok_or(EngineError::NoActiveDocument)?;
        let mut params = json!({});
        if !has_work_path {
            match shape_id_opt {
                Some(sid) => {
                    params["shape"] = json!(sid);
                }
                None => {
                    return Err(EngineError::InvalidParams {
                        detail: "Önce bir Vektör Şekil veya Kalem Yolu oluşturun".into(),
                    });
                }
            }
        }
        guard
            .session
            .execute("type.fillPath", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Şeklin İçine Metin Doldur"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn attach_text_to_circle_path_pro_impl(
        &self,
        radius_norm: f32,
        start_px: f32,
        flip: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let (aid, doc_w, doc_h) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let id = ds
                .active_layer()
                .ok_or_else(|| EngineError::InvalidParams { detail: "Aktif metin katmanı bulunamadı".into() })?;
            if !matches!(ds.doc().layer(id).map(|l| &l.content), Some(LayerContent::Text(_))) {
                return Err(EngineError::InvalidParams {
                    detail: "Aktif katman bir metin katmanı değil".into(),
                });
            }
            let d = ds.doc();
            (id, d.size.width.max(1) as f32, d.size.height.max(1) as f32)
        };
        let r = (doc_w.min(doc_h) * radius_norm.clamp(0.10, 0.48)).max(24.0);
        let cx = doc_w * 0.5;
        let cy = doc_h * 0.5;
        let circle_params = build_shape_params(
            "ellipse",
            cx - r,
            cy - r,
            cx + r,
            cy + r,
            "",
            "#FFFFFF",
            1.0,
            0.0,
            4,
        );
        if let Err(e) = guard.session.execute("shape.create", circle_params) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let circle_id = guard
            .session
            .active()
            .and_then(|ds| ds.active_layer())
            .ok_or_else(|| EngineError::CommandFailed { detail: "Daire yolu oluşturulamadı".into() })?;
        if let Some(ds) = guard.session.active_mut() {
            let _ = ds.set_active_layer(Some(aid));
        }
        let start_val = if start_px.is_finite() { start_px.max(0.0) as f64 } else { 0.0 };
        let attach_res = guard.session.execute(
            "type.attachToPath",
            json!({
                "layer": aid.0,
                "shape": circle_id.0,
                "start": start_val,
                "flip": flip
            }),
        );
        let _ = guard.session.execute("layer.delete", json!({ "layer": circle_id.0 }));
        if let Some(ds) = guard.session.active_mut() {
            let _ = ds.set_active_layer(Some(aid));
        }
        if let Err(e) = attach_res {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Daireye Sar"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn vector_active_path_json_impl(&self) -> Result<String, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let active_id = ds.active_layer();

        // Prefer active Shape layer path, then work_path, then first saved path
        let mut source = "none";
        let mut found_path: Option<&photocraft_doc::Path> = None;
        if let Some(aid) = active_id {
            if let Some(layer) = doc.layers.iter().find(|l| l.id == aid) {
                if let LayerContent::Shape(ref shape) = layer.content {
                    source = "layer";
                    found_path = Some(&shape.path);
                }
            }
        }
        if found_path.is_none() {
            if let Some(ref wp) = doc.work_path {
                source = "work";
                found_path = Some(wp);
            } else if let Some(first) = doc.paths.first() {
                source = "saved";
                found_path = Some(&first.path);
            }
        }

        let mut subpaths_json = Vec::new();
        if let Some(p) = found_path {
            for sp in &p.subpaths {
                let knots: Vec<Value> = sp
                    .knots
                    .iter()
                    .map(|k| {
                        json!({
                            "ax": k.anchor.x, "ay": k.anchor.y,
                            "ix": k.in_ctrl.x, "iy": k.in_ctrl.y,
                            "ox": k.out_ctrl.x, "oy": k.out_ctrl.y,
                            "smooth": k.smooth
                        })
                    })
                    .collect();
                subpaths_json.push(json!({ "closed": sp.closed, "knots": knots }));
            }
        }
        Ok(json!({ "source": source, "subpaths": subpaths_json }).to_string())
    }

    pub(super) fn vector_move_anchor_pro_impl(
        &self,
        subpath: u32,
        knot: u32,
        dx: f64,
        dy: f64,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "anchors": [[subpath, knot]], "move": [dx, dy] });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.moveAnchors", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn vector_move_handle_pro_impl(
        &self,
        subpath: u32,
        knot: u32,
        handle: String,
        to_x: f64,
        to_y: f64,
        independent: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let h = if handle == "in" { "in" } else { "out" };
        let mut p = json!({
            "subpath": subpath,
            "knot": knot,
            "handle": h,
            "to": [to_x, to_y],
            "independent": independent
        });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.moveHandle", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn vector_convert_point_pro_impl(&self, subpath: u32, knot: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "subpath": subpath, "knot": knot, "curvature": true });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.convertPoint", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn vector_add_anchor_pro_impl(&self, subpath: u32, knot: u32, t: f64) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "subpath": subpath, "knot": knot, "t": t.clamp(0.05, 0.95) });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.addAnchor", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn vector_delete_anchor_pro_impl(&self, subpath: u32, knot: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "subpath": subpath, "knot": knot });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.deleteAnchor", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn vector_path_selection_pro_impl(&self, op: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = match op.as_str() {
            "add" => "path.addToSelection",
            "subtract" => "path.subtractFromSelection",
            "intersect" => "path.intersectWithSelection",
            _ => "path.toSelection",
        };
        let mut p = json!({});
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute(cmd, p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn apply_offset_path_pro_impl(&self, offset_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let active_id = ds.active_layer();

        let src_path = active_id
            .and_then(|aid| doc.layers.iter().find(|l| l.id == aid))
            .and_then(|l| match &l.content {
                LayerContent::Shape(shape) => Some((true, shape.path.clone())),
                _ => None,
            })
            .or_else(|| doc.work_path.as_ref().map(|p| (false, p.clone())))
            .or_else(|| doc.paths.first().map(|np| (false, np.path.clone())))
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Ofset Yol için aktif bir vektör şekil veya çalışma yolu bulunamadı".into(),
            })?;

        let new_path = offset_path_knots(&src_path.1, f64::from(offset_px.clamp(-200.0, 200.0)));
        guard
            .session
            .edit("Ofset Yol", |doc, active| {
                if src_path.0 {
                    if let Some(aid) = *active {
                        if let Some(layer) = doc.layers.iter().find(|l| l.id == aid).cloned() {
                            if let LayerContent::Shape(mut shape) = layer.content {
                                shape.path = new_path.clone();
                                shape.cache = None;
                                let mut created = Layer::new(
                                    format!("{} (Ofset {:+.0}px)", layer.name, offset_px),
                                    LayerContent::Shape(shape),
                                );
                                created.opacity = layer.opacity;
                                created.blend = layer.blend;
                                let new_id = created.id;
                                doc.layers.push(created);
                                *active = Some(new_id);
                            }
                        }
                    }
                } else {
                    doc.work_path = Some(new_path.clone());
                }
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn export_document_svg_bytes_impl(&self) -> Result<Vec<u8>, EngineError> {
        use std::fmt::Write;
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let w = doc.size.width.max(1);
        let h = doc.size.height.max(1);
        let mut defs = String::new();
        let mut body = String::with_capacity(2048);
        let mut grad_idx = 0usize;
        let mut exported_count = 0usize;
        for layer in doc.layers.iter() {
            if !layer.visible {
                continue;
            }
            if let LayerContent::Shape(ref shape) = layer.content {
                let d = path_to_svg_d(&shape.path);
                if d.is_empty() {
                    continue;
                }
                let fill_attr = match &shape.fill {
                    Some(photocraft_doc::Fill::Solid(c)) => {
                        let [r, g, b, _] = c.to_rgba8();
                        format!("#{r:02X}{g:02X}{b:02X}")
                    }
                    Some(photocraft_doc::Fill::Gradient { stops, angle, reverse, .. }) => {
                        grad_idx += 1;
                        let gid = format!("grad_{grad_idx}");
                        let rad = angle.to_radians();
                        let dx = rad.cos() * 0.5;
                        let dy = -rad.sin() * 0.5;
                        let (x1, y1, x2, y2) = if *reverse {
                            ((0.5 + dx) * 100.0, (0.5 + dy) * 100.0, (0.5 - dx) * 100.0, (0.5 - dy) * 100.0)
                        } else {
                            ((0.5 - dx) * 100.0, (0.5 - dy) * 100.0, (0.5 + dx) * 100.0, (0.5 + dy) * 100.0)
                        };
                        let _ = writeln!(
                            defs,
                            r#"    <linearGradient id="{gid}" x1="{x1:.1}%" y1="{y1:.1}%" x2="{x2:.1}%" y2="{y2:.1}%">"#
                        );
                        for (pos, col) in stops {
                            let [r, g, b, a] = col.to_rgba8();
                            let pct = (pos.clamp(0.0, 1.0) * 100.0);
                            let op = (a as f32) / 255.0;
                            let _ = writeln!(
                                defs,
                                r##"      <stop offset="{pct:.1}%" stop-color="#{r:02X}{g:02X}{b:02X}" stop-opacity="{op:.3}" />"##
                            );
                        }
                        let _ = writeln!(defs, "    </linearGradient>");
                        format!("url(#{gid})")
                    }
                    Some(_) => "#3B82F6".to_string(),
                    None => "none".to_string(),
                };
                let (stroke_attr, stroke_w) = match &shape.stroke {
                    Some(st) if st.width > 0.0 => {
                        let col = match &st.paint {
                            photocraft_doc::Fill::Solid(c) => {
                                let [r, g, b, _] = c.to_rgba8();
                                format!("#{r:02X}{g:02X}{b:02X}")
                            },
                            _ => "#111827".to_string(),
                        };
                        (col, st.width)
                    }
                    _ => ("none".to_string(), 0.0),
                };
                let op = layer.opacity.clamp(0.0, 1.0);
                let _ = writeln!(
                    body,
                    r#"  <path d="{d}" fill="{fill_attr}" stroke="{stroke_attr}" stroke-width="{stroke_w:.2}" opacity="{op:.3}" />"#
                );
                exported_count += 1;
            }
        }

        if let Some(ref wp) = doc.work_path {
            let d = path_to_svg_d(wp);
            if !d.is_empty() {
                let _ = writeln!(
                    body,
                    r##"  <path d="{d}" fill="none" stroke="#111827" stroke-width="2" />"##
                );
                exported_count += 1;
            }
        }
        for np in &doc.paths {
            let d = path_to_svg_d(&np.path);
            if !d.is_empty() {
                let _ = writeln!(
                    body,
                    r##"  <path d="{d}" fill="none" stroke="#111827" stroke-width="2" />"##
                );
                exported_count += 1;
            }
        }
        let mut svg = String::with_capacity(body.len() + defs.len() + 256);
        let _ = writeln!(svg, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
        let _ = writeln!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#
        );
        if !defs.is_empty() {
            svg.push_str("  <defs>
");
            svg.push_str(&defs);
            svg.push_str("  </defs>
");
        }
        svg.push_str(&body);
        svg.push_str("</svg>\n");

        if exported_count == 0 {
            return Err(EngineError::CommandFailed {
                detail: "SVG dışa aktarmak için belgede en az bir vektör şekil veya yol bulunmalıdır".into(),
            });
        }
        Ok(svg.into_bytes())
    }

    /// Executes a Pen/Bezier vector path action: "select", "stroke", or "fill".
    pub(super) fn apply_bezier_path_pro_impl(
        &self,
        points_json: String,
        closed: bool,
        action: String,
        stroke_width: f32,
        color_hex: String,
    ) -> Result<DocumentInfo, EngineError> {
        let raw: Vec<[f64; 2]> = serde_json::from_str(&points_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if raw.len() < 2 {
            return Err(EngineError::CommandFailed { detail: "En az 2 yol noktası gerekli".into() });
        }
        // Smooth Chaikin subdivision (2 passes) for silky vector curves
        let mut pts = raw;
        if pts.len() >= 3 {
            for _ in 0..2 {
                let mut next = Vec::with_capacity(pts.len() * 2);
                let n = pts.len();
                if !closed {
                    next.push(pts[0]);
                }
                let segs = if closed { n } else { n - 1 };
                for i in 0..segs {
                    let a = pts[i];
                    let b = pts[(i + 1) % n];
                    next.push([0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]]);
                    next.push([0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1]]);
                }
                if !closed {
                    next.push(pts[n - 1]);
                }
                pts = next;
            }
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        match action.as_str() {
            "select" => {
                let poly: Vec<Value> = pts.iter().map(|p| json!([p[0], p[1]])).collect();
                guard
                    .session
                    .execute("select.lasso", json!({ "points": poly, "mode": "replace", "feather": 0.0 }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            "fill" => {
                let poly: Vec<Value> = pts.iter().map(|p| json!([p[0], p[1]])).collect();
                guard
                    .session
                    .execute("select.lasso", json!({ "points": poly, "mode": "replace", "feather": 0.0 }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                guard
                    .session
                    .execute("edit.fill", json!({ "color": color_hex, "opacity": 1.0 }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                let _ = guard.session.execute("select.deselect", json!({}));
            }
            _ => {
                // "stroke": paint along path using PhotoCraft brush tool
                let mut stroke_pts: Vec<Value> = pts.iter().map(|p| json!([p[0], p[1], 1.0])).collect();
                if closed && pts.len() >= 3 {
                    stroke_pts.push(json!([pts[0][0], pts[0][1], 1.0]));
                }
                guard
                    .session
                    .execute(
                        "paint.stroke",
                        json!({
                            "points": stroke_pts,
                            "size": stroke_width.clamp(1.0, 200.0),
                            "hardness": 0.9,
                            "opacity": 1.0,
                            "flow": 1.0,
                            "color": color_hex
                        }),
                    )
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn combine_shape_layers_pro_impl(&self, op: String, layer_ids: Vec<u64>) -> Result<DocumentInfo, EngineError> {
        let cmd = match op.as_str() {
            "unite" => "layer.combineShapes.unite",
            "subtract" | "subtractFrontShape" => "layer.combineShapes.subtractFrontShape",
            "intersect" | "intersectShapeAreas" => "layer.combineShapes.intersectShapeAreas",
            "exclude" | "excludeOverlappingShapes" => "layer.combineShapes.excludeOverlappingShapes",
            "merge" | "mergeShapeComponents" => "layer.combineShapes.mergeShapeComponents",
            _ => "layer.combineShapes.unite",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        // Collect target shape layer IDs: either caller-specified or top 2 visible shape layers
        let targets: Vec<LayerId> = if layer_ids.len() >= 2 {
            layer_ids.into_iter().map(LayerId).collect()
        } else {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let mut shapes: Vec<LayerId> = ds
                .doc()
                .layers
                .iter()
                .filter(|l| l.visible && matches!(l.content, LayerContent::Shape(_)))
                .map(|l| l.id)
                .collect();
            if shapes.len() >= 2 {
                let n = shapes.len();
                shapes.split_off(n - 2)
            } else {
                Vec::new()
            }
        };
        if targets.len() >= 2 {
            guard
                .session
                .execute("layer.select", json!({ "layer": targets[0].0 }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            for tid in &targets[1..] {
                guard
                    .session
                    .execute("layer.select", json!({ "layer": tid.0, "mode": "add" }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        }
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_vector_mask_shape_pro_impl(
        &self,
        shape: String,
        cx_norm: f32,
        cy_norm: f32,
        w_norm: f32,
        h_norm: f32,
        invert: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let pw = proxy.base_doc.size.width.max(1) as f64;
        let ph = proxy.base_doc.size.height.max(1) as f64;
        let path_json = Self::build_vector_mask_path_json(
            &shape,
            pw * (cx_norm.clamp(0.05, 0.95) as f64),
            ph * (cy_norm.clamp(0.05, 0.95) as f64),
            pw * (w_norm.clamp(0.05, 1.0) as f64) * 0.5,
            ph * (h_norm.clamp(0.05, 1.0) as f64) * 0.5,
        );
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        let _ = ps.execute("layer.vectorMask.delete", json!({}));
        let _ = ps.execute("layer.vectorMask.add", json!({ "path": path_json, "hide": invert }));
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_vector_mask_shape_pro_impl(
        &self,
        shape: String,
        cx_norm: f32,
        cy_norm: f32,
        w_norm: f32,
        h_norm: f32,
        invert: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let (dw, dh) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (ds.doc().size.width.max(1) as f64, ds.doc().size.height.max(1) as f64)
        };
        let path_json = Self::build_vector_mask_path_json(
            &shape,
            dw * (cx_norm.clamp(0.05, 0.95) as f64),
            dh * (cy_norm.clamp(0.05, 0.95) as f64),
            dw * (w_norm.clamp(0.05, 1.0) as f64) * 0.5,
            dh * (h_norm.clamp(0.05, 1.0) as f64) * 0.5,
        );
        let _ = guard.session.execute("layer.vectorMask.delete", json!({}));
        guard
            .session
            .execute("layer.vectorMask.add", json!({ "path": path_json, "hide": invert }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn delete_vector_mask_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.vectorMask.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn rasterize_vector_mask_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.rasterize.vectorMask", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn list_shape_presets_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("shape.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update_proxy_shape_preset_impl(
        &self,
        preset_name: String,
        group_name: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        keep_aspect: bool,
        rotation_deg: f32,
    ) -> Result<(), EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let sc = proxy.scale;
        let lx = x0.min(x1) * sc;
        let ty = y0.min(y1) * sc;
        let rw = ((x1 - x0).abs() * sc).max(2.0);
        let rh = ((y1 - y0).abs() * sc).max(2.0);
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("keepAspect".into(), json!(keep_aspect));
        params.insert("rect".into(), json!([lx as f64, ty as f64, rw as f64, rh as f64]));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        if !fill_hex.trim().is_empty() {
            params.insert("fill".into(), json!(fill_hex.trim()));
        } else {
            params.insert("fill".into(), Value::Null);
        }
        if stroke_width > 0.05 && !stroke_hex.trim().is_empty() {
            params.insert(
                "stroke".into(),
                json!({ "color": stroke_hex.trim(), "width": (stroke_width * sc).clamp(0.5, 200.0) as f64 }),
            );
        }
        let _ = ps.execute("shape.presets.place", Value::Object(params));
        if rotation_deg.is_finite() && rotation_deg.abs() > 0.05 {
            let _ = ps.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": rotation_deg as f64,
                    "interpolation": "bilinear"
                }),
            );
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn place_shape_preset_pro_impl(
        &self,
        preset_name: String,
        group_name: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        keep_aspect: bool,
        rotation_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Şekil şablonu adı boş".into() });
        }
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("keepAspect".into(), json!(keep_aspect));
        let rw = (x1 - x0).abs();
        let rh = (y1 - y0).abs();
        if rw > 1.0 && rh > 1.0 {
            let lx = x0.min(x1);
            let ty = y0.min(y1);
            params.insert("rect".into(), json!([lx as f64, ty as f64, rw as f64, rh as f64]));
        }
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        if !fill_hex.trim().is_empty() {
            params.insert("fill".into(), json!(fill_hex.trim()));
        } else {
            params.insert("fill".into(), Value::Null);
        }
        if stroke_width > 0.05 && !stroke_hex.trim().is_empty() {
            params.insert(
                "stroke".into(),
                json!({ "color": stroke_hex.trim(), "width": stroke_width.clamp(0.5, 200.0) as f64 }),
            );
        }
        guard
            .session
            .execute("shape.presets.place", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if rotation_deg.is_finite() && rotation_deg.abs() > 0.05 {
            if let Err(e) = guard.session.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": rotation_deg as f64,
                    "interpolation": "bicubic"
                }),
            ) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            collapse_history_since(&mut guard.session, before_past, Some("Vektör Şekil"));
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn save_shape_preset_pro_impl(&self, name: String, group_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("name".into(), json!(if name.trim().is_empty() { "Özel Şekil" } else { name.trim() }));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        let val = guard
            .session
            .execute("shape.presets.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn reset_shape_presets_pro_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("shape.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn list_open_documents_json_impl(&self) -> Result<String, EngineError> {
        let guard = self.core.lock();
        let active_idx = guard.session.active_index();
        let docs: Vec<Value> = guard
            .session
            .documents()
            .iter()
            .enumerate()
            .map(|(i, tracked)| {
                let d = tracked.doc();
                json!({
                    "index": i,
                    "name": d.name,
                    "width": d.size.width,
                    "height": d.size.height,
                    "layerCount": d.layers.len(),
                    "dirty": tracked.is_dirty(),
                    "isActive": active_idx == Some(i),
                })
            })
            .collect();
        Ok(json!({ "activeIndex": active_idx, "documents": docs }).to_string())
    }

    pub(super) fn list_favorite_fonts_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("type.font.library", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn toggle_favorite_font_pro_impl(&self, family: String) -> Result<String, EngineError> {
        let fam = family.trim();
        if fam.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Yazı tipi adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("type.font.favorite", json!({ "family": fam }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn set_warp_grid_size_pro_impl(&self, size: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("edit.transform.warpGrid", json!({ "size": size.clamp(1, 16) }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn split_warp_grid_pro_impl(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.trim() {
            "horizontal" => "edit.transform.splitWarpHorizontally",
            "vertical" => "edit.transform.splitWarpVertically",
            "crosswise" => "edit.transform.splitWarpCrosswise",
            "remove" => "edit.transform.removeWarpSplit",
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Geçersiz warp bölme modu: {other}"),
                })
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn vector_mask_action_pro_impl(&self, action: String) -> Result<DocumentInfo, EngineError> {
        let (cmd, params) = match action.as_str() {
            "revealAll" => ("layer.vectorMask.revealAll", json!({})),
            "hideAll" => ("layer.vectorMask.hideAll", json!({})),
            "currentPath" => ("layer.vectorMask.currentPath", json!({"name": "work"})),
            "fromPath" => ("layer.vectorMask.fromPath", json!({"name": "work"})),
            "toggleEnabled" => ("layer.vectorMask.enabled", json!({})),
            "toggleLinked" => ("layer.vectorMask.linked", json!({})),
            "invert" => ("layer.vectorMask.edit", json!({"invert": true})),
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen vektör maske aksiyonu: {action}"),
                });
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn edit_vector_mask_props_pro_impl(
        &self,
        density_pct: f32,
        feather_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute(
                "layer.vectorMask.edit",
                json!({
                    "density": density_pct.clamp(0.0, 100.0) as f64,
                    "feather": feather_px.clamp(0.0, 1000.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn get_vector_mask_info_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.vectorMask.info", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub(super) fn selection_to_work_path_pro_impl(&self, tolerance_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute(
                "select.toWorkPath",
                json!({"tolerance": tolerance_px.clamp(0.5, 10.0) as f64}),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn selection_to_shape_layer_pro_impl(&self, tolerance_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute(
                "select.convertToShape",
                json!({"tolerance": tolerance_px.clamp(0.5, 10.0) as f64}),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Lists saved vector path names on the active document for Custom Path Symmetry.
    pub(super) fn list_saved_paths_pro_impl(&self) -> Result<Vec<String>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        Ok(ds.doc().paths.iter().map(|p| p.name.clone()).collect())
    }

    pub(super) fn build_vector_mask_path_json(shape: &str, cx: f64, cy: f64, rx: f64, ry: f64) -> Value {
        let knots: Vec<Value> = match shape {
            "ellipse" => {
                let kx = rx * 0.5522847498;
                let ky = ry * 0.5522847498;
                vec![
                    json!({"anchor": [cx, cy - ry], "in": [cx - kx, cy - ry], "out": [cx + kx, cy - ry], "smooth": true}),
                    json!({"anchor": [cx + rx, cy], "in": [cx + rx, cy - ky], "out": [cx + rx, cy + ky], "smooth": true}),
                    json!({"anchor": [cx, cy + ry], "in": [cx + kx, cy + ry], "out": [cx - kx, cy + ry], "smooth": true}),
                    json!({"anchor": [cx - rx, cy], "in": [cx - rx, cy + ky], "out": [cx - rx, cy - ky], "smooth": true}),
                ]
            }
            "roundedRect" => {
                let r = rx.min(ry) * 0.28;
                let k = r * 0.5522847498;
                let (l, t, ri, b) = (cx - rx, cy - ry, cx + rx, cy + ry);
                vec![
                    json!({"anchor": [l + r, t], "in": [l + r - k, t], "out": [l + r, t], "smooth": false}),
                    json!({"anchor": [ri - r, t], "in": [ri - r, t], "out": [ri - r + k, t], "smooth": false}),
                    json!({"anchor": [ri, t + r], "in": [ri, t + r - k], "out": [ri, t + r], "smooth": false}),
                    json!({"anchor": [ri, b - r], "in": [ri, b - r], "out": [ri, b - r + k], "smooth": false}),
                    json!({"anchor": [ri - r, b], "in": [ri - r + k, b], "out": [ri - r, b], "smooth": false}),
                    json!({"anchor": [l + r, b], "in": [l + r, b], "out": [l + r - k, b], "smooth": false}),
                    json!({"anchor": [l, b - r], "in": [l, b - r + k], "out": [l, b - r], "smooth": false}),
                    json!({"anchor": [l, t + r], "in": [l, t + r], "out": [l, t + r - k], "smooth": false}),
                ]
            }
            "triangle" => vec![
                json!([cx, cy - ry]),
                json!([cx + rx, cy + ry]),
                json!([cx - rx, cy + ry]),
            ],
            "diamond" => vec![
                json!([cx, cy - ry]),
                json!([cx + rx, cy]),
                json!([cx, cy + ry]),
                json!([cx - rx, cy]),
            ],
            "hexagon" => (0..6)
                .map(|i| {
                    let a = (i as f64) * std::f64::consts::PI / 3.0 - std::f64::consts::FRAC_PI_2;
                    json!([cx + rx * a.cos(), cy + ry * a.sin()])
                })
                .collect(),
            "star" => (0..10)
                .map(|i| {
                    let a = (i as f64) * std::f64::consts::PI / 5.0 - std::f64::consts::FRAC_PI_2;
                    let s = if i % 2 == 0 { 1.0 } else { 0.44 };
                    json!([cx + rx * s * a.cos(), cy + ry * s * a.sin()])
                })
                .collect(),
            _ => vec![
                json!([cx - rx, cy - ry]),
                json!([cx + rx, cy - ry]),
                json!([cx + rx, cy + ry]),
                json!([cx - rx, cy + ry]),
            ],
        };
        json!({
            "subpaths": [{
                "closed": true,
                "op": "combine",
                "knots": knots
            }],
            "fillRule": "nonzero"
        })
    }
}
