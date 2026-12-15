//! Offline AI Background Removal engine module (u2netp.onnx matting pipeline).
//! Leaf domain module: zero cross-domain imports, zero unwrap/expect/panic!.

use photocraft_color::PixelFormat;
use photocraft_doc::{LayerContent, LayerMask};
use photocraft_raster::Surface;
use serde_json::json;

use super::helpers::{
    collapse_history_since, downscale_rgba_bilinear, history_past_len, rollback_history_to,
    safe_clamp_f32,
};
use super::types::{AiLayerRasterInput, DocumentInfo, EngineError};
use super::KastamonuEngine;

const MAX_MASK_DIM: u32 = 4096;

/// Renders a single layer into a full-document `[f32; 4]` RGBA buffer aligned to `doc.bounds()`.
fn render_layer_full_canvas_f32(
    doc: &photocraft_doc::Document,
    layer: &photocraft_doc::Layer,
) -> (usize, usize, Vec<[f32; 4]>) {
    let canvas = doc.bounds();
    let doc_w = canvas.width().max(1) as usize;
    let doc_h = canvas.height().max(1) as usize;
    let mut full = vec![[0.0f32; 4]; doc_w * doc_h];
    let buf = photocraft_compose::render_layer_in(doc, layer, canvas);
    if buf.rect.is_empty() || buf.px.is_empty() {
        return (doc_w, doc_h, full);
    }
    let rw = buf.rect.width().max(1) as usize;
    let rh = buf.rect.height().max(1) as usize;
    let ox = buf.rect.x0 - canvas.x0;
    let oy = buf.rect.y0 - canvas.y0;
    for y in 0..rh {
        let dy = oy + y as i32;
        if dy < 0 || dy >= doc_h as i32 {
            continue;
        }
        let dst_row = (dy as usize) * doc_w;
        let src_row = y * rw;
        for x in 0..rw {
            let dx = ox + x as i32;
            if dx < 0 || dx >= doc_w as i32 {
                continue;
            }
            if let Some(&px) = buf.px.get(src_row + x) {
                full[dst_row + dx as usize] = [
                    px[0].clamp(0.0, 1.0),
                    px[1].clamp(0.0, 1.0),
                    px[2].clamp(0.0, 1.0),
                    px[3].clamp(0.0, 1.0),
                ];
            }
        }
    }
    (doc_w, doc_h, full)
}

/// Bilinearly resizes a grayscale `u8` mask `(sw, sh)` to `f32` `[0..1]` `(dw, dh)`.
fn resize_mask_u8_to_f32(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<f32> {
    let mut dst = vec![0.0f32; dw * dh];
    if src.is_empty() || sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return dst;
    }
    let sx_scale = sw as f32 / dw as f32;
    let sy_scale = sh as f32 / dh as f32;
    let max_x = (sw - 1) as f32;
    let max_y = (sh - 1) as f32;
    for y in 0..dh {
        let sy = ((y as f32 + 0.5) * sy_scale - 0.5).clamp(0.0, max_y);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy - y0 as f32;
        let row0 = y0 * sw;
        let row1 = y1 * sw;
        let dst_row = y * dw;
        for x in 0..dw {
            let sx = ((x as f32 + 0.5) * sx_scale - 0.5).clamp(0.0, max_x);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx - x0 as f32;
            let v00 = src.get(row0 + x0).copied().unwrap_or(0) as f32;
            let v10 = src.get(row0 + x1).copied().unwrap_or(0) as f32;
            let v01 = src.get(row1 + x0).copied().unwrap_or(0) as f32;
            let v11 = src.get(row1 + x1).copied().unwrap_or(0) as f32;
            let top = v00 + (v10 - v00) * fx;
            let bot = v01 + (v11 - v01) * fx;
            dst[dst_row + x] = ((top + (bot - top) * fy) / 255.0).clamp(0.0, 1.0);
        }
    }
    dst
}

/// Bilinearly resizes an `f32` plane `(sw, sh)` to `(dw, dh)`.
fn resize_f32_bilinear(src: &[f32], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<f32> {
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let mut dst = vec![0.0f32; dw * dh];
    if src.is_empty() || sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return dst;
    }
    let sx_scale = sw as f32 / dw as f32;
    let sy_scale = sh as f32 / dh as f32;
    let max_x = (sw - 1) as f32;
    let max_y = (sh - 1) as f32;
    for y in 0..dh {
        let sy = ((y as f32 + 0.5) * sy_scale - 0.5).clamp(0.0, max_y);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy - y0 as f32;
        let row0 = y0 * sw;
        let row1 = y1 * sw;
        let dst_row = y * dw;
        for x in 0..dw {
            let sx = ((x as f32 + 0.5) * sx_scale - 0.5).clamp(0.0, max_x);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx - x0 as f32;
            let v00 = src.get(row0 + x0).copied().unwrap_or(0.0);
            let v10 = src.get(row0 + x1).copied().unwrap_or(0.0);
            let v01 = src.get(row1 + x0).copied().unwrap_or(0.0);
            let v11 = src.get(row1 + x1).copied().unwrap_or(0.0);
            let top = v00 + (v10 - v00) * fx;
            let bot = v01 + (v11 - v01) * fx;
            dst[dst_row + x] = top + (bot - top) * fy;
        }
    }
    dst
}

/// O(N) 2D box mean filter using `f64` integral image (zero precision drift on 4K images).
fn box_mean_prefix_sum(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if w == 0 || h == 0 || radius == 0 {
        return src.to_vec();
    }
    let stride = w + 1;
    let mut sat = vec![0.0f64; (h + 1) * stride];
    for y in 0..h {
        let mut row_acc = 0.0f64;
        let src_row = y * w;
        let cur_row = (y + 1) * stride;
        let prev_row = y * stride;
        for x in 0..w {
            let v = src.get(src_row + x).copied().unwrap_or(0.0);
            row_acc += if v.is_finite() { v as f64 } else { 0.0 };
            sat[cur_row + x + 1] = sat[prev_row + x + 1] + row_acc;
        }
    }
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius + 1).min(h);
        let r0 = y0 * stride;
        let r1 = y1 * stride;
        let out_row = y * w;
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w);
            let area = ((y1 - y0) * (x1 - x0)).max(1) as f64;
            let sum = sat[r1 + x1] - sat[r0 + x1] - sat[r1 + x0] + sat[r0 + x0];
            out[out_row + x] = (sum / area) as f32;
        }
    }
    out
}

/// Fast Guided Filter (He & Sun 2015): O(N) prefix-sum box filter with subsampling `s = 4`,
/// radius `r = 16`, regularization `eps = 0.002`.
fn fast_guided_filter(
    guide: &[f32],
    mask: &[f32],
    w: usize,
    h: usize,
    sub_s: usize,
    radius: usize,
    eps: f32,
) -> Vec<f32> {
    if w == 0 || h == 0 || guide.len() != w * h || mask.len() != w * h {
        return mask.to_vec();
    }
    let s = sub_s.max(1);
    let sw = (w / s).max(1);
    let sh = (h / s).max(1);
    let r_sub = (radius / s).max(1).min(sw.min(sh).max(1));

    let g_sub = resize_f32_bilinear(guide, w, h, sw, sh);
    let p_sub = resize_f32_bilinear(mask, w, h, sw, sh);
    let n_sub = sw * sh;

    let mut ii = vec![0.0f32; n_sub];
    let mut ip = vec![0.0f32; n_sub];
    for i in 0..n_sub {
        let gi = g_sub[i];
        ii[i] = gi * gi;
        ip[i] = gi * p_sub[i];
    }

    let mean_i = box_mean_prefix_sum(&g_sub, sw, sh, r_sub);
    let mean_p = box_mean_prefix_sum(&p_sub, sw, sh, r_sub);
    let mean_ii = box_mean_prefix_sum(&ii, sw, sh, r_sub);
    let mean_ip = box_mean_prefix_sum(&ip, sw, sh, r_sub);

    let mut a_sub = vec![0.0f32; n_sub];
    let mut b_sub = vec![0.0f32; n_sub];
    for i in 0..n_sub {
        let var_i = (mean_ii[i] - mean_i[i] * mean_i[i]).max(0.0);
        let cov_ip = mean_ip[i] - mean_i[i] * mean_p[i];
        let a = cov_ip / (var_i + eps);
        let b = mean_p[i] - a * mean_i[i];
        a_sub[i] = if a.is_finite() { a } else { 0.0 };
        b_sub[i] = if b.is_finite() { b } else { mean_p[i] };
    }

    let mean_a_sub = box_mean_prefix_sum(&a_sub, sw, sh, r_sub);
    let mean_b_sub = box_mean_prefix_sum(&b_sub, sw, sh, r_sub);
    let mean_a = resize_f32_bilinear(&mean_a_sub, sw, sh, w, h);
    let mean_b = resize_f32_bilinear(&mean_b_sub, sw, sh, w, h);

    let mut out = vec![0.0f32; w * h];
    for i in 0..(w * h) {
        let q = mean_a[i] * guide[i] + mean_b[i];
        out[i] = if q.is_finite() { q.clamp(0.0, 1.0) } else { mask[i] };
    }
    out
}

/// Separable morphological erosion (`dilate = false`) or dilation (`dilate = true`).
fn morph_shift_separable(src: &[f32], w: usize, h: usize, radius: usize, dilate: bool) -> Vec<f32> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let mut tmp = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w);
            let mut acc = src[row + x0];
            for k in (x0 + 1)..x1 {
                let v = src[row + k];
                acc = if dilate { acc.max(v) } else { acc.min(v) };
            }
            tmp[row + x] = acc;
        }
    }
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius + 1).min(h);
        let out_row = y * w;
        for x in 0..w {
            let mut acc = tmp[y0 * w + x];
            for k in (y0 + 1)..y1 {
                let v = tmp[k * w + x];
                acc = if dilate { acc.max(v) } else { acc.min(v) };
            }
            out[out_row + x] = acc;
        }
    }
    out
}

/// Checks active layer editability for AI matting: rejects locked layers and Group/Adjustment layers.
fn validate_active_ai_layer(
    doc: &photocraft_doc::Document,
    active_id: photocraft_doc::LayerId,
) -> Result<bool, EngineError> {
    let layer = doc.layer(active_id).ok_or_else(|| EngineError::CommandFailed {
        detail: "Aktif katman bulunamadı.".into(),
    })?;
    let is_default_bg = doc.background().map(|l| l.id) == Some(active_id);
    if !is_default_bg && (layer.locks.pixels || layer.locks.all) {
        return Err(EngineError::CommandFailed {
            detail: "Seçili katman kilitli; AI arka plan silme uygulanamaz.".into(),
        });
    }
    if matches!(layer.content, LayerContent::Group(_) | LayerContent::Adjustment(_)) {
        return Err(EngineError::CommandFailed {
            detail: "Grup veya ayar katmanında AI arka plan silme uygulanamaz; görsel piksel içeren bir katman seçin."
                .into(),
        });
    }
    Ok(is_default_bg)
}

#[uniffi::export]
impl KastamonuEngine {
    /// Renders the active layer onto the document canvas, scales to `max_dim` (64..=1024),
    /// and returns unpremultiplied RGBA8 pixels for on-device ONNX inference.
    pub fn render_active_layer_rgba_for_ai(
        &self,
        max_dim: u32,
    ) -> Result<AiLayerRasterInput, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let active_id = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
            detail: "Aktif katman seçili değil.".into(),
        })?;
        let _ = validate_active_ai_layer(doc, active_id)?;
        let layer = doc.layer(active_id).ok_or_else(|| EngineError::CommandFailed {
            detail: "Aktif katman bulunamadı.".into(),
        })?;

        let cap = max_dim.clamp(64, 1024) as usize;
        let (doc_w, doc_h, full_px) = render_layer_full_canvas_f32(doc, layer);
        let long_side = doc_w.max(doc_h).max(1);
        let (out_w, out_h) = if long_side > cap {
            let scale = cap as f64 / long_side as f64;
            (
                ((doc_w as f64 * scale).round() as usize).max(1),
                ((doc_h as f64 * scale).round() as usize).max(1),
            )
        } else {
            (doc_w, doc_h)
        };
        let rgba = downscale_rgba_bilinear(&full_px, doc_w, doc_h, out_w, out_h);
        Ok(AiLayerRasterInput {
            width: out_w as u32,
            height: out_h as u32,
            rgba,
        })
    }

    /// Processes a raw L8 saliency mask (with optional Fast Guided Filter, contrast, edge shift,
    /// feathering, and inversion) and applies a non-destructive live preview to the active document.
    #[allow(clippy::too_many_arguments)]
    pub fn preview_ai_matte_pro(
        &self,
        mask_l8: Vec<u8>,
        mask_w: u32,
        mask_h: u32,
        mode: String,
        refine_edges: bool,
        edge_shift_px: f32,
        contrast: f32,
        feather_px: f32,
        invert: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if mask_w == 0 || mask_h == 0 || mask_w > MAX_MASK_DIM || mask_h > MAX_MASK_DIM {
            return Err(EngineError::InvalidParams {
                detail: "Geçersiz AI maske boyutları (1..=4096 aralığında olmalı).".into(),
            });
        }
        let expected_len = (mask_w as usize).saturating_mul(mask_h as usize);
        if mask_l8.len() != expected_len {
            return Err(EngineError::InvalidParams {
                detail: format!(
                    "AI maske bayt uzunluğu uyuşmuyor: beklenen {expected_len}, gelen {}.",
                    mask_l8.len()
                ),
            });
        }
        if !edge_shift_px.is_finite() || !contrast.is_finite() || !feather_px.is_finite() {
            return Err(EngineError::InvalidParams {
                detail: "AI maske parametreleri sonlu sayı (NaN/Inf dışı) olmalıdır.".into(),
            });
        }
        let label = match mode.as_str() {
            "mask" => "AI Arka Plan Sil",
            "selection" => "AI Özne Seç",
            "cutout_layer" => "AI Özne Katmanı",
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Geçersiz AI çıktı modu: {mode}"),
                });
            }
        };

        let mut guard = self.core.lock();
        guard.dismiss_compare();

        // Roll back any previous live AI preview before reading clean document state
        let before_past = if let Some((bp, _)) = guard.ai_matte_before_past.take() {
            rollback_history_to(&mut guard.session, bp);
            bp
        } else {
            history_past_len(&guard.session)
        };

        let (doc_w, doc_h, rect, active_id, is_default_bg, guide_luma) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman seçili değil.".into(),
            })?;
            let is_bg = validate_active_ai_layer(doc, aid)?;
            let bounds = doc.bounds();
            let dw = bounds.width().max(1) as usize;
            let dh = bounds.height().max(1) as usize;
            let luma = if refine_edges {
                if let Some(layer) = doc.layer(aid) {
                    let (_, _, px) = render_layer_full_canvas_f32(doc, layer);
                    px.iter()
                        .map(|p| (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]).clamp(0.0, 1.0))
                        .collect::<Vec<f32>>()
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            (dw, dh, bounds, aid, is_bg, luma)
        };

        // 1. Bilinear upscale mask to document dimensions
        let mut mask_f = resize_mask_u8_to_f32(&mask_l8, mask_w as usize, mask_h as usize, doc_w, doc_h);

        // 2. Fast Guided Filter (s = 4, r = 16, eps = 0.002) using active layer luminance guide
        if refine_edges && guide_luma.len() == doc_w * doc_h {
            let sub_s = if doc_w.min(doc_h) >= 16 { 4 } else { 1 };
            mask_f = fast_guided_filter(&guide_luma, &mask_f, doc_w, doc_h, sub_s, 16, 0.002);
        }

        // 3. Contrast tightening around 0.5
        let c = safe_clamp_f32(contrast, 0.0, 2.0, 1.0);
        if (c - 1.0).abs() > 1e-4 {
            for v in &mut mask_f {
                *v = ((*v - 0.5) * c + 0.5).clamp(0.0, 1.0);
            }
        }

        // 4. Morphological edge shift (-5.0..=5.0 px)
        let shift = safe_clamp_f32(edge_shift_px, -5.0, 5.0, 0.0);
        let shift_r = shift.abs().round() as usize;
        if shift_r > 0 {
            mask_f = morph_shift_separable(&mask_f, doc_w, doc_h, shift_r, shift > 0.0);
        }

        // 5. Feathering (0.0..=20.0 px) via 2-pass O(N) prefix-sum box blur
        let feather = safe_clamp_f32(feather_px, 0.0, 20.0, 0.0);
        let feather_r = feather.round() as usize;
        if feather_r > 0 {
            mask_f = box_mean_prefix_sum(&mask_f, doc_w, doc_h, feather_r);
            mask_f = box_mean_prefix_sum(&mask_f, doc_w, doc_h, feather_r);
        }

        // 6. Optional invert + convert to L8
        let mut final_mask = vec![0u8; doc_w * doc_h];
        for (dst, &v) in final_mask.iter_mut().zip(mask_f.iter()) {
            let clamped = v.clamp(0.0, 1.0);
            let out_v = if invert { 1.0 - clamped } else { clamped };
            *dst = (out_v * 255.0).round() as u8;
        }

        let mask_surf = Surface::from_interleaved(PixelFormat::GRAY8, rect, &final_mask);

        // 7. Apply non-destructively according to mode (rollback cleanly on any failure)
        let apply_res: Result<(), EngineError> = match mode.as_str() {
            "mask" => {
                let mut target_id = active_id;
                if is_default_bg {
                    guard
                        .session
                        .execute("layer.new.layerFromBackground", json!({}))
                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                    if let Some(new_aid) = guard.session.active().and_then(|ds| ds.active_layer()) {
                        target_id = new_aid;
                    }
                }
                guard
                    .session
                    .edit(label, |doc, _active| {
                        if let Some(l) = doc.layer_mut(target_id) {
                            l.mask = Some(LayerMask {
                                surface: mask_surf.clone(),
                                enabled: true,
                                linked: true,
                                density: 1.0,
                                feather: 0.0,
                            });
                        }
                        Ok(())
                    })
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
            }
            "selection" => guard
                .session
                .edit(label, |doc, _active| {
                    doc.selection = Some(mask_surf.clone());
                    Ok(())
                })
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() }),
            "cutout_layer" => {
                guard
                    .session
                    .execute("layer.duplicate", json!({ "name": "AI Özne" }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                guard
                    .session
                    .edit(label, |doc, active| {
                        if let Some(new_id) = *active {
                            if let Some(l) = doc.layer_mut(new_id) {
                                l.mask = Some(LayerMask {
                                    surface: mask_surf.clone(),
                                    enabled: true,
                                    linked: true,
                                    density: 1.0,
                                    feather: 0.0,
                                });
                            }
                        }
                        Ok(())
                    })
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
            }
            _ => Err(EngineError::InvalidParams {
                detail: format!("Geçersiz AI çıktı modu: {mode}"),
            }),
        };

        if let Err(err) = apply_res {
            rollback_history_to(&mut guard.session, before_past);
            guard.mark_full_dirty();
            guard.mark_selection_dirty();
            return Err(err);
        }

        guard.ai_matte_before_past = Some((before_past, label.to_string()));
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// Collapses the live AI preview history into a single Undo step.
    pub fn commit_ai_matte_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        if let Some((bp, label)) = guard.ai_matte_before_past.take() {
            collapse_history_since(&mut guard.session, bp, Some(&label));
        }
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// Rolls back any live AI preview completely without leaving Undo residue.
    pub fn cancel_ai_matte_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        if let Some((bp, _)) = guard.ai_matte_before_past.take() {
            rollback_history_to(&mut guard.session, bp);
        }
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }
}
