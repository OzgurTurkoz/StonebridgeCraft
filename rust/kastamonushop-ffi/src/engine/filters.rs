use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_algo::{FilterParams, IrisPin};
use photocraft_raster::Surface;
use rayon::prelude::*;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError, LayerThumbnail};
use super::helpers::{buffer_to_rgba8_surface, collapse_history_since, collect_visible_content_layers, ellipse_mask, find_primary_photo_raster_layer, flatten_to_surface, has_visible_content_recursive, hide_layer_and_above_recursive, history_past_len, insert_layer_below_recursive, is_layer_effectively_editable, resolve_explicit_target_layer, rollback_history_to, safe_clamp_f32, safe_f32};
use super::proxy::{ensure_proxy_preview_heavy_locked, ensure_proxy_preview_locked, execute_filter_cmd_with_target, extract_proxy_target_rgba, prepare_proxy_session_for_target, run_proxy_camera_raw_gpu_or_cpu, warp_surface_fast_triangles, write_proxy_target_surface};

fn rgba_f32_to_surface_par(rgba: &[[f32; 4]], w: usize, h: usize) -> Surface {
    let n = w * h;
    let mut u8_buf = vec![0u8; n * 4];
    u8_buf.par_chunks_mut(4).enumerate().for_each(|(i, dst)| {
        let p = rgba.get(i).copied().unwrap_or([0.0; 4]);
        dst[0] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    });
    let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
    Surface::from_interleaved(fmt, Rect::new(0, 0, w as i32, h as i32), &u8_buf)
}

fn normalize_tilt_iris_geom(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    doc_w: f32,
    doc_h: f32,
) -> (f32, f32, f32, f32) {
    let cx = safe_f32(cx, 0.5);
    let cy = safe_f32(cy, 0.5);
    let rx = safe_f32(rx, 0.25);
    let ry = safe_f32(ry, 0.25);
    let dw = doc_w.max(1.0);
    let dh = doc_h.max(1.0);
    let is_pixel_space = (dw > 1.0 || dh > 1.0) && (cx > 1.0 || cy > 1.0 || rx > 1.0 || ry > 1.0);
    let (nx, ny, nrx, nry) = if is_pixel_space {
        let min_dim = dw.min(dh).max(1.0);
        (cx / dw, cy / dh, rx / min_dim, ry / min_dim)
    } else {
        (cx, cy, rx, ry)
    };
    (
        nx.clamp(0.0, 1.0),
        ny.clamp(0.0, 1.0),
        nrx.clamp(0.02, 1.0),
        nry.clamp(0.02, 1.0),
    )
}

fn build_tilt_iris_filter_params(
    mode: &str,
    cx: f32,
    cy: f32,
    radius_x: f32,
    radius_y: f32,
    angle_deg: f32,
    blur_px: f32,
    feather: f32,
    doc_w: f32,
    doc_h: f32,
) -> FilterParams {
    let (nx, ny, nrx, nry) = normalize_tilt_iris_geom(cx, cy, radius_x, radius_y, doc_w, doc_h);
    let blur = safe_clamp_f32(blur_px, 0.5, 100.0, 10.0);
    let ang = safe_clamp_f32(angle_deg, -180.0, 180.0, 0.0);
    let fth = safe_clamp_f32(feather, 0.05, 1.0, 0.5);
    if mode == "irisBlur" {
        FilterParams::IrisBlur {
            pins: vec![IrisPin {
                x: nx,
                y: ny,
                radius_x: nrx,
                radius_y: nry,
                angle: ang,
                roundness: 0.0,
                feather: (1.0 - fth).clamp(0.05, 0.95),
                blur,
            }],
        }
    } else {
        let focus = (nry * (1.0 - fth * 0.5)).clamp(0.02, 0.95);
        let transition = (nry * fth).clamp(0.04, 0.95);
        FilterParams::TiltShift {
            blur,
            center_x: nx,
            center_y: ny,
            angle: ang,
            focus,
            transition,
        }
    }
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

    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let base_surf = rgba_f32_to_surface_par(&orig, doc_w, doc_h);
    let rad = safe_clamp_f32(radius_px, 0.5, 40.0, 4.0);
    let low_surf = photocraft_algo::apply(
        &base_surf,
        &FilterParams::GaussianBlur { radius: rad },
        rect,
        rect,
        None,
    );
    let mut low = vec![[0.0f32; 4]; n];
    low_surf.read_rgba_into(rect, &mut low);

    let mut high_u8 = vec![0u8; n * 4];
    high_u8.par_chunks_mut(4).enumerate().for_each(|(i, dst)| {
        let op = orig[i];
        let lp = low[i];
        for c in 0..3 {
            let hval = (0.5 + (op[c] - lp[c]) * 0.5).clamp(0.0, 1.0);
            dst[c] = (hval * 255.0).round() as u8;
        }
        dst[3] = (op[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    });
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
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let area = Rect::new(0, 0, w as i32, h as i32);
        if !matches!(layer.content, LayerContent::Raster(_)) {
            return Err(EngineError::CommandFailed {
                detail: "Zemin gölgesi piksel katmanlarında çalışır".into(),
            });
        }
        let rgba = if layer.mask.is_some() {
            let buf = photocraft_compose::render_layer_in(doc, layer, area);
            let mut px = buf.into_px();
            px.resize(w * h, [0.0f32; 4]);
            px
        } else if let LayerContent::Raster(surf) = &layer.content {
            let mut px = vec![[0.0f32; 4]; w * h];
            surf.read_rgba_into(area, &mut px);
            px
        } else {
            vec![[0.0f32; 4]; w * h]
        };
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
    let mut shadow_u8 = vec![0u8; doc_w * doc_h * 4];
    shadow_u8
        .par_chunks_mut(doc_w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let dy = (y as f32) - (base_y + offset_y_px);
            if dy < 0.0 {
                return;
            }
            let src_yf = base_y - (dy / len_scale);
            let sy = src_yf.round() as isize;
            if sy < 0 || sy >= doc_h as isize {
                return;
            }
            let syu = sy as usize;
            let shift_x = dy * skew_x;
            let fade = 1.0 - (dy / ((doc_h as f32) * 0.85)).clamp(0.0, 0.65);
            for x in 0..doc_w {
                let sx = ((x as f32) - shift_x).round() as isize;
                if sx < 0 || sx >= doc_w as isize {
                    continue;
                }
                let a = src_rgba[syu * doc_w + (sx as usize)][3] * op * fade;
                if a > 0.001 {
                    row[x * 4 + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        });

    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let raw_surf = Surface::from_interleaved(PixelFormat::RGBA8, rect, &shadow_u8);
    let blur_rad = safe_clamp_f32(blur_px, 0.0, 48.0, 0.0);
    let rgba8_surf = if blur_rad > 0.05 {
        photocraft_algo::apply(
            &raw_surf,
            &FilterParams::GaussianBlur { radius: blur_rad },
            rect,
            rect,
            None,
        )
    } else {
        raw_surf
    };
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
        if !matches!(layer.content, LayerContent::Raster(_)) {
            return Err(EngineError::CommandFailed {
                detail: "Işık sarma piksel katmanlarında çalışır".into(),
            });
        }
        let w = doc.size.width.max(1) as usize;
        let h = doc.size.height.max(1) as usize;
        let area = Rect::new(0, 0, w as i32, h as i32);
        let fg = if layer.mask.is_some() {
            let buf = photocraft_compose::render_layer_in(doc, layer, area);
            let mut px = buf.into_px();
            px.resize(w * h, [0.0f32; 4]);
            px
        } else if let LayerContent::Raster(surf) = &layer.content {
            let mut px = vec![[0.0f32; 4]; w * h];
            surf.read_rgba_into(area, &mut px);
            px
        } else {
            vec![[0.0f32; 4]; w * h]
        };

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

    let rad = safe_clamp_f32(radius_px, 0.5, 48.0, 4.0);
    let strn = strength.clamp(0.0, 1.0);
    let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
    let n = doc_w * doc_h;

    let bg_surf = rgba_f32_to_surface_par(&bg_rgba, doc_w, doc_h);
    let bg_blur_surf = photocraft_algo::apply(
        &bg_surf,
        &FilterParams::GaussianBlur { radius: rad },
        rect,
        rect,
        None,
    );
    let mut bg_blur = vec![[0.0f32; 4]; n];
    bg_blur_surf.read_rgba_into(rect, &mut bg_blur);

    let alpha_only: Vec<[f32; 4]> = fg_rgba.iter().map(|p| [0.0, 0.0, 0.0, p[3]]).collect();
    let alpha_surf = rgba_f32_to_surface_par(&alpha_only, doc_w, doc_h);
    let alpha_blur_surf = photocraft_algo::apply(
        &alpha_surf,
        &FilterParams::GaussianBlur { radius: rad },
        rect,
        rect,
        None,
    );
    let mut alpha_blur = vec![[0.0f32; 4]; n];
    alpha_blur_surf.read_rgba_into(rect, &mut alpha_blur);

    let mut out_u8 = vec![0u8; n * 4];
    out_u8.par_chunks_mut(4).enumerate().for_each(|(i, dst)| {
        let fg = fg_rgba[i];
        let a = fg[3];
        if a <= 0.001 {
            return;
        }
        let edge = (1.0 - alpha_blur[i][3]).clamp(0.0, 1.0) * strn;
        let bgc = bg_blur[i];
        let r = fg[0] + edge * (1.0 - fg[0]) * bgc[0];
        let g = fg[1] + edge * (1.0 - fg[1]) * bgc[1];
        let b = fg[2] + edge * (1.0 - fg[2]) * bgc[2];
        dst[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    });
    let rgba8_surf = Surface::from_interleaved(PixelFormat::RGBA8, rect, &out_u8);
    let target_fmt = PixelFormat::new(fmt.mode, fmt.sample, true);
    let new_surf = if target_fmt == PixelFormat::RGBA8 {
        rgba8_surf
    } else {
        rgba8_surf.convert(target_fmt)
    };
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
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_photo_mirror(&self, mode: String, axis_ratio: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.clear_proxy_preview();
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
        let r = safe_clamp_f32(radius, 0.0, 80.0, 0.0);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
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
        let active_hidden = !all_layers
            && ps
                .active()
                .and_then(|ds| {
                    let lid = ds.active_layer()?;
                    ds.doc().layer(lid).map(|l| !l.visible)
                })
                .unwrap_or(false);
        if active_hidden {
            proxy.session = ps;
            guard.mark_proxy_frame_dirty();
            return Ok(());
        }
        let scaled_r = safe_clamp_f32(safe_clamp_f32(radius, 0.0, 80.0, 0.0) * proxy.scale, 0.0, 60.0, 0.0);
        if scaled_r >= 0.5 {
            execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "filter.blur.gaussianBlur",
                json!({ "radius": scaled_r as f64 }),
                None,
            )?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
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
        let amt = safe_clamp_f32(amount, 0.0, 250.0, 0.0);
        if amt >= 1.0 {
            execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "filter.sharpen.unsharpMask",
                json!({
                    "amount": amt as f64,
                    "radius": (1.5 * proxy.scale as f64).clamp(0.4, 3.0),
                    "threshold": 0
                }),
                None,
            )?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    /// 60 FPS Live Proxy Preview for Cinematic Looks + Vignette + Film Grain (`filter.cameraRaw`).
    /// Uses Vulkan GPU `CameraRawDevelop` when available and falls back to CPU seamlessly.
    pub fn update_proxy_cinema_look(
        &self,
        preset: String,
        intensity: f32,
        vignette: f32,
        grain: f32,
    ) -> Result<(), EngineError> {
        let params = build_cinema_look_params(&preset, intensity, vignette, grain);
        run_proxy_camera_raw_gpu_or_cpu(self, params, false)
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
        guard.clear_proxy_preview();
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
        let scaled_dist = safe_clamp_f32((safe_clamp_f32(distance, 0.0, 200.0, 0.0) * proxy.scale).round(), 0.0, 120.0, 0.0);
        if scaled_dist >= 1.0 {
            execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "filter.blur.motionBlur",
                json!({ "angle": safe_clamp_f32(angle, -180.0, 180.0, 0.0) as f64, "distance": scaled_dist as f64 }),
                None,
            )?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    /// Commits Motion Blur (`filter.blur.motionBlur`) at full resolution.
    pub fn apply_motion_blur(&self, angle: f32, distance: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.blur.motionBlur",
            json!({
                "angle": safe_clamp_f32(angle, -180.0, 180.0, 0.0) as f64,
                "distance": safe_clamp_f32(distance, 1.0, 200.0, 1.0) as f64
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
        let amt = safe_clamp_f32(amount, 0.0, 100.0, 0.0).round();
        if amt >= 1.0 {
            let m = if method == "spin" { "spin" } else { "zoom" };
            execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "filter.blur.radialBlur",
                json!({ "amount": amt as i64, "method": m, "quality": "draft", "centerX": 0.5, "centerY": 0.5 }),
                None,
            )?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    /// Commits Radial Blur (`filter.blur.radialBlur`) at full resolution.
    pub fn apply_radial_blur(&self, amount: f32, method: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let m = if method == "spin" { "spin" } else { "zoom" };
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.blur.radialBlur",
            json!({
                "amount": safe_clamp_f32(amount, 1.0, 100.0, 1.0).round() as i64,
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
        let r = safe_clamp_f32(radius, 2.0, 60.0, 2.0);
        let mut guard = self.core.lock();
        guard.clear_all_live_sessions();
        guard.dismiss_compare();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let (id, _) = find_primary_photo_raster_layer(doc, ds.active_layer())
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Portre bulanıklığı uygulanacak fotoğraf katmanı bulunamadı".into(),
                })?;
            let is_bg = doc.background().map(|l| l.id) == Some(id);
            if !is_bg && doc.layer(id).is_some_and(|l| l.locks.pixels || l.locks.all) {
                return Err(EngineError::CommandFailed {
                    detail: "Hedef katmanın pikselleri kilitli — Portre Bulanıklığı için önce katman kilidini açın".into(),
                });
            }
            id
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
        if let Err(e) = guard.session.execute("select.modify.feather", json!({ "radius": 3.0 })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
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
                    ps.execute("filter.cameraRaw", params).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
                    ps.execute(cmd, params).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
            execute_filter_cmd_with_target(&mut ps, all_layers, cmd, params, None)?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    /// Commits a Filter Gallery effect once at full resolution (undoable).
    pub fn apply_gallery_filter(&self, kind: String, amount: f32, detail: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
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
                    ps.execute(cmd, params).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
            execute_filter_cmd_with_target(&mut ps, all_layers, cmd, params, None)?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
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
        guard.clear_proxy_preview();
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
        ensure_proxy_preview_locked(&mut guard)?;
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
            execute_filter_cmd_with_target(&mut fresh, all_layers, "filter.vanishingPoint", params, None)?;
            proxy.session = fresh;
        }
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_vanishing_point_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("filter.vanishingPoint", params)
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
        ensure_proxy_preview_heavy_locked(&mut guard)?;
        let (scale, doc_w, doc_h, orig_clone) = {
            let Some(proxy) = guard.proxy_preview.as_mut() else {
                return Ok(());
            };
            if proxy.tilt_base_rgba.is_none() {
                proxy.tilt_base_rgba = Some(extract_proxy_target_rgba(proxy, active_id, all_layers));
            }
            let (w, h, ref orig) = *proxy.tilt_base_rgba.as_ref().ok_or_else(|| {
                EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() }
            })?;
            (proxy.scale, w, h, orig.clone())
        };

        let eff_rad = safe_clamp_f32(radius_px * scale, 0.5, 32.0, 1.0);
        let rad_tenths = (eff_rad * 10.0).round() as u32;
        let rect = Rect::new(0, 0, doc_w as i32, doc_h as i32);
        let need_blur = match &guard.fs_blur_cache {
            Some((cr, _)) => *cr != rad_tenths,
            None => true,
        };
        if need_blur {
            let base_surf = rgba_f32_to_surface_par(&orig_clone, doc_w, doc_h);
            let low_surf = photocraft_algo::apply(
                &base_surf,
                &FilterParams::GaussianBlur { radius: eff_rad },
                rect,
                rect,
                None,
            );
            guard.fs_blur_cache = Some((rad_tenths, low_surf));
        }

        let n = doc_w * doc_h;
        let mut low = vec![[0.0f32; 4]; n];
        if let Some((_, ref low_surf)) = guard.fs_blur_cache {
            low_surf.read_rgba_into(rect, &mut low);
        }

        let mut out_u8 = vec![0u8; n * 4];
        match preview_mode.as_str() {
            "low" => {
                out_u8.par_chunks_mut(4).enumerate().for_each(|(i, dst)| {
                    dst[0] = (safe_clamp_f32(low[i][0], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                    dst[1] = (safe_clamp_f32(low[i][1], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                    dst[2] = (safe_clamp_f32(low[i][2], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                    dst[3] = (safe_clamp_f32(orig_clone[i][3], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                });
            }
            "high" => {
                out_u8.par_chunks_mut(4).enumerate().for_each(|(i, dst)| {
                    for c in 0..3 {
                        let hval = safe_clamp_f32(0.5 + (orig_clone[i][c] - low[i][c]) * 0.5, 0.0, 1.0, 0.0);
                        dst[c] = (hval * 255.0).round() as u8;
                    }
                    dst[3] = (safe_clamp_f32(orig_clone[i][3], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                });
            }
            _ => {
                out_u8.par_chunks_mut(4).enumerate().for_each(|(i, dst)| {
                    for c in 0..3 {
                        let lval = safe_clamp_f32(low[i][c], 0.0, 1.0, 0.0);
                        let hval = safe_clamp_f32(0.5 + (orig_clone[i][c] - lval) * 0.5, 0.0, 1.0, 0.0);
                        let combined = safe_clamp_f32(lval + 2.0 * hval - 1.0, 0.0, 1.0, 0.0);
                        dst[c] = (combined * 255.0).round() as u8;
                    }
                    dst[3] = (safe_clamp_f32(orig_clone[i][3], 0.0, 1.0, 0.0) * 255.0).round() as u8;
                });
            }
        }
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        let surf = Surface::from_interleaved(fmt, rect, &out_u8);
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            write_proxy_target_surface(proxy, active_id, all_layers, surf, "FS Preview");
        }
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_frequency_separation_pro(
        &self,
        radius_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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
        ensure_proxy_preview_heavy_locked(&mut guard)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            if proxy.tilt_base_rgba.is_none() {
                proxy.tilt_base_rgba = Some(extract_proxy_target_rgba(proxy, active_id, all_layers));
            }
            let (w, h, ref sharp) = *proxy.tilt_base_rgba.as_ref().ok_or_else(|| {
                EngineError::CommandFailed { detail: "Önizleme önbelleği hazır değil".into() }
            })?;
            let real_w = proxy.real_size.0.max(1) as f32;
            let real_h = proxy.real_size.1.max(1) as f32;
            let params = build_tilt_iris_filter_params(
                &mode,
                cx,
                cy,
                radius_x,
                radius_y,
                angle_deg,
                blur_px * proxy.scale,
                feather,
                real_w,
                real_h,
            );
            let rect = Rect::new(0, 0, w as i32, h as i32);
            let base_surf = rgba_f32_to_surface_par(sharp, w, h);
            let sel_surf = proxy
                .base_doc
                .selection
                .as_ref()
                .cloned();
            let out_surf = photocraft_algo::apply(
                &base_surf,
                &params,
                rect,
                rect,
                sel_surf.as_ref(),
            );
            write_proxy_target_surface(proxy, active_id, all_layers, out_surf, "DOF Preview");
        }
        guard.mark_proxy_frame_dirty();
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
        guard.clear_proxy_preview();

        let (doc_w, doc_h, fmt, target_id, base_surf, sel_surf) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let w = doc.size.width.max(1);
            let h = doc.size.height.max(1);
            let bounds = Rect::new(0, 0, w as i32, h as i32);
            let aid = ds.active_layer().or_else(|| doc.layers.last().map(|l| l.id))
                .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
            let surf = if all_layers {
                flatten_to_surface(doc)
            } else {
                let layer = doc.layer(aid)
                    .ok_or_else(|| EngineError::CommandFailed { detail: "Aktif katman bulunamadı".into() })?;
                let is_bg = doc.background().map(|l| l.id) == Some(aid);
                if !is_bg && (layer.locks.pixels || layer.locks.all) {
                    return Err(EngineError::CommandFailed {
                        detail: "Aktif katmanın pikselleri kilitli olduğu için Alan Derinliği uygulanamıyor. Çözüm: Katman kilidini açın veya 'Tüm Katmanlar' hedefini kullanın.".into(),
                    });
                }
                match &layer.content {
                    LayerContent::Raster(s) => s.clone(),
                    _ => {
                        let buf = photocraft_compose::render_layer_in(doc, layer, bounds);
                        buffer_to_rgba8_surface(&buf)
                    }
                }
            };
            let sel = doc.selection.as_ref().cloned();
            (w, h, doc.pixel_format(), aid, surf, sel)
        };

        let bounds = Rect::new(0, 0, doc_w as i32, doc_h as i32);
        let params = build_tilt_iris_filter_params(
            &mode,
            cx,
            cy,
            radius_x,
            radius_y,
            angle_deg,
            blur_px,
            feather,
            doc_w as f32,
            doc_h as f32,
        );
        let out_raw = photocraft_algo::apply(
            &base_surf,
            &params,
            bounds,
            bounds,
            sel_surf.as_ref(),
        );
        let target_fmt = PixelFormat::new(fmt.mode, fmt.sample, true);
        let out_surf = if out_raw.format() == target_fmt {
            out_raw
        } else {
            out_raw.convert(target_fmt)
        };

        guard
            .session
            .edit("Alan Derinliği", |doc, active| {
                if all_layers {
                    let layer = Layer::new("Alan Derinliği", LayerContent::Raster(out_surf.clone()));
                    let id = layer.id;
                    doc.layers.push(layer);
                    *active = Some(id);
                } else if let Some(layer) = doc.layer_mut(target_id) {
                    layer.content = LayerContent::Raster(out_surf.clone());
                }
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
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
        execute_filter_cmd_with_target(
            &mut ps,
            all_layers,
            "filter.lensCorrection",
            json!({
                "distortion": safe_clamp_f32(distortion, -100.0, 100.0, 0.0) as f64,
                "vignetteAmount": safe_clamp_f32(vignette_amount, -100.0, 100.0, 0.0) as f64,
                "redCyan": safe_clamp_f32(red_cyan, -100.0, 100.0, 0.0) as f64,
                "blueYellow": safe_clamp_f32(blue_yellow, -100.0, 100.0, 0.0) as f64,
                "vertical": safe_clamp_f32(vertical, -100.0, 100.0, 0.0) as f64,
                "horizontal": safe_clamp_f32(horizontal, -100.0, 100.0, 0.0) as f64
            }),
            None,
        )?;
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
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
        guard.clear_proxy_preview();
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "filter.lensCorrection",
            json!({
                "distortion": safe_clamp_f32(distortion, -100.0, 100.0, 0.0) as f64,
                "vignetteAmount": safe_clamp_f32(vignette_amount, -100.0, 100.0, 0.0) as f64,
                "redCyan": safe_clamp_f32(red_cyan, -100.0, 100.0, 0.0) as f64,
                "blueYellow": safe_clamp_f32(blue_yellow, -100.0, 100.0, 0.0) as f64,
                "vertical": safe_clamp_f32(vertical, -100.0, 100.0, 0.0) as f64,
                "horizontal": safe_clamp_f32(horizontal, -100.0, 100.0, 0.0) as f64
            }),
            Some("Lens Düzeltme"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_warp_pro(
        &self,
        style: String,
        bend: f32,
        h_distort: f32,
        v_distort: f32,
        vertical: bool,
        _interpolation: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let b = safe_clamp_f32(bend, -100.0, 100.0, 0.0);
        let hd = safe_clamp_f32(h_distort, -100.0, 100.0, 0.0);
        let vd = safe_clamp_f32(v_distort, -100.0, 100.0, 0.0);
        let is_identity = style == "none" || (b.abs() < 0.05 && hd.abs() < 0.05 && vd.abs() < 0.05);

        let fast_raster_capable = active_id
            .and_then(|aid| proxy.base_doc.layer(aid))
            .is_some_and(|layer| match &layer.content {
                LayerContent::Raster(_) => true,
                LayerContent::Smart(sm) => sm.cache.is_some(),
                _ => false,
            });

        if fast_raster_capable {
            let cache_hit = proxy
                .mesh_warp_base_cache
                .as_ref()
                .is_some_and(|(cached_id, cached_all, _)| *cached_id == active_id && !*cached_all);
            if !cache_hit {
                if let Some(aid) = active_id {
                    if let Some(layer) = proxy.base_doc.layer(aid) {
                        let base_opt = match &layer.content {
                            LayerContent::Raster(s) => Some(s.clone()),
                            LayerContent::Smart(sm) => sm.cache.clone(),
                            _ => None,
                        };
                        if let Some(base) = base_opt {
                            proxy.mesh_warp_base_cache = Some((active_id, false, base));
                        }
                    }
                }
            }

            if let Some((_, _, base_surf)) = proxy.mesh_warp_base_cache.as_ref() {
                let out_surf = if is_identity {
                    base_surf.clone()
                } else {
                    let cb = base_surf.content_bounds();
                    let style_warp = if cb.is_empty() {
                        None
                    } else {
                        let bounds = [cb.x0 as f64, cb.y0 as f64, cb.x1 as f64, cb.y1 as f64];
                        photocraft_geom::warp::WarpStyle::parse(&style).and_then(|ws| {
                            photocraft_geom::warp::StyleWarp::new(
                                ws,
                                b as f64,
                                hd as f64,
                                vd as f64,
                                vertical,
                                bounds,
                            )
                        })
                    };
                    if let Some(sw) = style_warp {
                        warp_surface_fast_triangles(
                            base_surf,
                            cb,
                            |x, y| sw.apply(x, y),
                            20,
                            photocraft_algo::transform::Interp::Bilinear,
                        )
                    } else {
                        base_surf.clone()
                    }
                };
                write_proxy_target_surface(proxy, active_id, false, out_surf, "Warp Preview");
                proxy.selection_only = false;
                guard.mark_proxy_frame_dirty();
                return Ok(());
            }
        }

        let proxy_doc = proxy.base_doc.as_ref().clone();
        let mut ps = Session::new();
        let _ = ps.open_document(proxy_doc, None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        if !is_identity {
            ps.execute(
                "edit.transform.warp",
                json!({
                    "style": style,
                    "bend": b as f64,
                    "hDistort": hd as f64,
                    "vDistort": vd as f64,
                    "vertical": vertical,
                    "interpolation": "bilinear"
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_proxy_frame_dirty();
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
        guard.clear_proxy_preview();
        if style != "none" {
            guard.session.execute(
                "edit.transform.warp",
                json!({
                    "style": style,
                    "bend": safe_clamp_f32(bend, -100.0, 100.0, 0.0) as f64,
                    "hDistort": safe_clamp_f32(h_distort, -100.0, 100.0, 0.0) as f64,
                    "vDistort": safe_clamp_f32(v_distort, -100.0, 100.0, 0.0) as f64,
                    "vertical": vertical,
                    "interpolation": interpolation
                }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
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
                    "minScore": safe_clamp_f32(min_score, 0.05, 0.99, 0.05) as f64,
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
            guard.mark_proxy_frame_dirty();
            return Ok(());
        }
        if face_rect.len() < 4 || landmarks.len() < 10 {
            return Err(EngineError::InvalidParams {
                detail: "Geçerli yüz kutusu ve 5 anatomik nokta gerekli".into(),
            });
        }
        let s_skin = safe_clamp_f32(skin_smooth / 100.0, 0.0, 1.0, 0.0);
        let s_eye = safe_clamp_f32(eye_bright / 100.0, 0.0, 1.0, 0.0);
        let s_teeth = safe_clamp_f32(teeth_whiten / 100.0, 0.0, 1.0, 0.0);
        let s_light = safe_clamp_f32(face_light / 100.0, 0.0, 1.0, 0.0);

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
        guard.mark_proxy_frame_dirty();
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
        let s_skin = safe_clamp_f32(skin_smooth / 100.0, 0.0, 1.0, 0.0);
        let s_eye = safe_clamp_f32(eye_bright / 100.0, 0.0, 1.0, 0.0);
        let s_teeth = safe_clamp_f32(teeth_whiten / 100.0, 0.0, 1.0, 0.0);
        let s_light = safe_clamp_f32(face_light / 100.0, 0.0, 1.0, 0.0);
        if s_skin < 0.005 && s_eye < 0.005 && s_teeth < 0.005 && s_light < 0.005 {
            return Err(EngineError::InvalidParams {
                detail: "En az bir portre ayarı (Cilt, Göz, Diş veya Yüz Işığı) 0'dan büyük olmalı".into(),
            });
        }

        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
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
        ensure_proxy_preview_heavy_locked(&mut guard)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut fresh = prepare_proxy_session_for_target(proxy, active_id, false, true);
            let _ = apply_cast_shadow_on_session(&mut fresh, angle_deg, length_pct, blur_px * scale, opacity, offset_y_px * scale, "Zemin Gölgesi");
            proxy.session = fresh;
        }
        guard.mark_proxy_frame_dirty();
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
        guard.clear_proxy_preview();
        apply_cast_shadow_on_session(&mut guard.session, angle_deg, length_pct, blur_px, opacity, offset_y_px, "Zemin Gölgesi")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_light_wrap_pro(&self, radius_px: f32, strength: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_heavy_locked(&mut guard)?;
        let scale = guard.proxy_preview.as_ref().map(|p| p.scale).unwrap_or(1.0);
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut fresh = prepare_proxy_session_for_target(proxy, active_id, false, true);
            let _ = apply_light_wrap_on_session(&mut fresh, (radius_px * scale).max(1.0), strength, "Işık Sarma");
            proxy.session = fresh;
        }
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_light_wrap_pro(&self, radius_px: f32, strength: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        apply_light_wrap_on_session(&mut guard.session, radius_px, strength, "Işık Sarma")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

}
