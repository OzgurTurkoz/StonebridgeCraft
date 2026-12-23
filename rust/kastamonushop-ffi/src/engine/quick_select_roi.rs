//! v4.2.7: High-precision 1:1 local ROI Quick Selection engine + isolated 1px pinhole closer.

use std::sync::Arc;
use photocraft_algo::matting::{RefineParams, refine_surface, region_surface};
use photocraft_algo::segment::SurfaceSampler;
use photocraft_algo::segment::quick::{Tuning, quick_select_with};
use photocraft_color::PixelFormat;
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};

use super::KastamonuEngine;
use super::helpers::{
    collapse_history_since, history_past_len, resample_gray8_selection_surface, safe_clamp_f32,
};
use super::types::{EngineError, SelectionBounds, StrokeSample};

const MAX_QUICK_DIM: u32 = 1280;
const FINE_BRUSH_ROI_MAX_SIZE: f32 = 20.0;
const MAX_LOCAL_ROI_DIM: u32 = 1024;
const MAX_LOCAL_ROI_PIXELS: u64 = 512 * 512;

fn fine_quick_tuning(clamped_size: f32) -> Tuning {
    let base = Tuning::default();
    let t_fine = ((clamped_size - 1.0) / 15.0).clamp(0.0, 1.0);
    Tuning {
        grow: 0.15 + (base.grow - 0.15) * t_fine,
        sigma: 0.025 + (base.sigma - 0.025) * t_fine,
        floor: 0.010 + (base.floor - 0.010) * t_fine,
        area: base.area * (1.0 + 2.0 * (1.0 - t_fine)),
        ..base
    }
}

fn mask_touches_interior_roi_wall(
    mask: &[u8],
    rw: usize,
    rh: usize,
    rx0: i32,
    ry0: i32,
    rx1: i32,
    ry1: i32,
    doc_w: i32,
    doc_h: i32,
) -> bool {
    if rw == 0 || rh == 0 || mask.len() < rw.saturating_mul(rh) {
        return false;
    }
    if rx0 > 0 {
        for y in 0..rh {
            if mask[y * rw] >= 128 {
                return true;
            }
        }
    }
    if rx1 < doc_w {
        for y in 0..rh {
            if mask[y * rw + (rw - 1)] >= 128 {
                return true;
            }
        }
    }
    if ry0 > 0 {
        for x in 0..rw {
            if mask[x] >= 128 {
                return true;
            }
        }
    }
    if ry1 < doc_h {
        let base = (rh - 1) * rw;
        for x in 0..rw {
            if mask[base + x] >= 128 {
                return true;
            }
        }
    }
    false
}

/// Closes isolated 1px pinholes enclosed by >= 7 selected (alpha >= 128) neighbors
/// without ever expanding outer selection boundaries.
pub(crate) fn close_isolated_pinholes_gray8(width: usize, height: usize, mask: &mut [u8]) {
    if width < 3 || height < 3 || mask.len() < width.saturating_mul(height) {
        return;
    }
    let orig = mask.to_vec();
    for y in 1..(height - 1) {
        let row_up = (y - 1) * width;
        let row_mid = y * width;
        let row_dn = (y + 1) * width;
        for x in 1..(width - 1) {
            let idx = row_mid + x;
            if orig[idx] >= 128 {
                continue;
            }
            let neighbors = [
                orig[row_up + x - 1],
                orig[row_up + x],
                orig[row_up + x + 1],
                orig[row_mid + x - 1],
                orig[row_mid + x + 1],
                orig[row_dn + x - 1],
                orig[row_dn + x],
                orig[row_dn + x + 1],
            ];
            let mut count = 0u32;
            let mut sum = 0u32;
            for &n in &neighbors {
                if n >= 128 {
                    count += 1;
                    sum += n as u32;
                }
            }
            if count >= 7 {
                mask[idx] = (sum / count).min(255) as u8;
            }
        }
    }
}

pub(crate) fn run_quick_select_stroke_pro(
    engine: &KastamonuEngine,
    samples: Vec<StrokeSample>,
    size: f32,
    subtract: bool,
    enhance_edge: bool,
) -> Result<Option<SelectionBounds>, EngineError> {
    if samples.is_empty() {
        return Ok(engine.get_selection_bounds());
    }
    let _progress_guard = engine.start_progress_scope();
    engine.set_progress_permille(50);

    let mut guard = engine.core.lock();
    guard.live_stroke = None;

    let (real_doc, active_id) = {
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        (Arc::clone(ds.doc()), ds.active_layer())
    };
    let doc_w = real_doc.size.width.max(1);
    let doc_h = real_doc.size.height.max(1);
    let is_multilayer = real_doc.layers.len() > 1;
    let mode = if subtract { "subtract" } else { "add" };
    let clamped_size = safe_clamp_f32(size, 1.0, 400.0, 1.0);
    let effective_enhance = enhance_edge;

    let mut valid_pts: Vec<(f32, f32)> = Vec::with_capacity(samples.len());
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for s in &samples {
        if s.x.is_finite() && s.y.is_finite() {
            let cx = safe_clamp_f32(s.x, 0.0, doc_w as f32, 0.0);
            let cy = safe_clamp_f32(s.y, 0.0, doc_h as f32, 0.0);
            if cx < min_x { min_x = cx; }
            if cy < min_y { min_y = cy; }
            if cx > max_x { max_x = cx; }
            if cy > max_y { max_y = cy; }
            valid_pts.push((cx, cy));
        }
    }
    if valid_pts.is_empty() {
        return Err(EngineError::InvalidParams {
            detail: "select_quick_stroke_pro: tüm koordinatlar geçersiz (NaN/Inf)".to_string(),
        });
    }

    let margin = (clamped_size * 8.0).clamp(96.0, 256.0).ceil() as i32;
    let rx0 = (min_x.floor() as i32 - margin).clamp(0, doc_w as i32 - 1);
    let ry0 = (min_y.floor() as i32 - margin).clamp(0, doc_h as i32 - 1);
    let rx1 = (max_x.ceil() as i32 + margin + 1).clamp(rx0 + 1, doc_w as i32);
    let ry1 = (max_y.ceil() as i32 + margin + 1).clamp(ry0 + 1, doc_h as i32);
    let roi_w = (rx1 - rx0) as u32;
    let roi_h = (ry1 - ry0) as u32;

    if clamped_size <= FINE_BRUSH_ROI_MAX_SIZE
        && roi_w <= MAX_LOCAL_ROI_DIM
        && roi_h <= MAX_LOCAL_ROI_DIM
        && (roi_w as u64).saturating_mul(roi_h as u64) <= MAX_LOCAL_ROI_PIXELS
    {
        // PATH A: Fine brush (<= 20px) -> 1:1 full-resolution local ROI with direct fine_quick_tuning + anti-block guard
        engine.set_progress_permille(180);
        let roi = Rect::new(rx0, ry0, rx1, ry1);
        let comp = if is_multilayer {
            photocraft_compose::render(real_doc.as_ref(), roi)
        } else if let Some(layer) = active_id.and_then(|id| real_doc.layer(id)) {
            photocraft_compose::render_layer_in(real_doc.as_ref(), layer, roi)
        } else {
            photocraft_compose::render(real_doc.as_ref(), roi)
        };
        let mut rgba_u8 = Vec::with_capacity(comp.px.len().saturating_mul(4));
        for p in &comp.px {
            rgba_u8.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
            rgba_u8.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
            rgba_u8.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
            rgba_u8.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        let local_rect = Rect::new(0, 0, roi_w as i32, roi_h as i32);
        let surf = Surface::from_interleaved(PixelFormat::RGBA8, local_rect, &rgba_u8);
        let sampler = SurfaceSampler(&surf);
        let local_pts: Vec<(f32, f32)> = valid_pts
            .iter()
            .map(|&(cx, cy)| (cx - rx0 as f32, cy - ry0 as f32))
            .collect();

        engine.set_progress_permille(350);
        let mut tuning = fine_quick_tuning(clamped_size);
        let mut mask_surf_opt = quick_select_with(&sampler, local_rect, &local_pts, clamped_size, &tuning)
            .map(|reg| region_surface(&reg));

        let n = (roi_w as usize).saturating_mul(roi_h as usize);
        let mut roi_mask_u8 = vec![0u8; n];
        if let Some(ref mask_surf) = mask_surf_opt {
            let fbuf = mask_surf.read_region(local_rect);
            for (dst, &v) in roi_mask_u8.iter_mut().zip(fbuf.iter()) {
                *dst = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            if mask_touches_interior_roi_wall(
                &roi_mask_u8,
                roi_w as usize,
                roi_h as usize,
                rx0,
                ry0,
                rx1,
                ry1,
                doc_w as i32,
                doc_h as i32,
            ) {
                tuning.area *= 2.5;
                if let Some(retry_reg) = quick_select_with(&sampler, local_rect, &local_pts, clamped_size, &tuning) {
                    mask_surf_opt = Some(region_surface(&retry_reg));
                }
            }
        }

        if effective_enhance {
            if let Some(ref mask_surf) = mask_surf_opt {
                if let Ok(Some(refined)) = refine_surface(
                    &sampler,
                    mask_surf,
                    local_rect,
                    &RefineParams::default(),
                    None,
                ) {
                    mask_surf_opt = Some(refined);
                }
            }
        }

        engine.set_progress_permille(750);
        roi_mask_u8.fill(0);
        if let Some(ref mask_surf) = mask_surf_opt {
            let fbuf = mask_surf.read_region(local_rect);
            for (dst, &v) in roi_mask_u8.iter_mut().zip(fbuf.iter()) {
                *dst = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        if !subtract {
            close_isolated_pinholes_gray8(roi_w as usize, roi_h as usize, &mut roi_mask_u8);
        }

        engine.set_progress_permille(900);
        let before_past = history_past_len(&guard.session);
        let roi_mask_ref = &roi_mask_u8;
        guard
            .session
            .edit("Hızlı Seçim", |doc, _| {
                let mut sel = doc
                    .selection
                    .take()
                    .unwrap_or_else(|| Surface::new(PixelFormat::GRAY8));
                let old_buf = sel.read_region(roi);
                let mut merged = vec![0.0f32; n];
                for i in 0..n {
                    let old_u8 = old_buf
                        .get(i)
                        .map(|&v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                        .unwrap_or(0);
                    let rv = roi_mask_ref[i];
                    let out_u8 = if subtract {
                        old_u8.saturating_sub(rv)
                    } else {
                        old_u8.max(rv)
                    };
                    merged[i] = out_u8 as f32 / 255.0;
                }
                sel.write_region(roi, &merged);
                doc.selection = if sel.content_bounds().is_empty() { None } else { Some(sel) };
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Hızlı Seçim"));
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        engine.set_progress_permille(980);
    } else if doc_w.max(doc_h) <= MAX_QUICK_DIM {
        // PATH B: Small document (<= 1280px) with larger brush — already 1:1 full resolution
        engine.set_progress_permille(200);
        let pts: Vec<Value> = valid_pts.iter().map(|&(cx, cy)| json!([cx as f64, cy as f64])).collect();
        let before_past = history_past_len(&guard.session);
        guard
            .session
            .execute(
                "select.quick",
                json!({
                    "points": pts,
                    "size": clamped_size as f64,
                    "mode": mode,
                    "sampleAllLayers": is_multilayer,
                    "enhanceEdge": effective_enhance
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if !subtract && clamped_size <= FINE_BRUSH_ROI_MAX_SIZE {
            let roi = Rect::new(rx0, ry0, rx1, ry1);
            guard
                .session
                .edit("Hızlı Seçim", |doc, _| {
                    if let Some(ref mut sel) = doc.selection {
                        let fbuf = sel.read_region(roi);
                        let n = (roi_w as usize).saturating_mul(roi_h as usize);
                        if fbuf.len() >= n {
                            let mut u8_buf = vec![0u8; n];
                            for i in 0..n {
                                u8_buf[i] = (fbuf[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                            }
                            close_isolated_pinholes_gray8(roi_w as usize, roi_h as usize, &mut u8_buf);
                            let out_f32: Vec<f32> = u8_buf.iter().map(|&v| v as f32 / 255.0).collect();
                            sel.write_region(roi, &out_f32);
                        }
                    }
                    Ok(())
                })
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            collapse_history_since(&mut guard.session, before_past, Some("Hızlı Seçim"));
        }
        engine.set_progress_permille(950);
        guard.dismiss_compare();
        guard.mark_selection_dirty();
    } else {
        // PATH C: High-res document + large brush (> 20px) or wide stroke -> 1280px working copy
        let mut qs = Session::new();
        let needs_sel_resample: bool;
        let reused_cache = guard
            .cached_proxy_base
            .as_ref()
            .filter(|c| {
                c.render_generation == guard.render_generation
                    && c.active_layer == active_id
                    && c.real_size == (doc_w, doc_h)
                    && c.base_doc.size.width.max(c.base_doc.size.height) >= 768
            })
            .map(|c| {
                let sel_stale = c.selection_generation != guard.selection_generation;
                (Arc::clone(&c.base_doc), sel_stale)
            });

        if let Some((cached_doc, sel_stale)) = reused_cache {
            qs.add_document((*cached_doc).clone(), None);
            qs.set_active(0);
            if active_id.is_some() {
                qs.set_active_layer(active_id);
            }
            needs_sel_resample = sel_stale;
        } else {
            let scale = MAX_QUICK_DIM as f32 / doc_w.max(doc_h) as f32;
            let qw = ((doc_w as f32 * scale).round() as u32).clamp(1, MAX_QUICK_DIM);
            let qh = ((doc_h as f32 * scale).round() as u32).clamp(1, MAX_QUICK_DIM);
            qs.add_document((*real_doc).clone(), None);
            qs.set_active(0);
            if active_id.is_some() {
                qs.set_active_layer(active_id);
            }
            qs.execute(
                "image.imageSize",
                json!({ "width": qw, "height": qh, "resample": "bilinear" }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            needs_sel_resample = real_doc.selection.is_some();
        }

        let (qw, qh) = qs
            .active()
            .map(|ds| (ds.doc().size.width.max(1), ds.doc().size.height.max(1)))
            .ok_or(EngineError::NoActiveDocument)?;
        let sx = qw as f32 / doc_w as f32;
        let sy = qh as f32 / doc_h as f32;

        if needs_sel_resample {
            let resampled = real_doc
                .selection
                .as_ref()
                .and_then(|s| resample_gray8_selection_surface(s, (doc_w, doc_h), (qw, qh)));
            if let Some(ds) = qs.active_mut() {
                Arc::make_mut(ds.doc_mut()).selection = resampled;
            }
        }

        engine.set_progress_permille(200);
        let q_pts: Vec<Value> = valid_pts
            .iter()
            .map(|&(cx, cy)| json!([(cx * sx) as f64, (cy * sy) as f64]))
            .collect();
        let q_size = (clamped_size * sx.min(sy)).clamp(1.0, 400.0);
        qs.execute(
            "select.quick",
            json!({
                "points": q_pts,
                "size": q_size as f64,
                "mode": mode,
                "sampleAllLayers": is_multilayer,
                "enhanceEdge": effective_enhance
            }),
        )
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

        engine.set_progress_permille(750);
        let upscaled_sel = qs
            .active()
            .and_then(|ds| ds.doc().selection.as_ref())
            .and_then(|q_sel| resample_gray8_selection_surface(q_sel, (qw, qh), (doc_w, doc_h)));

        engine.set_progress_permille(950);
        let before_past = history_past_len(&guard.session);
        let mut sel_holder = upscaled_sel;
        guard
            .session
            .edit("Hızlı Seçim", |doc, _| {
                doc.selection = sel_holder.take();
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Hızlı Seçim"));
        guard.dismiss_compare();
        guard.mark_selection_dirty();
    }

    let b = guard
        .active_document()
        .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
        .filter(|r| !r.is_empty())
        .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
    Ok(b)
}
