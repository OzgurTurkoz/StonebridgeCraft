use std::sync::Arc;
use photocraft_doc::{Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError, LayerBounds, LayerThumbnail, TextLayerStyle, TextProExtras};
use super::helpers::{collapse_history_since, exact_layer_bounds_locked, history_past_len, render_layer_thumbnail_from_region, rollback_history_to, safe_clamp_f32, safe_clamp_f64, safe_div_f32, safe_f32, safe_f64, serialize_text_char_runs_json};
use super::proxy::{ensure_proxy_preview_locked, execute_filter_cmd_with_target};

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
    let safe_doc_w = if doc_w.is_finite() && doc_w > 0.0 {
        doc_w
    } else {
        return Err(EngineError::InvalidParams { detail: "Geçersiz belge genişliği".into() });
    };
    let safe_doc_h = if doc_h.is_finite() && doc_h > 0.0 {
        doc_h
    } else {
        return Err(EngineError::InvalidParams { detail: "Geçersiz belge yüksekliği".into() });
    };
    let safe_ax = if anchor_x.is_finite() { anchor_x } else { safe_doc_w * 0.5 };
    let safe_ay = if anchor_y.is_finite() { anchor_y } else { safe_doc_h * 0.5 };
    let safe_pt = if base_size_pt.is_finite() && base_size_pt > 0.0 { base_size_pt } else { 32.0 };
    let safe_norm = if extras.box_width_norm.is_finite() { extras.box_width_norm } else { 0.0 };

    // 1. Real upstream Paragraph Box when box_width_norm >= 0.05, or revert Box -> Point when < 0.05
    if safe_norm >= 0.05 {
        let dpi = session
            .active()
            .map(|ds| {
                let d = ds.doc().resolution_dpi;
                if d.is_finite() && d >= 1.0 { d } else { 72.0 }
            })
            .unwrap_or(72.0);
        let glyph_px = (safe_pt * dpi / 72.0).max(safe_pt);
        let box_w = (safe_doc_w * safe_norm.clamp(0.05, 0.98))
            .max(glyph_px * 2.5)
            .max(32.0)
            .min(safe_doc_w);
        let box_h = (safe_doc_h * 0.85).max(glyph_px * 2.0).min(safe_doc_h);
        let bx = match align {
            "left" | "justify" => safe_ax,
            "right" | "justifyRight" => safe_ax - box_w,
            _ => safe_ax - box_w * 0.5,
        };
        let by = (safe_ay - glyph_px * 1.1).clamp(0.0, (safe_doc_h - glyph_px * 1.5).max(0.0));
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
                    if let Some(trk) = obj.get("tracking").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("tracking".into(), json!(trk.clamp(-200.0, 500.0)));
                    }
                    if let Some(krn) = obj.get("kerning").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("kerning".into(), json!(krn.clamp(-500.0, 500.0)));
                    } else if let Some(kstr) = obj.get("kerning").and_then(Value::as_str).filter(|s| matches!(*s, "metrics" | "optical" | "off")) {
                        entry.insert("kerning".into(), json!(kstr));
                    }
                    if let Some(bs) = obj.get("baselineShift").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("baselineShift".into(), json!(bs.clamp(-100.0, 100.0)));
                    }
                    if let Some(hs) = obj.get("horizontalScale").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("horizontalScale".into(), json!(hs.clamp(25.0, 300.0)));
                    }
                    if let Some(vs) = obj.get("verticalScale").and_then(Value::as_f64).filter(|v| v.is_finite()) {
                        entry.insert("verticalScale".into(), json!(vs.clamp(25.0, 300.0)));
                    }
                    if let Some(caps) = obj.get("caps").and_then(Value::as_str).filter(|s| matches!(*s, "normal" | "allCaps" | "smallCaps")) {
                        entry.insert("caps".into(), json!(caps));
                    }
                    if let Some(bl) = obj.get("baseline").and_then(Value::as_str).filter(|s| matches!(*s, "normal" | "superscript" | "subscript")) {
                        entry.insert("baseline".into(), json!(bl));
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

#[uniffi::export]
impl KastamonuEngine {
    /// Creates a real PhotoCraft text layer using Android system fonts (`/system/fonts`).
    /// Converts desired pixel height `size_px` into exact document points via `doc.resolution_dpi`.
    /// Registers an in-memory TrueType/OpenType font (e.g. bundled APK studio fonts)
    /// into PhotoCraft's global text engine and returns the discovered font family names.

    /// Returns all available font family names (bundled studio fonts + Android system fonts).

    /// If the currently active layer is a PhotoCraft Text layer, returns its full typography properties
    /// so the Typography Studio opens in `type.edit` mode automatically.

    /// Creates a new PhotoCraft text layer (`type.create`) or edits an existing text layer in-place
    /// (`type.edit` + `type.setStyle`) + optional curved text warp (`type.warpText`).
    #[allow(clippy::too_many_arguments)]

    /// Live 60 FPS proxy preview for Typography Studio (especially curved Text Warp `type.warpText`).
    /// Renders the exact PhotoCraft text + warp directly on the 512px proxy document so the user sees
    /// real-time bending, distortion, font, and alignment while dragging sliders.
    #[allow(clippy::too_many_arguments)]
    /// v2.2.0 Parça 1: Applies Text Pro non-destructive extras (Stroke, Drop Shadow, Outer Glow,
    /// Gradient Overlay, Opacity, Blend Mode, Rotation & optional Background Pill Box) to the active text layer.


    /// v2.9.58 — Converts the active text layer between Point Text and Paragraph Text
    /// (`type.convertToParagraphText` / `type.convertToPointText`).






    /// Creates an anti-aliased glyph-shaped selection mask (`type.createSelection`) without leaving a text layer behind.
    #[allow(clippy::too_many_arguments)]

    /// Rasterizes the currently active Text layer into a normal editable pixel layer (`type.rasterize`).


    /// Tiled upstream Unsharp Mask sharpen (`filter.sharpen.unsharpMask`) with transparency, lock & selection parity.
    pub fn apply_sharpen_fast(&self, amount: f32) -> Result<DocumentInfo, EngineError> {
        let amt = safe_clamp_f32(amount, 0.0, 250.0, 0.0);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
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

    /// Commits a native Vector Shape layer (`shape.create`) — movable, scalable, rotatable & compatible with Layer FX.
    #[allow(clippy::too_many_arguments)]

    pub fn artboard_new_pro(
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

    pub fn artboard_add_beside_pro(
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

    pub fn artboard_from_layers_pro(&self, name: String) -> Result<DocumentInfo, EngineError> {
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

    pub fn slice_list_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("slice.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn slice_action_pro(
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
                let has_slices = guard.session.execute("slice.list", json!({})).ok().and_then(|v| v.get("slices").and_then(Value::as_array).map(|a| !a.is_empty())).unwrap_or(false);
                if !has_slices { if let Err(e) = guard.session.execute("layer.newLayerBasedSlice", json!({})) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); } }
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

    pub fn type_opentype_toggle_pro(
        &self,
        feature: String,
        enabled: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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

    pub fn set_text_numerals_pro(&self, style: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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

    pub fn list_text_styles_json(&self, paragraph: bool) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let cmd = if paragraph { "type.paragraphStyle.list" } else { "type.characterStyle.list" };
        let res = guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(res.to_string())
    }

    pub fn create_text_style_pro(&self, paragraph: bool, name: String) -> Result<String, EngineError> {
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

    pub fn apply_text_style_pro(&self, paragraph: bool, style_id: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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

    pub fn delete_text_style_pro(&self, paragraph: bool, style_id: u32) -> Result<String, EngineError> {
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

    pub fn save_or_load_default_type_styles_pro(&self, save: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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

    pub fn hit_test_text_pro(&self, doc_x: f32, doc_y: f32) -> Result<String, EngineError> {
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

    pub fn replace_all_missing_fonts_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        guard
            .session
            .execute("type.replaceAllMissingFonts", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Eksik Fontları Düzelt"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_all_text_layers_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        guard
            .session
            .execute("type.updateAllTextLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Metin Katmanlarını Güncelle"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn type_orientation_pro(&self, vertical: bool) -> Result<DocumentInfo, EngineError> {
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

    pub fn type_path_or_convert_pro(&self, action: String) -> Result<DocumentInfo, EngineError> {
        if action == "fillPath" {
            return self.fill_text_in_path_pro();
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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

    pub fn set_text_path_placement_pro(
        &self,
        start_px: f32,
        end_px: Option<f32>,
        flip: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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

    pub fn fill_text_in_path_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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

    pub fn attach_text_to_circle_path_pro(
        &self,
        radius_norm: f32,
        start_px: f32,
        flip: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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
        let r = (doc_w.min(doc_h) * safe_clamp_f32(radius_norm, 0.10, 0.48, 0.35)).max(24.0);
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
        if let Err(e) = guard.session.execute("layer.delete", json!({ "layer": circle_id.0 })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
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









    /// Executes a Pen/Bezier vector path action: "select", "stroke", or "fill".




    pub fn delete_vector_mask_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.vectorMask.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn rasterize_vector_mask_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.rasterize.vectorMask", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_shape_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("shape.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_shape_preset(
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
        let sx0 = safe_f32(x0, 0.0);
        let sy0 = safe_f32(y0, 0.0);
        let sx1 = safe_f32(x1, 0.0);
        let sy1 = safe_f32(y1, 0.0);
        let lx = sx0.min(sx1) * sc;
        let ty = sy0.min(sy1) * sc;
        let rw = ((sx1 - sx0).abs() * sc).max(2.0);
        let rh = ((sy1 - sy0).abs() * sc).max(2.0);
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
        let sw = safe_f32(stroke_width, 0.0);
        if sw > 0.05 && !stroke_hex.trim().is_empty() {
            params.insert(
                "stroke".into(),
                json!({ "color": stroke_hex.trim(), "width": safe_clamp_f32(sw * sc, 0.5, 200.0, 1.0) as f64 }),
            );
        }
        ps.execute("shape.presets.place", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if rotation_deg.is_finite() && rotation_deg.abs() > 0.05 {
            ps.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": safe_clamp_f32(rotation_deg, -360.0, 360.0, 0.0) as f64,
                    "interpolation": "bilinear"
                }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn place_shape_preset_pro(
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
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("keepAspect".into(), json!(keep_aspect));
        let sx0 = safe_f32(x0, 0.0);
        let sy0 = safe_f32(y0, 0.0);
        let sx1 = safe_f32(x1, 0.0);
        let sy1 = safe_f32(y1, 0.0);
        let rw = (sx1 - sx0).abs();
        let rh = (sy1 - sy0).abs();
        if rw > 1.0 && rh > 1.0 {
            let lx = sx0.min(sx1);
            let ty = sy0.min(sy1);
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
        let sw = safe_f32(stroke_width, 0.0);
        if sw > 0.05 && !stroke_hex.trim().is_empty() {
            params.insert(
                "stroke".into(),
                json!({ "color": stroke_hex.trim(), "width": safe_clamp_f32(sw, 0.5, 200.0, 1.0) as f64 }),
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

    pub fn save_shape_preset_pro(&self, name: String, group_name: String) -> Result<String, EngineError> {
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

    pub fn reset_shape_presets_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("shape.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_favorite_fonts_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("type.font.library", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn toggle_favorite_font_pro(&self, family: String) -> Result<String, EngineError> {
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

    pub fn set_warp_grid_size_pro(&self, size: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("edit.transform.warpGrid", json!({ "size": size.clamp(1, 16) }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn split_warp_grid_pro(&self, mode: String) -> Result<DocumentInfo, EngineError> {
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
        guard.clear_proxy_preview();
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_mask_action_pro(&self, action: String) -> Result<DocumentInfo, EngineError> {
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
        guard.clear_proxy_preview();
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn edit_vector_mask_props_pro(
        &self,
        density_pct: f32,
        feather_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(
                "layer.vectorMask.edit",
                json!({
                    "density": safe_clamp_f32(density_pct, 0.0, 100.0, 100.0) as f64,
                    "feather": safe_clamp_f32(feather_px, 0.0, 1000.0, 0.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn get_vector_mask_info_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.vectorMask.info", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub fn selection_to_work_path_pro(&self, tolerance_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(
                "select.toWorkPath",
                json!({"tolerance": safe_clamp_f32(tolerance_px, 0.5, 10.0, 2.0) as f64}),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn selection_to_shape_layer_pro(&self, tolerance_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(
                "select.convertToShape",
                json!({"tolerance": safe_clamp_f32(tolerance_px, 0.5, 10.0, 2.0) as f64}),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Lists saved vector path names on the active document for Custom Path Symmetry.
    pub fn list_saved_paths_pro(&self) -> Result<Vec<String>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        Ok(ds.doc().paths.iter().map(|p| p.name.clone()).collect())
    }
}

impl KastamonuEngine {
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
