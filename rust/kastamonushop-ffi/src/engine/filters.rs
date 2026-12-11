use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::{Rect, Size};
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{AutoLevelsResult, CameraRawPresetValues, DocumentInfo, EngineError, LayerThumbnail};
use super::helpers::{apply_render_transform_if_needed, box_blur_rgba_f32, clear_live_sessions_on_doc_switch, collapse_history_since, collect_visible_content_layers, ellipse_mask, extract_render_transform_params, find_primary_photo_raster_layer, has_visible_content_recursive, hide_layer_and_above_recursive, history_past_len, insert_layer_below_recursive, is_layer_effectively_editable, resolve_explicit_target_layer, rgba_to_hex_str, rollback_history_to, smoothstep01};
use super::proxy::{apply_adjustment_clipping_if_single, ensure_proxy_preview_locked, ensure_proxy_preview_sized_locked, execute_filter_cmd_with_target, extract_proxy_target_rgba, prepare_commit_target_for_adjustment, prepare_commit_targets_for_filter, prepare_proxy_session_for_target, write_proxy_target_surface};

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

    // Optional clarity (local midtone contrast via blurred unsharp difference)
    let clarity_amt = clarity.clamp(-1.0, 1.0);
    let blurred = if clarity_amt.abs() > 0.01 {
        let mut bl = work.clone();
        let rad = ((doc_w.min(doc_h) as f32 * 0.015).round() as usize).clamp(2, 16);
        box_blur_rgba_f32(&mut bl, doc_w, doc_h, rad);
        Some(bl)
    } else {
        None
    };

    let exp_mul = 2.0f32.powf(exposure.clamp(-3.0, 3.0));
    let cont_mul = (1.0 + contrast.clamp(-1.0, 1.0) * 0.85).max(0.1);
    let warm_amt = warmth.clamp(-1.0, 1.0);
    let sat_mul = (1.0 + saturation.clamp(-1.0, 1.0)).max(0.0);

    let mut adj_u8 = vec![0u8; n * 4];
    for i in 0..n {
        let mut r = work[i][0] * exp_mul;
        let mut g = work[i][1] * exp_mul;
        let mut b = work[i][2] * exp_mul;
        let a = work[i][3];

        // Contrast around 0.5
        r = (r - 0.5) * cont_mul + 0.5;
        g = (g - 0.5) * cont_mul + 0.5;
        b = (b - 0.5) * cont_mul + 0.5;

        // Warmth (temperature shift)
        r += warm_amt * 0.14;
        b -= warm_amt * 0.14;

        // Saturation
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        r = luma + (r - luma) * sat_mul;
        g = luma + (g - luma) * sat_mul;
        b = luma + (b - luma) * sat_mul;

        // Clarity
        if let Some(ref bl) = blurred {
            let dr = work[i][0] - bl[i][0];
            let dg = work[i][1] - bl[i][1];
            let db = work[i][2] - bl[i][2];
            r += dr * clarity_amt * 0.75;
            g += dg * clarity_amt * 0.75;
            b += db * clarity_amt * 0.75;
        }

        adj_u8[i * 4] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        adj_u8[i * 4 + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        adj_u8[i * 4 + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        adj_u8[i * 4 + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    // Build soft grayscale mask (PixelFormat::GRAY8)
    let x0 = x0_norm * doc_w as f32;
    let y0 = y0_norm * doc_h as f32;
    let x1 = x1_norm * doc_w as f32;
    let y1 = y1_norm * doc_h as f32;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
    let fth = feather.clamp(0.02, 1.0);
    let is_radial = mode == "radial";

    let mut mask_u8 = vec![0u8; n];
    for y in 0..doc_h {
        let py = y as f32 + 0.5;
        for x in 0..doc_w {
            let px = x as f32 + 0.5;
            let mut m = if is_radial {
                let r = ((px - x0) * (px - x0) + (py - y0) * (py - y0)).sqrt() / dist;
                let inner = (1.0 - fth).clamp(0.0, 0.98);
                1.0 - smoothstep01((r - inner) / (1.0 - inner).max(0.02))
            } else {
                // Linear gradient: 1.0 on (x0, y0) side, transitions to 0.0 toward (x1, y1)
                let proj = ((px - x0) * dx + (py - y0) * dy) / (dist * dist);
                let half_band = (fth * 0.5).max(0.01);
                1.0 - smoothstep01((proj - (0.5 - half_band)) / (2.0 * half_band))
            };
            if invert {
                m = 1.0 - m;
            }
            mask_u8[y * doc_w + x] = (m.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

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

pub(super) fn apply_frequency_separation_on_session(
    session: &mut Session,
    radius_px: f32,
    preview_mode: &str,
    commit_layers: bool,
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
    let mut orig = flat_rgba;
    orig.resize(n, [0.0f32; 4]);

    let mut low = orig.clone();
    let rad = radius_px.round().clamp(1.0, 40.0) as usize;
    box_blur_rgba_f32(&mut low, doc_w, doc_h, rad);
    box_blur_rgba_f32(&mut low, doc_w, doc_h, (rad / 2).max(1));

    let mut low_u8 = vec![0u8; n * 4];
    let mut high_u8 = vec![0u8; n * 4];
    for i in 0..n {
        for c in 0..3 {
            low_u8[i * 4 + c] = (low[i][c].clamp(0.0, 1.0) * 255.0).round() as u8;
            // Exact 8-bit Linear Light texture layer: 0.5 + (orig - low) * 0.5
            let hval = (0.5 + (orig[i][c] - low[i][c]) * 0.5).clamp(0.0, 1.0);
            high_u8[i * 4 + c] = (hval * 255.0).round() as u8;
        }
        let a_u8 = (orig[i][3].clamp(0.0, 1.0) * 255.0).round() as u8;
        low_u8[i * 4 + 3] = a_u8;
        high_u8[i * 4 + 3] = a_u8;
    }

    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let low_surf = Surface::from_interleaved(fmt, rect, &low_u8);
    let high_surf = Surface::from_interleaved(fmt, rect, &high_u8);

    if commit_layers {
        session
            .edit(label, |doc, active| {
                let low_layer = Layer::new("Düşük Frekans (Renk & Ton)", LayerContent::Raster(low_surf.clone()));
                let mut high_layer = Layer::new("Yüksek Frekans (Doku)", LayerContent::Raster(high_surf.clone()));
                high_layer.blend = photocraft_doc::BlendMode::LinearLight;
                let high_id = high_layer.id;
                let insert_at = (active_idx + 1).min(doc.layers.len());
                doc.layers.insert(insert_at, low_layer);
                doc.layers.insert((insert_at + 1).min(doc.layers.len()), high_layer);
                *active = Some(high_id);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    } else {
        session
            .edit(label, |doc, active| {
                let insert_at = (active_idx + 1).min(doc.layers.len());
                match preview_mode {
                    "low" => {
                        let l = Layer::new("FS Önizleme (Düşük)", LayerContent::Raster(low_surf.clone()));
                        let id = l.id;
                        doc.layers.insert(insert_at, l);
                        *active = Some(id);
                    }
                    "high" => {
                        let h = Layer::new("FS Önizleme (Yüksek)", LayerContent::Raster(high_surf.clone()));
                        let id = h.id;
                        doc.layers.insert(insert_at, h);
                        *active = Some(id);
                    }
                    _ => {
                        let l = Layer::new("FS Önizleme (Düşük)", LayerContent::Raster(low_surf.clone()));
                        let mut h = Layer::new("FS Önizleme (Yüksek)", LayerContent::Raster(high_surf.clone()));
                        h.blend = photocraft_doc::BlendMode::LinearLight;
                        let id = h.id;
                        doc.layers.insert(insert_at, l);
                        doc.layers.insert((insert_at + 1).min(doc.layers.len()), h);
                        *active = Some(id);
                    }
                }
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    }
    Ok(())
}

pub(super) fn compute_face_portrait_surface_parallel(
    doc: &Document,
    face_rect: &[f32],
    landmarks: &[f32],
    s_skin: f32,
    s_eye: f32,
    s_teeth: f32,
    s_light: f32,
) -> Result<(Rect, Surface), EngineError> {
    use rayon::prelude::*;

    let doc_fmt = doc.pixel_format();
    let bounds = doc.bounds();
    let fx = face_rect[0];
    let fy = face_rect[1];
    let fw = face_rect[2].max(8.0);
    let fh = face_rect[3].max(8.0);
    let pad_x = (fw * 0.16).max(8.0);
    let pad_y = (fh * 0.16).max(8.0);
    let x0 = ((fx - pad_x).floor() as i32).clamp(bounds.x0, bounds.x1.saturating_sub(1));
    let y0 = ((fy - pad_y).floor() as i32).clamp(bounds.y0, bounds.y1.saturating_sub(1));
    let x1 = ((fx + fw + pad_x).ceil() as i32).clamp(x0 + 1, bounds.x1);
    let y1 = ((fy + fh + pad_y).ceil() as i32).clamp(y0 + 1, bounds.y1);
    let roi = Rect::new(x0, y0, x1, y1);

    let orig = photocraft_compose::render(doc, roi).into_px();
    let rw = roi.width() as usize;
    let rh = roi.height() as usize;
    if rw == 0 || rh == 0 || orig.len() != rw * rh {
        return Err(EngineError::CommandFailed { detail: "Yüz bölgesi hesaplanamadı".into() });
    }

    let face_cx = fx + fw * 0.5;
    let face_cy = fy + fh * 0.5;
    let face_rx = fw * 0.54;
    let face_ry = fh * 0.58;

    let (re_x, re_y) = (landmarks[0], landmarks[1]);
    let (le_x, le_y) = (landmarks[2], landmarks[3]);
    let (mr_x, mr_y) = (landmarks[6], landmarks[7]);
    let (ml_x, ml_y) = (landmarks[8], landmarks[9]);
    let eye_dist = ((le_x - re_x).powi(2) + (le_y - re_y).powi(2)).sqrt().max(fw * 0.28);
    let eye_rx = (eye_dist * 0.26).max(4.0);
    let eye_ry = (eye_dist * 0.16).max(3.0);
    let mouth_cx = (mr_x + ml_x) * 0.5;
    let mouth_cy = (mr_y + ml_y) * 0.5;
    let mouth_w = ((ml_x - mr_x).powi(2) + (ml_y - mr_y).powi(2)).sqrt().max(fw * 0.25);
    let mouth_rx = (mouth_w * 0.56).max(5.0);
    let mouth_ry = (mouth_w * 0.28).max(3.5);

    let radius: i32 = if s_skin > 0.005 { ((fw * 0.018).round() as i32).clamp(2, 6) } else { 0 };
    let sigma_c = 0.085f32;
    let inv_2sc2 = 1.0 / (2.0 * sigma_c * sigma_c);
    let sigma_s = (radius as f32 * 0.65).max(1.0);
    let inv_2ss2 = 1.0 / (2.0 * sigma_s * sigma_s);

    let mut out_u8 = vec![0u8; rw * rh * 4];
    out_u8
        .par_chunks_mut(rw * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let doc_y = roi.y0 as f32 + y as f32 + 0.5;
            for x in 0..rw {
                let doc_x = roi.x0 as f32 + x as f32 + 0.5;
                let idx = y * rw + x;
                let c0 = orig[idx];
                let face_m = ellipse_mask(doc_x, doc_y, face_cx, face_cy, face_rx, face_ry, 0.32);
                if face_m <= 0.002 || c0[3] <= 0.002 {
                    continue;
                }

                let re_m = ellipse_mask(doc_x, doc_y, re_x, re_y, eye_rx, eye_ry, 0.45);
                let le_m = ellipse_mask(doc_x, doc_y, le_x, le_y, eye_rx, eye_ry, 0.45);
                let eyes_m = re_m.max(le_m);
                let mouth_m = ellipse_mask(doc_x, doc_y, mouth_cx, mouth_cy, mouth_rx, mouth_ry, 0.45);

                let mut r = c0[0];
                let mut g = c0[1];
                let mut b = c0[2];

                // 1) Skin Smooth: edge-preserving bilateral blur inside face oval, excluding eyes & mouth
                if s_skin > 0.005 && radius > 0 {
                    let skin_m = (face_m * (1.0 - eyes_m) * (1.0 - mouth_m)).clamp(0.0, 1.0);
                    if skin_m > 0.01 {
                        let mut wr = 0.0f32;
                        let mut wg = 0.0f32;
                        let mut wb = 0.0f32;
                        let mut wsum = 0.0f32;
                        for dy in -radius..=radius {
                            let ny = (y as i32 + dy).clamp(0, rh as i32 - 1) as usize;
                            for dx in -radius..=radius {
                                let nx = (x as i32 + dx).clamp(0, rw as i32 - 1) as usize;
                                let nc = orig[ny * rw + nx];
                                if nc[3] <= 0.01 {
                                    continue;
                                }
                                let dr = nc[0] - c0[0];
                                let dg = nc[1] - c0[1];
                                let db = nc[2] - c0[2];
                                let dist2 = dr * dr + dg * dg + db * db;
                                let sp2 = (dx * dx + dy * dy) as f32;
                                let w = (-dist2 * inv_2sc2 - sp2 * inv_2ss2).exp() * nc[3];
                                wr += nc[0] * w;
                                wg += nc[1] * w;
                                wb += nc[2] * w;
                                wsum += w;
                            }
                        }
                        if wsum > 1e-5 {
                            let blend = (s_skin * 0.78 * skin_m).clamp(0.0, 0.85);
                            r = r * (1.0 - blend) + (wr / wsum) * blend;
                            g = g * (1.0 - blend) + (wg / wsum) * blend;
                            b = b * (1.0 - blend) + (wb / wsum) * blend;
                        }
                    }
                }

                // 2) Eye Bright & Clarity
                if s_eye > 0.005 && eyes_m > 0.01 {
                    let amt = s_eye * eyes_m;
                    let lift = 1.0 + amt * 0.24;
                    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
                    let contrast = 1.0 + amt * 0.14;
                    r = ((r - luma) * contrast + luma * lift).clamp(0.0, 1.0);
                    g = ((g - luma) * contrast + luma * lift).clamp(0.0, 1.0);
                    b = ((b - luma) * contrast + luma * (lift + amt * 0.04)).clamp(0.0, 1.0);
                }

                // 3) Teeth Whiten (targets bright warm/yellowish pixels inside mouth, avoids red lips)
                if s_teeth > 0.005 && mouth_m > 0.01 {
                    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
                    let max_c = r.max(g).max(b);
                    let min_c = r.min(g).min(b);
                    let sat = if max_c > 1e-4 { (max_c - min_c) / max_c } else { 0.0 };
                    let redness = (r - g).max(0.0);
                    if luma > 0.34 && sat < 0.48 && redness < 0.16 {
                        let tooth_w = mouth_m * s_teeth * ((luma - 0.34) / 0.45).clamp(0.0, 1.0);
                        let target_l = (luma + tooth_w * 0.16).clamp(0.0, 1.0);
                        let desat = (tooth_w * 0.65).clamp(0.0, 0.72);
                        r = (r * (1.0 - desat) + target_l * desat).clamp(0.0, 1.0);
                        g = (g * (1.0 - desat) + target_l * desat).clamp(0.0, 1.0);
                        b = (b * (1.0 - desat) + (target_l + tooth_w * 0.04).min(1.0) * desat).clamp(0.0, 1.0);
                    }
                }

                // 4) Face Light (soft screen/dodge lift centered on face oval)
                if s_light > 0.005 {
                    let lm = s_light * face_m * 0.38;
                    r = (r + (1.0 - r) * r * lm * 1.45).clamp(0.0, 1.0);
                    g = (g + (1.0 - g) * g * lm * 1.45).clamp(0.0, 1.0);
                    b = (b + (1.0 - b) * b * lm * 1.45).clamp(0.0, 1.0);
                }

                let a = (c0[3] * face_m).clamp(0.0, 1.0);
                let o = x * 4;
                row[o] = (r * 255.0).round() as u8;
                row[o + 1] = (g * 255.0).round() as u8;
                row[o + 2] = (b * 255.0).round() as u8;
                row[o + 3] = (a * 255.0).round() as u8;
            }
        });

    let rgba8_surf = Surface::from_interleaved(PixelFormat::RGBA8, roi, &out_u8);
    let target_fmt = PixelFormat::new(doc_fmt.mode, doc_fmt.sample, true);
    let retouch_surf = if target_fmt == PixelFormat::RGBA8 {
        rgba8_surf
    } else {
        rgba8_surf.convert(target_fmt)
    };
    Ok((roi, retouch_surf))
}

pub(super) fn build_cinema_look_params(preset: &str, intensity: f32, vignette: f32, grain: f32) -> Value {
    let k = (intensity.clamp(0.0, 100.0) / 100.0) as f64;
    let (exp, con, hi, sh, temp, tint, clar, deh, vib, sat) = match preset {
        "golden" => (0.20, 14.0, -18.0, 22.0, 34.0, 6.0, 12.0, 8.0, 26.0, 10.0),
        "tealOrange" => (0.05, 22.0, -24.0, 18.0, -16.0, -4.0, 18.0, 14.0, 28.0, 8.0),
        "noir" => (0.10, 36.0, -15.0, -10.0, 0.0, 0.0, 28.0, 18.0, 0.0, -100.0),
        "vivid" => (0.12, 18.0, -12.0, 16.0, 6.0, 2.0, 20.0, 12.0, 42.0, 22.0),
        "vintage" => (0.08, -8.0, -28.0, 26.0, 22.0, 10.0, -6.0, -10.0, -14.0, -18.0),
        "cyber" => (-0.08, 28.0, -10.0, 14.0, -30.0, 24.0, 24.0, 20.0, 38.0, 18.0),
        _ => (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    };
    json!({
        "exposure": exp * k,
        "contrast": con * k,
        "highlights": hi * k,
        "shadows": sh * k,
        "temperature": temp * k,
        "tint": tint * k,
        "clarity": clar * k,
        "dehaze": deh * k,
        "vibrance": vib * k,
        "saturation": sat * k,
        "vignetteAmount": vignette.clamp(-100.0, 100.0) as f64,
        "grainAmount": grain.clamp(0.0, 100.0) as f64,
        "grainSize": 28.0,
        "grainRoughness": 50.0,
        "seed": 42u32
    })
}

pub(super) fn run_hsl_mixer_on_doc(doc: &mut Document, target_id: LayerId, hsl_hue: &[f32], hsl_sat: &[f32], hsl_lum: &[f32]) {
    let mut h_adj = [0.0f32; 8];
    let mut s_adj = [0.0f32; 8];
    let mut l_adj = [0.0f32; 8];
    let mut any_active = false;
    for i in 0..8 {
        h_adj[i] = hsl_hue.get(i).copied().unwrap_or(0.0).clamp(-100.0, 100.0);
        s_adj[i] = hsl_sat.get(i).copied().unwrap_or(0.0).clamp(-100.0, 100.0);
        l_adj[i] = hsl_lum.get(i).copied().unwrap_or(0.0).clamp(-100.0, 100.0);
        if h_adj[i].abs() > 0.2 || s_adj[i].abs() > 0.2 || l_adj[i].abs() > 0.2 {
            any_active = true;
        }
    }
    if !any_active {
        return;
    }
    const BANDS: [f32; 8] = [0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 270.0, 300.0];
    let bounds = doc.bounds();
    let w = doc.size.width as usize;
    let h = doc.size.height as usize;
    if w == 0 || h == 0 {
        return;
    }
    let sel_mask: Option<Vec<f32>> = doc.selection.as_ref().and_then(|sel| {
        if sel.content_bounds().is_empty() { None } else { Some(sel.read_region(bounds)) }
    });
    let Some(layer) = doc.layers.iter_mut().find(|l| l.id == target_id) else {
        return;
    };
    let LayerContent::Raster(surf) = &mut layer.content else {
        return;
    };
    let ch = surf.format().channels();
    if ch < 3 {
        return;
    }
    let mut data = surf.read_region(bounds);
    if data.len() < w * h * ch {
        return;
    }
    let m_ch = sel_mask.as_ref().map(|m| (m.len() / (w * h)).max(1)).unwrap_or(1);

    for i in 0..(w * h) {
        let mask_w = sel_mask.as_ref().map(|m| m[i * m_ch].clamp(0.0, 1.0)).unwrap_or(1.0);
        if mask_w < 0.002 {
            continue;
        }
        let base = i * ch;
        let r = data[base].clamp(0.0, 1.0);
        let g = data[base + 1].clamp(0.0, 1.0);
        let b = data[base + 2].clamp(0.0, 1.0);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let d = max_c - min_c;
        if d < 1e-4 {
            continue; // Pure gray has no hue band
        }
        let l = (max_c + min_c) * 0.5;
        let s = if l > 0.5 { d / (2.0 - max_c - min_c).max(1e-5) } else { d / (max_c + min_c).max(1e-5) };
        let mut hue = if (max_c - r).abs() < 1e-6 {
            60.0 * (((g - b) / d).rem_euclid(6.0))
        } else if (max_c - g).abs() < 1e-6 {
            60.0 * (((b - r) / d) + 2.0)
        } else {
            60.0 * (((r - g) / d) + 4.0)
        };
        if hue < 0.0 { hue += 360.0; }

        // True perceptual chroma gating (d = max_c - min_c, NOT HSL s which explodes near black/white!)
        // Near-neutral blacks, grays, whites, and JPEG noise (d <= 0.03) stay 100% untouched.
        let ct = ((d - 0.03) / 0.13).clamp(0.0, 1.0);
        let chroma_w = (ct * ct * (3.0 - 2.0 * ct)) * mask_w;
        if chroma_w < 1e-4 {
            continue;
        }

        // Smooth Hermite weights across the 8 circular hue bands (zero sharp seams on skin tones)
        let mut dh = 0.0f32;
        let mut ds = 0.0f32;
        let mut dl = 0.0f32;
        for bi in 0..8 {
            let prev_b = BANDS[(bi + 7) % 8];
            let curr_b = BANDS[bi];
            let next_b = BANDS[(bi + 1) % 8];
            let left_span = (curr_b - prev_b).rem_euclid(360.0).max(1.0);
            let right_span = (next_b - curr_b).rem_euclid(360.0).max(1.0);
            let mut diff = hue - curr_b;
            if diff > 180.0 { diff -= 360.0; }
            if diff < -180.0 { diff += 360.0; }
            let lin = if diff >= 0.0 && diff < right_span {
                1.0 - diff / right_span
            } else if diff < 0.0 && (-diff) < left_span {
                1.0 + diff / left_span
            } else {
                0.0
            };
            if lin > 0.0 {
                let weight = lin * lin * (3.0 - 2.0 * lin);
                dh += h_adj[bi] * weight;
                ds += s_adj[bi] * weight;
                dl += l_adj[bi] * weight;
            }
        }
        if dh.abs() < 0.05 && ds.abs() < 0.05 && dl.abs() < 0.05 {
            continue;
        }
        // Lightroom-calibrated curves:
        // - Hue: ±30° smooth shift
        // - Saturation: multiplicative desat; vibrance-protected boost so mid-tones don't clip
        // - Lightness: parabolic midtone envelope 4*l*(1-l) so blacks never glow and whites never block
        let new_h = (hue + dh * 0.30 * chroma_w).rem_euclid(360.0);
        let ds_norm = (ds / 100.0) * chroma_w;
        let new_s = if ds_norm < 0.0 {
            (s * (1.0 + ds_norm)).clamp(0.0, 1.0)
        } else {
            (s + (1.0 - s) * s.sqrt() * 0.85 * ds_norm).clamp(0.0, 1.0)
        };
        let l_env = (4.0 * l * (1.0 - l)).clamp(0.0, 1.0);
        let new_l = (l + (dl / 100.0) * 0.32 * chroma_w * l_env).clamp(0.0, 1.0);

        // HSL -> RGB
        let c = (1.0 - (2.0 * new_l - 1.0).abs()) * new_s;
        let x = c * (1.0 - ((new_h / 60.0) % 2.0 - 1.0).abs());
        let m = new_l - c * 0.5;
        let (r1, g1, b1) = if new_h < 60.0 {
            (c, x, 0.0)
        } else if new_h < 120.0 {
            (x, c, 0.0)
        } else if new_h < 180.0 {
            (0.0, c, x)
        } else if new_h < 240.0 {
            (0.0, x, c)
        } else if new_h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };
        data[base] = (r1 + m).clamp(0.0, 1.0);
        data[base + 1] = (g1 + m).clamp(0.0, 1.0);
        data[base + 2] = (b1 + m).clamp(0.0, 1.0);
    }
    surf.write_region_par(bounds, &data);
}

/// Maps a StonebridgeCraft Light & Distort kind + controls into the exact verified PhotoCraft command & JSON.
/// Supported kinds: `lensFlare`, `lensBlur`, `wave`, `spherize`, `twirl`.
pub(super) fn build_light_distort_cmd(
    kind: &str,
    amount: f32,
    detail: f32,
    param_x: f32,
    param_y: f32,
    variant: &str,
    scale: f32,
) -> Option<(&'static str, Value)> {
    let sc = scale.clamp(0.12, 1.0) as f64;
    match kind {
        "lensFlare" => {
            let lens = match variant {
                "prime35" | "prime105" | "moviePrime" | "zoom" => variant,
                _ => "moviePrime",
            };
            let brightness = (10.0 + (amount.clamp(0.0, 100.0) as f64) * 2.4).clamp(10.0, 300.0);
            let cx = (param_x.clamp(0.0, 100.0) as f64) / 100.0;
            let cy = (param_y.clamp(0.0, 100.0) as f64) / 100.0;
            Some((
                "filter.render.lensFlare",
                json!({
                    "brightness": brightness,
                    "centerX": cx,
                    "centerY": cy,
                    "lens": lens,
                }),
            ))
        }
        "lensBlur" => {
            let shape = match variant {
                "hexagon" | "octagon" | "pentagon" | "square" | "triangle" => variant,
                _ => "hexagon",
            };
            let radius = ((1.0 + (amount.clamp(0.0, 100.0) as f64) * 0.26) * sc).clamp(0.5, 32.0);
            let spec_bright = ((detail.clamp(0.0, 100.0) as f64) * 0.80).clamp(0.0, 100.0);
            Some((
                "filter.blur.lensBlur",
                json!({
                    "radius": radius,
                    "shape": shape,
                    "bladeCurvature": 35.0,
                    "brightness": spec_bright,
                    "threshold": 210.0,
                    "depthMap": "none",
                }),
            ))
        }
        "wave" => {
            let wtype = match variant {
                "triangle" | "square" | "sine" => variant,
                _ => "sine",
            };
            let d_inv = (100.0 - detail.clamp(0.0, 100.0)) as f64;
            let wl_min = ((12.0 + d_inv * 0.65) * sc).clamp(2.0, 990.0);
            let wl_max = (wl_min * 2.2).clamp(wl_min + 2.0, 999.0);
            let amp_min = ((1.0 + (amount.clamp(0.0, 100.0) as f64) * 0.28) * sc).clamp(1.0, 990.0);
            let amp_max = (amp_min * 2.0 + 1.0).clamp(amp_min + 1.0, 999.0);
            Some((
                "filter.distort.wave",
                json!({
                    "type": wtype,
                    "generators": 3,
                    "wavelengthMin": wl_min,
                    "wavelengthMax": wl_max,
                    "amplitudeMin": amp_min,
                    "amplitudeMax": amp_max,
                    "undefinedAreas": "repeat",
                    "seed": 42u32,
                }),
            ))
        }
        "spherize" => {
            let mode = match variant {
                "horizontalOnly" | "verticalOnly" | "normal" => variant,
                _ => "normal",
            };
            let amt = (amount.clamp(-100.0, 100.0) as f64);
            Some((
                "filter.distort.spherize",
                json!({
                    "amount": amt,
                    "mode": mode,
                }),
            ))
        }
        "twirl" => {
            let angle = (amount.clamp(-360.0, 360.0) as f64);
            Some((
                "filter.distort.twirl",
                json!({
                    "angle": angle,
                }),
            ))
        }
        _ => None,
    }
}

pub(super) fn build_gallery_filter_cmd(kind: &str, amount: f32, detail: f32, scale: f32) -> Option<(&'static str, Value)> {
    let a = (amount.clamp(0.0, 100.0) / 100.0) as f64;
    let d = (detail.clamp(0.0, 100.0) / 100.0) as f64;
    let sc = scale.clamp(0.1, 1.0) as f64;
    match kind {
        "oilPaint" => Some((
            "filter.stylize.oilPaint",
            json!({
                "stylization": (0.5 + a * 8.5).clamp(0.1, 10.0),
                "cleanliness": (1.0 + d * 8.0).clamp(0.0, 10.0),
                "scale": (0.5 + a * 3.0).clamp(0.1, 10.0),
                "bristleDetail": 5.0,
                "lighting": true,
                "angle": -60.0,
                "shine": (0.5 + d * 3.5).clamp(0.0, 10.0)
            }),
        )),
        "watercolor" => Some((
            "filter.gallery.watercolor",
            json!({
                "brushDetail": (1.0 + d * 13.0).round().clamp(1.0, 14.0) as i64,
                "shadowIntensity": (a * 8.0).round().clamp(0.0, 10.0) as i64,
                "texture": (1.0 + a * 2.0).round().clamp(1.0, 3.0) as i64
            }),
        )),
        "charcoal" => Some((
            "filter.gallery.charcoal",
            json!({
                "charcoalThickness": (1.0 + a * 6.0).round().clamp(1.0, 7.0) as i64,
                "detail": (d * 5.0).round().clamp(0.0, 5.0) as i64,
                "lightDarkBalance": (20.0 + d * 60.0).round().clamp(0.0, 100.0) as i64
            }),
        )),
        "glowingEdges" => Some((
            "filter.gallery.glowingEdges",
            json!({
                "edgeWidth": (1.0 + a * 10.0).round().clamp(1.0, 14.0) as i64,
                "edgeBrightness": (4.0 + d * 14.0).round().clamp(0.0, 20.0) as i64,
                "smoothness": (2.0 + (1.0 - d) * 10.0).round().clamp(1.0, 15.0) as i64
            }),
        )),
        "emboss" => Some((
            "filter.stylize.emboss",
            json!({
                "angle": 135.0,
                "height": ((1.0 + a * 12.0) * sc).clamp(1.0, 100.0),
                "amount": (60.0 + d * 280.0).clamp(1.0, 500.0)
            }),
        )),
        "mosaic" => Some((
            "filter.pixelate.mosaic",
            json!({
                "cellSize": ((4.0 + a * 64.0) * sc).round().clamp(2.0, 200.0)
            }),
        )),
        "crystallize" => Some((
            "filter.pixelate.crystallize",
            json!({
                "cellSize": ((6.0 + a * 74.0) * sc).round().clamp(3.0, 300.0),
                "seed": 42u32
            }),
        )),
        "pointillize" => Some((
            "filter.pixelate.pointillize",
            json!({
                "cellSize": ((4.0 + a * 44.0) * sc).round().clamp(3.0, 300.0),
                "seed": 42u32
            }),
        )),
        "colorHalftone" => Some((
            "filter.pixelate.colorHalftone",
            json!({
                "maxRadius": ((4.0 + a * 26.0) * sc).round().clamp(4.0, 127.0)
            }),
        )),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub(super) enum PhotoMirrorDir {
    LeftToRight,
    RightToLeft,
    TopToBottom,
    BottomToTop,
}

pub(super) fn apply_photo_mirror_on_session(
    session: &mut Session,
    all_layers: bool,
    mode: &str,
    axis_ratio: f32,
    history_label: Option<&str>,
) -> Result<(), EngineError> {
    let ratio = axis_ratio.clamp(0.05, 0.95);
    let dir = match mode {
        "enine_auto" => {
            if ratio >= 0.5 { PhotoMirrorDir::LeftToRight } else { PhotoMirrorDir::RightToLeft }
        }
        "enine_flip" => {
            if ratio >= 0.5 { PhotoMirrorDir::RightToLeft } else { PhotoMirrorDir::LeftToRight }
        }
        "boyuna_auto" => {
            if ratio >= 0.5 { PhotoMirrorDir::TopToBottom } else { PhotoMirrorDir::BottomToTop }
        }
        "boyuna_flip" => {
            if ratio >= 0.5 { PhotoMirrorDir::BottomToTop } else { PhotoMirrorDir::TopToBottom }
        }
        "left_to_right" => PhotoMirrorDir::LeftToRight,
        "right_to_left" => PhotoMirrorDir::RightToLeft,
        "top_to_bottom" => PhotoMirrorDir::TopToBottom,
        "bottom_to_top" => PhotoMirrorDir::BottomToTop,
        _ => {
            if ratio >= 0.5 { PhotoMirrorDir::LeftToRight } else { PhotoMirrorDir::RightToLeft }
        }
    };

    let (target_ids, prev_active, to_rasterize) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let prev = ds.active_layer();
        let ids: Vec<LayerId> = if all_layers {
            let v = collect_visible_content_layers(doc);
            if v.is_empty() {
                return Err(EngineError::CommandFailed {
                    detail: "Aynalanacak kilitsiz görünür katman bulunamadı".into(),
                });
            }
            v
        } else {
            let tid = resolve_explicit_target_layer(doc, prev)?;
            if is_layer_effectively_editable(&doc.layers, tid) != Some(true) {
                return Err(EngineError::CommandFailed {
                    detail: "Seçili katman gizli veya kilitli — Ayna uygulanamaz".into(),
                });
            }
            vec![tid]
        };
        let mut rast = Vec::new();
        for &tid in &ids {
            if let Some(l) = doc.layer(tid) {
                if matches!(
                    l.content,
                    LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_)
                ) {
                    rast.push(tid);
                }
            }
        }
        (ids, prev, rast)
    };

    let before_past = history_past_len(session);
    for tid in to_rasterize {
        session.set_active_layer(Some(tid));
        if let Err(e) = session.execute("layer.rasterize.layer", json!({})) {
            rollback_history_to(session, before_past);
            if prev_active.is_some() {
                session.set_active_layer(prev_active);
            }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
    }

    let target_set: std::collections::HashSet<LayerId> = target_ids.into_iter().collect();
    let label = history_label.unwrap_or("Ayna Efekti");

    let edit_res = session.edit(label, |doc, _| {
        let w = doc.size.width as usize;
        let h = doc.size.height as usize;
        if w < 2 || h < 2 {
            return Ok(());
        }

        let ax_f = ratio * (w - 1) as f32;
        let ay_f = ratio * (h - 1) as f32;
        let ax = ax_f.round().clamp(1.0, (w - 1) as f32) as usize;
        let ay = ay_f.round().clamp(1.0, (h - 1) as f32) as usize;

        let sel_surf: Option<Surface> = doc.selection.as_ref().and_then(|s| {
            if s.content_bounds().is_empty() {
                None
            } else {
                Some(s.clone())
            }
        });

        #[allow(clippy::too_many_arguments)]
        fn mirror_surface_strips(
            surf: &mut Surface,
            w: usize,
            h: usize,
            ratio: f32,
            ax_f: f32,
            ay_f: f32,
            ax: usize,
            ay: usize,
            dir: PhotoMirrorDir,
            sel_surf: Option<&Surface>,
            lock_alpha: bool,
        ) {
            const STRIP_H: usize = 128;
            let fmt = surf.format();
            let ch = fmt.channels();
            if ch == 0 {
                return;
            }
            let row_stride = w * ch;
            let color_ch = if lock_alpha && fmt.alpha && ch > 1 { ch - 1 } else { ch };

            let blend_lerp = |dst_buf: &mut [f32],
                              dst: usize,
                              src_buf: &[f32],
                              src0: usize,
                              src1: usize,
                              frac: f32,
                              m: f32| {
                if m <= 0.0001 {
                    return;
                }
                let inv_f = 1.0 - frac;
                if lock_alpha && fmt.alpha {
                    let orig_alpha = dst_buf[dst + ch - 1];
                    if orig_alpha <= 0.0 {
                        return;
                    }
                    if m >= 0.9999 {
                        for c in 0..color_ch {
                            dst_buf[dst + c] = src_buf[src0 + c] * inv_f + src_buf[src1 + c] * frac;
                        }
                    } else {
                        let inv_m = 1.0 - m;
                        for c in 0..color_ch {
                            let s_val = src_buf[src0 + c] * inv_f + src_buf[src1 + c] * frac;
                            dst_buf[dst + c] = dst_buf[dst + c] * inv_m + s_val * m;
                        }
                    }
                    dst_buf[dst + ch - 1] = orig_alpha;
                } else if m >= 0.9999 {
                    for c in 0..ch {
                        dst_buf[dst + c] = src_buf[src0 + c] * inv_f + src_buf[src1 + c] * frac;
                    }
                } else {
                    let inv_m = 1.0 - m;
                    for c in 0..ch {
                        let s_val = src_buf[src0 + c] * inv_f + src_buf[src1 + c] * frac;
                        dst_buf[dst + c] = dst_buf[dst + c] * inv_m + s_val * m;
                    }
                }
            };

            match dir {
                PhotoMirrorDir::LeftToRight | PhotoMirrorDir::RightToLeft => {
                    let (x_start, x_end, scale) = match dir {
                        PhotoMirrorDir::LeftToRight => (ax, w, (ratio / (1.0 - ratio)).min(1.0)),
                        PhotoMirrorDir::RightToLeft => (0, ax, ((1.0 - ratio) / ratio).min(1.0)),
                        _ => (0, 0, 1.0),
                    };
                    if x_start >= x_end {
                        return;
                    }
                    let max_x = (w - 1) as f32;
                    let mut x_map: Vec<(usize, usize, f32)> = Vec::with_capacity(x_end - x_start);
                    for x in x_start..x_end {
                        let src_x = match dir {
                            PhotoMirrorDir::LeftToRight => (ax_f - scale * (x as f32 - ax_f)).clamp(0.0, max_x),
                            PhotoMirrorDir::RightToLeft => (ax_f + scale * (ax_f - x as f32)).clamp(0.0, max_x),
                            _ => 0.0,
                        };
                        let i0 = (src_x.floor() as usize).min(w - 1);
                        let i1 = (i0 + 1).min(w - 1);
                        let frac = src_x - i0 as f32;
                        x_map.push((i0, i1, frac));
                    }

                    let mut y0 = 0usize;
                    while y0 < h {
                        let y1 = (y0 + STRIP_H).min(h);
                        let sh = y1 - y0;
                        let strip_rect = Rect::new(0, y0 as i32, w as i32, y1 as i32);
                        let mut strip = surf.read_region(strip_rect);
                        if strip.len() < row_stride * sh {
                            y0 = y1;
                            continue;
                        }
                        let src_snap = strip.clone();
                        let sel_strip = sel_surf.map(|s| s.read_region(strip_rect));
                        let m_ch = sel_strip
                            .as_ref()
                            .map(|m| (m.len() / (w * sh).max(1)).max(1))
                            .unwrap_or(1);

                        for ly in 0..sh {
                            let base = ly * row_stride;
                            for (off, &(i0, i1, frac)) in x_map.iter().enumerate() {
                                let x = x_start + off;
                                let dst = base + x * ch;
                                let src0 = base + i0 * ch;
                                let src1 = base + i1 * ch;
                                let m = sel_strip
                                    .as_ref()
                                    .map(|mask| mask[(ly * w + x) * m_ch].clamp(0.0, 1.0))
                                    .unwrap_or(1.0);
                                blend_lerp(&mut strip, dst, &src_snap, src0, src1, frac, m);
                            }
                        }
                        surf.write_region_par(strip_rect, &strip);
                        y0 = y1;
                    }
                }
                PhotoMirrorDir::TopToBottom | PhotoMirrorDir::BottomToTop => {
                    let src_surf = surf.clone();
                    let (mut y0, y_end, scale) = match dir {
                        PhotoMirrorDir::TopToBottom => (ay, h, (ratio / (1.0 - ratio)).min(1.0)),
                        PhotoMirrorDir::BottomToTop => (0usize, ay, ((1.0 - ratio) / ratio).min(1.0)),
                        _ => (0, 0, 1.0),
                    };
                    let max_y = (h - 1) as f32;
                    while y0 < y_end {
                        let y1 = (y0 + STRIP_H).min(y_end);
                        let sh = y1 - y0;
                        let dst_rect = Rect::new(0, y0 as i32, w as i32, y1 as i32);
                        let mut dst_strip = surf.read_region(dst_rect);
                        if dst_strip.len() < row_stride * sh {
                            y0 = y1;
                            continue;
                        }
                        let mut y_map: Vec<(usize, usize, f32)> = Vec::with_capacity(sh);
                        let mut src_min_y = h - 1;
                        let mut src_max_y = 0usize;
                        for y in y0..y1 {
                            let src_y = match dir {
                                PhotoMirrorDir::TopToBottom => (ay_f - scale * (y as f32 - ay_f)).clamp(0.0, max_y),
                                PhotoMirrorDir::BottomToTop => (ay_f + scale * (ay_f - y as f32)).clamp(0.0, max_y),
                                _ => 0.0,
                            };
                            let i0 = (src_y.floor() as usize).min(h - 1);
                            let i1 = (i0 + 1).min(h - 1);
                            let frac = src_y - i0 as f32;
                            src_min_y = src_min_y.min(i0);
                            src_max_y = src_max_y.max(i1);
                            y_map.push((i0, i1, frac));
                        }
                        let src_rect = Rect::new(0, src_min_y as i32, w as i32, (src_max_y + 1) as i32);
                        let src_strip = src_surf.read_region(src_rect);
                        if src_strip.len() < row_stride * (src_max_y + 1 - src_min_y) {
                            y0 = y1;
                            continue;
                        }
                        let sel_strip = sel_surf.map(|s| s.read_region(dst_rect));
                        let m_ch = sel_strip
                            .as_ref()
                            .map(|m| (m.len() / (w * sh).max(1)).max(1))
                            .unwrap_or(1);

                        for (ly, &(i0, i1, frac)) in y_map.iter().enumerate() {
                            let dst_base = ly * row_stride;
                            let src0_base = (i0 - src_min_y) * row_stride;
                            let src1_base = (i1 - src_min_y) * row_stride;
                            for x in 0..w {
                                let m = sel_strip
                                    .as_ref()
                                    .map(|mask| mask[(ly * w + x) * m_ch].clamp(0.0, 1.0))
                                    .unwrap_or(1.0);
                                blend_lerp(
                                    &mut dst_strip,
                                    dst_base + x * ch,
                                    &src_strip,
                                    src0_base + x * ch,
                                    src1_base + x * ch,
                                    frac,
                                    m,
                                );
                            }
                        }
                        surf.write_region_par(dst_rect, &dst_strip);
                        y0 = y1;
                    }
                }
            }
        }

        #[allow(clippy::too_many_arguments)]
        fn mirror_target_layers_recursive(
            layers: &mut [Layer],
            target_set: &std::collections::HashSet<LayerId>,
            w: usize,
            h: usize,
            ratio: f32,
            ax_f: f32,
            ay_f: f32,
            ax: usize,
            ay: usize,
            dir: PhotoMirrorDir,
            sel_surf: Option<&Surface>,
        ) {
            for layer in layers.iter_mut() {
                if !layer.visible || layer.locks.all || layer.locks.pixels {
                    continue;
                }
                let lock_transparency = layer.locks.transparency;
                let is_target = target_set.contains(&layer.id);
                match &mut layer.content {
                    LayerContent::Group(g) => {
                        mirror_target_layers_recursive(
                            &mut g.children,
                            target_set,
                            w,
                            h,
                            ratio,
                            ax_f,
                            ay_f,
                            ax,
                            ay,
                            dir,
                            sel_surf,
                        );
                    }
                    LayerContent::Raster(surf) if is_target => {
                        let lock_alpha = lock_transparency && surf.format().alpha;
                        mirror_surface_strips(
                            surf,
                            w,
                            h,
                            ratio,
                            ax_f,
                            ay_f,
                            ax,
                            ay,
                            dir,
                            sel_surf,
                            lock_alpha,
                        );
                        if sel_surf.is_none() {
                            if let Some(mask) = layer.mask.as_mut().filter(|m| m.linked && m.enabled) {
                                mirror_surface_strips(
                                    &mut mask.surface,
                                    w,
                                    h,
                                    ratio,
                                    ax_f,
                                    ay_f,
                                    ax,
                                    ay,
                                    dir,
                                    None,
                                    false,
                                );
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        mirror_target_layers_recursive(
            &mut doc.layers,
            &target_set,
            w,
            h,
            ratio,
            ax_f,
            ay_f,
            ax,
            ay,
            dir,
            sel_surf.as_ref(),
        );
        Ok(())
    });

    if prev_active.is_some() {
        session.set_active_layer(prev_active);
    }
    if let Err(e) = edit_res {
        rollback_history_to(session, before_past);
        return Err(EngineError::CommandFailed { detail: e.to_string() });
    }
    if let Some(lbl) = history_label {
        collapse_history_since(session, before_past, Some(lbl));
    }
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

#[uniffi::export]
impl KastamonuEngine {
    /// Bakes the 60 FPS GPU-previewed Photo Mirror Effect into the photo raster layer once (single clean Undo step).
    /// `mode`: `"left_to_right"`, `"right_to_left"`, `"top_to_bottom"`, `"bottom_to_top"`.
    pub fn update_proxy_photo_mirror(&self, mode: String, axis_ratio: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let all_layers = guard.effect_target_all_layers;
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let mut fresh = {
            let proxy = guard.proxy_preview.as_ref().ok_or(EngineError::NoActiveDocument)?;
            prepare_proxy_session_for_target(proxy, active_id, all_layers, false)
        };
        apply_photo_mirror_on_session(&mut fresh, all_layers, &mode, axis_ratio, None)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_photo_mirror(&self, mode: String, axis_ratio: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.proxy_preview = None;
        let all_layers = guard.effect_target_all_layers;
        apply_photo_mirror_on_session(
            &mut guard.session,
            all_layers,
            &mode,
            axis_ratio,
            Some("Ayna Efekti"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Tiled upstream Gaussian Blur (`filter.blur.gaussian`) with transparency, lock & selection-mask parity.
    pub fn apply_blur_fast(&self, radius: f32) -> Result<DocumentInfo, EngineError> {
        let r = radius.clamp(0.0, 80.0);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        if r >= 0.1 {
            execute_filter_cmd_with_target(
                &mut guard.session,
                all_layers,
                "filter.blur.gaussianBlur",
                json!({ "radius": r as f64 }),
                Some("Bulanıklaştırma"),
            )?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_adjustment(&self, kind: String, params_json: String) -> Result<(), EngineError> {
        let params: Value = if params_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params_json)
                .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?
        };
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, true);
        if ps.execute(&cmd, params).is_ok() {
            apply_adjustment_clipping_if_single(&mut ps, all_layers);
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_blur(&self, radius: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let scaled_r = (radius.clamp(0.0, 80.0) * proxy.scale).clamp(0.0, 60.0);
        if scaled_r >= 0.5 {
            let _ = execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "filter.blur.gaussianBlur",
                json!({ "radius": scaled_r as f64 }),
                None,
            );
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_sharpen(&self, amount: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let amt = amount.clamp(0.0, 250.0);
        if amt >= 1.0 {
            let _ = execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "filter.sharpen.unsharpMask",
                json!({
                    "amount": amt as f64,
                    "radius": (1.5 * proxy.scale as f64).clamp(0.4, 3.0),
                    "threshold": 0
                }),
                None,
            );
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// v2.3.0 Parça 2: Computes 0.5%/99.5% auto-levels black & white points per channel in <1ms.
    pub fn compute_auto_levels(&self) -> Result<AutoLevelsResult, EngineError> {
        let mut guard = self.core.lock();
        let doc = if let Some(ref p) = guard.proxy_preview {
            p.session.active().map(|ds| Arc::clone(ds.doc()))
        } else {
            let need_proxy = guard.session.active().is_some_and(|ds| {
                let sz = ds.doc().size;
                sz.width.max(sz.height) > 1024
            });
            if need_proxy {
                let _ = ensure_proxy_preview_locked(&mut guard);
                guard.proxy_preview.as_ref().and_then(|p| p.session.active().map(|ds| Arc::clone(ds.doc())))
            } else {
                guard.session.active().map(|ds| Arc::clone(ds.doc()))
            }
        }.ok_or(EngineError::NoActiveDocument)?;

        let flat = photocraft_compose::flatten(doc.as_ref());
        let w = flat.rect.width().max(0) as usize;
        let h = flat.rect.height().max(0) as usize;
        let step = (((w * h) as f32 / 30_000.0).sqrt().ceil() as usize).max(1);
        let mut hist_l = [0u32; 256];
        let mut hist_r = [0u32; 256];
        let mut hist_g = [0u32; 256];
        let mut hist_b = [0u32; 256];
        let mut total = 0u32;
        let mut y = 0usize;
        while y < h {
            let row = y * w;
            let mut x = 0usize;
            while x < w {
                let px = flat.px[row + x];
                if px[3] > 0.05 {
                    let r = (px[0].clamp(0.0, 1.0) * 255.0).round() as usize;
                    let g = (px[1].clamp(0.0, 1.0) * 255.0).round() as usize;
                    let b = (px[2].clamp(0.0, 1.0) * 255.0).round() as usize;
                    let l = ((0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0) * 255.0).round() as usize;
                    hist_r[r.min(255)] += 1;
                    hist_g[g.min(255)] += 1;
                    hist_b[b.min(255)] += 1;
                    hist_l[l.min(255)] += 1;
                    total += 1;
                }
                x += step;
            }
            y += step;
        }
        let clip_range = |hist: &[u32; 256]| -> (f32, f32) {
            if total == 0 { return (0.0, 255.0); }
            let lo_t = ((total as f32) * 0.005) as u32;
            let hi_t = ((total as f32) * 0.995) as u32;
            let mut acc = 0u32;
            let mut lo = 0u32;
            let mut hi = 255u32;
            let mut found_lo = false;
            for (i, &c) in hist.iter().enumerate() {
                acc += c;
                if !found_lo && acc >= lo_t {
                    lo = i as u32;
                    found_lo = true;
                }
                if acc >= hi_t {
                    hi = i as u32;
                    break;
                }
            }
            if hi <= lo + 12 { (0.0, 255.0) } else { (lo.min(200) as f32, hi.max(lo + 15).min(255) as f32) }
        };
        let (rgb_black, rgb_white) = clip_range(&hist_l);
        let (red_black, red_white) = clip_range(&hist_r);
        let (green_black, green_white) = clip_range(&hist_g);
        let (blue_black, blue_white) = clip_range(&hist_b);
        Ok(AutoLevelsResult {
            rgb_black, rgb_white,
            red_black, red_white,
            green_black, green_white,
            blue_black, blue_white,
        })
    }

    /// Ultra-fast (<0.3ms) live Floating Loupe / Magnifier pixel sampler around `(doc_x, doc_y)`.
    /// Composites all visible raster layers (including in-progress live strokes!) onto a tiny
    /// `out_size x out_size` RGBA8 buffer with crisp checkerboard transparency.
    pub fn sample_loupe_patch(
        &self,
        doc_x: f32,
        doc_y: f32,
        half_extent_px: f32,
        out_size: u32,
    ) -> Option<LayerThumbnail> {
        let guard = self.core.lock();
        let doc = guard.active_document()?;
        let os = out_size.clamp(32, 96) as usize;
        let he = half_extent_px.clamp(4.0, 120.0);
        let doc_w = doc.size.width as i32;
        let doc_h = doc.size.height as i32;
        if doc_w <= 0 || doc_h <= 0 {
            return None;
        }

        // Collect visible raster layers bottom-to-top
        let mut visible_layers: Vec<(&Surface, f32)> = Vec::new();
        for l in &doc.layers {
            if !l.visible || l.opacity <= 0.001 {
                continue;
            }
            if let LayerContent::Raster(surf) = &l.content {
                visible_layers.push((surf, l.opacity));
            }
        }

        let mut rgba = vec![0u8; os * os * 4];
        let step = (he * 2.0) / (os as f32);
        let start_x = doc_x - he;
        let start_y = doc_y - he;

        for py in 0..os {
            let sy = (start_y + (py as f32 + 0.5) * step).floor() as i32;
            let row = py * os * 4;
            for px in 0..os {
                let sx = (start_x + (px as f32 + 0.5) * step).floor() as i32;
                let di = row + px * 4;
                // Outside canvas: dark studio background
                if sx < 0 || sy < 0 || sx >= doc_w || sy >= doc_h {
                    rgba[di] = 26;
                    rgba[di + 1] = 27;
                    rgba[di + 2] = 34;
                    rgba[di + 3] = 255;
                    continue;
                }
                // Checkerboard base for transparent pixels
                let chk = (((px / 6) + (py / 6)) & 1) == 0;
                let bg_v = if chk { 0.82f32 } else { 0.64f32 };
                let mut acc_r = bg_v;
                let mut acc_g = bg_v;
                let mut acc_b = bg_v;

                for (surf, op) in &visible_layers {
                    let c = surf.rgba(sx, sy);
                    let a = (c[3] * *op).clamp(0.0, 1.0);
                    if a > 0.002 {
                        let inv = 1.0 - a;
                        acc_r = c[0] * a + acc_r * inv;
                        acc_g = c[1] * a + acc_g * inv;
                        acc_b = c[2] * a + acc_b * inv;
                    }
                }
                rgba[di] = (acc_r.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[di + 1] = (acc_g.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[di + 2] = (acc_b.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[di + 3] = 255;
            }
        }

        Some(LayerThumbnail {
            width: os as u32,
            height: os as u32,
            rgba,
        })
    }

    /// One-tap Smart Auto Enhance using PhotoCraft's native `image.autoTone`, `image.autoColor`, or `image.autoContrast`.
    pub fn apply_auto_enhance(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Otomatik iyileştirme uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        let cmd = match mode.as_str() {
            "color" => "image.autoColor",
            "contrast" => "image.autoContrast",
            _ => "image.autoTone",
        };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for Cinematic Looks + Vignette + Film Grain (`filter.cameraRaw`).
    pub fn update_proxy_cinema_look(
        &self,
        preset: String,
        intensity: f32,
        vignette: f32,
        grain: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let params = build_cinema_look_params(&preset, intensity, vignette, grain);
        let _ = execute_filter_cmd_with_target(&mut ps, all_layers, "filter.cameraRaw", params, None);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits Cinematic Look + Vignette + Film Grain once at full resolution.
    pub fn apply_cinema_look(
        &self,
        preset: String,
        intensity: f32,
        vignette: f32,
        grain: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = build_cinema_look_params(&preset, intensity, vignette, grain);
        execute_filter_cmd_with_target(&mut guard.session, all_layers, "filter.cameraRaw", params, Some("Sinema Stili"))?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for Motion Blur (`filter.blur.motionBlur`).
    pub fn update_proxy_motion_blur(&self, angle: f32, distance: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let scaled_dist = (distance.clamp(0.0, 200.0) * proxy.scale).round().clamp(0.0, 120.0);
        if scaled_dist >= 1.0 {
            let _ = execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "filter.blur.motionBlur",
                json!({ "angle": angle.clamp(-180.0, 180.0) as f64, "distance": scaled_dist as f64 }),
                None,
            );
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits Motion Blur (`filter.blur.motionBlur`) at full resolution.
    pub fn apply_motion_blur(&self, angle: f32, distance: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.blur.motionBlur",
            json!({
                "angle": angle.clamp(-180.0, 180.0) as f64,
                "distance": distance.clamp(1.0, 200.0) as f64
            }),
            Some("Hareket Bulanıklığı"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for Radial Blur (`filter.blur.radialBlur`, zoom or spin).
    pub fn update_proxy_radial_blur(&self, amount: f32, method: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let amt = amount.round().clamp(0.0, 100.0);
        if amt >= 1.0 {
            let m = if method == "spin" { "spin" } else { "zoom" };
            let _ = execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "filter.blur.radialBlur",
                json!({ "amount": amt as i64, "method": m, "quality": "draft", "centerX": 0.5, "centerY": 0.5 }),
                None,
            );
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits Radial Blur (`filter.blur.radialBlur`) at full resolution.
    pub fn apply_radial_blur(&self, amount: f32, method: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let m = if method == "spin" { "spin" } else { "zoom" };
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.blur.radialBlur",
            json!({
                "amount": amount.round().clamp(1.0, 100.0) as i64,
                "method": m,
                "quality": "good",
                "centerX": 0.5,
                "centerY": 0.5
            }),
            Some("Radyal Bulanıklık"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// One-tap Smart Action: Automatically selects the main subject and blurs ONLY the background (Portrait Bokeh).
    pub fn smart_portrait_blur(&self, radius: f32) -> Result<DocumentInfo, EngineError> {
        let r = radius.clamp(2.0, 60.0);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Portre bulanıklığı uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?
        };
        let before_past = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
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
                detail: "Ana konu tespit edilemedi — manuel seçim yapıp Bulanıklaştır kullanabilirsin".into(),
            });
        }
        if let Err(e) = guard.session.execute("select.inverse", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let _ = guard.session.execute("select.modify.feather", json!({ "radius": 3.0 }));
        if let Err(e) = guard.session.execute("filter.blur.gaussianBlur", json!({ "radius": r as f64 })) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let _ = guard.session.execute("select.deselect", json!({}));
        collapse_history_since(&mut guard.session, before_past, Some("Portre Bulanıklığı"));
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// Generates 7 live mini-preview thumbnails of the user's ACTUAL open photo for the Cinema Looks strip.
    pub fn render_cinema_look_thumbs(&self, thumb_size: u32) -> Result<Vec<LayerThumbnail>, EngineError> {
        let presets = ["none", "golden", "tealOrange", "noir", "vivid", "vintage", "cyber"];
        let base_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let real_w = doc.size.width.max(1);
            let real_h = doc.size.height.max(1);
            let max_d = thumb_size.clamp(48, 128);
            let scale = (max_d as f32 / real_w.max(real_h) as f32).min(1.0);
            let tw = ((real_w as f32 * scale).round() as u32).clamp(16, max_d);
            let th = ((real_h as f32 * scale).round() as u32).clamp(16, max_d);
            let mut ps = Session::new();
            ps.add_document((**doc).clone(), None);
            ps.set_active(0);
            if tw < real_w || th < real_h {
                let _ = ps.execute("image.imageSize", json!({ "width": tw, "height": th, "resample": "bilinear" }));
            }
            ps.active().map(|d| Arc::clone(d.doc())).ok_or(EngineError::NoActiveDocument)?
        };

        self.cancel_requested.store(false, std::sync::atomic::Ordering::SeqCst);
        let mut results = Vec::with_capacity(presets.len());
        for preset in presets {
            if self.cancel_requested.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(EngineError::CommandFailed { detail: "İşlem kullanıcı tarafından iptal edildi".into() });
            }
            let mut ps = Session::new();
            ps.add_document((*base_doc).clone(), None);
            ps.set_active(0);
            let tid = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(id) = tid {
                ps.set_active_layer(Some(id));
                if preset != "none" {
                    let params = build_cinema_look_params(preset, 85.0, -20.0, 0.0);
                    let _ = ps.execute("filter.cameraRaw", params);
                }
                if let Some(ds) = ps.active() {
                    let doc = ds.doc();
                    let w = doc.size.width.max(1);
                    let h = doc.size.height.max(1);
                    if let Some(layer) = doc.layers.iter().find(|l| l.id == id) {
                        if let LayerContent::Raster(surf) = &layer.content {
                            let mut rgba = vec![0u8; (w * h * 4) as usize];
                            for y in 0..h {
                                for x in 0..w {
                                    let c = surf.rgba(x as i32, y as i32);
                                    let i = ((y * w + x) * 4) as usize;
                                    rgba[i] = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 1] = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 2] = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 3] = (c[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                                }
                            }
                            results.push(LayerThumbnail { width: w, height: h, rgba });
                        }
                    }
                }
            }
        }
        Ok(results)
    }

    /// Generates 10 live mini-preview thumbnails of the user's ACTUAL open photo for the Filter Gallery
    /// (`none` + 9 Artistic & Pixelate filters).
    pub fn render_filter_gallery_thumbs(&self, thumb_size: u32) -> Result<Vec<LayerThumbnail>, EngineError> {
        let kinds = [
            "none",
            "oilPaint",
            "watercolor",
            "charcoal",
            "glowingEdges",
            "emboss",
            "mosaic",
            "crystallize",
            "pointillize",
            "colorHalftone",
        ];
        let base_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let real_w = doc.size.width.max(1);
            let real_h = doc.size.height.max(1);
            let max_d = thumb_size.clamp(48, 96);
            let scale = (max_d as f32 / real_w.max(real_h) as f32).min(1.0);
            let tw = ((real_w as f32 * scale).round() as u32).clamp(16, max_d);
            let th = ((real_h as f32 * scale).round() as u32).clamp(16, max_d);
            let mut ps = Session::new();
            ps.add_document((**doc).clone(), None);
            ps.set_active(0);
            if tw < real_w || th < real_h {
                let _ = ps.execute("image.imageSize", json!({ "width": tw, "height": th, "resample": "bilinear" }));
            }
            ps.active().map(|d| Arc::clone(d.doc())).ok_or(EngineError::NoActiveDocument)?
        };

        let mut results = Vec::with_capacity(kinds.len());
        for kind in kinds {
            let mut ps = Session::new();
            ps.add_document((*base_doc).clone(), None);
            ps.set_active(0);
            let tid = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(id) = tid {
                ps.set_active_layer(Some(id));
                if let Some((cmd, params)) = build_gallery_filter_cmd(kind, 45.0, 55.0, 0.22) {
                    let _ = ps.execute(cmd, params);
                }
                if let Some(ds) = ps.active() {
                    let doc = ds.doc();
                    let w = doc.size.width.max(1);
                    let h = doc.size.height.max(1);
                    if let Some(layer) = doc.layers.iter().find(|l| l.id == id) {
                        if let LayerContent::Raster(surf) = &layer.content {
                            let mut rgba = vec![0u8; (w * h * 4) as usize];
                            for y in 0..h {
                                for x in 0..w {
                                    let c = surf.rgba(x as i32, y as i32);
                                    let i = ((y * w + x) * 4) as usize;
                                    rgba[i] = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 1] = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 2] = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 3] = (c[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                                }
                            }
                            results.push(LayerThumbnail { width: w, height: h, rgba });
                        }
                    }
                }
            }
        }
        Ok(results)
    }

    /// 60 FPS Live Proxy Preview for Filter Gallery (Artistic & Pixelate).
    pub fn update_proxy_gallery_filter(&self, kind: String, amount: f32, detail: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        if let Some((cmd, params)) = build_gallery_filter_cmd(&kind, amount, detail, proxy.scale) {
            let _ = execute_filter_cmd_with_target(&mut ps, all_layers, cmd, params, None);
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits a Filter Gallery effect once at full resolution (undoable).
    pub fn apply_gallery_filter(&self, kind: String, amount: f32, detail: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let Some((cmd, params)) = build_gallery_filter_cmd(&kind, amount, detail, 1.0) else {
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        };
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(&mut guard.session, all_layers, cmd, params, Some("Filtre Galerisi"))?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Renders 6 live mini photo thumbnails (`Orijinal` + 5 Light & Distort effects) on the active document.
    pub fn render_light_distort_thumbs(&self, thumb_size: u32) -> Result<Vec<LayerThumbnail>, EngineError> {
        let specs: [(&str, f32, f32, f32, f32, &str); 6] = [
            ("none", 0.0, 0.0, 50.0, 50.0, ""),
            ("lensFlare", 55.0, 50.0, 32.0, 28.0, "moviePrime"),
            ("lensBlur", 45.0, 40.0, 50.0, 50.0, "hexagon"),
            ("wave", 45.0, 55.0, 50.0, 50.0, "sine"),
            ("spherize", 65.0, 50.0, 50.0, 50.0, "normal"),
            ("twirl", 110.0, 50.0, 50.0, 50.0, ""),
        ];
        let base_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let real_w = doc.size.width.max(1);
            let real_h = doc.size.height.max(1);
            let max_d = thumb_size.clamp(48, 96);
            let scale = (max_d as f32 / real_w.max(real_h) as f32).min(1.0);
            let tw = ((real_w as f32 * scale).round() as u32).clamp(16, max_d);
            let th = ((real_h as f32 * scale).round() as u32).clamp(16, max_d);
            let mut ps = Session::new();
            ps.add_document((**doc).clone(), None);
            ps.set_active(0);
            if tw < real_w || th < real_h {
                let _ = ps.execute("image.imageSize", json!({ "width": tw, "height": th, "resample": "bilinear" }));
            }
            ps.active().map(|d| Arc::clone(d.doc())).ok_or(EngineError::NoActiveDocument)?
        };

        let mut results = Vec::with_capacity(specs.len());
        for (kind, amt, det, px, py, var) in specs {
            let mut ps = Session::new();
            ps.add_document((*base_doc).clone(), None);
            ps.set_active(0);
            let tid = ps
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
            if let Some(id) = tid {
                ps.set_active_layer(Some(id));
                if let Some((cmd, params)) = build_light_distort_cmd(kind, amt, det, px, py, var, 0.25) {
                    let _ = ps.execute(cmd, params);
                }
                if let Some(ds) = ps.active() {
                    let doc = ds.doc();
                    let w = doc.size.width.max(1);
                    let h = doc.size.height.max(1);
                    if let Some(layer) = doc.layers.iter().find(|l| l.id == id) {
                        if let LayerContent::Raster(surf) = &layer.content {
                            let mut rgba = vec![0u8; (w * h * 4) as usize];
                            for y in 0..h {
                                for x in 0..w {
                                    let c = surf.rgba(x as i32, y as i32);
                                    let i = ((y * w + x) * 4) as usize;
                                    rgba[i] = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 1] = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 2] = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                                    rgba[i + 3] = (c[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                                }
                            }
                            results.push(LayerThumbnail { width: w, height: h, rgba });
                        }
                    }
                }
            }
        }
        Ok(results)
    }

    /// 60 FPS live proxy preview for Light & Distort effects (`lensFlare`, `lensBlur`, `wave`, `spherize`, `twirl`).
    pub fn update_proxy_light_distort(
        &self,
        kind: String,
        amount: f32,
        detail: f32,
        param_x: f32,
        param_y: f32,
        variant: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        if let Some((cmd, params)) = build_light_distort_cmd(&kind, amount, detail, param_x, param_y, &variant, proxy.scale) {
            let _ = execute_filter_cmd_with_target(&mut ps, all_layers, cmd, params, None);
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits a Light & Distort effect once at full resolution (undoable).
    pub fn apply_light_distort(
        &self,
        kind: String,
        amount: f32,
        detail: f32,
        param_x: f32,
        param_y: f32,
        variant: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let Some((cmd, params)) = build_light_distort_cmd(&kind, amount, detail, param_x, param_y, &variant, 1.0) else {
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        };
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(&mut guard.session, all_layers, cmd, params, Some("Işık ve Bozulma"))?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 3D Vanishing Point (`filter.vanishingPoint`) supporting perspective planes, tear-off planes, layer paste & 3D clone.
    /// Live proxy preview for 3D Vanishing Point (`filter.vanishingPoint`), scaling corners & clone coords into proxy space.
    pub fn update_proxy_vanishing_point(&self, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0) as f64;

        // Scale plane corners into proxy pixel space
        if let Some(planes) = params.get_mut("planes").and_then(Value::as_array_mut) {
            for pl in planes.iter_mut() {
                if let Some(corners) = pl.get_mut("corners").and_then(Value::as_array_mut) {
                    for c in corners.iter_mut() {
                        if let Some(xy) = c.as_array_mut() {
                            if xy.len() == 2 {
                                if let (Some(x), Some(y)) = (xy[0].as_f64(), xy[1].as_f64()) {
                                    xy[0] = json!(x * scale);
                                    xy[1] = json!(y * scale);
                                }
                            }
                        }
                    }
                }
            }
        }
        // Scale 3D clone source, points, and brush size into proxy pixel space
        if let Some(clones) = params.get_mut("clone").and_then(Value::as_array_mut) {
            for cl in clones.iter_mut() {
                if let Some(src) = cl.get_mut("source").and_then(Value::as_array_mut) {
                    if src.len() == 2 {
                        if let (Some(x), Some(y)) = (src[0].as_f64(), src[1].as_f64()) {
                            src[0] = json!(x * scale);
                            src[1] = json!(y * scale);
                        }
                    }
                }
                if let Some(pts) = cl.get_mut("points").and_then(Value::as_array_mut) {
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
                if let Some(sz) = cl.get("size").and_then(Value::as_f64) {
                    cl["size"] = json!((sz * scale).max(1.0));
                }
            }
        }

        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut fresh = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
            let _ = execute_filter_cmd_with_target(&mut fresh, all_layers, "filter.vanishingPoint", params, None);
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_vanishing_point_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("filter.vanishingPoint", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_color_to_alpha_pro(
        &self,
        color_hex: String,
        trans_thresh: f32,
        opac_thresh: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let params = json!({
            "color": color_hex,
            "transparencyThreshold": f64::from(trans_thresh.clamp(0.0, 0.98)),
            "opacityThreshold": f64::from(opac_thresh.clamp(0.02, 1.0))
        });
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut fresh = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
            let _ = execute_filter_cmd_with_target(&mut fresh, all_layers, "filter.other.colorToAlpha", params, None);
            proxy.session = fresh;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_color_to_alpha_pro(
        &self,
        color_hex: String,
        trans_thresh: f32,
        opac_thresh: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let params = json!({
            "color": color_hex,
            "transparencyThreshold": f64::from(trans_thresh.clamp(0.0, 0.98)),
            "opacityThreshold": f64::from(opac_thresh.clamp(0.02, 1.0))
        });
        guard
            .session
            .execute("filter.other.colorToAlpha", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_frequency_separation_pro(
        &self,
        radius_px: f32,
        preview_mode: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            if proxy.tilt_base_rgba.is_none() {
                proxy.tilt_base_rgba = Some(extract_proxy_target_rgba(proxy, active_id, all_layers));
            }
            let (doc_w, doc_h, ref orig) = *proxy.tilt_base_rgba.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;
            let rad = (radius_px * scale).round().clamp(1.0, 32.0) as usize;
            let need_blur = match &proxy.fs_blur_cache {
                Some((cr, _)) => *cr != rad,
                None => true,
            };
            if need_blur {
                let mut low = orig.clone();
                box_blur_rgba_f32(&mut low, doc_w, doc_h, rad);
                box_blur_rgba_f32(&mut low, doc_w, doc_h, (rad / 2).max(1));
                proxy.fs_blur_cache = Some((rad, low));
            }
            let (_, ref low) = *proxy.fs_blur_cache.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;
            let n = doc_w * doc_h;
            let mut out_u8 = vec![0u8; n * 4];
            match preview_mode.as_str() {
                "low" => {
                    for i in 0..n {
                        let o = i * 4;
                        out_u8[o]     = (low[i][0].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 1] = (low[i][1].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 2] = (low[i][2].clamp(0.0, 1.0) * 255.0).round() as u8;
                        out_u8[o + 3] = (orig[i][3].clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
                "high" => {
                    for i in 0..n {
                        let o = i * 4;
                        for c in 0..3 {
                            let hval = (0.5 + (orig[i][c] - low[i][c]) * 0.5).clamp(0.0, 1.0);
                            out_u8[o + c] = (hval * 255.0).round() as u8;
                        }
                        out_u8[o + 3] = (orig[i][3].clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
                _ => {
                    // Real low + high LinearLight reconstruction (with subtle high-pass detail visibility)
                    for i in 0..n {
                        let o = i * 4;
                        for c in 0..3 {
                            let lval = low[i][c].clamp(0.0, 1.0);
                            let hval = (0.5 + (orig[i][c] - lval) * 0.5).clamp(0.0, 1.0);
                            // LinearLight(low, high) = low + 2 * high - 1
                            let combined = (lval + 2.0 * hval - 1.0).clamp(0.0, 1.0);
                            out_u8[o + c] = (combined * 255.0).round() as u8;
                        }
                        out_u8[o + 3] = (orig[i][3].clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
            }
            let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
            let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
            let surf = Surface::from_interleaved(fmt, rect, &out_u8);
            write_proxy_target_surface(proxy, active_id, all_layers, surf, "FS Preview");
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_frequency_separation_pro(
        &self,
        radius_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_frequency_separation_on_session(
            &mut guard.session,
            radius_px,
            "combined",
            true,
            "Frekans Ayrıştırma",
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn timeline_info_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("timeline.info", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn timeline_create_pro(&self, duration: u32, fps: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let d = duration.clamp(1, 300) as u64;
        let f = fps.clamp(1.0, 60.0);
        let val = guard
            .session
            .execute("timeline.create", json!({ "duration": d, "fps": f }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn timeline_set_props_pro(&self, duration: u32, fps: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let d = duration.clamp(1, 300) as u64;
        let f = fps.clamp(1.0, 60.0);
        let val = guard
            .session
            .execute("timeline.setProps", json!({ "duration": d, "fps": f }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn timeline_delete_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("timeline.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn timeline_set_frame_pro(
        &self,
        frame: u32,
        sync_layer_visibility: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let _ = guard.session.execute("timeline.setFrame", json!({ "frame": frame as u64 }));
        if sync_layer_visibility {
            let mut new_active: Option<LayerId> = None;
            if let Some(ds) = guard.session.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                let count = doc.layers.len();
                if count > 0 {
                    let target_idx = (frame as usize) % count;
                    for (idx, layer) in doc.layers.iter_mut().enumerate() {
                        layer.visible = idx == target_idx;
                    }
                    new_active = Some(doc.layers[target_idx].id);
                }
            }
            if new_active.is_some() {
                guard.session.set_active_layer(new_active);
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_tilt_iris_pro(
        &self,
        mode: String,
        cx: f32,
        cy: f32,
        radius_x: f32,
        radius_y: f32,
        angle_deg: f32,
        blur_px: f32,
        feather: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        // Fast 384px interactive proxy + cached separable blur for 60 FPS handle & slider response
        ensure_proxy_preview_sized_locked(&mut guard, 384)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            if proxy.tilt_base_rgba.is_none() {
                proxy.tilt_base_rgba = Some(extract_proxy_target_rgba(proxy, active_id, all_layers));
            }
            let (w, h, ref sharp) = *proxy.tilt_base_rgba.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;
            let rad = ((blur_px * scale).round() as usize).clamp(1, 32);
            let need_reblur = match &proxy.tilt_blur_cache {
                Some((cached_rad, _)) => *cached_rad != rad,
                None => true,
            };
            if need_reblur {
                let mut blurred = sharp.clone();
                box_blur_rgba_f32(&mut blurred, w, h, rad);
                box_blur_rgba_f32(&mut blurred, w, h, (rad / 2).max(1));
                proxy.tilt_blur_cache = Some((rad, blurred));
            }
            let (_, ref blurred) = *proxy.tilt_blur_cache.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() })?;

            let scx = cx * scale;
            let scy = cy * scale;
            let rx = (radius_x * scale).max(6.0);
            let ry = (radius_y * scale).max(6.0);
            let fth = feather.clamp(0.05, 1.0);
            let inner = (1.0 - fth).clamp(0.0, 0.96);
            let inv_band = 1.0 / (1.0 - inner).max(0.04);
            let ang = angle_deg.to_radians();
            let cos_a = ang.cos();
            let sin_a = ang.sin();
            let is_iris = mode == "irisBlur";

            let mut out_u8 = vec![0u8; w * h * 4];
            for y in 0..h {
                let dy = y as f32 + 0.5 - scy;
                let row = y * w;
                for x in 0..w {
                    let dx = x as f32 + 0.5 - scx;
                    let d = if is_iris {
                        let lx = (dx * cos_a + dy * sin_a) / rx;
                        let ly = (-dx * sin_a + dy * cos_a) / ry;
                        (lx * lx + ly * ly).sqrt()
                    } else {
                        let perp = (-dx * sin_a + dy * cos_a).abs();
                        perp / ry
                    };
                    let t = smoothstep01((d - inner) * inv_band);
                    let idx = row + x;
                    let sp = sharp[idx];
                    let bp = blurred[idx];
                    let inv_t = 1.0 - t;
                    let o = idx * 4;
                    out_u8[o]     = ((sp[0] * inv_t + bp[0] * t).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 1] = ((sp[1] * inv_t + bp[1] * t).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 2] = ((sp[2] * inv_t + bp[2] * t).clamp(0.0, 1.0) * 255.0).round() as u8;
                    out_u8[o + 3] = ((sp[3] * inv_t + bp[3] * t).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
            let rect = Rect::new(0, 0, w as i32, h as i32);
            let surf = Surface::from_interleaved(fmt, rect, &out_u8);
            write_proxy_target_surface(proxy, active_id, all_layers, surf, "DOF Preview");
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_tilt_iris_pro(
        &self,
        mode: String,
        cx: f32,
        cy: f32,
        radius_x: f32,
        radius_y: f32,
        angle_deg: f32,
        blur_px: f32,
        feather: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let cmd = if mode == "irisBlur" { "filter.blurGallery.irisBlur" } else { "filter.blurGallery.tiltShift" };
        let params = json!({
            "x": f64::from(cx),
            "y": f64::from(cy),
            "radiusX": f64::from(radius_x).max(8.0),
            "radiusY": f64::from(radius_y).max(8.0),
            "angle": f64::from(angle_deg),
            "blur": f64::from(blur_px).clamp(1.0, 100.0),
            "feather": f64::from(feather.clamp(0.05, 1.0))
        });
        execute_filter_cmd_with_target(&mut guard.session, all_layers, cmd, params, Some("Alan Derinliği"))?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Extracts dominant HEX colors (#RRGGBB) from the active document via fast k-means quantization.
    pub fn extract_dominant_palette(&self, count: u32) -> Result<Vec<String>, EngineError> {
        let k = (count.clamp(3, 8)) as usize;
        let real_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            Arc::clone(ds.doc())
        };
        let mut ps = Session::new();
        ps.add_document((*real_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute("image.imageSize", json!({ "width": 48, "height": 48, "resample": "bilinear" }));
        let _ = ps.execute("layer.flattenImage", json!({}));
        let ds = ps.active().ok_or(EngineError::NoActiveDocument)?;
        let out_doc = ds.doc();
        let mut samples: Vec<[f32; 3]> = Vec::new();
        if let Some(layer) = out_doc.layers.iter().rev().find(|l| l.visible) {
            if let LayerContent::Raster(surf) = &layer.content {
                let w = out_doc.size.width.max(1);
                let h = out_doc.size.height.max(1);
                for y in 0..h {
                    for x in 0..w {
                        let p = surf.rgba(x as i32, y as i32);
                        if p[3] > 0.25 {
                            samples.push([
                                p[0].clamp(0.0, 1.0) * 255.0,
                                p[1].clamp(0.0, 1.0) * 255.0,
                                p[2].clamp(0.0, 1.0) * 255.0,
                            ]);
                        }
                    }
                }
            }
        }
        if samples.is_empty() {
            return Ok(vec!["#181A20".into(), "#F59E0B".into(), "#F3F4F6".into()]);
        }
        let step = (samples.len() / k).max(1);
        let mut centroids: Vec<[f32; 3]> = (0..k)
            .map(|i| samples[(i * step).min(samples.len() - 1)])
            .collect();
        let mut counts = vec![0usize; k];
        for _ in 0..8 {
            let mut sums = vec![[0.0f32; 3]; k];
            counts.fill(0);
            for s in &samples {
                let mut best = 0usize;
                let mut best_d = f32::MAX;
                for (ci, c) in centroids.iter().enumerate() {
                    let dr = s[0] - c[0];
                    let dg = s[1] - c[1];
                    let db = s[2] - c[2];
                    let d = dr * dr + dg * dg + db * db;
                    if d < best_d {
                        best_d = d;
                        best = ci;
                    }
                }
                sums[best][0] += s[0];
                sums[best][1] += s[1];
                sums[best][2] += s[2];
                counts[best] += 1;
            }
            for ci in 0..k {
                if counts[ci] > 0 {
                    let inv = 1.0 / counts[ci] as f32;
                    centroids[ci] = [sums[ci][0] * inv, sums[ci][1] * inv, sums[ci][2] * inv];
                }
            }
        }
        let mut ranked: Vec<(usize, [f32; 3])> = counts.into_iter().zip(centroids.into_iter()).collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0));
        let mut out = Vec::new();
        for (_, c) in ranked {
            let hex = format!(
                "#{:02X}{:02X}{:02X}",
                c[0].round().clamp(0.0, 255.0) as u8,
                c[1].round().clamp(0.0, 255.0) as u8,
                c[2].round().clamp(0.0, 255.0) as u8
            );
            if !out.contains(&hex) {
                out.push(hex);
            }
        }
        Ok(out)
    }

    /// Runs a single Macro/Recipe PhotoCraft command step on the active document.
    pub fn run_macro_step(&self, cmd_id: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let params: Value = serde_json::from_str(&params_json).unwrap_or_else(|_| json!({}));
        guard
            .session
            .execute(&cmd_id, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_proxy_quality(&self, max_dim: u32) {
        let mut guard = self.core.lock();
        let clamped = max_dim.clamp(256, 1536);
        if guard.proxy_max_dim != clamped {
            guard.proxy_max_dim = clamped;
            guard.proxy_preview = None;
            guard.mark_full_dirty();
        }
    }

    /// Creates a single native PhotoCraft adjustment layer with final slider values (called once on Uygula after 60 FPS GPU preview).
    pub fn apply_adjustment_once(&self, kind: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = if params_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params_json)
                .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?
        };
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.live_stroke = None;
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

    /// Parses a real Adobe Lightroom / Camera Raw `.xmp` preset file directly into slider values.
    pub fn parse_xmp_preset_bytes(&self, bytes: Vec<u8>) -> Result<CameraRawPresetValues, EngineError> {
        let mut cr = photocraft_algo::camera_raw::CameraRaw::default();
        photocraft_io::camera_raw_xmp::load(&mut cr, &bytes)
            .map_err(|e| EngineError::IoFailed { detail: e })?;
        Ok(CameraRawPresetValues {
            exposure: cr.exposure,
            contrast: cr.contrast,
            highlights: cr.highlights,
            shadows: cr.shadows,
            whites: cr.whites,
            blacks: cr.blacks,
            temperature: cr.temperature,
            tint: cr.tint,
            vibrance: cr.vibrance,
            saturation: cr.saturation,
            texture: cr.texture,
            clarity: cr.clarity,
            dehaze: cr.dehaze,
            sharpen_amount: cr.sharpen_amount,
            noise_luminance: cr.noise_luminance,
            noise_color: cr.noise_color,
            grade_shadow_hue: cr.grade_shadows.hue,
            grade_shadow_sat: cr.grade_shadows.sat,
            grade_mid_hue: cr.grade_midtones.hue,
            grade_mid_sat: cr.grade_midtones.sat,
            grade_high_hue: cr.grade_highlights.hue,
            grade_high_sat: cr.grade_highlights.sat,
            cal_red_hue: cr.calibration_hue[0],
            cal_red_sat: cr.calibration_sat[0],
            cal_green_hue: cr.calibration_hue[1],
            cal_green_sat: cr.calibration_sat[1],
            cal_blue_hue: cr.calibration_hue[2],
            cal_blue_sat: cr.calibration_sat[2],
            vignette_amount: cr.vignette_amount,
            grain_amount: cr.grain_amount,
        })
    }

    /// Live 60 FPS proxy preview for Lens Correction (`filter.lensCorrection`).
    pub fn update_proxy_lens_correction(
        &self,
        distortion: f32,
        vignette_amount: f32,
        red_cyan: f32,
        blue_yellow: f32,
        vertical: f32,
        horizontal: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let _ = execute_filter_cmd_with_target(
            &mut ps,
            all_layers,
            "filter.lensCorrection",
            json!({
                "distortion": distortion.clamp(-100.0, 100.0) as f64,
                "vignetteAmount": vignette_amount.clamp(-100.0, 100.0) as f64,
                "redCyan": red_cyan.clamp(-100.0, 100.0) as f64,
                "blueYellow": blue_yellow.clamp(-100.0, 100.0) as f64,
                "vertical": vertical.clamp(-100.0, 100.0) as f64,
                "horizontal": horizontal.clamp(-100.0, 100.0) as f64
            }),
            None,
        );
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits Lens Correction (`filter.lensCorrection`) in 1 clean Undo step.
    pub fn apply_lens_correction(
        &self,
        distortion: f32,
        vignette_amount: f32,
        red_cyan: f32,
        blue_yellow: f32,
        vertical: f32,
        horizontal: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.lensCorrection",
            json!({
                "distortion": distortion.clamp(-100.0, 100.0) as f64,
                "vignetteAmount": vignette_amount.clamp(-100.0, 100.0) as f64,
                "redCyan": red_cyan.clamp(-100.0, 100.0) as f64,
                "blueYellow": blue_yellow.clamp(-100.0, 100.0) as f64,
                "vertical": vertical.clamp(-100.0, 100.0) as f64,
                "horizontal": horizontal.clamp(-100.0, 100.0) as f64
            }),
            Some("Lens Düzeltme"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Live 60 FPS proxy preview for imported `.cube` / `.3dl` / `.look` 3D LUT file.
    pub fn update_proxy_color_lookup(&self, file_name: String, lut_text: String, opacity: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, true);
        if let Ok(out) = ps.execute(
            "layer.newAdjustmentLayer.colorLookup",
            json!({ "data": lut_text, "fileName": file_name, "lutFormat": "auto" }),
        ) {
            apply_adjustment_clipping_if_single(&mut ps, all_layers);
            if let Some(lid) = out.get("layer").and_then(Value::as_u64) {
                let _ = ps.execute(
                    "layer.setProps",
                    json!({ "layer": lid, "opacity": opacity.clamp(0.0, 1.0) }),
                );
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_builtin_color_lookup(&self, look_id: String, opacity: f32) -> Result<(), EngineError> {
        let lid_str = look_id.trim();
        if lid_str.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, true);
        if let Ok(out) = ps.execute(
            "layer.newAdjustmentLayer.colorLookup",
            json!({ "lut": lid_str }),
        ) {
            apply_adjustment_clipping_if_single(&mut ps, all_layers);
            if let Some(lid) = out.get("layer").and_then(Value::as_u64) {
                let _ = ps.execute(
                    "layer.setProps",
                    json!({ "layer": lid, "opacity": opacity.clamp(0.0, 1.0) as f64 }),
                );
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits an imported `.cube` / `.3dl` / `.look` 3D LUT as a non-destructive Color Lookup adjustment layer.
    pub fn apply_color_lookup(&self, file_name: String, lut_text: String, opacity: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        prepare_commit_target_for_adjustment(&mut guard.session, all_layers);
        let out = guard
            .session
            .execute(
                "layer.newAdjustmentLayer.colorLookup",
                json!({ "data": lut_text, "fileName": file_name, "lutFormat": "auto" }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        apply_adjustment_clipping_if_single(&mut guard.session, all_layers);
        if let Some(lid) = out.get("layer").and_then(Value::as_u64) {
            if let Some(ds) = guard.session.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                if let Some(l) = doc.layers.iter_mut().find(|l| l.id.0 == lid) {
                    l.opacity = opacity.clamp(0.0, 1.0);
                }
            }
        }
        collapse_history_since(&mut guard.session, before_past, Some("3D LUT"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_color_range(
        &self,
        preset: String,
        color_hex: String,
        fuzziness: f32,
        invert: bool,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let valid_preset = match preset.as_str() {
            "sampledColors" | "reds" | "yellows" | "greens" | "cyans" | "blues" | "magentas"
            | "highlights" | "midtones" | "shadows" | "skinTones" | "outOfGamut" => preset.as_str(),
            _ => "sampledColors",
        };
        let mut params = json!({
            "select": valid_preset,
            "fuzziness": fuzziness.clamp(0.0, 200.0) as f64,
            "invert": invert,
            "sampleAllLayers": sample_all_layers,
            "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
        });
        if valid_preset == "sampledColors" && !color_hex.trim().is_empty() {
            params["color"] = json!(color_hex.trim());
        }
        let _ = ps.execute("select.colorRange", params);
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }

    pub fn update_proxy_focus_area(
        &self,
        range_pct: f32,
        noise_pct: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute(
            "select.focusArea",
            json!({
                "range": (range_pct / 100.0).clamp(0.0, 1.0) as f64,
                "noise": (noise_pct / 100.0).clamp(0.0, 1.0) as f64,
                "sampleAllLayers": sample_all_layers,
                "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
            }),
        );
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }

    pub fn update_proxy_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        interpolation: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        if style != "none" {
            let _ = ps.execute(
                "edit.transform.warp",
                json!({
                    "style": style,
                    "bend": bend.clamp(-100.0, 100.0) as f64,
                    "hDistort": h_distort.clamp(-100.0, 100.0) as f64,
                    "vDistort": v_distort.clamp(-100.0, 100.0) as f64,
                    "vertical": vertical,
                    "interpolation": interpolation
                }),
            );
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        interpolation: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        if style != "none" {
            guard.session.execute(
                "edit.transform.warp",
                json!({
                    "style": style,
                    "bend": bend.clamp(-100.0, 100.0) as f64,
                    "hDistort": h_distort.clamp(-100.0, 100.0) as f64,
                    "vDistort": v_distort.clamp(-100.0, 100.0) as f64,
                    "vertical": vertical,
                    "interpolation": interpolation
                }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn reveal_all_canvas(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute("image.revealAll", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_rotate_arbitrary(&self, angle_deg: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        if angle_deg.abs() > 0.05 {
            let _ = ps.execute(
                "image.rotation.arbitrary",
                json!({ "angle": angle_deg.clamp(-180.0, 180.0) as f64 }),
            );
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn update_proxy_fade_last_edit(&self, opacity_pct: f32, blend_mode: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        // Run live fade preview by cloning the full current session's active document + previous state via undo/redo check
        let has_prev = guard.session.active().map(|ds| ds.history.past_len() > 0).unwrap_or(false);
        if !has_prev {
            return Ok(());
        }
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let cur_proxy_doc = guard.proxy_preview.as_ref().ok_or(EngineError::NoActiveDocument)?.base_doc.as_ref().clone();
        // Temporarily step back 1 state on real session, snapshot downscaled prev doc, then step forward 1 state
        let prev_doc_opt = if guard.session.execute("edit.undo", json!({})).is_ok() {
            let d = guard.session.active().map(|ds| (**ds.doc()).clone());
            let _ = guard.session.execute("edit.redo", json!({}));
            d
        } else {
            None
        };
        let Some(prev_full_doc) = prev_doc_opt else {
            return Ok(());
        };
        let pw = cur_proxy_doc.size.width.max(1);
        let ph = cur_proxy_doc.size.height.max(1);
        let mut prev_s = Session::new();
        let _ = prev_s.open_document(prev_full_doc, None);
        if prev_s.active().map(|ds| ds.doc().size.width != pw || ds.doc().size.height != ph).unwrap_or(false) {
            let _ = prev_s.execute("image.imageSize", json!({ "width": pw, "height": ph, "resample": "bilinear" }));
        }
        let prev_flat = prev_s.active().map(|ds| photocraft_compose::flatten(ds.doc())).ok_or(EngineError::NoActiveDocument)?;
        let cur_flat = photocraft_compose::flatten(&cur_proxy_doc);
        let alpha = (opacity_pct / 100.0).clamp(0.0, 1.0);
        let mode = blend_mode.as_str();
        let mut out_rgba = Vec::with_capacity((pw * ph * 4) as usize);
        for (p, c) in prev_flat.px.iter().zip(cur_flat.px.iter()) {
            let blend_chan = |b: f32, f: f32| -> f32 {
                match mode {
                    "multiply" => b * f,
                    "screen" => 1.0 - (1.0 - b) * (1.0 - f),
                    "overlay" => if b < 0.5 { 2.0 * b * f } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - f) },
                    "softLight" => (1.0 - 2.0 * f) * b * b + 2.0 * f * b,
                    _ => f,
                }
            };
            let r = (p[0] * (1.0 - alpha) + blend_chan(p[0], c[0]) * alpha).clamp(0.0, 1.0);
            let g = (p[1] * (1.0 - alpha) + blend_chan(p[1], c[1]) * alpha).clamp(0.0, 1.0);
            let b = (p[2] * (1.0 - alpha) + blend_chan(p[2], c[2]) * alpha).clamp(0.0, 1.0);
            let a = (p[3] * (1.0 - alpha) + c[3] * alpha).clamp(0.0, 1.0);
            out_rgba.push((r * 255.0).round() as u8);
            out_rgba.push((g * 255.0).round() as u8);
            out_rgba.push((b * 255.0).round() as u8);
            out_rgba.push((a * 255.0).round() as u8);
        }
        let surf = Surface::from_interleaved(PixelFormat::RGBA8, Rect::new(0, 0, pw as i32, ph as i32), &out_rgba);
        let mut out_doc = Document::new("Fade Preview", Size::new(pw, ph), ColorMode::Rgb, SampleType::U8);
        out_doc.layers.push(Layer::new("Fade", LayerContent::Raster(surf)));
        let mut ps = Session::new();
        let _ = ps.open_document(out_doc, None);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            proxy.session = ps;
            proxy.selection_only = false;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_fade_last_edit(&self, opacity_pct: f32, blend_mode: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "edit.fade",
            json!({
                "opacity": opacity_pct.clamp(0.0, 100.0) as f64,
                "mode": blend_mode
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_filter_pro(&self, cmd_id: String, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let (render_ox, render_oy, render_scale) = extract_render_transform_params(&cmd_id, &mut params);
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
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
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_filter_pro(&self, cmd_id: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let (render_ox, render_oy, render_scale) = extract_render_transform_params(&cmd_id, &mut params);
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        execute_filter_cmd_with_target(&mut guard.session, all_layers, &cmd_id, params, None)?;
        if render_ox.abs() > 1e-4 || render_oy.abs() > 1e-4 || (render_scale - 1.0).abs() > 1e-3 {
            apply_render_transform_if_needed(&mut guard.session, render_ox, render_oy, render_scale);
            collapse_history_since(&mut guard.session, before_past, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Returns the canonical upstream Filter Gallery catalogue JSON for all 47 artistic filters
    /// directly from `photocraft_algo::GalleryFilter::ALL` (key, name, category, command, params, usesColours).
    pub fn get_art_filter_gallery_catalog_json(&self) -> Result<String, EngineError> {
        let filters: Vec<Value> = photocraft_algo::GalleryFilter::ALL
            .iter()
            .map(|f| {
                json!({
                    "key": f.key(),
                    "name": f.name(),
                    "category": f.category(),
                    "command": f.command_id(),
                    "params": f.params_doc(),
                    "usesColours": f.uses_colours(),
                })
            })
            .collect();
        let catalog = json!({
            "categories": photocraft_algo::GALLERY_CATEGORIES,
            "filters": filters,
        });
        serde_json::to_string(&catalog)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub fn fit_active_frame_content(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let m = if mode == "frameToContent" { "frameToContent" } else { "contentToFrame" };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.frame.fit", json!({ "mode": m }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_swatches_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("swatches.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn add_swatch_pro(
        &self,
        name: String,
        color_hex: String,
        group: String,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = json!({ "color": color_hex.trim() });
        if !name.trim().is_empty() {
            params["name"] = json!(name.trim());
        }
        if !group.trim().is_empty() {
            params["group"] = json!(group.trim());
        }
        let val = guard
            .session
            .execute("swatches.add", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_list_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_get_json(&self, action_name: String) -> Result<String, EngineError> {
        let nm = action_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Eylem adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.get", json!({ "action": nm }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_record_start(
        &self,
        name: String,
        set_name: String,
        allow_tools: bool,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("actions.allowToolRecording", json!({ "enabled": allow_tools }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut params = serde_json::Map::new();
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        if !set_name.trim().is_empty() {
            params.insert("set".into(), json!(set_name.trim()));
        }
        let val = guard
            .session
            .execute("actions.record", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_record_stop(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.stop", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_play(
        &self,
        action_name: String,
        from_step: i32,
        single_history_state: bool,
    ) -> Result<String, EngineError> {
        let nm = action_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Oynatılacak eylem adı boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("actions.setHistory", json!({ "singleState": single_history_state }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut params = serde_json::Map::new();
        params.insert("action".into(), json!(nm));
        if from_step > 0 {
            params.insert("from".into(), json!(from_step as u32));
        }
        let val = guard
            .session
            .execute("actions.play", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn actions_toggle_step(&self, action_name: String, step_index: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.toggle", json!({ "action": action_name.trim(), "step": step_index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_delete(&self, action_name: String, step_index: i32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let params = if step_index >= 0 {
            json!({ "action": action_name.trim(), "step": step_index as u32 })
        } else {
            json!({ "action": action_name.trim() })
        };
        let val = guard
            .session
            .execute("actions.delete", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_rename(&self, action_name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.rename", json!({ "action": action_name.trim(), "name": new_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_new_set(&self, set_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let params = if set_name.trim().is_empty() {
            json!({})
        } else {
            json!({ "name": set_name.trim() })
        };
        let val = guard
            .session
            .execute("actions.newSet", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn detect_faces_json(
        &self,
        min_score: f32,
        sample_all_layers: bool,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "image.detectFaces",
                json!({
                    "minScore": min_score.clamp(0.05, 0.99) as f64,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn update_proxy_face_portrait_pro(
        &self,
        face_rect: Vec<f32>,
        landmarks: Vec<f32>,
        skin_smooth: f32,
        eye_bright: f32,
        teeth_whiten: f32,
        face_light: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        if skin_smooth < 0.5 && eye_bright < 0.5 && teeth_whiten < 0.5 && face_light < 0.5 {
            if let Some(proxy) = guard.proxy_preview.as_mut() {
                proxy.session = prepare_proxy_session_for_target(proxy, active_id, false, true);
            }
            guard.mark_full_dirty();
            return Ok(());
        }
        if face_rect.len() < 4 || landmarks.len() < 10 {
            return Err(EngineError::InvalidParams {
                detail: "Geçerli yüz kutusu ve 5 anatomik nokta gerekli".into(),
            });
        }
        let s_skin = (skin_smooth / 100.0).clamp(0.0, 1.0);
        let s_eye = (eye_bright / 100.0).clamp(0.0, 1.0);
        let s_teeth = (teeth_whiten / 100.0).clamp(0.0, 1.0);
        let s_light = (face_light / 100.0).clamp(0.0, 1.0);

        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let sc = proxy.scale;
        let scaled_rect: Vec<f32> = face_rect.iter().map(|v| *v * sc).collect();
        let scaled_lm: Vec<f32> = landmarks.iter().map(|v| *v * sc).collect();
        let (_roi, retouch_surf) = compute_face_portrait_surface_parallel(
            &proxy.base_doc,
            &scaled_rect,
            &scaled_lm,
            s_skin,
            s_eye,
            s_teeth,
            s_light,
        )?;
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, false, true);
        let _ = ps.edit("Yüz Portre Önizleme", |doc, active| {
            let layer = Layer::new("Yüz Portre Rötuşu", LayerContent::Raster(retouch_surf.clone()));
            let new_id = layer.id;
            doc.layers.push(layer);
            *active = Some(new_id);
            Ok(())
        });
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_face_portrait_pro(
        &self,
        face_rect: Vec<f32>,
        landmarks: Vec<f32>,
        skin_smooth: f32,
        eye_bright: f32,
        teeth_whiten: f32,
        face_light: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if face_rect.len() < 4 || landmarks.len() < 10 {
            return Err(EngineError::InvalidParams {
                detail: "Geçerli yüz kutusu ve 5 anatomik nokta gerekli".into(),
            });
        }
        let s_skin = (skin_smooth / 100.0).clamp(0.0, 1.0);
        let s_eye = (eye_bright / 100.0).clamp(0.0, 1.0);
        let s_teeth = (teeth_whiten / 100.0).clamp(0.0, 1.0);
        let s_light = (face_light / 100.0).clamp(0.0, 1.0);
        if s_skin < 0.005 && s_eye < 0.005 && s_teeth < 0.005 && s_light < 0.005 {
            return Err(EngineError::InvalidParams {
                detail: "En az bir portre ayarı (Cilt, Göz, Diş veya Yüz Işığı) 0'dan büyük olmalı".into(),
            });
        }

        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let (_roi, retouch_surf) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            compute_face_portrait_surface_parallel(
                ds.doc(),
                &face_rect,
                &landmarks,
                s_skin,
                s_eye,
                s_teeth,
                s_light,
            )?
        };
        guard
            .session
            .edit("Yüz Portre Rötuşu", |doc, active| {
                let layer = Layer::new("Yüz Portre Rötuşu", LayerContent::Raster(retouch_surf.clone()));
                let new_id = layer.id;
                doc.layers.push(layer);
                *active = Some(new_id);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_dual_colors_pro(&self, fg_hex: String, bg_hex: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        if !fg_hex.trim().is_empty() {
            params.insert("foreground".into(), json!(fg_hex.trim()));
        }
        if !bg_hex.trim().is_empty() {
            params.insert("background".into(), json!(bg_hex.trim()));
        }
        guard
            .session
            .execute("tools.setColors", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let fg = rgba_to_hex_str(guard.session.tools.foreground);
        let bg = rgba_to_hex_str(guard.session.tools.background);
        Ok(json!({ "foreground": fg, "background": bg }).to_string())
    }

    pub fn swap_dual_colors_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("tools.swapColors", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let fg = rgba_to_hex_str(guard.session.tools.foreground);
        let bg = rgba_to_hex_str(guard.session.tools.background);
        Ok(json!({ "foreground": fg, "background": bg }).to_string())
    }

    pub fn default_dual_colors_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("tools.defaultColors", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let fg = rgba_to_hex_str(guard.session.tools.foreground);
        let bg = rgba_to_hex_str(guard.session.tools.background);
        Ok(json!({ "foreground": fg, "background": bg }).to_string())
    }

    pub fn quick_fill_pro(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.trim() {
            "fg" => "edit.fillForeground",
            "bg" => "edit.fillBackground",
            "fg_preserve" => "edit.fillForegroundPreserve",
            "bg_preserve" => "edit.fillBackgroundPreserve",
            "history" => "edit.fillHistory",
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Geçersiz dolgu modu: {other}"),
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

    pub fn black_white_auto_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("image.adjustments.blackWhite.auto", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_builtin_color_lookups_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("image.adjustments.colorLookup.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_builtin_color_lookup_pro(
        &self,
        look_id: String,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let lid_str = look_id.trim();
        if lid_str.is_empty() {
            return Err(EngineError::InvalidParams { detail: "LUT kimliği boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        prepare_commit_target_for_adjustment(&mut guard.session, all_layers);
        let out = guard
            .session
            .execute("layer.newAdjustmentLayer.colorLookup", json!({ "lut": lid_str }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        apply_adjustment_clipping_if_single(&mut guard.session, all_layers);
        if let Some(layer_id) = out.get("layer").and_then(Value::as_u64) {
            if let Err(e) = guard.session.execute(
                "layer.setProps",
                json!({ "layer": layer_id, "opacity": opacity.clamp(0.0, 1.0) as f64 }),
            ) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        collapse_history_since(&mut guard.session, before_past, Some("Yerleşik LUT"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn repeat_last_filter_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("filter.lastFilter", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Lock-free cancellation trigger — never blocks on `self.core.lock()` even during heavy CPU ops.
    pub fn request_cancel_pro(&self) {
        self.cancel_requested.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn cancel_active_jobs_pro(&self, job_id: Option<u64>) -> Result<String, EngineError> {
        // Always set the lock-free cancel flag first so any running heavy loop aborts immediately.
        self.cancel_requested.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(mut guard) = self.core.try_lock() {
            let had_proxy = guard.proxy_preview.take().is_some();
            let params = match job_id {
                Some(id) => json!({ "job": id }),
                None => json!({}),
            };
            let mut val = guard
                .session
                .execute("jobs.cancel", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            let existing = val.get("cancelled").and_then(Value::as_u64).unwrap_or(0);
            if had_proxy {
                val["cancelled"] = json!(existing + 1);
            }
            val["cancelFlagSet"] = json!(true);
            guard.mark_full_dirty();
            Ok(val.to_string())
        } else {
            // Core mutex is currently held by a heavy operation; lock-free cancel flag was set.
            Ok(json!({ "cancelled": 1, "cancelFlagSet": true, "deferred": true }).to_string())
        }
    }

    pub fn list_tool_presets_json(&self, tool_filter: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let params = if tool_filter.trim().is_empty() {
            json!({})
        } else {
            json!({ "tool": tool_filter.trim() })
        };
        let val = guard
            .session
            .execute("tool.presets.list", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn reset_tool_presets_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("tool.presets.reset", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_notes_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("notes.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn add_note_pro(
        &self,
        x: f32,
        y: f32,
        text: String,
        author: String,
        color_hex: String,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("x".into(), json!(x as f64));
        params.insert("y".into(), json!(y as f64));
        params.insert("text".into(), json!(text));
        params.insert("author".into(), json!(author.trim()));
        if !color_hex.trim().is_empty() {
            params.insert("color".into(), json!(color_hex.trim()));
        }
        let val = guard
            .session
            .execute("notes.add", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn update_note_pro(
        &self,
        index: u32,
        text: String,
        author: String,
        color_hex: String,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("index".into(), json!(index));
        params.insert("text".into(), json!(text));
        if !author.trim().is_empty() {
            params.insert("author".into(), json!(author.trim()));
        }
        if !color_hex.trim().is_empty() {
            params.insert("color".into(), json!(color_hex.trim()));
        }
        let val = guard
            .session
            .execute("notes.set", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn delete_note_pro(&self, index: Option<u32>) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let params = match index {
            Some(i) => json!({ "index": i }),
            None => json!({ "all": true }),
        };
        let val = guard
            .session
            .execute("notes.delete", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn list_variables_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("variables.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn define_variable_pro(
        &self,
        var_name: String,
        layer_id: u64,
        var_type: String,
    ) -> Result<String, EngineError> {
        let nm = var_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Değişken adı boş olamaz".into() });
        }
        let vt = match var_type.as_str() {
            "visibility" | "textReplacement" | "pixelReplacement" => var_type.as_str(),
            _ => "textReplacement",
        };
        let mut guard = self.core.lock();
        // Preserve existing defs and append/replace by name
        let cur = guard
            .session
            .execute("variables.list", json!({}))
            .unwrap_or_else(|_| json!({ "defs": [] }));
        let mut defs: Vec<Value> = cur
            .get("defs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|d| d.get("name").and_then(Value::as_str) != Some(nm))
            .collect();
        defs.push(json!({ "name": nm, "layer": layer_id, "type": vt }));
        let val = guard
            .session
            .execute("image.variables.define", json!({ "defs": defs }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_variable_dataset_pro(&self, dataset_name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("image.applyDataSet", json!({ "name": dataset_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_channels_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("channel.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn new_alpha_channel_pro(&self, name: String, from_selection: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut params = serde_json::Map::new();
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        params.insert("fill".into(), json!(if from_selection { "selection" } else { "black" }));
        guard
            .session
            .execute("channel.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn new_spot_channel_pro(
        &self,
        name: String,
        color_hex: String,
        solidity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut params = serde_json::Map::new();
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        params.insert("color".into(), json!(if color_hex.trim().is_empty() { "#FF0000" } else { color_hex.trim() }));
        params.insert("solidity".into(), json!(solidity.clamp(0.0, 100.0) as f64));
        params.insert("fromSelection".into(), json!(true));
        guard
            .session
            .execute("channel.newSpot", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_channel_pro(&self, channel_name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("channel.delete", json!({ "channel": channel_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn toggle_channel_visible_pro(&self, channel_name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("channel.setVisible", json!({ "channel": channel_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn split_channels_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let orig_idx = guard.session.active_index().ok_or(EngineError::NoActiveDocument)?;
        let needs_flatten = guard
            .session
            .active()
            .map(|ds| ds.doc().layers.len() > 1)
            .unwrap_or(false);
        if needs_flatten {
            // Preserve the user's original multi-layer tab completely untouched!
            let dup = guard
                .session
                .execute("history.newDocument", json!({ "name": "Kanal Ayırma Kopyası" }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            let dup_idx = dup
                .get("document")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .or_else(|| guard.session.active_index());
            if let Err(e) = guard.session.execute("layer.flattenImage", json!({})) {
                if let Some(di) = dup_idx {
                    let _ = guard.session.close(di);
                }
                let _ = guard.session.set_active(orig_idx);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            if let Err(e) = guard.session.execute("channel.split", json!({ "closeOriginal": true })) {
                if let Some(di) = dup_idx {
                    let _ = guard.session.close(di);
                }
                let _ = guard.session.set_active(orig_idx);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        } else {
            guard
                .session
                .execute("channel.split", json!({ "closeOriginal": false }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn convert_multichannel_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("image.mode.multichannel", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_trap_pro(&self, width_px: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("image.trap", json!({ "width": width_px.clamp(1, 20) }))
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
        guard.proxy_preview = None;
        guard
            .session
            .execute(
                "layer.smartObjects.warp",
                json!({
                    "style": style.trim(),
                    "bend": bend.clamp(-100.0, 100.0) as f64,
                    "hDistort": h_distort.clamp(-100.0, 100.0) as f64,
                    "vDistort": v_distort.clamp(-100.0, 100.0) as f64,
                    "vertical": vertical,
                    "interpolation": if interp.trim().is_empty() { "bicubic" } else { interp.trim() }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_swatch_pro(&self, swatch_name: String, group_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("swatch".into(), json!(swatch_name.trim()));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        let val = guard
            .session
            .execute("swatches.delete", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn reset_swatches_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("swatches.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    /// 60 FPS Live Proxy Preview for 8-Channel HSL Color Mixer (O(1) RAM, exact 1:1 parity with Uygula).
    pub fn update_proxy_hsl_mixer(
        &self,
        hsl_hue: Vec<f32>,
        hsl_sat: Vec<f32>,
        hsl_lum: Vec<f32>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        if all_layers {
            if let Ok(targets) = prepare_commit_targets_for_filter(&mut ps, true, true) {
                let _ = ps.edit("Proxy HSL", |doc, _| {
                    for tid in &targets {
                        run_hsl_mixer_on_doc(doc, *tid, &hsl_hue, &hsl_sat, &hsl_lum);
                    }
                    Ok(())
                });
            }
        } else if let Some(tid) = ps.active().and_then(|ds| ds.active_layer()) {
            let _ = ps.edit("Proxy HSL", |doc, _| {
                run_hsl_mixer_on_doc(doc, tid, &hsl_hue, &hsl_sat, &hsl_lum);
                Ok(())
            });
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits 8-Channel HSL Color Mixer once at full resolution (zero working-memory error even on 50MP photos).
    pub fn apply_hsl_mixer(
        &self,
        hsl_hue: Vec<f32>,
        hsl_sat: Vec<f32>,
        hsl_lum: Vec<f32>,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let prev_active = guard.session.active().and_then(|ds| ds.active_layer());
        let before_past = history_past_len(&guard.session);
        let targets = prepare_commit_targets_for_filter(&mut guard.session, all_layers, true)?;
        if let Err(e) = guard.session.edit("HSL Renk Mikseri", |doc, _| {
            for target_id in &targets {
                run_hsl_mixer_on_doc(doc, *target_id, &hsl_hue, &hsl_sat, &hsl_lum);
            }
            Ok(())
        }) {
            guard.session.set_active_layer(prev_active);
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        guard.session.set_active_layer(prev_active);
        collapse_history_since(&mut guard.session, before_past, Some("HSL Renk Mikseri"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_cast_shadow_pro(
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

    pub fn apply_cast_shadow_pro(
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

    pub fn update_proxy_light_wrap_pro(&self, radius_px: f32, strength: f32) -> Result<(), EngineError> {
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

    pub fn apply_light_wrap_pro(&self, radius_px: f32, strength: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        apply_light_wrap_on_session(&mut guard.session, radius_px, strength, "Işık Sarma")?;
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
        guard.proxy_preview = None;
        apply_local_light_mask_on_session(
            &mut guard.session, &mode, x0_norm, y0_norm, x1_norm, y1_norm,
            feather, invert, exposure, contrast, warmth, saturation, clarity,
            "Bölgesel Işık Maskesi",
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }
}
