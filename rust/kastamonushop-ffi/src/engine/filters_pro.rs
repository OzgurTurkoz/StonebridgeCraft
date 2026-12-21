use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Layer, LayerContent};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::KastamonuEngine;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use super::types::{CachedWideAngleState, DocumentInfo, EngineError, GalleryFilterMeta, GalleryParamMeta, GalleryThumbEntry};
use rayon::prelude::*;
use super::helpers::{apply_render_transform_if_needed, buffer_to_rgba8_surface, collapse_history_since, extract_render_transform_params, flatten_to_surface, history_past_len, safe_clamp_f32, smoothstep01};

fn gaussian_blur_rgba_f32(work: &[[f32; 4]], w: usize, h: usize, radius: f32) -> Vec<[f32; 4]> {
    let n = w * h;
    if n == 0 || radius <= 0.01 {
        return work.to_vec();
    }
    let bounds = Rect::new(0, 0, w as i32, h as i32);
    let mut flat = Vec::with_capacity(n * 4);
    for p in work.iter().take(n) {
        flat.extend_from_slice(p);
    }
    let mut surf = Surface::new(PixelFormat::RGBA8);
    surf.write_region(bounds, &flat);
    let blurred = photocraft_algo::apply(
        &surf,
        &photocraft_algo::FilterParams::GaussianBlur { radius: radius.clamp(0.5, 64.0) },
        bounds,
        bounds,
        None,
    );
    let raw = blurred.read_region(bounds);
    let mut out = vec![[0.0f32; 4]; n];
    for (i, dst) in out.iter_mut().enumerate() {
        let base = i * 4;
        if base + 3 < raw.len() {
            *dst = [raw[base], raw[base + 1], raw[base + 2], raw[base + 3]];
        }
    }
    out
}
use super::proxy::{ensure_proxy_preview_heavy_locked, ensure_proxy_preview_locked, execute_filter_cmd_with_target, extract_proxy_target_rgba, prepare_proxy_session_for_target, write_proxy_target_surface};

pub(super) fn apply_local_light_mask_on_session(
    session: &mut Session,
    mode: &str,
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
    label: &str,
) -> Result<(), EngineError> {
    let (doc_w, doc_h, fmt, active_idx, flat_rgba) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id));
        let idx = aid
            .and_then(|id| doc.layers.iter().position(|l| l.id == id))
            .unwrap_or_else(|| doc.layers.len().saturating_sub(1));
        let flat = photocraft_compose::flatten(doc);
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        (w, h, fmt, idx, flat.px.clone())
    };

    let n = doc_w * doc_h;
    let mut work = flat_rgba;
    work.resize(n, [0.0f32; 4]);

    // Optional clarity (local midtone contrast via native PhotoCraft GaussianBlur)
    let clarity_amt = clarity.clamp(-1.0, 1.0);
    let blurred = if clarity_amt.abs() > 0.01 {
        let rad = ((doc_w.min(doc_h) as f32 * 0.015).round()).clamp(2.0, 16.0);
        Some(gaussian_blur_rgba_f32(&work, doc_w, doc_h, rad))
    } else {
        None
    };

    let exp_mul = 2.0f32.powf(exposure.clamp(-3.0, 3.0));
    let cont_mul = (1.0 + contrast.clamp(-1.0, 1.0) * 0.85).max(0.1);
    let warm_amt = warmth.clamp(-1.0, 1.0);
    let sat_mul = (1.0 + saturation.clamp(-1.0, 1.0)).max(0.0);

    let mut adj_u8 = vec![0u8; n * 4];
    let blurred_ref = blurred.as_deref();
    adj_u8.par_chunks_mut(4).enumerate().for_each(|(i, dst)| {
        let sp = work[i];
        let mut r = sp[0] * exp_mul;
        let mut g = sp[1] * exp_mul;
        let mut b = sp[2] * exp_mul;
        let a = sp[3];

        r = (r - 0.5) * cont_mul + 0.5;
        g = (g - 0.5) * cont_mul + 0.5;
        b = (b - 0.5) * cont_mul + 0.5;

        r += warm_amt * 0.14;
        b -= warm_amt * 0.14;

        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        r = luma + (r - luma) * sat_mul;
        g = luma + (g - luma) * sat_mul;
        b = luma + (b - luma) * sat_mul;

        if let Some(bl) = blurred_ref {
            let bp = bl[i];
            r += (sp[0] - bp[0]) * clarity_amt * 0.75;
            g += (sp[1] - bp[1]) * clarity_amt * 0.75;
            b += (sp[2] - bp[2]) * clarity_amt * 0.75;
        }

        dst[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    });

    // Build soft grayscale mask (PixelFormat::GRAY8) in parallel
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

    let mut mask_u8 = vec![0u8; n];
    mask_u8.par_chunks_mut(doc_w).enumerate().for_each(|(y, row_out)| {
        let py = y as f32 + 0.5;
        for x in 0..doc_w {
            let px = x as f32 + 0.5;
            let mut m = if is_radial {
                let r = ((px - x0) * (px - x0) + (py - y0) * (py - y0)).sqrt() / dist;
                1.0 - smoothstep01((r - inner) * inv_rad_band)
            } else {
                let proj = ((px - x0) * dx + (py - y0) * dy) / dist_sq;
                1.0 - smoothstep01((proj - (0.5 - half_band)) * inv_lin_band)
            };
            if invert {
                m = 1.0 - m;
            }
            row_out[x] = (m.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    });

    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let adj_surf = Surface::from_interleaved(fmt, rect, &adj_u8);
    let mask_surf = Surface::from_interleaved(PixelFormat::GRAY8, rect, &mask_u8);
    let layer_name = if is_radial {
        "Bölgesel Işık (Radyal)"
    } else {
        "Bölgesel Işık (Doğrusal)"
    };

    session
        .edit(label, |doc, active| {
            let mut layer = Layer::new(layer_name, LayerContent::Raster(adj_surf.clone()));
            layer.mask = Some(photocraft_doc::LayerMask {
                surface: mask_surf.clone(),
                enabled: true,
                linked: true,
                density: 1.0,
                feather: 0.0,
            });
            let new_id = layer.id;
            let insert_at = (active_idx + 1).min(doc.layers.len());
            doc.layers.insert(insert_at, layer);
            *active = Some(new_id);
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    Ok(())
}


#[uniffi::export]
impl KastamonuEngine {
    pub fn update_proxy_filter_pro(&self, cmd_id: String, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let (render_ox, render_oy, render_scale) = extract_render_transform_params(&cmd_id, &mut params);
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        ensure_proxy_preview_locked(&mut guard)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05) as f64;
        let int_radius_cmd = matches!(
            cmd_id.as_str(),
            "filter.noise.median" | "filter.noise.dustAndScratches"
        );
        if let Some(obj) = params.as_object_mut() {
            if cmd_id == "filter.render.flame" {
                for (k, min_px) in [("length", 48.0), ("width", 16.0)] {
                    if let Some(v) = obj.get(k).and_then(Value::as_f64) {
                        obj.insert(k.to_string(), json!((v * scale).round().max(min_px) as i64));
                    }
                }
            }
            for k in ["radius", "distance", "horizontal", "vertical"] {
                if let Some(v) = obj.get(k).and_then(Value::as_f64) {
                    if k == "horizontal" || k == "vertical" || (k == "radius" && int_radius_cmd) {
                        let iv = if k == "radius" {
                            (v * scale).round().max(1.0) as i64
                        } else {
                            (v * scale).round() as i64
                        };
                        obj.insert(k.to_string(), json!(iv));
                    } else {
                        let min_r = if cmd_id == "filter.blur.shapeBlur" { 5.0 } else { 0.5 };
                        let scaled = (v * scale).max(min_r);
                        obj.insert(k.to_string(), json!(scaled));
                    }
                }
            }
        }
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        if execute_filter_cmd_with_target(&mut ps, all_layers, &cmd_id, params, None).is_ok() {
            apply_render_transform_if_needed(&mut ps, render_ox, render_oy, render_scale);
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_filter_pro(&self, cmd_id: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let (render_ox, render_oy, render_scale) = extract_render_transform_params(&cmd_id, &mut params);
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        execute_filter_cmd_with_target(&mut guard.session, all_layers, &cmd_id, params, None)?;
        if render_ox.abs() > 1e-4 || render_oy.abs() > 1e-4 || (render_scale - 1.0).abs() > 1e-3 {
            apply_render_transform_if_needed(&mut guard.session, render_ox, render_oy, render_scale);
            collapse_history_since(&mut guard.session, before_past, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn repeat_last_filter_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("filter.lastFilter", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_smart_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        interp: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(
                "layer.smartObjects.warp",
                json!({
                    "style": style.trim(),
                    "bend": safe_clamp_f32(bend, -100.0, 100.0, 0.0) as f64,
                    "hDistort": safe_clamp_f32(h_distort, -100.0, 100.0, 0.0) as f64,
                    "vDistort": safe_clamp_f32(v_distort, -100.0, 100.0, 0.0) as f64,
                    "vertical": vertical,
                    "interpolation": if interp.trim().is_empty() { "bicubic" } else { interp.trim() }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_local_light_mask_pro(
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
        ensure_proxy_preview_heavy_locked(&mut guard)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            if proxy.tilt_base_rgba.is_none() {
                proxy.tilt_base_rgba = Some(extract_proxy_target_rgba(proxy, active_id, all_layers));
            }
            let (doc_w, doc_h, ref work) = *proxy.tilt_base_rgba.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;
            let n = doc_w * doc_h;
            let clarity_amt = safe_clamp_f32(clarity, -1.0, 1.0, 0.0);
            let rad = ((doc_w.min(doc_h) as f32 * 0.015).round() as usize).clamp(2, 16);
            if clarity_amt.abs() > 0.01 {
                let need_blur = match &proxy.clarity_blur_cache {
                    Some((cr, _)) => *cr != rad,
                    None => true,
                };
                if need_blur {
                    let bl = gaussian_blur_rgba_f32(work, doc_w, doc_h, rad as f32);
                    proxy.clarity_blur_cache = Some((rad, bl));
                }
            }
            let blurred_opt = if clarity_amt.abs() > 0.01 {
                proxy.clarity_blur_cache.as_ref().map(|(_, v)| v.as_slice())
            } else {
                None
            };

            let exp_mul = 2.0f32.powf(safe_clamp_f32(exposure, -3.0, 3.0, 0.0));
            let cont_mul = (1.0 + safe_clamp_f32(contrast, -1.0, 1.0, 0.0) * 0.85).max(0.1);
            let warm_amt = safe_clamp_f32(warmth, -1.0, 1.0, 0.0);
            let sat_mul = (1.0 + safe_clamp_f32(saturation, -1.0, 1.0, 0.0)).max(0.0);

            let x0 = x0_norm * doc_w as f32;
            let y0 = y0_norm * doc_h as f32;
            let x1 = x1_norm * doc_w as f32;
            let y1 = y1_norm * doc_h as f32;
            let dx = x1 - x0;
            let dy = y1 - y0;
            let dist = (dx * dx + dy * dy).sqrt().max(1.0);
            let dist_sq = dist * dist;
            let fth = safe_clamp_f32(feather, 0.02, 1.0, 1.0);
            let is_radial = mode == "radial";
            let inner = safe_clamp_f32(1.0 - fth, 0.0, 0.98, 0.0);
            let inv_rad_band = 1.0 / (1.0 - inner).max(0.02);
            let half_band = (fth * 0.5).max(0.01);
            let inv_lin_band = 1.0 / (2.0 * half_band);

            let mut out_u8 = vec![0u8; n * 4];
            out_u8.par_chunks_mut(doc_w * 4).enumerate().for_each(|(y, row_out)| {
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
                    let o = x * 4;
                    if m <= 0.002 {
                        row_out[o]     = (safe_clamp_f32(sp[0], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                        row_out[o + 1] = (safe_clamp_f32(sp[1], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                        row_out[o + 2] = (safe_clamp_f32(sp[2], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                        row_out[o + 3] = (safe_clamp_f32(sp[3], 0.0, 1.0, 0.0) * 255.0).round() as u8;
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
                    row_out[o]     = (safe_clamp_f32(sp[0] * inv_m + r * m, 0.0, 1.0, 0.0) * 255.0).round() as u8;
                    row_out[o + 1] = (safe_clamp_f32(sp[1] * inv_m + g * m, 0.0, 1.0, 0.0) * 255.0).round() as u8;
                    row_out[o + 2] = (safe_clamp_f32(sp[2] * inv_m + b * m, 0.0, 1.0, 0.0) * 255.0).round() as u8;
                    row_out[o + 3] = (safe_clamp_f32(sp[3], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                }
            });
            let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
            let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
            let surf = Surface::from_interleaved(fmt, rect, &out_u8);
            write_proxy_target_surface(proxy, active_id, all_layers, surf, "Local Light Preview");
        }
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_local_light_mask_pro(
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
        guard.clear_proxy_preview();
        apply_local_light_mask_on_session(
            &mut guard.session, &mode, x0_norm, y0_norm, x1_norm, y1_norm,
            feather, invert, exposure, contrast, warmth, saturation, clarity,
            "Bölgesel Işık Maskesi",
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }


    // =========================================================================
    // Phase 7 (v3.2.0 / v3.2.1): Smart Filters Conversion, Quick Filters v2,
    // Smart Blur, Morph Min/Max, Custom 5x5 Kernel, Displace, Adaptive Wide Angle,
    // Mezzotint, HSB/HSL & Video De-Interlace
    // =========================================================================

    pub fn convert_for_smart_filters(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        guard
            .session
            .execute("filter.convertForSmartFilters", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_quick_filter_v2(&self, filter_id: String) -> Result<(), EngineError> {
        let trimmed = filter_id.trim();
        let is_original = trimmed.is_empty() || trimmed == "original";
        if !is_original && quick_filter_v2_label(trimmed).is_none() {
            return Err(EngineError::InvalidParams {
                detail: format!("Desteklenmeyen hızlı filtre: {filter_id}"),
            });
        }
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        if !is_original {
            execute_filter_cmd_with_target(&mut ps, all_layers, trimmed, json!({}), None)?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_quick_filter_v2(&self, filter_id: String) -> Result<DocumentInfo, EngineError> {
        let label = quick_filter_v2_label(filter_id.as_str()).ok_or_else(|| {
            EngineError::InvalidParams {
                detail: format!("Desteklenmeyen hızlı filtre: {filter_id}"),
            }
        })?;
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(&mut guard.session, all_layers, &filter_id, json!({}), Some(label))?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_smart_blur(
        &self,
        radius: f32,
        threshold: f32,
        quality: String,
        mode: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let scaled_r = safe_clamp_f32(safe_clamp_f32(radius, 0.1, 100.0, 1.0) * proxy.scale, 0.1, 100.0, 100.0);
        let params = build_smart_blur_params(scaled_r, threshold, &quality, &mode);
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        execute_filter_cmd_with_target(&mut ps, all_layers, "filter.blur.smartBlur", params, None)?;
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_smart_blur(
        &self,
        radius: f32,
        threshold: f32,
        quality: String,
        mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = build_smart_blur_params(radius, threshold, &quality, &mode);
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.blur.smartBlur",
            params,
            Some("Akıllı Bulanıklık"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_morph_filter(
        &self,
        kind: String,
        radius: f32,
        preserve: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let cmd = if kind == "maximum" { "filter.other.maximum" } else { "filter.other.minimum" };
        let pres = if preserve == "squareness" { "squareness" } else { "roundness" };
        let scaled_r = safe_clamp_f32(safe_clamp_f32(radius, 0.2, 500.0, 1.0) * proxy.scale, 0.2, 500.0, 100.0);
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        execute_filter_cmd_with_target(
            &mut ps,
            all_layers,
            cmd,
            json!({ "radius": f64::from(scaled_r), "preserve": pres }),
            None,
        )?;
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_morph_filter(
        &self,
        kind: String,
        radius: f32,
        preserve: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let (cmd, label) = if kind == "maximum" {
            ("filter.other.maximum", "Maksimum (Genişlet)")
        } else {
            ("filter.other.minimum", "Minimum (Aşındır)")
        };
        let pres = if preserve == "squareness" { "squareness" } else { "roundness" };
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            cmd,
            json!({ "radius": f64::from(safe_clamp_f32(radius, 0.2, 500.0, 1.0)), "preserve": pres }),
            Some(label),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_custom_kernel(
        &self,
        kernel: Vec<f32>,
        scale: f32,
        offset: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let params = build_custom_kernel_params(&kernel, scale, offset);
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        execute_filter_cmd_with_target(&mut ps, all_layers, "filter.other.custom", params, None)?;
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_custom_kernel(
        &self,
        kernel: Vec<f32>,
        scale: f32,
        offset: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = build_custom_kernel_params(&kernel, scale, offset);
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.other.custom",
            params,
            Some("Özel 5×5 Çekirdek"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_displace(
        &self,
        horizontal: f32,
        vertical: f32,
        fit: String,
        undefined_areas: String,
        map_layer_id: i64,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let h_scaled = safe_clamp_f32(safe_clamp_f32(horizontal, -999.0, 999.0, 0.0) * proxy.scale, -999.0, 999.0, 100.0);
        let v_scaled = safe_clamp_f32(safe_clamp_f32(vertical, -999.0, 999.0, 0.0) * proxy.scale, -999.0, 999.0, 100.0);
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        run_displace_with_target(
            &mut ps,
            all_layers,
            h_scaled,
            v_scaled,
            &fit,
            &undefined_areas,
            map_layer_id,
            None,
        )?;
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_displace(
        &self,
        horizontal: f32,
        vertical: f32,
        fit: String,
        undefined_areas: String,
        map_layer_id: i64,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        run_displace_with_target(
            &mut guard.session,
            all_layers,
            horizontal,
            vertical,
            &fit,
            &undefined_areas,
            map_layer_id,
            Some("Yer Değiştir (Displace)"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_adaptive_wide_angle(
        &self,
        model: String,
        focal_length: f32,
        crop_factor: f32,
        scale_pct: f32,
        constraints_xy: Vec<f32>,
        constraint_orientations: Vec<String>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let (scale, base_generation) = {
            let Some(proxy) = guard.proxy_preview.as_ref() else {
                return Ok(());
            };
            (proxy.scale, proxy.base_generation)
        };
        let cs = f64::from(scale.max(0.01));

        // [DUVAR-6A] WideAngle is #[non_exhaustive]: mutate from ::default(), never struct literal
        let mut wa = photocraft_algo::wideangle::WideAngle::default();
        wa.model = match model.as_str() {
            "fisheye" => photocraft_algo::wideangle::WideModel::Fisheye,
            "perspective" => photocraft_algo::wideangle::WideModel::Perspective,
            "fullSpherical" => photocraft_algo::wideangle::WideModel::FullSpherical,
            _ => photocraft_algo::wideangle::WideModel::Auto,
        };
        wa.focal_length = f64::from(safe_clamp_f32(focal_length, 0.0, 200.0, 0.0));
        wa.crop_factor = f64::from(safe_clamp_f32(crop_factor, 0.1, 10.0, 1.0));
        wa.scale = f64::from(safe_clamp_f32(scale_pct, 50.0, 150.0, 100.0));
        wa.constraints = constraints_xy
            .chunks_exact(4)
            .enumerate()
            .map(|(i, c)| {
                let orient = match constraint_orientations.get(i).map(String::as_str) {
                    Some("horizontal") => photocraft_algo::wideangle::Orientation::Horizontal,
                    Some("vertical") => photocraft_algo::wideangle::Orientation::Vertical,
                    _ => photocraft_algo::wideangle::Orientation::Free,
                };
                photocraft_algo::wideangle::Constraint::new(
                    [f64::from(c[0]) * cs, f64::from(c[1]) * cs],
                    [f64::from(c[2]) * cs, f64::from(c[3]) * cs],
                    orient,
                )
            })
            .collect();

        let mut hasher = DefaultHasher::new();
        base_generation.hash(&mut hasher);
        active_id.map(|id| id.0).unwrap_or(0).hash(&mut hasher);
        all_layers.hash(&mut hasher);
        model.hash(&mut hasher);
        wa.focal_length.to_bits().hash(&mut hasher);
        wa.crop_factor.to_bits().hash(&mut hasher);
        wa.scale.to_bits().hash(&mut hasher);
        for v in &constraints_xy {
            v.to_bits().hash(&mut hasher);
        }
        for o in &constraint_orientations {
            o.hash(&mut hasher);
        }
        let key_hash = hasher.finish();

        let mut ps = {
            let Some(proxy) = guard.proxy_preview.as_ref() else {
                return Ok(());
            };
            prepare_proxy_session_for_target(proxy, active_id, all_layers, false)
        };
        let target_tid = ps.active().and_then(|ds| ds.active_layer());

        let cache_hit = guard
            .cached_wide_angle
            .as_ref()
            .is_some_and(|c| c.key_hash == key_hash);

        if !cache_hit {
            let extracted: Option<(Surface, Rect)> = ps.active().and_then(|ds| {
                let doc = ds.doc();
                let bounds = doc.bounds();
                if bounds.is_empty() {
                    return None;
                }
                if all_layers {
                    Some((flatten_to_surface(doc), bounds))
                } else {
                    let tid = target_tid?;
                    let layer = doc.layer(tid)?;
                    let surf = match &layer.content {
                        LayerContent::Raster(s) => s.clone(),
                        _ => {
                            let buf = photocraft_compose::render_layer_in(doc, layer, bounds);
                            buffer_to_rgba8_surface(&buf)
                        }
                    };
                    Some((surf, bounds))
                }
            });
            if let Some((base_surf, bounds)) = extracted {
                let mesh = photocraft_algo::wideangle::solve(&wa, bounds);
                let tris = mesh.triangles();
                guard.cached_wide_angle = Some(CachedWideAngleState {
                    key_hash,
                    mesh,
                    tris,
                    base_surf,
                    bounds,
                });
            } else {
                guard.cached_wide_angle = None;
            }
        }

        if let Some(st) = guard.cached_wide_angle.as_ref() {
            let warped = photocraft_algo::warp::warp_triangles(
                &st.base_surf,
                st.bounds,
                &st.mesh.verts,
                &st.tris,
                photocraft_algo::transform::Interp::Bilinear,
            );
            if all_layers {
                ps.edit("Geniş Açı Önizleme", |doc, active| {
                    let comp = Layer::new("Geniş Açı Önizleme", LayerContent::Raster(warped.clone()));
                    let comp_id = comp.id;
                    doc.layers.clear();
                    doc.layers.push(comp);
                    *active = Some(comp_id);
                    Ok(())
                })
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            } else if let Some(tid) = target_tid {
                ps.edit("Geniş Açı Önizleme", |doc, _| {
                    if let Some(layer) = doc.layer_mut(tid) {
                        layer.content = LayerContent::Raster(warped.clone());
                    }
                    Ok(())
                })
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        }

        if let Some(proxy) = guard.proxy_preview.as_mut() {
            proxy.session = ps;
        }
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_adaptive_wide_angle(
        &self,
        model: String,
        focal_length: f32,
        crop_factor: f32,
        scale_pct: f32,
        constraints_xy: Vec<f32>,
        constraint_orientations: Vec<String>,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = build_adaptive_wide_angle_params(
            &model,
            focal_length,
            crop_factor,
            scale_pct,
            &constraints_xy,
            &constraint_orientations,
            1.0,
        );
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.adaptiveWideAngle",
            params,
            Some("Geniş Açı Düzeltme"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_mezzotint(&self, mezzotint_type: String, seed: u32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let ty = normalize_mezzotint_type(&mezzotint_type);
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        execute_filter_cmd_with_target(
            &mut ps,
            all_layers,
            "filter.pixelate.mezzotint",
            json!({ "type": ty, "seed": seed }),
            None,
        )?;
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_mezzotint(&self, mezzotint_type: String, seed: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let ty = normalize_mezzotint_type(&mezzotint_type);
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.pixelate.mezzotint",
            json!({ "type": ty, "seed": seed }),
            Some("Mezzotint"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_hsb_hsl(&self, input_mode: String, row_order: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let params = build_hsb_hsl_params(&input_mode, &row_order);
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        execute_filter_cmd_with_target(&mut ps, all_layers, "filter.other.hsbHsl", params, None)?;
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_hsb_hsl(&self, input_mode: String, row_order: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = build_hsb_hsl_params(&input_mode, &row_order);
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.other.hsbHsl",
            params,
            Some("HSB / HSL Dönüşüm"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_deinterlace(&self, eliminate: String, create_by: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let params = build_deinterlace_params(&eliminate, &create_by);
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        execute_filter_cmd_with_target(&mut ps, all_layers, "filter.video.deInterlace", params, None)?;
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_deinterlace(&self, eliminate: String, create_by: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = build_deinterlace_params(&eliminate, &create_by);
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.video.deInterlace",
            params,
            Some("Taramayı Kaldır (De-Interlace)"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }
}

fn build_smart_blur_params(radius: f32, threshold: f32, quality: &str, mode: &str) -> Value {
    let q = match quality {
        "low" => "low",
        "high" => "high",
        _ => "medium",
    };
    let m = match mode {
        "edgeOnly" => "edgeOnly",
        "overlayEdge" => "overlayEdge",
        _ => "normal",
    };
    json!({
        "radius": f64::from(radius.clamp(0.1, 100.0)),
        "threshold": f64::from(threshold.clamp(0.1, 100.0)),
        "quality": q,
        "mode": m
    })
}

#[uniffi::export]
impl KastamonuEngine {
    /// Returns the canonical 47-filter Filter Gallery catalog directly from
    /// `photocraft_algo::GalleryFilter::ALL` (single source of truth, zero hardcoded params).
    pub fn get_filter_gallery_catalog(&self) -> Vec<GalleryFilterMeta> {
        photocraft_algo::GalleryFilter::ALL
            .iter()
            .copied()
            .map(|f| {
                let doc = f.params_doc();
                let params = f
                    .params()
                    .into_iter()
                    .map(|p| match p.kind {
                        photocraft_algo::GalleryParamKind::Range { min, max, default } => GalleryParamMeta {
                            key: p.key.to_string(),
                            kind: "range".to_string(),
                            min_val: min,
                            max_val: max,
                            default_val: default,
                            choices: Vec::new(),
                            default_bool: false,
                        },
                        photocraft_algo::GalleryParamKind::Choice(opts) => GalleryParamMeta {
                            key: p.key.to_string(),
                            kind: "choice".to_string(),
                            min_val: 0.0,
                            max_val: 0.0,
                            default_val: 0.0,
                            choices: opts.into_iter().map(String::from).collect(),
                            default_bool: false,
                        },
                        photocraft_algo::GalleryParamKind::Bool(def) => GalleryParamMeta {
                            key: p.key.to_string(),
                            kind: "bool".to_string(),
                            min_val: 0.0,
                            max_val: 0.0,
                            default_val: 0.0,
                            choices: Vec::new(),
                            default_bool: def,
                        },
                    })
                    .collect();
                GalleryFilterMeta {
                    key: f.key().to_string(),
                    name: f.name().to_string(),
                    category: f.category().to_string(),
                    command_id: f.command_id().to_string(),
                    uses_foreground: doc.contains("\"foreground\""),
                    uses_background: doc.contains("\"background\""),
                    uses_glow_color: doc.contains("\"glowColor\""),
                    params,
                }
            })
            .collect()
    }

    /// Single-pass mini-document batch thumbnail renderer (OOM/ANR guarded: max 16 keys per call,
    /// source doc downsampled & flattened ONCE into a ~31 KB mini-doc before per-filter cloning).
    pub fn render_gallery_thumbnails_batch(
        &self,
        filter_keys: Vec<String>,
        max_dim: u32,
    ) -> Result<Vec<GalleryThumbEntry>, EngineError> {
        let src_doc = {
            let guard = self.core.lock();
            if let Some(ref p) = guard.proxy_preview {
                Arc::clone(&p.base_doc)
            } else {
                let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                Arc::clone(ds.doc())
            }
        };
        let cap = max_dim.clamp(48, 112);
        let rw = src_doc.size.width.max(1);
        let rh = src_doc.size.height.max(1);
        let scale = (cap as f32 / rw.max(rh) as f32).min(1.0);
        let tw = ((rw as f32 * scale).round() as u32).clamp(1, cap);
        let th = ((rh as f32 * scale).round() as u32).clamp(1, cap);

        let mut base_session = Session::new();
        base_session.add_document((*src_doc).clone(), None);
        base_session.set_active(0);
        if tw != rw || th != rh {
            base_session
                .execute(
                    "image.imageSize",
                    json!({ "width": tw, "height": th, "resample": "bilinear" }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        base_session
            .execute("layer.flattenImage", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let base_thumb_doc = base_session
            .active()
            .ok_or(EngineError::NoActiveDocument)?
            .doc()
            .clone();
        let (orig_w, orig_h, orig_rgba) = extract_flattened_rgba8(&base_thumb_doc);

        let mut out = Vec::with_capacity(filter_keys.len().min(16));
        for raw_key in filter_keys.into_iter().take(16) {
            let trimmed = raw_key.trim();
            if trimmed.is_empty() || trimmed == "original" {
                out.push(GalleryThumbEntry {
                    key: "original".to_string(),
                    width: orig_w,
                    height: orig_h,
                    rgba: orig_rgba.clone(),
                });
                continue;
            }
            let Some(f) = photocraft_algo::GalleryFilter::from_key(trimmed) else {
                continue;
            };
            let mut ts = Session::new();
            ts.add_document((*base_thumb_doc).clone(), None);
            ts.set_active(0);
            if ts.execute(f.command_id(), json!({})).is_err() {
                continue;
            }
            if ts.execute("layer.flattenImage", json!({})).is_err() {
                continue;
            }
            if let Some(ds) = ts.active() {
                let (cw, ch, rgba) = extract_flattened_rgba8(ds.doc());
                out.push(GalleryThumbEntry {
                    key: f.key().to_string(),
                    width: cw,
                    height: ch,
                    rgba,
                });
            }
        }
        Ok(out)
    }

    /// Live 512px proxy preview for any of the 47 Filter Gallery filters (or `"original"` reset).
    /// Scales spatial radius/size parameters by `proxy.scale` while preserving sign (e.g. negative `glowSize`).
    pub fn update_proxy_filter_gallery(
        &self,
        filter_key: String,
        params_json: String,
    ) -> Result<(), EngineError> {
        let trimmed = filter_key.trim();
        let is_original = trimmed.is_empty() || trimmed == "original";
        let filter_opt = if is_original {
            None
        } else {
            let f = photocraft_algo::GalleryFilter::from_key(trimmed).ok_or_else(|| {
                EngineError::InvalidParams {
                    detail: format!("Bilinmeyen Filtre Galerisi anahtarı: {filter_key}"),
                }
            })?;
            Some(f)
        };
        let mut params: Value = if params_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params_json).map_err(|e| EngineError::InvalidParams {
                detail: e.to_string(),
            })?
        };
        if !params.is_object() {
            params = json!({});
        }

        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        if let Some(f) = filter_opt {
            scale_gallery_params_for_proxy(f, &mut params, proxy.scale);
            execute_filter_cmd_with_target(&mut ps, all_layers, f.command_id(), params, None)?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    /// Commits any of the 47 Filter Gallery filters at full resolution with a single atomic Undo step.
    pub fn apply_filter_gallery(
        &self,
        filter_key: String,
        params_json: String,
    ) -> Result<DocumentInfo, EngineError> {
        let trimmed = filter_key.trim();
        let f = photocraft_algo::GalleryFilter::from_key(trimmed).ok_or_else(|| {
            EngineError::InvalidParams {
                detail: format!("Bilinmeyen Filtre Galerisi anahtarı: {filter_key}"),
            }
        })?;
        let mut params: Value = if params_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params_json).map_err(|e| EngineError::InvalidParams {
                detail: e.to_string(),
            })?
        };
        if !params.is_object() {
            params = json!({});
        }

        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            f.command_id(),
            params,
            Some(f.name()),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }
}

fn build_custom_kernel_params(kernel: &[f32], scale: f32, offset: f32) -> Value {
    let mut k = vec![0.0_f64; 25];
    for (i, &v) in kernel.iter().take(25).enumerate() {
        if v.is_finite() {
            k[i] = f64::from(v.clamp(-999.0, 999.0));
        }
    }
    if k.iter().all(|v| v.abs() < 1e-6) {
        k[12] = 1.0;
    }
    let sc = if scale.is_finite() { scale.clamp(1.0, 9999.0) } else { 1.0 };
    let off = if offset.is_finite() { offset.clamp(-9999.0, 9999.0) } else { 0.0 };
    json!({ "kernel": k, "scale": f64::from(sc), "offset": f64::from(off) })
}

#[allow(clippy::too_many_arguments)]
fn run_displace_with_target(
    session: &mut Session,
    all_layers: bool,
    horizontal: f32,
    vertical: f32,
    fit: &str,
    undefined_areas: &str,
    map_layer_id: i64,
    history_label: Option<&str>,
) -> Result<(), EngineError> {
    let orig_idx = session.active_index().ok_or(EngineError::NoActiveDocument)?;
    let fit_s = if fit == "tile" { "tile" } else { "stretch" };
    let undef_s = if undefined_areas == "wrap" { "wrap" } else { "repeat" };
    let mut map = serde_json::Map::new();
    map.insert("horizontal".into(), json!(f64::from(horizontal.clamp(-999.0, 999.0))));
    map.insert("vertical".into(), json!(f64::from(vertical.clamp(-999.0, 999.0))));
    map.insert("fit".into(), json!(fit_s));
    map.insert("undefinedAreas".into(), json!(undef_s));

    if all_layers {
        let doc_clone = {
            let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
            (**ds.doc()).clone()
        };
        let src_idx = session.add_document(doc_clone, None);
        session.set_active(orig_idx);
        map.insert("mapDocument".into(), json!(src_idx));
        if map_layer_id >= 0 {
            map.insert("mapLayer".into(), json!(map_layer_id as u64));
        }
        let res = execute_filter_cmd_with_target(
            session,
            all_layers,
            "filter.distort.displace",
            Value::Object(map),
            history_label,
        );
        let _ = session.close(src_idx);
        session.set_active(orig_idx);
        return res;
    }

    map.insert("mapDocument".into(), json!(orig_idx));
    if map_layer_id >= 0 {
        map.insert("mapLayer".into(), json!(map_layer_id as u64));
    }
    execute_filter_cmd_with_target(
        session,
        all_layers,
        "filter.distort.displace",
        Value::Object(map),
        history_label,
    )
}

fn build_adaptive_wide_angle_params(
    model: &str,
    focal_length: f32,
    crop_factor: f32,
    scale_pct: f32,
    constraints_xy: &[f32],
    constraint_orientations: &[String],
    coord_scale: f32,
) -> Value {
    let model_s = match model {
        "fisheye" => "fisheye",
        "perspective" => "perspective",
        "fullSpherical" => "fullSpherical",
        _ => "auto",
    };
    let cs = f64::from(coord_scale.max(0.01));
    let constraints: Vec<Value> = constraints_xy
        .chunks_exact(4)
        .enumerate()
        .map(|(i, c)| {
            let orient_s = match constraint_orientations.get(i).map(String::as_str) {
                Some("horizontal") => "horizontal",
                Some("vertical") => "vertical",
                _ => "free",
            };
            json!({
                "a": [f64::from(c[0]) * cs, f64::from(c[1]) * cs],
                "b": [f64::from(c[2]) * cs, f64::from(c[3]) * cs],
                "orientation": orient_s
            })
        })
        .collect();
    json!({
        "model": model_s,
        "focalLength": f64::from(focal_length.clamp(0.0, 200.0)),
        "cropFactor": f64::from(crop_factor.clamp(0.1, 10.0)),
        "scale": f64::from(scale_pct.clamp(50.0, 150.0)),
        "constraints": constraints
    })
}

fn build_hsb_hsl_params(input_mode: &str, row_order: &str) -> Value {
    let in_m = match input_mode {
        "hsb" => "hsb",
        "hsl" => "hsl",
        _ => "rgb",
    };
    let out_m = match row_order {
        "hsb" => "hsb",
        "hsl" => "hsl",
        _ => "rgb",
    };
    json!({ "inputMode": in_m, "rowOrder": out_m })
}

fn build_deinterlace_params(eliminate: &str, create_by: &str) -> Value {
    let elim = if eliminate == "oddFields" { "oddFields" } else { "evenFields" };
    let cby = if create_by == "duplication" { "duplication" } else { "interpolation" };
    json!({ "eliminate": elim, "createBy": cby })
}

fn normalize_mezzotint_type(raw: &str) -> &'static str {
    match raw {
        "fineDots" => "fineDots",
        "mediumDots" => "mediumDots",
        "grainyDots" => "grainyDots",
        "coarseDots" => "coarseDots",
        "shortLines" => "shortLines",
        "mediumLines" => "mediumLines",
        "longLines" => "longLines",
        "shortStrokes" => "shortStrokes",
        "mediumStrokes" => "mediumStrokes",
        "longStrokes" => "longStrokes",
        _ => "fineDots",
    }
}

fn quick_filter_v2_label(filter_id: &str) -> Option<&'static str> {
    match filter_id {
        "filter.blur.average" => Some("Ortalama Bulanıklık"),
        "filter.blur.blur" => Some("Bulanıklaştır"),
        "filter.blur.blurMore" => Some("Daha Fazla Bulanıklaştır"),
        "filter.sharpen.sharpen" => Some("Keskinleştir"),
        "filter.sharpen.sharpenMore" => Some("Daha Fazla Keskinleştir"),
        "filter.sharpen.sharpenEdges" => Some("Kenarları Keskinleştir"),
        "filter.pixelate.facet" => Some("Faset"),
        "filter.pixelate.fragment" => Some("Parçala"),
        "filter.noise.despeckle" => Some("Leke Gider"),
        "filter.video.ntscColors" => Some("NTSC Renkleri"),
        _ => None,
    }
}

const GALLERY_SPATIAL_KEYS: &[&str] = &[
    "pencilWidth",
    "brushSize",
    "glowSize",
    "strokeSize",
    "edgeThickness",
    "strokeLength",
    "edgeWidth",
    "sprayRadius",
    "strokeWidth",
    "rippleSize",
    "charcoalThickness",
    "size",
    "tileSize",
    "groutWidth",
    "squareSize",
    "cellSize",
    "borderThickness",
    "crackSpacing",
    "fiberLength",
];

fn scale_gallery_params_for_proxy(
    f: photocraft_algo::GalleryFilter,
    params: &mut Value,
    scale: f32,
) {
    let s = if scale.is_finite() {
        f64::from(scale.clamp(0.05, 1.0))
    } else {
        1.0
    };
    if (s - 1.0).abs() < 1e-3 {
        return;
    }
    let Some(map) = params.as_object_mut() else {
        return;
    };
    for prm in f.params() {
        if !GALLERY_SPATIAL_KEYS.contains(&prm.key) {
            continue;
        }
        let photocraft_algo::GalleryParamKind::Range { min, max, .. } = prm.kind else {
            continue;
        };
        let Some(v) = map.get(prm.key).and_then(Value::as_f64) else {
            continue;
        };
        if !v.is_finite() {
            continue;
        }
        let scaled = if v.abs() < 1e-6 {
            0.0
        } else {
            v.signum() * (v.abs() * s).max(1.0)
        };
        let clamped = scaled.clamp(f64::from(min), f64::from(max));
        map.insert(prm.key.to_string(), json!(clamped));
    }
}

fn extract_flattened_rgba8(doc: &photocraft_doc::Document) -> (u32, u32, Vec<u8>) {
    let cw = doc.size.width.max(1);
    let ch = doc.size.height.max(1);
    let mut rgba = vec![0u8; (cw as usize) * (ch as usize) * 4];
    if let Some(layer) = doc.layers.iter().rev().find(|l| l.visible) {
        if let LayerContent::Raster(surf) = &layer.content {
            for y in 0..ch {
                for x in 0..cw {
                    let p = surf.rgba(x as i32, y as i32);
                    let idx = ((y as usize) * (cw as usize) + (x as usize)) * 4;
                    let to_u8 = |c: f32| -> u8 {
                        let safe = if c.is_finite() { c.clamp(0.0, 1.0) } else { 0.0 };
                        (safe * 255.0).round() as u8
                    };
                    rgba[idx] = to_u8(p[0]);
                    rgba[idx + 1] = to_u8(p[1]);
                    rgba[idx + 2] = to_u8(p[2]);
                    rgba[idx + 3] = to_u8(p[3]);
                }
            }
        }
    }
    (cw, ch, rgba)
}
