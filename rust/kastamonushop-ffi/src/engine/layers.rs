use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError, LayerBoundsEntry, LayerSummary, LayerThumbnail, SelectionBounds, SmartFilterItem, StrokeSample};
use super::helpers::{box_blur_rgba_f32, collapse_history_since, exact_layer_bounds_locked, find_primary_photo_raster_layer, has_visible_content_recursive, hide_layer_and_above_recursive, history_past_len, insert_layer_below_recursive, render_layer_thumbnail_from_region, rollback_history_to, smoothstep01};
use super::proxy::{apply_adjustment_clipping_if_single, ensure_proxy_preview_locked, ensure_proxy_preview_sized_locked, execute_filter_cmd_with_target, extract_proxy_target_rgba, prepare_commit_target_for_adjustment, prepare_proxy_session_for_target, sync_layer_props_to_active_previews_locked, write_proxy_target_surface};
use super::filters::apply_local_light_mask_on_session;
use super::selection_io::commit_generated_doc_into_active;

pub(super) fn apply_radial_array_on_session(
    session: &mut Session,
    count: u32,
    radius_px: f32,
    start_angle_deg: f32,
    rotate_copies: bool,
    label: &str,
) -> Result<(), EngineError> {
    let copies = count.clamp(2, 24) as usize;
    let (doc_w, doc_h, fmt, active_idx, src_rgba, src_cx, src_cy, b_x0, b_y0, b_w, b_h) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id))
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let idx = doc.layers.iter().position(|l| l.id == aid)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let layer = &doc.layers[idx];
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        if let Some(surf) = layer.surface() {
            let cb = surf.content_bounds();
            let area = if cb.is_empty() {
                Rect::new(0, 0, w as i32, h as i32)
            } else {
                cb.intersect(&Rect::new(0, 0, w as i32, h as i32))
            };
            let bw = area.width().max(1) as usize;
            let bh = area.height().max(1) as usize;
            let mut buf = vec![[0.0f32; 4]; bw * bh];
            surf.read_rgba_into(area, &mut buf);
            let cx = area.x0 as f32 + bw as f32 * 0.5;
            let cy = area.y0 as f32 + bh as f32 * 0.5;
            (w, h, fmt, idx, buf, cx, cy, area.x0 as f32, area.y0 as f32, bw, bh)
        } else {
            let flat = photocraft_compose::flatten(doc);
            let mut buf = flat.px.clone();
            buf.resize(w * h, [0.0f32; 4]);
            (w, h, fmt, idx, buf, w as f32 * 0.5, h as f32 * 0.5, 0.0, 0.0, w, h)
        }
    };

    let doc_cx = doc_w as f32 * 0.5;
    let doc_cy = doc_h as f32 * 0.5;
    let mut dst = vec![[0.0f32; 4]; doc_w * doc_h];

    for k in 0..copies {
        let ang_deg = start_angle_deg + (k as f32) * (360.0 / copies as f32);
        let ang = ang_deg.to_radians();
        let target_cx = doc_cx + radius_px * ang.cos();
        let target_cy = doc_cy + radius_px * ang.sin();
        let rot = if rotate_copies { ang } else { 0.0 };
        let cos_r = rot.cos();
        let sin_r = rot.sin();

        // Bounding box of rotated copy in destination space
        let half_diag = ((b_w * b_w + b_h * b_h) as f32).sqrt() * 0.5 + 2.0;
        let min_x = (target_cx - half_diag).floor().max(0.0) as usize;
        let max_x = (target_cx + half_diag).ceil().min((doc_w - 1) as f32) as usize;
        let min_y = (target_cy - half_diag).floor().max(0.0) as usize;
        let max_y = (target_cy + half_diag).ceil().min((doc_h - 1) as f32) as usize;

        for y in min_y..=max_y {
            let dy = y as f32 + 0.5 - target_cy;
            let row = y * doc_w;
            for x in min_x..=max_x {
                let dx = x as f32 + 0.5 - target_cx;
                // Inverse rotate into source local coords
                let sx_doc = src_cx + (dx * cos_r + dy * sin_r);
                let sy_doc = src_cy + (-dx * sin_r + dy * cos_r);
                let lx = sx_doc - b_x0 - 0.5;
                let ly = sy_doc - b_y0 - 0.5;
                if lx < 0.0 || ly < 0.0 || lx > (b_w - 1) as f32 || ly > (b_h - 1) as f32 {
                    continue;
                }
                let x0 = lx.floor() as usize;
                let y0 = ly.floor() as usize;
                let x1 = (x0 + 1).min(b_w - 1);
                let y1 = (y0 + 1).min(b_h - 1);
                let fx = lx - x0 as f32;
                let fy = ly - y0 as f32;
                let p00 = src_rgba[y0 * b_w + x0];
                let p10 = src_rgba[y0 * b_w + x1];
                let p01 = src_rgba[y1 * b_w + x0];
                let p11 = src_rgba[y1 * b_w + x1];
                let mut sp = [0.0f32; 4];
                for c in 0..4 {
                    let top = p00[c] * (1.0 - fx) + p10[c] * fx;
                    let bot = p01[c] * (1.0 - fx) + p11[c] * fx;
                    sp[c] = top * (1.0 - fy) + bot * fy;
                }
                let sa = sp[3];
                if sa <= 0.001 {
                    continue;
                }
                let dp = dst[row + x];
                let da = dp[3];
                let out_a = sa + da * (1.0 - sa);
                if out_a > 1e-5 {
                    let inv_oa = 1.0 / out_a;
                    dst[row + x] = [
                        (sp[0] * sa + dp[0] * da * (1.0 - sa)) * inv_oa,
                        (sp[1] * sa + dp[1] * da * (1.0 - sa)) * inv_oa,
                        (sp[2] * sa + dp[2] * da * (1.0 - sa)) * inv_oa,
                        out_a.clamp(0.0, 1.0),
                    ];
                }
            }
        }
    }

    let mut out_u8 = vec![0u8; doc_w * doc_h * 4];
    for (i, p) in dst.iter().enumerate() {
        out_u8[i * 4] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let surf = Surface::from_interleaved(fmt, rect, &out_u8);
    let layer_name = format!("Dairesel Çoğaltma ({copies})");

    session
        .edit(label, |doc, active| {
            let l = Layer::new(layer_name.clone(), LayerContent::Raster(surf.clone()));
            let id = l.id;
            let insert_at = (active_idx + 1).min(doc.layers.len());
            doc.layers.insert(insert_at, l);
            *active = Some(id);
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    Ok(())
}

pub(super) fn apply_cast_shadow_on_session(
    session: &mut Session,
    angle_deg: f32,
    length_pct: f32,
    blur_px: f32,
    opacity: f32,
    offset_y_px: f32,
    label: &str,
) -> Result<(), EngineError> {
    let (doc_w, doc_h, fmt, active_id, src_rgba, base_y) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id))
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let layer = doc.layer(aid)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let LayerContent::Raster(surf) = &layer.content else {
            return Err(EngineError::CommandFailed {
                detail: "Zemin gölgesi piksel katmanlarında çalışır".into(),
            });
        };
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let area = Rect::new(0, 0, w as i32, h as i32);
        let mut rgba = vec![[0.0f32; 4]; w * h];
        surf.read_rgba_into(area, &mut rgba);
        // Find lowest non-transparent row (foot baseline)
        let mut max_y = 0usize;
        for y in 0..h {
            for x in 0..w {
                if rgba[y * w + x][3] > 0.05 {
                    max_y = y;
                    break;
                }
            }
        }
        (w, h, doc.pixel_format(), aid, rgba, max_y as f32)
    };

    let len_scale = (length_pct / 100.0).clamp(0.10, 2.0);
    let skew_x = angle_deg.clamp(-70.0, 70.0).to_radians().tan();
    let op = opacity.clamp(0.02, 1.0);
    let mut shadow = vec![[0.0f32; 4]; doc_w * doc_h];

    for y in 0..doc_h {
        let dy = (y as f32) - (base_y + offset_y_px);
        if dy < 0.0 { continue; }
        let src_yf = base_y - (dy / len_scale);
        let sy = src_yf.round() as isize;
        if sy < 0 || sy >= doc_h as isize { continue; }
        let syu = sy as usize;
        let shift_x = dy * skew_x;
        let fade = (1.0 - (dy / ((doc_h as f32) * 0.85)).clamp(0.0, 0.65));
        for x in 0..doc_w {
            let sx = ((x as f32) - shift_x).round() as isize;
            if sx < 0 || sx >= doc_w as isize { continue; }
            let a = src_rgba[syu * doc_w + (sx as usize)][3] * op * fade;
            if a > 0.001 {
                shadow[y * doc_w + x] = [0.0, 0.0, 0.0, a.clamp(0.0, 1.0)];
            }
        }
    }
    let rad = blur_px.round().clamp(0.0, 48.0) as usize;
    if rad > 0 {
        box_blur_rgba_f32(&mut shadow, doc_w, doc_h, rad);
    }

    let mut u8_rgba = vec![0u8; doc_w * doc_h * 4];
    for (i, p) in shadow.iter().enumerate() {
        u8_rgba[i * 4] = 0;
        u8_rgba[i * 4 + 1] = 0;
        u8_rgba[i * 4 + 2] = 0;
        u8_rgba[i * 4 + 3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let rgba8_surf = Surface::from_interleaved(PixelFormat::RGBA8, rect, &u8_rgba);
    let target_fmt = PixelFormat::new(fmt.mode, fmt.sample, true);
    let surf = if target_fmt == PixelFormat::RGBA8 {
        rgba8_surf
    } else {
        rgba8_surf.convert(target_fmt)
    };

    session
        .edit(label, |doc, active| {
            let mut sh_opt = Some(Layer::new("Zemin Gölgesi", LayerContent::Raster(surf.clone())));
            if !insert_layer_below_recursive(&mut doc.layers, active_id, &mut sh_opt) {
                if let Some(sh_layer) = sh_opt {
                    doc.layers.insert(0, sh_layer);
                }
            }
            *active = Some(active_id);
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    Ok(())
}

pub(super) fn apply_light_wrap_on_session(
    session: &mut Session,
    radius_px: f32,
    strength: f32,
    label: &str,
) -> Result<(), EngineError> {
    let (doc_w, doc_h, fmt, active_id, fg_rgba, bg_rgba) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id))
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let layer = doc.layer(aid)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
        let LayerContent::Raster(surf) = &layer.content else {
            return Err(EngineError::CommandFailed {
                detail: "Işık sarma piksel katmanlarında çalışır".into(),
            });
        };
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let area = Rect::new(0, 0, w as i32, h as i32);
        let mut fg = vec![[0.0f32; 4]; w * h];
        surf.read_rgba_into(area, &mut fg);

        // Build background-only document from layers strictly below active layer (recursive for groups)
        let mut bg_doc = (**doc).clone();
        let _ = hide_layer_and_above_recursive(&mut bg_doc.layers, aid);
        let bg = if !has_visible_content_recursive(&bg_doc.layers) {
            vec![[1.0f32, 0.96, 0.88, 1.0]; w * h]
        } else {
            let flat = photocraft_compose::flatten(&bg_doc);
            if flat.px.len() == w * h {
                flat.px.clone()
            } else {
                vec![[1.0f32, 0.96, 0.88, 1.0]; w * h]
            }
        };
        (w, h, doc.pixel_format(), aid, fg, bg)
    };

    let rad = radius_px.round().clamp(1.0, 48.0) as usize;
    let strn = strength.clamp(0.0, 1.0);
    let mut bg_blur = bg_rgba;
    box_blur_rgba_f32(&mut bg_blur, doc_w, doc_h, rad);

    let mut alpha_blur: Vec<[f32; 4]> = fg_rgba.iter().map(|p| [0.0, 0.0, 0.0, p[3]]).collect();
    box_blur_rgba_f32(&mut alpha_blur, doc_w, doc_h, rad);

    let mut out_u8 = vec![0u8; doc_w * doc_h * 4];
    for i in 0..(doc_w * doc_h) {
        let fg = fg_rgba[i];
        let a = fg[3];
        if a <= 0.001 {
            continue;
        }
        // Inward edge weight: high near transparent boundary, 0 deep inside subject
        let edge = (1.0 - alpha_blur[i][3]).clamp(0.0, 1.0) * strn;
        let bgc = bg_blur[i];
        // Screen-blend light wrap into foreground RGB
        let r = fg[0] + edge * (1.0 - fg[0]) * bgc[0];
        let g = fg[1] + edge * (1.0 - fg[1]) * bgc[1];
        let b = fg[2] + edge * (1.0 - fg[2]) * bgc[2];
        out_u8[i * 4] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        out_u8[i * 4 + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let new_surf = Surface::from_interleaved(fmt, rect, &out_u8);
    session
        .edit(label, |doc, _| {
            if let Some(layer) = doc.layer_mut(active_id) {
                layer.content = LayerContent::Raster(new_surf.clone());
            }
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    Ok(())
}

pub(super) fn extract_render_transform_params(cmd_id: &str, params: &mut Value) -> (f64, f64, f64) {
    let is_movable_render = matches!(
        cmd_id,
        "filter.render.tree" | "filter.render.flame" | "filter.render.pictureFrame"
    );
    if !is_movable_render {
        return (0.0, 0.0, 1.0);
    }
    if let Some(obj) = params.as_object_mut() {
        let ox = obj.remove("offsetXNorm").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(-1.0, 1.0);
        let oy = obj.remove("offsetYNorm").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(-1.0, 1.0);
        let rs = obj.remove("renderScale").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.25, 2.5);
        return (ox, oy, rs);
    }
    (0.0, 0.0, 1.0)
}

pub(super) fn apply_render_transform_if_needed(session: &mut Session, ox: f64, oy: f64, rs: f64) {
    if ox.abs() <= 1e-4 && oy.abs() <= 1e-4 && (rs - 1.0).abs() <= 1e-3 {
        return;
    }
    let (doc_w, doc_h) = match session.active() {
        Some(ds) => (ds.doc().size.width.max(1) as f64, ds.doc().size.height.max(1) as f64),
        None => return,
    };
    let _ = session.execute(
        "edit.transform",
        json!({
            "dx": ox * doc_w,
            "dy": oy * doc_h,
            "scaleX": (rs * 100.0).clamp(25.0, 250.0),
            "scaleY": (rs * 100.0).clamp(25.0, 250.0),
            "rotate": 0.0,
            "interpolation": "bicubic"
        }),
    );
}

pub(super) fn build_blend_if_params(this_black: u8, this_white: u8, under_black: u8, under_white: u8, feather: u8) -> Value {
    let f = feather.min(80);
    let tb0 = this_black;
    let tb1 = this_black.saturating_add(f).min(this_white);
    let tw1 = this_white;
    let tw0 = this_white.saturating_sub(f).max(tb1);
    let ub0 = under_black;
    let ub1 = under_black.saturating_add(f).min(under_white);
    let uw1 = under_white;
    let uw0 = under_white.saturating_sub(f).max(ub1);
    json!({
        "blendIf": [{
            "channel": "gray",
            "thisLayer": [tb0, tb1, tw0, tw1],
            "underlying": [ub0, ub1, uw0, uw1]
        }]
    })
}

impl KastamonuEngine {
    /// Applies the net result of GPU-previewed flips and 90-degree rotations in one clean batch.
    pub(super) fn apply_canvas_transform_batch_impl(
        &self,
        quarter_turns_cw: i32,
        flip_h: bool,
        flip_v: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let turns = ((quarter_turns_cw % 4) + 4) % 4;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.live_filter = None;

        if flip_h {
            guard
                .session
                .execute("image.imageRotation.flipCanvasHorizontal", json!({}))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        if flip_v {
            guard
                .session
                .execute("image.imageRotation.flipCanvasVertical", json!({}))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        match turns {
            1 => {
                guard
                    .session
                    .execute("image.imageRotation.90cw", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            2 => {
                guard
                    .session
                    .execute("image.imageRotation.180", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            3 => {
                guard
                    .session
                    .execute("image.imageRotation.90ccw", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            _ => {}
        }

        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_layer_effect_impl(
        &self,
        kind: String,
        color_hex: String,
        size: f32,
        opacity: f32,
        distance: f32,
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
        let is_bg = ps.active().is_some_and(|ds| {
            let bottom = ds.doc().layers.first().map(|l| l.id);
            ds.active_layer().is_some() && ds.active_layer() == bottom
        });
        let op = opacity.clamp(5.0, 100.0) as f64;
        let sz = (size * proxy.scale).clamp(1.0, 150.0) as f64;
        let dist = (distance * proxy.scale).clamp(0.0, 150.0) as f64;
        let stroke_pos = if is_bg { "inside" } else { "outside" };
        let (cmd, params) = match kind.as_str() {
            "dropShadow" => (
                "layer.layerStyle.dropShadow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "distance": dist, "angle": 120.0 }),
            ),
            "stroke" => (
                "layer.layerStyle.stroke",
                json!({ "color": color_hex, "opacity": op, "size": sz, "position": stroke_pos }),
            ),
            "innerShadow" => (
                "layer.layerStyle.innerShadow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "distance": dist, "angle": 120.0, "blend": "Multiply" }),
            ),
            "outerGlow" => (
                "layer.layerStyle.outerGlow",
                json!({ "color": color_hex, "opacity": op, "size": sz }),
            ),
            "innerGlow" => (
                "layer.layerStyle.innerGlow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "source": "edge", "blend": "Screen" }),
            ),
            "colorOverlay" => (
                "layer.layerStyle.colorOverlay",
                json!({ "color": color_hex, "opacity": op }),
            ),
            "gradientOverlay" => (
                "layer.layerStyle.gradientOverlay",
                json!({ "from": color_hex, "to": "#000000", "opacity": op, "angle": (distance.clamp(0.0, 360.0)) as f64, "style": "linear", "blend": "Normal" }),
            ),
            _ => return Ok(()),
        };
        let _ = ps.execute(cmd, params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// 60 FPS Live Proxy Preview for non-destructive Gradient Fill (`gradient.fill.create`).
    pub(super) fn update_proxy_gradient_impl(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        start_hex: String,
        end_hex: String,
        opacity: f32,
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
        let params = json!({
            "from": [(from_x * sc) as f64, (from_y * sc) as f64],
            "to": [(to_x * sc) as f64, (to_y * sc) as f64],
            "style": style,
            "stops": [[0.0, start_hex], [1.0, end_hex]],
            "opacity": opacity.clamp(5.0, 100.0) as f64
        });
        let _ = ps.execute("gradient.fill.create", params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits a real non-destructive Gradient Fill layer (`gradient.fill.create`), masked by any active selection.
    pub(super) fn apply_gradient_fill_impl(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        start_hex: String,
        end_hex: String,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let params = json!({
            "from": [from_x as f64, from_y as f64],
            "to": [to_x as f64, to_y as f64],
            "style": style,
            "stops": [[0.0, start_hex], [1.0, end_hex]],
            "opacity": opacity.clamp(5.0, 100.0) as f64
        });
        guard
            .session
            .execute("gradient.fill.create", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// One-tap Smart Action: Automatically selects the main subject, inverts, and erases the background to transparency.
    pub(super) fn smart_remove_background_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.dismiss_compare();
        let (target_id, is_default_bg, is_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let tid = find_primary_photo_raster_layer(doc, ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Arka planı silinecek fotoğraf katmanı bulunamadı".into(),
                })?;
            let is_bg = doc.background().map(|l| l.id) == Some(tid);
            let locked = doc
                .layer(tid)
                .map(|l| l.locks.pixels || l.locks.all)
                .unwrap_or(false);
            (tid, is_bg, locked)
        };
        if !is_default_bg && is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — arka planı kaldırmak için önce Katmanlar panelinden kilidi açın".into(),
            });
        }
        let before_past = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if is_default_bg {
            if let Err(e) = guard.session.execute("layer.new.layerFromBackground", json!({})) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute("select.subject", json!({ "sampleAllLayers": true })) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if !has_sel {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed {
                detail: "Ana konu otomatik tespit edilemedi — Seçim araçlarıyla elle seçebilirsin".into(),
            });
        }
        let _ = guard.session.execute(
            "select.refineEdge",
            json!({
                "radius": 4.0,
                "smartRadius": true,
                "smooth": 8.0,
                "feather": 1.0,
                "contrast": 15.0,
                "decontaminate": false,
                "output": "selection",
                "sampleAllLayers": true
            }),
        );
        let still_has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if !still_has_sel {
            let _ = guard.session.execute("select.subject", json!({ "sampleAllLayers": true }));
        }
        if let Err(e) = guard.session.execute("select.inverse", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Err(e) = guard.session.execute("edit.clear", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let _ = guard.session.execute("select.deselect", json!({}));
        collapse_history_since(&mut guard.session, before_past, Some("Arka Planı Sil"));
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn get_active_layer_bounds_impl(&self) -> Option<SelectionBounds> {
        let guard = self.core.lock();
        let ds = guard.session.active()?;
        let active_id = ds.active_layer()?;
        let doc = ds.doc();
        let layer = doc.layers.iter().find(|l| l.id == active_id)?;
        let b = exact_layer_bounds_locked(&doc, layer).unwrap_or_else(|| doc.bounds());
        if b.is_empty() {
            Some(SelectionBounds {
                x0: 0,
                y0: 0,
                x1: doc.size.width as i32,
                y1: doc.size.height as i32,
            })
        } else {
            Some(SelectionBounds { x0: b.x0, y0: b.y0, x1: b.x1, y1: b.y1 })
        }
    }

    /// Sets the document undo/history depth (35..200) and proportional history memory budget.
    /// One-tap offline Remove Background (`layer.removeBackground`) creating a non-destructive layer mask.
    pub(super) fn remove_background_pro_impl(
        &self,
        refine: bool,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let (is_default_bg, is_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            if let Some(aid) = ds.active_layer() {
                let is_bg = doc.background().map(|l| l.id) == Some(aid);
                let locked = doc.layer(aid).is_some_and(|l| l.locks.pixels || l.locks.all);
                (is_bg, locked)
            } else {
                (false, false)
            }
        };
        if !is_default_bg && is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — arka planı kaldırmak için önce Katmanlar panelinden kilidi açın".into(),
            });
        }
        let before_past = history_past_len(&guard.session);
        if is_default_bg {
            if let Err(e) = guard.session.execute("layer.new.layerFromBackground", json!({})) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute(
            "layer.removeBackground",
            json!({ "refine": refine, "sampleAllLayers": sample_all_layers }),
        ) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Arka Planı Kaldır"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Panorama Stitching (`file.automate.photomerge`) — commits stitched panorama as an Undoable step.
    pub(super) fn photomerge_pro_impl(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let orig_count = guard.session.documents().len();
        let res = guard
            .session
            .execute("file.automate.photomerge", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let gen_idx = res
            .get("document")
            .and_then(Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or_else(|| guard.session.documents().len().saturating_sub(1));
        commit_generated_doc_into_active(&mut guard, orig_count, gen_idx, "Panorama Birleştirme")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Merge to HDR Pro (`file.automate.mergeToHdrPro`) — commits merged HDR as an Undoable step.
    pub(super) fn merge_to_hdr_pro_impl(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let orig_count = guard.session.documents().len();
        let res = guard
            .session
            .execute("file.automate.mergeToHdrPro", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let gen_idx = res
            .get("document")
            .and_then(Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or_else(|| guard.session.documents().len().saturating_sub(1));
        commit_generated_doc_into_active(&mut guard, orig_count, gen_idx, "HDR Pro Birleştirme")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_mesh_warp_pro_impl(&self, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if let Some(obj) = params.as_object_mut() {
            obj.insert("interpolation".into(), json!("bilinear"));
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0) as f64;
        if let Some(rect) = params.get_mut("rect").and_then(Value::as_array_mut) {
            for v in rect.iter_mut() {
                if let Some(f) = v.as_f64() { *v = json!(f * scale); }
            }
        }
        if let Some(pts) = params.get_mut("mesh").and_then(|m| m.get_mut("points")).and_then(Value::as_array_mut) {
            for pt in pts.iter_mut() {
                if let Some(xy) = pt.as_array_mut() {
                    if xy.len() == 2 {
                        if let (Some(x), Some(y)) = (xy[0].as_f64(), xy[1].as_f64()) {
                            xy[0] = json!(x * scale);
                            xy[1] = json!(y * scale);
                        }
                    }
                }
            }
        }
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut fresh = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
            let _ = execute_filter_cmd_with_target(&mut fresh, all_layers, "edit.transform.warp", params, None);
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_mesh_warp_pro_impl(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "edit.transform.warp",
            params,
            Some("Kafes Bükme"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_free_distort_pro_impl(&self, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if let Some(obj) = params.as_object_mut() {
            obj.insert("interpolation".into(), json!("bilinear"));
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0) as f64;
        if let Some(rect) = params.get_mut("rect").and_then(Value::as_array_mut) {
            for v in rect.iter_mut() {
                if let Some(f) = v.as_f64() { *v = json!(f * scale); }
            }
        }
        if let Some(quad) = params.get_mut("quad").and_then(Value::as_array_mut) {
            for pt in quad.iter_mut() {
                if let Some(xy) = pt.as_array_mut() {
                    if xy.len() == 2 {
                        if let (Some(x), Some(y)) = (xy[0].as_f64(), xy[1].as_f64()) {
                            xy[0] = json!(x * scale);
                            xy[1] = json!(y * scale);
                        }
                    }
                }
            }
        }
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut fresh = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
            let _ = execute_filter_cmd_with_target(&mut fresh, all_layers, "edit.transform", params, None);
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_free_distort_pro_impl(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "edit.transform",
            params,
            Some("4 Köşe Bükme"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn active_layer_has_transparency_impl(&self) -> bool {
        let guard = self.core.lock();
        let Some(ds) = guard.session.active() else { return true; };
        let doc = ds.doc();
        let Some(aid) = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id)) else {
            return true;
        };
        let Some(layer) = doc.layers.iter().find(|l| l.id == aid) else {
            return true;
        };
        if layer.mask.is_some() {
            return true;
        }
        let Some(surf) = layer.surface() else {
            return true;
        };
        let dw = doc.size.width.max(1) as i32;
        let dh = doc.size.height.max(1) as i32;
        let cb = surf.content_bounds();
        if cb.is_empty() || cb.x0 > 0 || cb.y0 > 0 || cb.x1 < dw || cb.y1 < dh {
            return true;
        }
        // Sparse 32x32 single-pixel stack probe (16 bytes total, zero heap allocation).
        let step_x = (dw / 32).max(1);
        let step_y = (dh / 32).max(1);
        let mut px = [[0.0f32; 4]; 1];
        let mut y = 0;
        while y < dh {
            let mut x = 0;
            while x < dw {
                surf.read_rgba_into(Rect::new(x, y, x + 1, y + 1), &mut px);
                if px[0][3] < 0.98 {
                    return true;
                }
                x += step_x;
            }
            y += step_y;
        }
        false
    }

    pub(super) fn update_proxy_cast_shadow_pro_impl(
        &self,
        angle_deg: f32,
        length_pct: f32,
        blur_px: f32,
        opacity: f32,
        offset_y_px: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut fresh = prepare_proxy_session_for_target(proxy, active_id, false, true);
            let _ = apply_cast_shadow_on_session(&mut fresh, angle_deg, length_pct, blur_px * scale, opacity, offset_y_px * scale, "Zemin Gölgesi");
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_cast_shadow_pro_impl(
        &self,
        angle_deg: f32,
        length_pct: f32,
        blur_px: f32,
        opacity: f32,
        offset_y_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_cast_shadow_on_session(&mut guard.session, angle_deg, length_pct, blur_px, opacity, offset_y_px, "Zemin Gölgesi")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_light_wrap_pro_impl(&self, radius_px: f32, strength: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut fresh = prepare_proxy_session_for_target(proxy, active_id, false, true);
            let _ = apply_light_wrap_on_session(&mut fresh, (radius_px * scale).max(1.0), strength, "Işık Sarma");
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_light_wrap_pro_impl(&self, radius_px: f32, strength: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_light_wrap_on_session(&mut guard.session, radius_px, strength, "Işık Sarma")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_local_light_mask_pro_impl(
        &self,
        mode: String,
        x0_norm: f32,
        y0_norm: f32,
        x1_norm: f32,
        y1_norm: f32,
        feather: f32,
        invert: bool,
        exposure: f32,
        contrast: f32,
        warmth: f32,
        saturation: f32,
        clarity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            if proxy.tilt_base_rgba.is_none() {
                proxy.tilt_base_rgba = Some(extract_proxy_target_rgba(proxy, active_id, all_layers));
            }
            let (doc_w, doc_h, ref work) = *proxy.tilt_base_rgba.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;
            let n = doc_w * doc_h;
            let clarity_amt = clarity.clamp(-1.0, 1.0);
            let rad = ((doc_w.min(doc_h) as f32 * 0.015).round() as usize).clamp(2, 16);
            if clarity_amt.abs() > 0.01 {
                let need_blur = match &proxy.clarity_blur_cache {
                    Some((cr, _)) => *cr != rad,
                    None => true,
                };
                if need_blur {
                    let mut bl = work.clone();
                    box_blur_rgba_f32(&mut bl, doc_w, doc_h, rad);
                    proxy.clarity_blur_cache = Some((rad, bl));
                }
            }
            let blurred_opt = if clarity_amt.abs() > 0.01 {
                proxy.clarity_blur_cache.as_ref().map(|(_, v)| v.as_slice())
            } else {
                None
            };

            let exp_mul = 2.0f32.powf(exposure.clamp(-3.0, 3.0));
            let cont_mul = (1.0 + contrast.clamp(-1.0, 1.0) * 0.85).max(0.1);
            let warm_amt = warmth.clamp(-1.0, 1.0);
            let sat_mul = (1.0 + saturation.clamp(-1.0, 1.0)).max(0.0);

            let x0 = x0_norm * doc_w as f32;
            let y0 = y0_norm * doc_h as f32;
            let x1 = x1_norm * doc_w as f32;
            let y1 = y1_norm * doc_h as f32;
            let dx = x1 - x0;
            let dy = y1 - y0;
            let dist = (dx * dx + dy * dy).sqrt().max(1.0);
            let dist_sq = dist * dist;
            let fth = feather.clamp(0.02, 1.0);
            let is_radial = mode == "radial";
            let inner = (1.0 - fth).clamp(0.0, 0.98);
            let inv_rad_band = 1.0 / (1.0 - inner).max(0.02);
            let half_band = (fth * 0.5).max(0.01);
            let inv_lin_band = 1.0 / (2.0 * half_band);

            let mut out_u8 = vec![0u8; n * 4];
            for y in 0..doc_h {
                let py = y as f32 + 0.5;
                let row = y * doc_w;
                for x in 0..doc_w {
                    let px = x as f32 + 0.5;
                    let mut m = if is_radial {
                        let r = ((px - x0) * (px - x0) + (py - y0) * (py - y0)).sqrt() / dist;
                        1.0 - smoothstep01((r - inner) * inv_rad_band)
                    } else {
                        let proj = ((px - x0) * dx + (py - y0) * dy) / dist_sq;
                        1.0 - smoothstep01((proj - (0.5 - half_band)) * inv_lin_band)
                    };
                    if invert { m = 1.0 - m; }

                    let idx = row + x;
                    let sp = work[idx];
                    let o = idx * 4;
                    if m <= 0.002 {
                        out_u8[o]     = (sp[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 1] = (sp[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 2] = (sp[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 3] = (sp[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                        continue;
                    }
                    let mut r = sp[0] * exp_mul;
                    let mut g = sp[1] * exp_mul;
                    let mut b = sp[2] * exp_mul;
                    r = (r - 0.5) * cont_mul + 0.5;
                    g = (g - 0.5) * cont_mul + 0.5;
                    b = (b - 0.5) * cont_mul + 0.5;
                    r += warm_amt * 0.14;
                    b -= warm_amt * 0.14;
                    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                    r = luma + (r - luma) * sat_mul;
                    g = luma + (g - luma) * sat_mul;
                    b = luma + (b - luma) * sat_mul;
                    if let Some(bl) = blurred_opt {
                        let bp = bl[idx];
                        r += (sp[0] - bp[0]) * clarity_amt * 0.75;
                        g += (sp[1] - bp[1]) * clarity_amt * 0.75;
                        b += (sp[2] - bp[2]) * clarity_amt * 0.75;
                    }
                    let inv_m = 1.0 - m;
                    out_u8[o]     = ((sp[0] * inv_m + r * m).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 1] = ((sp[1] * inv_m + g * m).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 2] = ((sp[2] * inv_m + b * m).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 3] = (sp[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
            let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
            let surf = Surface::from_interleaved(fmt, rect, &out_u8);
            write_proxy_target_surface(proxy, active_id, all_layers, surf, "Local Light Preview");
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_local_light_mask_pro_impl(
        &self,
        mode: String,
        x0_norm: f32,
        y0_norm: f32,
        x1_norm: f32,
        y1_norm: f32,
        feather: f32,
        invert: bool,
        exposure: f32,
        contrast: f32,
        warmth: f32,
        saturation: f32,
        clarity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_local_light_mask_on_session(
            &mut guard.session, &mode, x0_norm, y0_norm, x1_norm, y1_norm,
            feather, invert, exposure, contrast, warmth, saturation, clarity,
            "Bölgesel Işık Maskesi",
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn list_patterns_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("pattern.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn define_pattern_pro_impl(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let clean = if name.trim().is_empty() { "Özel Desen".to_string() } else { name.trim().to_string() };
        let val = guard
            .session
            .execute("edit.definePattern", json!({ "name": clean }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn delete_pattern_pro_impl(&self, pattern_id: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("pattern.delete", json!({ "pattern": pattern_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn update_proxy_pattern_fill_pro_impl(
        &self,
        pattern_id: String,
        scale_pct: f32,
        angle_deg: f32,
        phase_x: f32,
        phase_y: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale_factor = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        let clamped_scale_pct = (scale_pct * scale_factor).clamp(25.0, 1000.0);
        let clamped_angle = angle_deg.clamp(-180.0, 180.0);
        let clamped_phase = (phase_x * scale_factor, phase_y * scale_factor);
        let clamped_opacity = opacity.clamp(0.05, 1.0);

        let updated_in_place = if let Some(proxy) = guard.proxy_preview.as_mut() {
            if let Some(ds) = proxy.session.active_mut() {
                let target_id = ds.active_layer();
                let doc = Arc::make_mut(ds.doc_mut());
                if let Some(lid) = target_id {
                    if let Some(layer) = doc.layer_mut(lid) {
                        if let LayerContent::Fill(photocraft_doc::Fill::Pattern {
                            id,
                            name,
                            scale,
                            angle,
                            phase,
                            ..
                        }) = &mut layer.content
                        {
                            if *id == pattern_id || *name == pattern_id {
                                *scale = (clamped_scale_pct / 100.0).clamp(0.25, 10.0);
                                *angle = clamped_angle;
                                *phase = clamped_phase;
                                layer.opacity = clamped_opacity;
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        if !updated_in_place {
            let lib_patterns = guard.session.patterns.clone();
            if let Some(proxy) = guard.proxy_preview.as_mut() {
                let base = Arc::clone(&proxy.base_doc);
                let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
                let mut fresh = Session::new();
                fresh.patterns = lib_patterns;
                fresh.add_document((*base).clone(), None);
                fresh.set_active(0);
                if active_id.is_some() { fresh.set_active_layer(active_id); }
                let params = json!({
                    "pattern": pattern_id,
                    "scale": clamped_scale_pct,
                    "angle": clamped_angle,
                    "link": true,
                    "phase": [clamped_phase.0, clamped_phase.1]
                });
                if fresh.execute("layer.newFillLayer.pattern", params).is_ok() {
                    if let Some(lid) = fresh.active().and_then(|ds| ds.active_layer()) {
                        let _ = fresh.execute("layer.setProps", json!({
                            "layer": lid.0,
                            "opacity": clamped_opacity
                        }));
                    }
                }
                proxy.session = fresh;
            }
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_pattern_fill_pro_impl(
        &self,
        pattern_id: String,
        scale_pct: f32,
        angle_deg: f32,
        phase_x: f32,
        phase_y: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let params = json!({
            "pattern": pattern_id,
            "scale": scale_pct.clamp(1.0, 1000.0),
            "angle": angle_deg.clamp(-180.0, 180.0),
            "link": true,
            "phase": [phase_x, phase_y]
        });
        guard
            .session
            .execute("layer.newFillLayer.pattern", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if (opacity - 1.0).abs() > 0.01 {
            let op_clamped = opacity.clamp(0.05, 1.0);
            if let Some(ds) = guard.session.active_mut() {
                let target_id = ds.active_layer();
                let doc = Arc::make_mut(ds.doc_mut());
                if let Some(tid) = target_id {
                    if let Some(layer) = doc.layers.iter_mut().find(|l| l.id == tid) {
                        layer.opacity = op_clamped;
                    }
                }
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn timeline_restore_layer_visibilities_pro_impl(
        &self,
        visible_layer_ids: Vec<u64>,
        show_all: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        if let Some(ds) = guard.session.active_mut() {
            let doc = Arc::make_mut(ds.doc_mut());
            for layer in doc.layers.iter_mut() {
                layer.visible = if show_all {
                    true
                } else {
                    visible_layer_ids.contains(&layer.id.0)
                };
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn timeline_add_frame_layer_pro_impl(&self, duplicate_current: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let before_past = history_past_len(&guard.session);
        let layer_count = guard.session.active().map(|ds| ds.doc().layers.len()).unwrap_or(0);
        let frame_name = format!("Kare {}", layer_count + 1);
        let add_res = if duplicate_current {
            guard.session.execute("layer.duplicate", json!({ "name": frame_name }))
        } else {
            guard.session.execute("layer.new.layer", json!({ "name": frame_name }))
        };
        if let Err(e) = add_res {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let new_count = guard.session.active().map(|ds| ds.doc().layers.len()).unwrap_or(1) as u64;
        let has_tl = guard.session.active().map(|ds| ds.doc().timeline.is_some()).unwrap_or(false);
        if has_tl {
            let _ = guard.session.execute("timeline.setProps", json!({ "duration": new_count.max(1) }));
            let _ = guard.session.execute("timeline.setFrame", json!({ "frame": new_count.saturating_sub(1) }));
        } else {
            let _ = guard.session.execute("timeline.create", json!({ "duration": new_count.max(1), "fps": 6.0 }));
        }
        collapse_history_since(&mut guard.session, before_past, Some("Kare Ekle"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_radial_array_pro_impl(
        &self,
        count: u32,
        radius_px: f32,
        start_angle_deg: f32,
        rotate_copies: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let base = Arc::clone(&proxy.base_doc);
            let active_id = proxy.session.active().and_then(|ds| ds.active_layer());
            let mut fresh = Session::new();
            fresh.add_document((*base).clone(), None);
            fresh.set_active(0);
            if active_id.is_some() { fresh.set_active_layer(active_id); }
            let _ = apply_radial_array_on_session(
                &mut fresh,
                count,
                radius_px * scale,
                start_angle_deg,
                rotate_copies,
                "Dairesel Çoğaltma Önizleme",
            );
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_radial_array_pro_impl(
        &self,
        count: u32,
        radius_px: f32,
        start_angle_deg: f32,
        rotate_copies: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_radial_array_on_session(
            &mut guard.session,
            count,
            radius_px,
            start_angle_deg,
            rotate_copies,
            "Dairesel Çoğaltma",
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn get_all_layer_bounds_impl(&self) -> Vec<LayerBoundsEntry> {
        let guard = self.core.lock();
        let Some(ds) = guard.session.active() else {
            return Vec::new();
        };
        let doc = ds.doc();
        let mut out = Vec::with_capacity(doc.layers.len());
        for layer in &doc.layers {
            if !layer.visible {
                continue;
            }
            let kind = match &layer.content {
                LayerContent::Group(_) => continue,
                LayerContent::Raster(_) => "raster",
                LayerContent::Text(_) => "text",
                LayerContent::Shape(_) => "shape",
                LayerContent::Smart(_) => "smart",
                _ => continue,
            };
            if let Some(b) = exact_layer_bounds_locked(&doc, layer) {
                let aabb_cx = (b.x0 + b.x1) as f32 * 0.5;
                let aabb_cy = (b.y0 + b.y1) as f32 * 0.5;
                let aabb_w = (b.x1 - b.x0).max(1) as f32;
                let aabb_h = (b.y1 - b.y0).max(1) as f32;
                let (oriented_cx, oriented_cy, oriented_w, oriented_h, rot_deg) = match &layer.content {
                    LayerContent::Smart(sm) => {
                        let [a, bm, c, d, e, f] = sm.transform.m;
                        let det = a * d - bm * c;
                        let raw_deg = bm.atan2(a).to_degrees();
                        let clean_deg = if raw_deg.abs() < 0.01 { 0.0 } else { raw_deg as f32 };
                        if det.abs() > 1e-6 {
                            let dx = aabb_cx as f64 - e;
                            let dy = aabb_cy as f64 - f;
                            let half_src_w = (d * dx - c * dy) / det;
                            let half_src_h = (-bm * dx + a * dy) / det;
                            let src_w = (2.0 * half_src_w).abs();
                            let src_h = (2.0 * half_src_h).abs();
                            let ow = (a.hypot(bm) * src_w) as f32;
                            let oh = (c.hypot(d) * src_h) as f32;
                            if src_w >= 1.0 && src_h >= 1.0 && ow.is_finite() && oh.is_finite() && ow >= 2.0 && oh >= 2.0 {
                                (aabb_cx, aabb_cy, ow, oh, clean_deg)
                            } else {
                                (aabb_cx, aabb_cy, aabb_w, aabb_h, 0.0)
                            }
                        } else {
                            (aabb_cx, aabb_cy, aabb_w, aabb_h, 0.0)
                        }
                    }
                    LayerContent::Text(tl) => {
                        let [a, bm, ..] = tl.transform.m;
                        let raw_deg = bm.atan2(a).to_degrees();
                        let clean_deg = if raw_deg.abs() < 0.01 { 0.0 } else { raw_deg as f32 };
                        (aabb_cx, aabb_cy, aabb_w, aabb_h, clean_deg)
                    }
                    _ => (aabb_cx, aabb_cy, aabb_w, aabb_h, 0.0),
                };
                out.push(LayerBoundsEntry {
                    layer_id: layer.id.0,
                    name: layer.name.clone(),
                    layer_kind: kind.to_string(),
                    locked: layer.locks.pixels || layer.locks.position || layer.locks.all,
                    x0: b.x0,
                    y0: b.y0,
                    x1: b.x1,
                    y1: b.y1,
                    oriented_cx,
                    oriented_cy,
                    oriented_w,
                    oriented_h,
                    rot_deg,
                });
            }
        }
        out
    }

    /// Hit-tests visible layers from top to bottom at document pixel `(doc_x, doc_y)`.
    /// Skips fully transparent pixels on raster layers (with a small 6px touch tolerance for thin strokes)
    /// and returns the topmost matching layer ID, or `None` if tapping empty space.
    pub(super) fn hit_test_layer_at_impl(&self, doc_x: f32, doc_y: f32) -> Option<u64> {
        let guard = self.core.lock();
        let ds = guard.session.active()?;
        let doc = ds.doc();
        let ix = doc_x.round() as i32;
        let iy = doc_y.round() as i32;
        let offsets: [(i32, i32); 5] = [(0, 0), (-5, 0), (5, 0), (0, -5), (0, 5)];

        for layer in doc.layers.iter().rev() {
            if !layer.visible {
                continue;
            }
            match &layer.content {
                LayerContent::Group(_) => continue,
                LayerContent::Raster(surf) => {
                    let cb = surf.content_bounds();
                    if cb.is_empty() {
                        continue;
                    }
                    if ix < cb.x0 - 6 || ix > cb.x1 + 6 || iy < cb.y0 - 6 || iy > cb.y1 + 6 {
                        continue;
                    }
                    let hit = offsets.iter().any(|&(ox, oy)| {
                        let px = surf.rgba(ix + ox, iy + oy);
                        px[3] > 0.06
                    });
                    if hit {
                        return Some(layer.id.0);
                    }
                }
                LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_) => {
                    if let Some(b) = exact_layer_bounds_locked(&doc, layer) {
                        let pad = 12;
                        if ix >= b.x0 - pad && ix <= b.x1 + pad && iy >= b.y0 - pad && iy <= b.y1 + pad {
                            return Some(layer.id.0);
                        }
                    }
                }
                _ => continue,
            }
        }
        None
    }

    /// Temporarily hides a layer in the GPU composite while dragging its floating preview (zero undo steps).
    pub(super) fn set_transform_hidden_layer_impl(&self, layer_id: Option<u64>) {
        let mut guard = self.core.lock();
        guard.transform_hidden_layer = layer_id.map(LayerId);
        guard.mark_full_dirty();
    }

    /// Independently moves, scales (%), and rotates (deg) ONLY the currently active layer (`edit.transform`).
    pub(super) fn transform_active_layer_impl(
        &self,
        dx: f32,
        dy: f32,
        scale_pct: f32,
        rotate_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.proxy_preview = None;
        guard.transform_hidden_layer = None;

        let (active_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let id = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Taşınacak aktif katman seçili değil".into(),
            })?;
            let locked = ds
                .doc()
                .layers
                .iter()
                .find(|l| l.id == id)
                .is_some_and(|l| l.locks.pixels || l.locks.position || l.locks.all);
            (id, locked)
        };

        drop(guard);
        self.transform_active_layer_xy(dx, dy, scale_pct, scale_pct, rotate_deg)
    }

    /// Independently moves, stretches (scaleX%, scaleY%), and rotates (deg) the active layer in 1 clean Undo step.
    pub(super) fn transform_active_layer_xy_impl(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.proxy_preview = None;
        guard.transform_hidden_layer = None;

        let (is_locked, is_raster, smart_local_info) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let id = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Taşınacak aktif katman seçili değil".into(),
            })?;
            let doc = ds.doc();
            doc.layers
                .iter()
                .find(|l| l.id == id)
                .map(|l| {
                    let locked = l.locks.pixels || l.locks.position || l.locks.all;
                    let raster = matches!(l.content, LayerContent::Raster(_));
                    let smart_info = match &l.content {
                        LayerContent::Smart(sm) => {
                            let theta = sm.transform.m[1].atan2(sm.transform.m[0]);
                            exact_layer_bounds_locked(&doc, l).map(|b| {
                                (theta, (b.x0 + b.x1) as f64 * 0.5, (b.y0 + b.y1) as f64 * 0.5)
                            })
                        }
                        _ => None,
                    };
                    (locked, raster, smart_info)
                })
                .unwrap_or((false, false, None))
        };

        if is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — taşımak veya boyutlandırmak için önce Katmanlar panelinden kilidi açın".into(),
            });
        }

        let sx = scale_x_pct.clamp(5.0, 2000.0) as f64;
        let sy = scale_y_pct.clamp(5.0, 2000.0) as f64;
        let is_pure_translation = (sx - 100.0).abs() < 0.01
            && (sy - 100.0).abs() < 0.01
            && (rotate_deg as f64).abs() < 0.01;
        if is_pure_translation {
            let ix = (dx as f64).round();
            let iy = (dy as f64).round();
            if ix == 0.0 && iy == 0.0 {
                return self.info_from_locked(&guard);
            }
            guard
                .session
                .execute(
                    "edit.transform",
                    json!({
                        "dx": ix,
                        "dy": iy,
                        "scaleX": 100.0,
                        "scaleY": 100.0,
                        "rotate": 0.0,
                        "interpolation": "nearest"
                    }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        } else if is_raster {
            let before_past = history_past_len(&guard.session);
            let _ = guard
                .session
                .execute("layer.smartObjects.convertToSmartObject", json!({}));
            let res = guard.session.execute(
                "edit.transform",
                json!({
                    "dx": dx as f64,
                    "dy": dy as f64,
                    "scaleX": sx,
                    "scaleY": sy,
                    "rotate": rotate_deg as f64,
                    "interpolation": "bicubic"
                }),
            );
            if let Err(e) = res {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            collapse_history_since(&mut guard.session, before_past, Some("Dönüştür"));
        } else if let Some((theta, cx, cy)) =
            smart_local_info.filter(|(th, _, _)| th.abs() > 1e-4 && (sx - sy).abs() > 0.01)
        {
            let rot_rad = (rotate_deg as f64).to_radians();
            let c0 = (-theta).cos();
            let s0 = (-theta).sin();
            let c1 = (theta + rot_rad).cos();
            let s1 = (theta + rot_rad).sin();
            let fx = sx / 100.0;
            let fy = sy / 100.0;
            let a = c1 * fx * c0 - s1 * fy * s0;
            let b = s1 * fx * c0 + c1 * fy * s0;
            let c = -c1 * fx * s0 - s1 * fy * c0;
            let d = -s1 * fx * s0 + c1 * fy * c0;
            let tx = (cx + dx as f64) - (a * cx + c * cy);
            let ty = (cy + dy as f64) - (b * cx + d * cy);
            guard
                .session
                .execute(
                    "edit.transform",
                    json!({
                        "matrix": [a, b, c, d, tx, ty],
                        "interpolation": "bicubic"
                    }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        } else {
            guard
                .session
                .execute(
                    "edit.transform",
                    json!({
                        "dx": dx as f64,
                        "dy": dy as f64,
                        "scaleX": sx,
                        "scaleY": sy,
                        "rotate": rotate_deg as f64,
                        "interpolation": "bicubic"
                    }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn delete_layer_by_id_impl(&self, layer_id: u64) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.delete", json!({ "layer": layer_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn get_layers_impl(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let active_id = ds.active_layer();
        let doc = ds.doc();
        let bottom_id = doc.layers.first().map(|l| l.id);

        let mut layers = Vec::new();
        let walked = doc.walk();
        for (path, _parent, layer) in walked.into_iter().rev() {
            let depth = path.len().saturating_sub(1);
            let is_bg = (depth == 0 && bottom_id == Some(layer.id)) || layer.name.eq_ignore_ascii_case("Background");
            let has_mask = layer.mask.is_some();
            let mask_enabled = layer.mask.as_ref().is_some_and(|m| m.enabled);
            layers.push(LayerSummary {
                id: layer.id.0,
                name: layer.name.clone(),
                visible: layer.visible,
                opacity: layer.opacity,
                blend_mode: format!("{:?}", layer.blend),
                is_group: matches!(layer.content, LayerContent::Group(_)),
                is_active: active_id == Some(layer.id),
                locked: layer.locks.pixels || layer.locks.position || layer.locks.all,
                is_background: is_bg,
                has_mask,
                mask_enabled,
                clipped: layer.clipped,
                depth: depth as u32,
                is_text: matches!(layer.content, LayerContent::Text(_)),
                fx_badges: if layer.effects.enabled { Self::effect_badges(&layer.effects.items) } else { Vec::new() },
                fill_opacity: layer.fill_opacity,
                lock_transparency: layer.locks.transparency,
                lock_pixels: layer.locks.pixels,
                lock_position: layer.locks.position,
                label_color: layer.label.id().to_string(),
                mask_density: layer.mask.as_ref().map(|m| (m.density * 100.0).clamp(0.0, 100.0)).unwrap_or(100.0),
                mask_feather: layer.mask.as_ref().map(|m| m.feather.max(0.0)).unwrap_or(0.0),
                is_smart_object: matches!(layer.content, LayerContent::Smart(_)),
                smart_filters_enabled: match &layer.content {
                    LayerContent::Smart(sm) => sm.filters_enabled,
                    _ => false,
                },
            });
        }
        Ok(layers)
    }

    /// Generates a lightweight RGBA8 mini-thumbnail (<= max_dim px) for a single layer
    /// so the user can visually see what is painted on each layer in the Layers panel.
    /// Renders ONLY the layer's tight `content_bounds` (zero canvas letterboxing) for 1:1 Free Transform preview.
    pub(super) fn get_layer_bounds_preview_impl(&self, layer_id: u64, max_dim: u32) -> Result<Option<LayerThumbnail>, EngineError> {
        let guard = self.core.lock();
        let doc = guard.active_document().ok_or(EngineError::NoActiveDocument)?;
        let Some(layer) = doc.layers.iter().find(|l| l.id.0 == layer_id) else {
            return Ok(None);
        };
        if !matches!(
            &layer.content,
            LayerContent::Raster(_) | LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_)
        ) {
            return Ok(None);
        }
        let b = exact_layer_bounds_locked(&doc, layer).unwrap_or_else(|| doc.bounds());
        if b.is_empty() {
            return Ok(None);
        }
        let bw = (b.x1 - b.x0).max(1) as u32;
        let bh = (b.y1 - b.y0).max(1) as u32;
        let cap = max_dim.clamp(32, 1024);
        let scale = (cap as f32 / bw.max(bh) as f32).min(1.0);
        let tw = ((bw as f32 * scale).round() as u32).clamp(1, cap);
        let th = ((bh as f32 * scale).round() as u32).clamp(1, cap);
        let rgba = render_layer_thumbnail_from_region(&doc, layer, b, tw, th, false);
        Ok(Some(LayerThumbnail { width: tw, height: th, rgba }))
    }

    pub(super) fn move_layer_up_impl(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.arrange.bringForward", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub(super) fn move_layer_down_impl(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.arrange.sendBackward", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub(super) fn duplicate_active_layer_impl(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.duplicate", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub(super) fn merge_layer_down_impl(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        // Bake active layer styles (fx) on both the active layer and the layer directly beneath it
        // before merging down so Drop Shadow / Glow / Stroke / Gradient Overlay never vanish on merge.
        let pair_to_bake: Vec<LayerId> = guard
            .session
            .active()
            .map(|ds| {
                let doc = ds.doc();
                let mut out = Vec::new();
                if let Some(aid) = ds.active_layer() {
                    if let Some(idx) = doc.layers.iter().position(|l| l.id == aid) {
                        if (doc.layers[idx].effects.enabled && !doc.layers[idx].effects.items.is_empty()) {
                            out.push(aid);
                        }
                        if idx > 0 && (doc.layers[idx - 1].effects.enabled && !doc.layers[idx - 1].effects.items.is_empty()) {
                            out.push(doc.layers[idx - 1].id);
                        }
                    }
                }
                out
            })
            .unwrap_or_default();
        let orig_active = guard.session.active().and_then(|ds| ds.active_layer());
        for lid in pair_to_bake {
            guard.session.set_active_layer(Some(lid));
            guard.session.execute("layer.rasterize.layerStyle", json!({})).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        if let Some(aid) = orig_active {
            guard.session.set_active_layer(Some(aid));
        }
        guard
            .session
            .execute("layer.mergeDown", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    /// Applies a non-destructive PhotoCraft Layer Style (`dropShadow`, `stroke`, `outerGlow`, `colorOverlay`).
    pub(super) fn apply_layer_effect_impl(
        &self,
        kind: String,
        color_hex: String,
        size: f32,
        opacity: f32,
        distance: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let is_bg = guard.session.active().is_some_and(|ds| {
            let bottom = ds.doc().layers.first().map(|l| l.id);
            ds.active_layer().is_some() && ds.active_layer() == bottom
        });
        let stroke_pos = if is_bg { "inside" } else { "outside" };
        let op = opacity.clamp(5.0, 100.0) as f64;
        let sz = size.clamp(1.0, 150.0) as f64;
        let dist = distance.clamp(0.0, 150.0) as f64;
        let (cmd, params) = match kind.as_str() {
            "dropShadow" => (
                "layer.layerStyle.dropShadow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "distance": dist, "angle": 120.0 }),
            ),
            "stroke" => (
                "layer.layerStyle.stroke",
                json!({ "color": color_hex, "opacity": op, "size": sz, "position": stroke_pos }),
            ),
            "innerShadow" => (
                "layer.layerStyle.innerShadow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "distance": dist, "angle": 120.0, "blend": "Multiply" }),
            ),
            "outerGlow" => (
                "layer.layerStyle.outerGlow",
                json!({ "color": color_hex, "opacity": op, "size": sz }),
            ),
            "innerGlow" => (
                "layer.layerStyle.innerGlow",
                json!({ "color": color_hex, "opacity": op, "size": sz, "source": "edge", "blend": "Screen" }),
            ),
            "colorOverlay" => (
                "layer.layerStyle.colorOverlay",
                json!({ "color": color_hex, "opacity": op }),
            ),
            "gradientOverlay" => (
                "layer.layerStyle.gradientOverlay",
                json!({ "from": color_hex, "to": "#000000", "opacity": op, "angle": (distance.clamp(0.0, 360.0)) as f64, "style": "linear", "blend": "Normal" }),
            ),
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen katman efekti: {other}"),
                })
            }
        };
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn clear_layer_effects_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        let _ = guard.session.execute("layer.layerStyle.clear", json!({}));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn add_layer_mask_impl(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.as_str() {
            "revealAll" => "layer.layerMask.revealAll",
            "hideAll" => "layer.layerMask.hideAll",
            "revealSelection" => "layer.layerMask.revealSelection",
            "hideSelection" => "layer.layerMask.hideSelection",
            "fromTransparency" => "layer.layerMask.fromTransparency",
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen maske modu: {other}"),
                })
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn toggle_layer_mask_enabled_impl(&self, layer_id: u64, enabled: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("layer.layerMask.enabled", json!({ "layer": layer_id, "enabled": enabled }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn invert_active_layer_mask_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard
            .session
            .edit("Maskeyi Ters Çevir", |doc, active| {
                let id = active.ok_or_else(|| photocraft_engine::EngineError::BadParams {
                    cmd: "layer.layerMask.invert".into(),
                    msg: "Aktif katman seçili değil".into(),
                })?;
                let canvas = doc.bounds();
                let layer = doc
                    .layer_mut(id)
                    .ok_or(photocraft_engine::EngineError::NoLayer(id))?;
                let Some(mask) = layer.mask.as_mut() else {
                    return Err(photocraft_engine::EngineError::BadParams {
                        cmd: "layer.layerMask.invert".into(),
                        msg: "Aktif katmanda maske yok".into(),
                    });
                };
                let old_def = mask.surface.default_pixel().first().copied().unwrap_or(0.0).clamp(0.0, 1.0);
                let mut next = Surface::with_default(photocraft_color::PixelFormat::GRAY8, &[1.0 - old_def]);
                let raw = mask.surface.read_region(canvas);
                let ch = mask.surface.channels().max(1);
                let mut inv = Vec::with_capacity((canvas.width() as usize) * (canvas.height() as usize));
                for chunk in raw.chunks_exact(ch) {
                    inv.push(1.0 - chunk[0].clamp(0.0, 1.0));
                }
                next.write_region(canvas, &inv);
                mask.surface = next;
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn delete_active_layer_mask_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.mask_paint_mode = false;
        guard
            .session
            .execute("layer.layerMask.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn apply_active_layer_mask_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.mask_paint_mode = false;
        guard
            .session
            .execute("layer.layerMask.apply", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn toggle_clipping_mask_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let (is_clipped, can_clip) = guard.session.active().map_or((false, false), |ds| {
            let aid = ds.active_layer();
            let doc = ds.doc();
            let clipped = aid.and_then(|id| doc.layer(id)).is_some_and(|l| l.clipped);
            let is_bottom = doc.layers.first().map(|l| l.id) == aid;
            (clipped, doc.layers.len() > 1 && !is_bottom)
        });
        if !is_clipped && !can_clip {
            return Err(EngineError::CommandFailed {
                detail: "Kırpma maskesi için altında en az 1 katman olmalı".into(),
            });
        }
        let cmd = if is_clipped {
            "layer.releaseClippingMask"
        } else {
            "layer.createClippingMask"
        };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn group_active_layer_impl(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let clean = if name.trim().is_empty() { "Grup".to_string() } else { name };
        guard
            .session
            .execute("layer.groupLayers", json!({ "name": clean }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn ungroup_active_layer_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("layer.ungroupLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_blend_if_impl(
        &self,
        this_black: u8,
        this_white: u8,
        under_black: u8,
        under_white: u8,
        feather: u8,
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
        let params = build_blend_if_params(this_black, this_white, under_black, under_white, feather);
        let _ = ps.execute("layer.layerStyle.blendingOptions", params);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_blend_if_impl(
        &self,
        this_black: u8,
        this_white: u8,
        under_black: u8,
        under_white: u8,
        feather: u8,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let params = build_blend_if_params(this_black, this_white, under_black, under_white, feather);
        guard
            .session
            .execute("layer.layerStyle.blendingOptions", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn reset_blend_if_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.layerStyle.blendingOptions", json!({ "blendIf": null }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn add_layer_impl(&self, name: String) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.new.layer", json!({ "name": name }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub(super) fn delete_active_layer_impl(&self) -> Result<Vec<LayerSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("layer.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        drop(guard);
        self.get_layers()
    }

    pub(super) fn set_layer_visibility_impl(&self, layer_id: u64, visible: bool) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        {
            let ds = guard.session.active_mut().ok_or(EngineError::NoActiveDocument)?;
            let doc = Arc::make_mut(ds.doc_mut());
            let layer = doc
                .layer_mut(LayerId(layer_id))
                .ok_or_else(|| EngineError::CommandFailed { detail: "Katman bulunamadı".into() })?;
            layer.visible = visible;
        }
        sync_layer_props_to_active_previews_locked(&mut guard, LayerId(layer_id));
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn set_layer_opacity_impl(&self, layer_id: u64, opacity: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("layer.setProps", json!({ "layer": layer_id, "opacity": opacity.clamp(0.0, 1.0) }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        sync_layer_props_to_active_previews_locked(&mut guard, LayerId(layer_id));
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn set_layer_blend_mode_impl(&self, layer_id: u64, blend_mode: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("layer.setProps", json!({ "layer": layer_id, "blend": blend_mode }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        sync_layer_props_to_active_previews_locked(&mut guard, LayerId(layer_id));
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn set_layer_locked_impl(&self, layer_id: u64, locked: bool) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        {
            let ds = guard.session.active_mut().ok_or(EngineError::NoActiveDocument)?;
            let doc = Arc::make_mut(ds.doc_mut());
            let layer = doc
                .layer_mut(LayerId(layer_id))
                .ok_or_else(|| EngineError::CommandFailed { detail: "Katman bulunamadı".into() })?;
            layer.locks.pixels = locked;
            layer.locks.position = locked;
            if !locked {
                layer.locks.all = false;
            }
        }
        sync_layer_props_to_active_previews_locked(&mut guard, LayerId(layer_id));
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn update_proxy_layer_style_stack_impl(&self, effects_json: String) -> Result<(), EngineError> {
        let mut effects: Vec<Value> = serde_json::from_str(&effects_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let Some(aid) = active_id else {
            return Ok(());
        };
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let scale = proxy.scale as f64;
        for item in &mut effects {
            let is_pat_overlay = item
                .get("kind")
                .and_then(|v| v.as_str())
                .map(|k| k.eq_ignore_ascii_case("patternOverlay"))
                .unwrap_or(false);
            if let Some(p) = item.get_mut("params").and_then(|v| v.as_object_mut()) {
                if let Some(sz) = p.get("size").and_then(|v| v.as_f64()) {
                    p.insert("size".into(), json!((sz * scale).clamp(1.0, 150.0)));
                }
                if let Some(dist) = p.get("distance").and_then(|v| v.as_f64()) {
                    p.insert("distance".into(), json!((dist * scale).clamp(0.0, 150.0)));
                }
                if is_pat_overlay {
                    if let Some(sc) = p.get("scale").and_then(|v| v.as_f64()) {
                        p.insert("scale".into(), json!(sc.clamp(25.0, 1000.0)));
                    }
                }
            }
        }
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        ps.set_active_layer(Some(aid));
        if effects.is_empty() {
            let _ = ps.execute("layer.layerStyle.clear", json!({ "layer": aid.0 }));
        } else {
            let _ = ps.execute(
                "layer.layerStyle.replace",
                json!({ "layer": aid.0, "effects": effects }),
            );
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_layer_style_stack_impl(&self, effects_json: String) -> Result<DocumentInfo, EngineError> {
        let effects: Vec<Value> = serde_json::from_str(&effects_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let aid = guard
            .session
            .active()
            .and_then(|ds| ds.active_layer())
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Efekt uygulanacak aktif katman yok".into(),
            })?;
        if effects.is_empty() {
            guard
                .session
                .execute("layer.layerStyle.clear", json!({ "layer": aid.0 }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        } else {
            guard
                .session
                .execute(
                    "layer.layerStyle.replace",
                    json!({ "layer": aid.0, "effects": effects }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn apply_remove_tool_impl(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        close_loops: bool,
        sample_all_layers: bool,
        new_layer: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Kaldırma fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Nesne kaldırılacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let pts_json: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.remove",
            json!({
                "points": pts_json,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": 1.0,
                "closeLoops": close_loops,
                "sampleAllLayers": sample_all_layers,
                "newLayer": new_layer
            }),
        );
        if was_locked && !new_layer {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if !new_layer && prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn toggle_quick_mask_mode_impl(&self, on: bool) -> Result<bool, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("select.editInQuickMaskMode", json!({ "on": on }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let active = guard
            .session
            .active()
            .is_some_and(|ds| ds.doc().quick_mask.is_some());
        guard.mark_selection_dirty();
        Ok(active)
    }

    pub(super) fn is_quick_mask_active_impl(&self) -> bool {
        let guard = self.core.lock();
        guard
            .session
            .active()
            .is_some_and(|ds| ds.doc().quick_mask.is_some())
    }

    pub(super) fn set_layer_fill_opacity_impl(&self, layer_id: u64, fill_opacity: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(
            "layer.setProps",
            json!({ "layer": layer_id, "fill": fill_opacity.clamp(0.0, 1.0) as f64 }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        sync_layer_props_to_active_previews_locked(&mut guard, LayerId(layer_id));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn set_layer_lock_impl(&self, layer_id: u64, lock_key: String, locked: bool) -> Result<DocumentInfo, EngineError> {
        let key = match lock_key.as_str() {
            "transparency" | "pixels" | "position" | "all" => lock_key.as_str(),
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown lock key: {lock_key}") }),
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut locks_obj = serde_json::Map::new();
        locks_obj.insert(key.to_string(), json!(locked));
        guard.session.execute(
            "layer.setProps",
            json!({ "layer": layer_id, "locks": Value::Object(locks_obj) }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        sync_layer_props_to_active_previews_locked(&mut guard, LayerId(layer_id));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn set_layer_label_color_impl(&self, layer_id: u64, color: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(
            "layer.setLabelColor",
            json!({ "layer": layer_id, "color": color }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        self.info_from_locked(&guard)
    }

    pub(super) fn arrange_layer_extreme_impl(&self, layer_id: u64, to_front: bool) -> Result<DocumentInfo, EngineError> {
        let cmd = if to_front { "layer.arrange.bringToFront" } else { "layer.arrange.sendToBack" };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(cmd, json!({ "layer": layer_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn align_active_layer_impl(&self, edge: String, align_to: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match edge.as_str() {
            "topEdges" => "layer.align.topEdges",
            "verticalCenters" => "layer.align.verticalCenters",
            "bottomEdges" => "layer.align.bottomEdges",
            "leftEdges" => "layer.align.leftEdges",
            "horizontalCenters" => "layer.align.horizontalCenters",
            "rightEdges" => "layer.align.rightEdges",
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown align edge: {edge}") }),
        };
        let to = match align_to.as_str() {
            "auto" | "layers" | "selection" | "canvas" => align_to.as_str(),
            _ => "canvas",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(cmd, json!({ "to": to }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn merge_group_layer_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.mergeGroup", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn add_solid_color_layer_impl(&self, hex_color: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.newFillLayer.solidColor", json!({ "color": hex_color }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn toggle_isolate_active_layer_impl(&self) -> Result<bool, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let res = guard.session.execute("select.isolateLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let isolated = res.get("isolated").and_then(Value::as_bool).unwrap_or(false);
        guard.mark_full_dirty();
        Ok(isolated)
    }

    pub(super) fn smart_object_action_impl(&self, action: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match action.as_str() {
            "convert" => "layer.smartObjects.convertToSmartObject",
            "resetTransform" => "layer.smartObjects.resetTransform",
            "toLayers" => "layer.smartObjects.convertToLayers",
            "rasterize" => "layer.smartObjects.rasterize",
            "toggleFilters" => "layer.smartFilter.disableSmartFilters",
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown smart object action: {action}") }),
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn layer_matting_action_impl(&self, action: String, amount: f32, radius: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let res = match action.as_str() {
            "defringe" => guard.session.execute("layer.matting.defringe", json!({ "width": radius.clamp(1.0, 200.0).round() as u32 })),
            "removeBlackMatte" => guard.session.execute("layer.matting.removeBlackMatte", json!({})),
            "removeWhiteMatte" => guard.session.execute("layer.matting.removeWhiteMatte", json!({})),
            "colorDecontaminate" => guard.session.execute("layer.matting.colorDecontaminate", json!({
                "amount": amount.clamp(0.0, 100.0) as f64,
                "radius": radius.clamp(1.0, 100.0).round() as u32
            })),
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown matting action: {action}") }),
        };
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn layer_style_pro_action_impl(&self, action: String, value: f32, altitude: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let res = match action.as_str() {
            "scaleEffects" => guard.session.execute("layer.layerStyle.scaleEffects", json!({ "scale": value.clamp(1.0, 1000.0) as f64 })),
            "createLayer" => guard.session.execute("layer.layerStyle.createLayer", json!({})),
            "globalLight" => guard.session.execute("layer.layerStyle.globalLight", json!({
                "angle": value.clamp(-360.0, 360.0) as f64,
                "altitude": altitude.clamp(0.0, 90.0) as f64
            })),
            _ => return Err(EngineError::InvalidParams { detail: format!("unknown layer style action: {action}") }),
        };
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_mask_props_impl(&self, density_pct: f32, feather_px: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        let _ = ps.execute(
            "layer.layerMask.edit",
            json!({
                "density": density_pct.clamp(0.0, 100.0) as f64,
                "feather": (feather_px.clamp(0.0, 1000.0) * scale) as f64
            }),
        );
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_layer_mask_props_impl(&self, density_pct: f32, feather_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "layer.layerMask.edit",
            json!({
                "density": density_pct.clamp(0.0, 100.0) as f64,
                "feather": feather_px.clamp(0.0, 1000.0) as f64
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn set_mask_view_mode_impl(&self, mode: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let res = guard.session.execute("view.layerMask", json!({ "mode": mode }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let active_mode = res.get("mode").and_then(Value::as_str).unwrap_or("off").to_string();
        guard.mask_view_mode = if active_mode == "off" { None } else { Some(active_mode.clone()) };
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        Ok(active_mode)
    }

    pub(super) fn mask_all_objects_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.maskAllObjects", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn mask_from_transparency_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.layerMask.fromTransparency", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update_proxy_transform_pro_impl(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
        interpolation: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        if let Some(ds) = ps.active() {
            let rect = Self::active_layer_rect_f64(ds.doc(), ds.active_layer());
            let quad = Self::build_transform_pro_quad(
                rect,
                dx as f64 * scale as f64,
                dy as f64 * scale as f64,
                scale_x_pct as f64,
                scale_y_pct as f64,
                rotate_deg as f64,
                skew_x_deg as f64,
                skew_y_deg as f64,
                persp_x as f64,
                persp_y as f64,
                flip_h,
                flip_v,
                &reference,
            );
            let _ = ps.execute(
                "edit.transform",
                json!({ "rect": rect, "quad": quad, "interpolation": interpolation }),
            );
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_transform_pro_impl(
        &self,
        dx: f32,
        dy: f32,
        scale_x_pct: f32,
        scale_y_pct: f32,
        rotate_deg: f32,
        skew_x_deg: f32,
        skew_y_deg: f32,
        persp_x: f32,
        persp_y: f32,
        flip_h: bool,
        flip_v: bool,
        reference: String,
        interpolation: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.transform_hidden_layer = None;
        let is_identity_affine = dx.abs() < 1e-3
            && dy.abs() < 1e-3
            && (scale_x_pct - 100.0).abs() < 1e-3
            && (scale_y_pct - 100.0).abs() < 1e-3
            && skew_x_deg.abs() < 1e-3
            && skew_y_deg.abs() < 1e-3
            && persp_x.abs() < 1e-4
            && persp_y.abs() < 1e-4;
        let native_preset_cmd = if is_identity_affine && flip_h && !flip_v && rotate_deg.abs() < 1e-3 {
            Some("edit.transform.flipHorizontal")
        } else if is_identity_affine && flip_v && !flip_h && rotate_deg.abs() < 1e-3 {
            Some("edit.transform.flipVertical")
        } else if is_identity_affine && !flip_h && !flip_v && (rotate_deg - 90.0).abs() < 1e-3 {
            Some("edit.transform.rotate90Cw")
        } else if is_identity_affine && !flip_h && !flip_v && ((rotate_deg + 90.0).abs() < 1e-3 || (rotate_deg - 270.0).abs() < 1e-3) {
            Some("edit.transform.rotate90Ccw")
        } else if is_identity_affine && !flip_h && !flip_v && (rotate_deg.abs() - 180.0).abs() < 1e-3 {
            Some("edit.transform.rotate180")
        } else {
            None
        };
        if let Some(preset_cmd) = native_preset_cmd {
            guard
                .session
                .execute(preset_cmd, json!({}))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        } else {
            let rect = {
                let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                Self::active_layer_rect_f64(ds.doc(), ds.active_layer())
            };
            let quad = Self::build_transform_pro_quad(
                rect,
                dx as f64,
                dy as f64,
                scale_x_pct as f64,
                scale_y_pct as f64,
                rotate_deg as f64,
                skew_x_deg as f64,
                skew_y_deg as f64,
                persp_x as f64,
                persp_y as f64,
                flip_h,
                flip_v,
                &reference,
            );
            guard.session.execute(
                "edit.transform",
                json!({ "rect": rect, "quad": quad, "interpolation": interpolation }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update_proxy_gradient_pro_impl(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        stops_hex: Vec<String>,
        reverse: bool,
        dither: bool,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        let stops_json = Self::build_gradient_stops_json(&stops_hex);
        let _ = ps.execute(
            "gradient.fill.create",
            json!({
                "from": [(from_x * scale) as f64, (from_y * scale) as f64],
                "to": [(to_x * scale) as f64, (to_y * scale) as f64],
                "style": style,
                "stops": stops_json,
                "reverse": reverse,
                "dither": dither,
                "opacity": (if opacity <= 1.0 { (opacity * 100.0) } else { opacity }).clamp(1.0, 100.0) as f64
            }),
        );
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_gradient_pro_impl(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        stops_hex: Vec<String>,
        reverse: bool,
        dither: bool,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let stops_json = Self::build_gradient_stops_json(&stops_hex);
        guard.session.execute(
            "gradient.fill.create",
            json!({
                "from": [from_x as f64, from_y as f64],
                "to": [to_x as f64, to_y as f64],
                "style": style,
                "stops": stops_json,
                "reverse": reverse,
                "dither": dither,
                "opacity": (if opacity <= 1.0 { (opacity * 100.0) } else { opacity }).clamp(1.0, 100.0) as f64
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_adjustment_layer_pro_impl(&self, kind: String, params_json: String) -> Result<(), EngineError> {
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let all_layers = guard.effect_target_all_layers;
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, true);
        if ps.execute(&cmd, params).is_ok() {
            apply_adjustment_clipping_if_single(&mut ps, all_layers);
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn create_adjustment_layer_pro_impl(&self, kind: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        prepare_commit_target_for_adjustment(&mut guard.session, all_layers);
        guard
            .session
            .execute(&cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        apply_adjustment_clipping_if_single(&mut guard.session, all_layers);
        collapse_history_since(&mut guard.session, before_past, None);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_frame_layer_pro_impl(&self, x: i32, y: i32, width: i32, height: i32, shape: String) -> Result<(), EngineError> {
        let sh = if shape == "ellipse" { "ellipse" } else { "rectangle" };
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let all_layers = guard.effect_target_all_layers;
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05) as f64;
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let _ = ps.execute(
            "layer.new.frame",
            json!({
                "x": ((x as f64) * scale).round() as i32,
                "y": ((y as f64) * scale).round() as i32,
                "width": (((width as f64) * scale).round() as i32).max(4),
                "height": (((height as f64) * scale).round() as i32).max(4),
                "shape": sh
            }),
        );
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn create_frame_layer_pro_impl(&self, x: i32, y: i32, width: i32, height: i32, shape: String, name: String) -> Result<DocumentInfo, EngineError> {
        let sh = if shape == "ellipse" { "ellipse" } else { "rectangle" };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut p = json!({
            "x": x,
            "y": y,
            "width": width.max(4),
            "height": height.max(4),
            "shape": sh
        });
        if !name.trim().is_empty() {
            p["name"] = json!(name.trim());
        }
        guard
            .session
            .execute("layer.new.frame", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn convert_active_layer_to_frame_impl(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let p = if name.trim().is_empty() { json!({}) } else { json!({ "name": name.trim() }) };
        guard
            .session
            .execute("layer.frame.convert", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn distribute_layers_pro_impl(&self, mode: String, layer_ids: Vec<u64>) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.as_str() {
            "topEdges" => "layer.distribute.topEdges",
            "verticalCenters" => "layer.distribute.verticalCenters",
            "bottomEdges" => "layer.distribute.bottomEdges",
            "leftEdges" => "layer.distribute.leftEdges",
            "horizontalCenters" => "layer.distribute.horizontalCenters",
            "rightEdges" => "layer.distribute.rightEdges",
            "horizontally" => "layer.distribute.horizontally",
            "vertically" => "layer.distribute.vertically",
            _ => "layer.distribute.horizontalCenters",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let targets: Vec<LayerId> = if layer_ids.len() >= 3 {
            layer_ids.into_iter().map(LayerId).collect()
        } else {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            ds.doc()
                .layers
                .iter()
                .filter(|l| l.visible && !l.locks.all && !l.locks.position && !l.name.eq_ignore_ascii_case("Background"))
                .map(|l| l.id)
                .collect()
        };
        if targets.len() < 3 {
            return Err(EngineError::CommandFailed {
                detail: "Katman dağıtma için en az 3 kilitsiz görünür katman gerekir".into(),
            });
        }
        let before_past = history_past_len(&guard.session);
        if let Err(e) = guard
            .session
            .execute("layer.select", json!({ "layer": targets[0].0, "mode": "replace" }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        for tid in &targets[1..] {
            if let Err(e) = guard
                .session
                .execute("layer.select", json!({ "layer": tid.0, "mode": "add" }))
            {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute(cmd, json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Dağıt"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn align_layers_multi_pro_impl(
        &self,
        edge: String,
        layer_ids: Vec<u64>,
    ) -> Result<DocumentInfo, EngineError> {
        let cmd = match edge.as_str() {
            "topEdges" => "layer.align.topEdges",
            "verticalCenters" => "layer.align.verticalCenters",
            "bottomEdges" => "layer.align.bottomEdges",
            "leftEdges" => "layer.align.leftEdges",
            "horizontalCenters" => "layer.align.horizontalCenters",
            "rightEdges" => "layer.align.rightEdges",
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen hizalama yönü: {edge}"),
                })
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let to = if layer_ids.len() >= 2 { "layers" } else { "canvas" };
        if !layer_ids.is_empty() {
            if let Err(e) = guard
                .session
                .execute("layer.select", json!({ "layer": layer_ids[0], "mode": "replace" }))
            {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            for &lid in &layer_ids[1..] {
                if let Err(e) = guard
                    .session
                    .execute("layer.select", json!({ "layer": lid, "mode": "add" }))
                {
                    rollback_history_to(&mut guard.session, before_past);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
            }
        }
        if let Err(e) = guard.session.execute(cmd, json!({ "to": to })) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Hizala"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn group_layers_multi_pro_impl(
        &self,
        layer_ids: Vec<u64>,
        name: String,
    ) -> Result<DocumentInfo, EngineError> {
        if layer_ids.len() < 2 {
            return Err(EngineError::InvalidParams {
                detail: "Gruplamak için en az 2 katman seçmelisiniz".into(),
            });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        if let Err(e) = guard
            .session
            .execute("layer.select", json!({ "layer": layer_ids[0], "mode": "replace" }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        for &lid in &layer_ids[1..] {
            if let Err(e) = guard
                .session
                .execute("layer.select", json!({ "layer": lid, "mode": "add" }))
            {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        let group_name = if name.trim().is_empty() { "Grup" } else { name.trim() };
        if let Err(e) = guard
            .session
            .execute("layer.new.groupFromLayers", json!({ "name": group_name }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Grupla"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn get_layer_effects_json_impl(&self, layer_id: u64) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let (resolved_id, cloned_effects) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let target_id = if layer_id != 0 {
                LayerId(layer_id)
            } else {
                ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                    detail: "Aktif katman seçili değil".into(),
                })?
            };
            let layer = ds
                .doc()
                .layer(target_id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Katman bulunamadı".into(),
                })?;
            (target_id.0, layer.effects.clone())
        };
        let count = cloned_effects.items.len();
        if count == 0 {
            return Err(EngineError::CommandFailed {
                detail: "Bu katmanda kopyalanacak fx stili yok. Çözüm: Önce Katman Stilleri (fx) panelinden bir efekt uygulayın.".into(),
            });
        }
        guard.copied_effects = Some(cloned_effects);
        Ok(json!({ "copied": true, "count": count, "sourceLayer": resolved_id }).to_string())
    }

    pub(super) fn apply_layer_effects_json_pro_impl(
        &self,
        layer_id: u64,
        _effects_json: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let copied = guard.copied_effects.clone().filter(|e| !e.items.is_empty()).ok_or_else(|| {
            EngineError::CommandFailed {
                detail: "Önce bir katmandan stil kopyalayın. Çözüm: Kaynak katmanda 'Stili Kopyala'ya dokunun.".into(),
            }
        })?;
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            if layer_id != 0 {
                LayerId(layer_id)
            } else {
                ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                    detail: "Stil yapıştırılacak katman seçili değil".into(),
                })?
            }
        };
        guard
            .session
            .edit("Katman Stilini Yapıştır", |doc, _| {
                if doc.effective_locks(target_id).all {
                    return Err(photocraft_engine::EngineError::Other(
                        "Katman tamamen kilitli — stil yapıştırmak için önce Katmanlar panelinden kilidi açın".into(),
                    ));
                }
                let l = doc
                    .layer_mut(target_id)
                    .ok_or_else(|| photocraft_engine::EngineError::Other("Katman bulunamadı".into()))?;
                let mut next = copied.clone();
                next.enabled = true;
                l.effects = next;
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn new_swatch_group_pro_impl(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let gname = if name.trim().is_empty() { "Özel Kartela" } else { name.trim() };
        let val = guard
            .session
            .execute("swatches.newGroup", json!({ "name": gname }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn list_gradient_presets_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("gradient.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn actions_duplicate_impl(&self, action_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.duplicate", json!({ "action": action_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn list_style_presets_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("style.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn apply_style_preset_pro_impl(
        &self,
        preset_name: String,
        group_name: String,
        additive: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Stil şablonu adı boş".into() });
        }
        let mut guard = self.core.lock();
        if let Some(ds) = guard.session.active() {
            if let Some(aid) = ds.active_layer() {
                if ds.doc().effective_locks(aid).all {
                    return Err(EngineError::CommandFailed {
                        detail: "Sebep: Aktif katman kilitli. Çözüm: Katmanlar panelinden kilidi kaldırın.".into(),
                    });
                }
            }
        }
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("add".into(), json!(additive));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        guard
            .session
            .execute("style.presets.apply", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn reset_style_presets_pro_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("style.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn list_style_contours_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.layerStyle.contours.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn new_style_contour_pro_impl(&self, name: String, preset_curve: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let curve = match preset_curve.trim() {
            "cone" => json!({"name": "Cone", "points": [[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]], "corners": [false, true, false]}),
            "ring" => json!({"name": "Ring", "points": [[0.0, 0.0], [0.25, 0.85], [0.5, 0.15], [0.75, 0.9], [1.0, 0.0]], "corners": [false, false, false, false, false]}),
            "gaussian" => json!({"name": "Gaussian", "points": [[0.0, 0.0], [0.3, 0.25], [0.7, 0.85], [1.0, 1.0]], "corners": [false, false, false, false]}),
            _ => json!({"name": "Linear", "points": [[0.0, 0.0], [1.0, 1.0]], "corners": [false, false]}),
        };
        let mut params = serde_json::Map::new();
        params.insert("contour".into(), curve);
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        let val = guard
            .session
            .execute("layer.layerStyle.contours.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn delete_style_contour_pro_impl(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.layerStyle.contours.delete", json!({ "name": name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn apply_gradient_fill_layer_pro_impl(
        &self,
        stops_hex: Vec<String>,
        style: String,
        angle_deg: f32,
        scale_pct: f32,
        reverse: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if stops_hex.len() < 2 {
            return Err(EngineError::InvalidParams { detail: "Degrade katmanı için en az 2 renk durağı gerekli".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let n = (stops_hex.len() - 1).max(1) as f64;
        let stops: Vec<Value> = stops_hex
            .iter()
            .enumerate()
            .map(|(i, hx)| json!([(i as f64) / n, hx.trim()]))
            .collect();
        guard
            .session
            .execute(
                "gradient.presets.apply",
                json!({
                    "stops": stops,
                    "style": if style.trim().is_empty() { "linear" } else { style.trim() },
                    "angle": angle_deg.clamp(-180.0, 180.0) as f64,
                    "scale": scale_pct.clamp(10.0, 1000.0) as f64,
                    "reverse": reverse
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn reset_gradient_presets_pro_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("gradient.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn rename_pattern_pro_impl(&self, pattern_id: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("pattern.rename", json!({ "pattern": pattern_id.trim(), "name": new_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn rename_swatch_group_pro_impl(&self, group_name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("swatches.renameGroup", json!({ "group": group_name.trim(), "name": new_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn get_active_smart_filters_impl(&self) -> Result<Vec<SmartFilterItem>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let Some(aid) = ds.active_layer() else {
            return Ok(Vec::new());
        };
        let Some(layer) = ds.doc().layer(aid) else {
            return Ok(Vec::new());
        };
        match &layer.content {
            LayerContent::Smart(sm) => Ok(sm
                .smart_filters
                .iter()
                .enumerate()
                .map(|(i, sf)| SmartFilterItem {
                    index: i as u32,
                    command: sf.command.clone(),
                    opacity: sf.opacity,
                    visible: sf.visible,
                })
                .collect()),
            _ => Ok(Vec::new()),
        }
    }

    pub(super) fn replace_smart_object_contents_bytes_impl(&self, bytes: Vec<u8>, ext: String) -> Result<DocumentInfo, EngineError> {
        let clean_ext = match ext.to_lowercase().as_str() {
            "jpg" | "jpeg" => "jpg",
            "webp" => "webp",
            "psd" => "psd",
            _ => "png",
        };
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp_path = std::env::temp_dir().join(format!("sbc_so_replace_{ts}.{clean_ext}"));
        std::fs::write(&tmp_path, &bytes)
            .map_err(|e| EngineError::CommandFailed { detail: format!("Geçici dosya yazılamadı: {e}") })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let res = guard
            .session
            .execute(
                "layer.smartObjects.replaceContents",
                json!({ "path": tmp_path.to_string_lossy().to_string() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() });
        let _ = std::fs::remove_file(&tmp_path);
        res?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn set_smart_filter_visible_impl(&self, index: u32, visible: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartFilter.setVisible", json!({ "index": index, "visible": visible }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn delete_smart_filter_impl(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartFilter.delete", json!({ "index": index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn move_smart_filter_impl(&self, from_index: u32, to_index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartFilter.move", json!({ "index": from_index, "to": to_index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn clear_smart_filters_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartFilter.clearSmartFilters", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn toggle_layer_mask_linked_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.layerMask.linked", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn move_layer_mask_to_pro_impl(
        &self,
        target_layer_id: u64,
        copy_mask: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let src_id = guard
            .session
            .active()
            .and_then(|ds| ds.active_layer())
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman seçili değil".into(),
            })?
            .0;
        guard
            .session
            .execute(
                "layer.layerMask.moveTo",
                json!({
                    "layer": src_id,
                    "to": target_layer_id,
                    "copy": copy_mask
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn get_gradient_fill_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("gradient.fill.get", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub(super) fn set_gradient_fill_pro_impl(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("gradient.fill.set", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn edit_gradient_fill_stop_pro_impl(
        &self,
        action: String,
        kind: String,
        index: Option<u32>,
        location: Option<f32>,
        color_hex: Option<String>,
        opacity_pct: Option<f32>,
    ) -> Result<DocumentInfo, EngineError> {
        let clean_kind = if kind.trim().is_empty() { "color".to_string() } else { kind };
        let mut map = serde_json::Map::new();
        map.insert("action".into(), json!(action));
        map.insert("kind".into(), json!(clean_kind));
        if let Some(i) = index {
            map.insert("index".into(), json!(i));
        }
        if let Some(loc) = location {
            map.insert("location".into(), json!(loc.clamp(0.0, 1.0) as f64));
        }
        if let Some(c) = color_hex.filter(|s| !s.trim().is_empty()) {
            map.insert("color".into(), json!(c));
        }
        if let Some(op) = opacity_pct {
            map.insert("opacity".into(), json!(op.clamp(0.0, 100.0) as f64));
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("gradient.fill.stop", Value::Object(map))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Toggles Layers panel isolation (`select.isolateLayers`) for the currently selected layer(s)
    /// and returns the list of isolated layer IDs (empty when isolation is turned off).
    pub(super) fn toggle_isolate_active_layer_pro_impl(&self) -> Result<Vec<u64>, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("select.isolateLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let ids: Vec<u64> = val
            .get("layers")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default();
        Ok(ids)
    }

    pub(super) fn build_gradient_stops_json(stops_hex: &[String]) -> Value {
        let list: Vec<String> = if stops_hex.len() >= 2 {
            stops_hex.to_vec()
        } else if stops_hex.len() == 1 {
            vec![stops_hex[0].clone(), "#000000".to_string()]
        } else {
            vec!["#FF6B00".to_string(), "#6C5CE7".to_string()]
        };
        let n = (list.len() - 1).max(1) as f64;
        Value::Array(
            list.iter()
                .enumerate()
                .map(|(i, hex)| json!([(i as f64) / n, hex]))
                .collect(),
        )
    }

    pub(super) fn active_layer_rect_f64(doc: &Document, active_id: Option<LayerId>) -> [f64; 4] {
        let b = active_id
            .and_then(|id| doc.layer(id))
            .and_then(|l| match &l.content {
                LayerContent::Raster(s) => {
                    let cb = s.content_bounds();
                    if cb.is_empty() { None } else { Some(cb) }
                }
                _ => None,
            })
            .unwrap_or_else(|| doc.bounds());
        [b.x0 as f64, b.y0 as f64, b.x1 as f64, b.y1 as f64]
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_transform_pro_quad(
        rect: [f64; 4],
        dx: f64,
        dy: f64,
        scale_x_pct: f64,
        scale_y_pct: f64,
        rotate_deg: f64,
        skew_x_deg: f64,
        skew_y_deg: f64,
        persp_x: f64,
        persp_y: f64,
        flip_h: bool,
        flip_v: bool,
        reference: &str,
    ) -> [[f64; 2]; 4] {
        let [x0, y0, x1, y1] = rect;
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let (px, py) = match reference {
            "topLeft" => (x0, y0),
            "top" => (cx, y0),
            "topRight" => (x1, y0),
            "left" => (x0, cy),
            "right" => (x1, cy),
            "bottomLeft" => (x0, y1),
            "bottom" => (cx, y1),
            "bottomRight" => (x1, y1),
            _ => (cx, cy),
        };
        let sx = (scale_x_pct / 100.0).clamp(0.05, 5.0) * if flip_h { -1.0 } else { 1.0 };
        let sy = (scale_y_pct / 100.0).clamp(0.05, 5.0) * if flip_v { -1.0 } else { 1.0 };
        let tx = skew_x_deg.clamp(-60.0, 60.0).to_radians().tan();
        let ty = skew_y_deg.clamp(-60.0, 60.0).to_radians().tan();
        let (sin_r, cos_r) = rotate_deg.to_radians().sin_cos();
        let p_x = (persp_x / 100.0).clamp(-0.45, 0.45);
        let p_y = (persp_y / 100.0).clamp(-0.45, 0.45);
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let mut out = [[0.0f64; 2]; 4];
        for (i, [cx0, cy0]) in corners.iter().enumerate() {
            let mut lx = cx0 - px;
            let mut ly = cy0 - py;
            if i == 0 || i == 1 { lx *= 1.0 - p_x; } else { lx *= 1.0 + p_x; }
            if i == 0 || i == 3 { ly *= 1.0 - p_y; } else { ly *= 1.0 + p_y; }
            lx *= sx;
            ly *= sy;
            let skx = lx + ly * tx;
            let sky = ly + lx * ty;
            let rx = skx * cos_r - sky * sin_r;
            let ry = skx * sin_r + sky * cos_r;
            out[i] = [px + rx + dx, py + ry + dy];
        }
        out
    }

    pub(super) fn effect_badges(effects: &[photocraft_doc::Effect]) -> Vec<String> {
        let mut out = Vec::new();
        for fx in effects {
            let label = match fx {
                photocraft_doc::Effect::DropShadow(_) => "Gölge",
                photocraft_doc::Effect::InnerShadow(_) => "İç Gölge",
                photocraft_doc::Effect::OuterGlow(_) => "Dış Işıma",
                photocraft_doc::Effect::InnerGlow(_) => "İç Işıma",
                photocraft_doc::Effect::Stroke(_) => "Kontur",
                photocraft_doc::Effect::ColorOverlay { .. } => "Renk",
                photocraft_doc::Effect::GradientOverlay { .. } => "Degrade",
                photocraft_doc::Effect::BevelEmboss(_) => "Kabartma",
                _ => "fx",
            };
            if !out.iter().any(|s: &String| s == label) {
                out.push(label.to_string());
            }
        }
        out
    }
}
