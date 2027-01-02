use std::sync::Arc;
use photocraft_doc::{Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError, LayerBounds, LayerThumbnail, TextLayerStyle, TextProExtras};
use super::helpers::{collapse_history_since, exact_layer_bounds_locked, history_past_len, render_layer_thumbnail_from_region, rollback_history_to, safe_clamp_f32, safe_clamp_f64, safe_div_f32, safe_f32, safe_f64, serialize_text_char_runs_json};
use super::proxy::{ensure_proxy_preview_locked, execute_filter_cmd_with_target};


use super::helpers::{apply_text_paragraph_and_runs_locked, build_shape_params, center_align_point_text_layer_if_needed, normalize_text_align};

#[uniffi::export]
impl KastamonuEngine {
    pub fn register_font_bytes(&self, bytes: Vec<u8>) -> Vec<String> {
        if bytes.is_empty() {
            return Vec::new();
        }
        let mut text_eng = photocraft_text::shared().lock().unwrap_or_else(|e| e.into_inner());
        text_eng.fonts.register_font_data(bytes)
    }

    pub fn list_available_fonts(&self) -> Vec<String> {
        let mut text_eng = photocraft_text::shared().lock().unwrap_or_else(|e| e.into_inner());
        let mut families = text_eng.fonts.families();
        families.sort();
        families.dedup();
        families
    }

    pub fn get_active_text_layer_style(&self) -> Option<TextLayerStyle> {
        let guard = self.core.lock();
        let ds = guard.session.active()?;
        let mut active_id = ds.active_layer()?;
        let doc = ds.doc();
        let mut layer = doc.layer(active_id)?;
        if matches!(&layer.content, LayerContent::Shape(_)) {
            if let Some(id_str) = layer.name.strip_prefix("Metin Arka Planı #") {
                if let Ok(parsed_id) = id_str.trim().parse::<u64>() {
                    if let Some(text_layer) = doc.layer(LayerId(parsed_id)) {
                        active_id = LayerId(parsed_id);
                        layer = text_layer;
                    }
                }
            }
        }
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
        let tr_scale = (t.transform.m[0].hypot(t.transform.m[1]) as f32).max(0.01);
        let scaled_size_px = if (tr_scale - 1.0).abs() > 0.02 {
            (size_pt * dpi / 72.0) * tr_scale
        } else {
            size_pt * dpi / 72.0
        };
        let size_px = scaled_size_px.clamp(6.0, 600.0);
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
            extras.kerning_mode = match s.kerning {
                photocraft_doc::text::Kerning::Optical => "optical",
                photocraft_doc::text::Kerning::Off => "off",
                photocraft_doc::text::Kerning::Metrics => "metrics",
            }.to_string();
            extras.baseline_mode = match s.baseline {
                photocraft_doc::text::FontBaseline::Superscript => "superscript",
                photocraft_doc::text::FontBaseline::Subscript => "subscript",
                photocraft_doc::text::FontBaseline::Normal => "normal",
            }.to_string();
            if !s.variations.is_empty() {
                let mut vmap = serde_json::Map::new();
                for v in &s.variations {
                    if v.value.is_finite() {
                        vmap.insert(v.axis.clone(), json!(v.value));
                    }
                }
                if !vmap.is_empty() {
                    extras.variations_json = Value::Object(vmap).to_string();
                }
            }
        }
        extras.anti_alias = match t.antialias {
            photocraft_doc::text::AntiAlias::None => "none",
            photocraft_doc::text::AntiAlias::Sharp => "sharp",
            photocraft_doc::text::AntiAlias::Crisp => "crisp",
            photocraft_doc::text::AntiAlias::Strong => "strong",
            photocraft_doc::text::AntiAlias::Windows => "windows",
            photocraft_doc::text::AntiAlias::WindowsLcd => "windowsLcd",
            photocraft_doc::text::AntiAlias::Smooth => "smooth",
        }.to_string();
        if let Some(p) = para_runs.first() {
            extras.first_line_indent = p.style.first_line_indent_pt;
            extras.start_indent = p.style.start_indent_pt;
            extras.end_indent = p.style.end_indent_pt;
            extras.space_before = p.style.space_before_pt;
            extras.space_after = p.style.space_after_pt;
            extras.hyphenate = p.style.hyphenate;
            extras.direction = match p.style.direction {
                photocraft_doc::text::TextDirection::Ltr => "ltr",
                photocraft_doc::text::TextDirection::Rtl => "rtl",
                photocraft_doc::text::TextDirection::Auto => "auto",
            }.to_string();
        }
        extras.runs_json = serialize_text_char_runs_json(&t.text, &char_runs, size_pt);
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

    pub fn add_or_edit_text_layer(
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
        guard.clear_proxy_preview();
        guard.live_text_bounds_doc = None;
        guard.live_text_preview_thumb = None;
        guard.live_text_proxy_layer_id = None;
        guard.live_text_bg_proxy_layer_id = None;
        guard.live_text_hidden_in_proxy = false;
        let (x, y, line_height) = (safe_f32(x, 0.0), safe_f32(y, 0.0), safe_clamp_f32(line_height, 0.5, 4.0, 1.2));
        let dpi = guard
            .session
            .active()
            .map(|ds| ds.doc().resolution_dpi.max(1.0))
            .unwrap_or(72.0);
        let size_pt = safe_clamp_f32(safe_div_f32(safe_f32(size_px, 24.0).max(4.0) * 72.0, dpi, 24.0), 0.5, 1296.0, 24.0);
        let weight: u32 = if bold { 700 } else { 400 };
        let tracking_clamped = safe_clamp_f32(tracking, -100.0, 600.0, 0.0);
        let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
            json!("auto")
        } else {
            json!(safe_clamp_f32(size_pt * safe_clamp_f32(line_height, 0.7, 2.8, 1.0), 2.0, 2000.0, 2.0))
        };
        let align_str = normalize_text_align(align.as_str());
        let caps_str = match caps.as_str() {
            "all" | "small" => caps.as_str(),
            _ => "normal",
        };
        let hs = safe_clamp_f32(h_scale, 10.0, 1000.0, 100.0);
        let vs = safe_clamp_f32(v_scale, 10.0, 1000.0, 100.0);
        let orient_str = if vertical { "vertical" } else { "horizontal" };
        let chosen_font = font_family.trim().to_string();

        let before_past = history_past_len(&guard.session);
        let can_edit_existing = edit_layer_id.and_then(|lid| {
            let ds = guard.session.active()?;
            let l = ds.doc().layer(LayerId(lid))?;
            if matches!(l.content, LayerContent::Text(_)) { Some(lid) } else { None }
        });

        let target_layer_id = if let Some(lid) = can_edit_existing {
            let existing_tr_scale = guard.session.active()
                .and_then(|ds| ds.doc().layer(LayerId(lid)))
                .and_then(|l| match &l.content { LayerContent::Text(t) => Some(t.transform.m[0].hypot(t.transform.m[1]) as f32), _ => None })
                .unwrap_or(1.0);
            let edit_params = if (existing_tr_scale - 1.0).abs() > 0.02 {
                json!({ "layer": lid, "text": text, "transform": [1.0, 0.0, 0.0, 1.0, x as f64, y as f64] })
            } else {
                json!({ "layer": lid, "text": text, "point": [x, y] })
            };
            if let Err(e) = guard.session.execute("type.edit", edit_params) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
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
            if let Err(e) = guard.session.execute(orient_cmd, json!({ "layer": lid })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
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
            "arc" | "arcLower" | "arcUpper" | "arch" | "bulge" | "shellLower" | "shellUpper"
                | "flag" | "wave" | "fish" | "rise" | "fisheye" | "inflate" | "squeeze" | "twist"
        );
        if let Some(lid) = target_layer_id {
            if valid_warp {
                if let Err(e) = guard.session.execute("type.warpText", json!({ "layer": lid, "style": ws, "bend": safe_clamp_f32(warp_bend, -100.0, 100.0, 0.0), "horizontalDistortion": safe_clamp_f32(warp_h_dist, -100.0, 100.0, 0.0), "verticalDistortion": safe_clamp_f32(warp_v_dist, -100.0, 100.0, 0.0), "orientation": orient_str })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
            } else if can_edit_existing.is_some() {
                if let Err(e) = guard.session.execute("type.warpText", json!({ "layer": lid, "style": "none" })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
            }
            if can_edit_existing.is_none() {
                center_align_point_text_layer_if_needed(&mut guard.session, lid, x, y, align_str);
            }
        }

        collapse_history_since(
            &mut guard.session,
            before_past,
            Some(if can_edit_existing.is_some() { "Metin Düzenle" } else { "Metin Ekle" }),
        );
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_text_pro_extras(
        &self,
        primary_color: String,
        extras: TextProExtras,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();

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
        if let Err(e) = guard.session.execute("layer.setProps", json!({ "layer": aid.0, "opacity": op as f64, "blend": blend })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }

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
            if let Err(e) = guard.session.execute("layer.layerStyle.clear", json!({ "layer": aid.0 })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
        } else if let Err(e) = guard.session.execute("layer.layerStyle.replace", json!({ "layer": aid.0, "effects": effects })) {
            rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() });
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
            if let Err(e) = guard.session.execute("edit.transform", json!({ "dx": 0.0, "dy": 0.0, "scaleX": 100.0, "scaleY": 100.0, "rotate": (-current_rot_deg) as f64, "interpolation": "bicubic" })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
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
            if let Err(e) = guard.session.execute("edit.transform", json!({ "dx": 0.0, "dy": 0.0, "scaleX": 100.0, "scaleY": 100.0, "rotate": apply_rot as f64, "interpolation": "bicubic" })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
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
            if let Err(e) = guard.session.execute("layer.delete", json!({ "layer": old_bg_id })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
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

    pub fn update_proxy_text_preview(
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

    pub fn convert_text_shape_pro(&self, to_paragraph: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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

    pub fn apply_text_kern_pair_pro(
        &self,
        caret_char: u32,
        delta_em_1000: f32,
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

    pub fn update_proxy_text_pro_preview(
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
            let size_pt = safe_clamp_f32(scaled_px * 72.0 / dpi, 0.5, 1296.0, 100.0);
            let weight: u32 = if bold { 700 } else { 400 };
            let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
                json!("auto")
            } else {
                json!(safe_clamp_f32(size_pt * safe_clamp_f32(line_height, 0.7, 2.8, 1.0), 1.0, 2000.0, 1.0))
            };
            let align_str = normalize_text_align(align.as_str());
            let caps_str = match caps.as_str() {
                "all" | "small" => caps.as_str(),
                _ => "normal",
            };
            let orient_str = if vertical { "vertical" } else { "horizontal" };
            let px_x = safe_f32(x, 0.0) * sc;
            let px_y = safe_f32(y, 0.0) * sc;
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
                "horizontalScale": safe_clamp_f32(h_scale, 10.0, 1000.0, 100.0),
                "verticalScale": safe_clamp_f32(v_scale, 10.0, 1000.0, 100.0),
                "color": color_hex,
                "align": align_str,
                "tracking": safe_clamp_f32(tracking, -100.0, 600.0, 0.0),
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
                        ps.execute(
                            "type.warpText",
                            json!({
                                "layer": lid,
                                "style": ws,
                                "bend": safe_clamp_f32(warp_bend, -100.0, 100.0, 0.0),
                                "horizontalDistortion": safe_clamp_f32(warp_h_dist, -100.0, 100.0, 0.0),
                                "verticalDistortion": safe_clamp_f32(warp_v_dist, -100.0, 100.0, 0.0),
                                "orientation": orient_str,
                            }),
                        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                    }
                    let op = safe_clamp_f32(extras.opacity, 0.05, 1.0, 1.0);
                    let blend = match extras.blend_mode.as_str() {
                        "Normal" | "Multiply" | "Screen" | "Overlay" | "SoftLight" | "HardLight" | "Darken" | "Lighten" => extras.blend_mode.as_str(),
                        _ => "Normal",
                    };
                    ps.execute("layer.setProps", json!({ "layer": lid, "opacity": op as f64, "blend": blend }))
                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

                    let mut effects: Vec<Value> = Vec::new();
                    if extras.gradient_enabled {
                        effects.push(json!({
                            "kind": "gradientOverlay",
                            "params": {
                                "from": color_hex,
                                "to": extras.gradient_end_color,
                                "opacity": 100.0,
                                "angle": safe_clamp_f32(extras.gradient_angle, -180.0, 180.0, 0.0) as f64,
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
                                "size": safe_clamp_f32(extras.stroke_width * sc, 1.0, 60.0, 1.0) as f64,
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
                                "size": safe_clamp_f32(extras.glow_size * sc, 1.0, 80.0, 1.0) as f64,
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
                                "size": safe_clamp_f32(extras.shadow_blur * sc, 0.0, 60.0, 0.0) as f64,
                                "distance": safe_clamp_f32(extras.shadow_distance * sc, 0.0, 80.0, 0.0) as f64,
                                "angle": safe_clamp_f32(extras.shadow_angle, -180.0, 180.0, 0.0) as f64,
                                "opacity": 82.0,
                                "blend": "Multiply"
                            }
                        }));
                    }
                    if !effects.is_empty() {
                        ps.execute("layer.layerStyle.replace", json!({ "layer": lid, "effects": effects }))
                            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                    }

                    if edit_layer_id.is_none() && extras.box_width_norm < 0.05 {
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

                    if extras.rotation_deg.is_finite() && extras.rotation_deg.abs() > 0.05 {
                        ps.execute(
                            "edit.transform",
                            json!({
                                "dx": 0.0, "dy": 0.0,
                                "scaleX": 100.0, "scaleY": 100.0,
                                "rotate": safe_clamp_f32(extras.rotation_deg, -180.0, 180.0, 0.0) as f64,
                                "interpolation": "bicubic"
                            }),
                        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                    }

                    if extras.bg_enabled {
                        if let Some(b) = computed_proxy_bounds {
                            let pw = ps.active().map(|ds| ds.doc().size.width.max(1) as f32).unwrap_or(512.0);
                            let ph = ps.active().map(|ds| ds.doc().size.height.max(1) as f32).unwrap_or(512.0);
                            let pad = safe_clamp_f32(extras.bg_padding * sc, 3.0, 80.0, 3.0);
                            let x0 = safe_clamp_f32(b.x0 as f32 - pad, 0.0, pw - 8.0, 0.0);
                            let y0 = safe_clamp_f32(b.y0 as f32 - pad * 0.7, 0.0, ph - 8.0, 0.0);
                            let x1 = safe_clamp_f32(b.x1 as f32 + pad, x0 + 8.0, pw, x0 + 8.0);
                            let y1 = safe_clamp_f32(b.y1 as f32 + pad * 0.7, y0 + 8.0, ph, y0 + 8.0);
                            let bg_params = build_shape_params(
                                "roundedRect",
                                x0,
                                y0,
                                x1,
                                y1,
                                &extras.bg_color,
                                "",
                                0.0,
                                safe_clamp_f32(extras.bg_radius * sc, 0.0, 60.0, 0.0),
                                4,
                            );
                            ps.execute("shape.create", bg_params)
                                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                            if let Some(ds) = ps.active() {
                                if let Some(bg_id) = ds.active_layer() {
                                    computed_bg_lid = Some(bg_id.0);
                                    ps.execute("layer.setProps", json!({ "layer": bg_id.0, "opacity": safe_clamp_f32(extras.bg_opacity, 0.05, 1.0, 1.0) as f64 }))
                                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                                    if extras.rotation_deg.is_finite() && extras.rotation_deg.abs() > 0.05 {
                                        ps.execute(
                                            "edit.transform",
                                            json!({
                                                "dx": 0.0, "dy": 0.0,
                                                "scaleX": 100.0, "scaleY": 100.0,
                                                "rotate": safe_clamp_f32(extras.rotation_deg, -180.0, 180.0, 0.0) as f64,
                                                "interpolation": "bicubic"
                                            }),
                                        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                                    }
                                    ps.execute("layer.arrange.sendBackward", json!({}))
                                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn get_live_text_bounds_doc(&self) -> Option<LayerBounds> {
        self.core.lock().live_text_bounds_doc.clone()
    }

    pub fn get_live_text_preview_thumb(&self) -> Option<LayerThumbnail> {
        self.core.lock().live_text_preview_thumb.clone()
    }

    pub fn set_live_text_hidden_in_proxy(&self, hidden: bool) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_text_hidden_in_proxy = hidden;
        let lid_opt = guard.live_text_proxy_layer_id;
        let bg_lid_opt = guard.live_text_bg_proxy_layer_id;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut changed = false;
            if let Some(lid) = lid_opt {
                proxy.session.execute("layer.setProps", json!({ "layer": lid, "visible": !hidden }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                changed = true;
            }
            if let Some(bg_lid) = bg_lid_opt {
                proxy.session.execute("layer.setProps", json!({ "layer": bg_lid, "visible": !hidden }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                changed = true;
            }
            if changed {
                guard.mark_full_dirty();
            }
        }
        Ok(())
    }

    pub fn create_text_selection_mask(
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
        guard.clear_proxy_preview();
        guard.live_text_bounds_doc = None;
        guard.live_text_preview_thumb = None;
        guard.live_text_proxy_layer_id = None;
        guard.live_text_bg_proxy_layer_id = None;
        guard.live_text_hidden_in_proxy = false;
        let (x, y, line_height) = (safe_f32(x, 0.0), safe_f32(y, 0.0), safe_clamp_f32(line_height, 0.5, 4.0, 1.2));
        let dpi = guard
            .session
            .active()
            .map(|ds| ds.doc().resolution_dpi.max(1.0))
            .unwrap_or(72.0);
        let size_pt = safe_clamp_f32(safe_div_f32(safe_f32(size_px, 24.0).max(4.0) * 72.0, dpi, 24.0), 0.5, 1296.0, 24.0);
        let weight: u32 = if bold { 700 } else { 400 };
        let leading_val: Value = if (line_height - 1.2).abs() < 0.03 {
            json!("auto")
        } else {
            json!(safe_clamp_f32(size_pt * safe_clamp_f32(line_height, 0.7, 2.8, 1.0), 2.0, 2000.0, 2.0))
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
            "horizontalScale": safe_clamp_f32(h_scale, 10.0, 1000.0, 100.0),
            "verticalScale": safe_clamp_f32(v_scale, 10.0, 1000.0, 100.0),
            "align": align_str,
            "tracking": safe_clamp_f32(tracking, -100.0, 600.0, 0.0),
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
                guard.session.execute("type.warpText", json!({ "layer": lid, "style": ws, "bend": safe_clamp_f32(warp_bend, -100.0, 100.0, 0.0), "horizontalDistortion": safe_clamp_f32(warp_h_dist, -100.0, 100.0, 0.0), "verticalDistortion": safe_clamp_f32(warp_v_dist, -100.0, 100.0, 0.0), "orientation": orient_str })).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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

    pub fn rasterize_active_text_layer(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard
            .session
            .execute("type.rasterize", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn add_text_layer(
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
        let size_pt = safe_clamp_f32(size_px.max(8.0) * 72.0 / dpi, 6.0, 1296.0, 100.0);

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
            "x": safe_f32(x, 0.0) as f64,
            "y": safe_f32(y, 0.0) as f64,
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

}
