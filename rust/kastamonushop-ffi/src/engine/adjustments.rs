use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::{Rect, Size};
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{AutoLevelsResult, CameraRawPresetValues, DocumentInfo, EngineError, LayerThumbnail};
use super::helpers::{clear_live_sessions_on_doc_switch, collapse_history_since, find_primary_photo_raster_layer, history_past_len, rgba_to_hex_str, rollback_history_to, safe_clamp_f32, safe_f32};
use super::proxy::{apply_adjustment_clipping_if_single, ensure_proxy_preview_heavy_locked, ensure_proxy_preview_locked, execute_filter_cmd_with_target, execute_filter_cmd_with_target_and_fade, prepare_commit_target_for_adjustment, prepare_commit_targets_for_filter, prepare_proxy_session_for_target};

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

#[uniffi::export]
impl KastamonuEngine {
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
        ps.execute(&cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        apply_adjustment_clipping_if_single(&mut ps, all_layers);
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

    /// Live Floating Loupe / Magnifier pixel sampler around `(doc_x, doc_y)`.
    /// Uses `photocraft_compose::render(doc, roi)` so every layer type (Raster, SmartObject,
    /// Group, Text, Shape, Adjustment, masks, transforms, blend modes) plus active selection tint
    /// renders accurately inside the loupe.
    pub fn sample_loupe_patch(
        &self,
        doc_x: f32,
        doc_y: f32,
        half_extent_px: f32,
        out_size: u32,
    ) -> Option<LayerThumbnail> {
        if !doc_x.is_finite() || !doc_y.is_finite() || !half_extent_px.is_finite() {
            return None;
        }
        let guard = self.core.lock();
        let doc = guard.active_document()?;
        let os = out_size.clamp(32, 96) as usize;
        let he = safe_clamp_f32(half_extent_px, 4.0, 120.0, 4.0);
        let doc_w = doc.size.width as i32;
        let doc_h = doc.size.height as i32;
        if doc_w <= 0 || doc_h <= 0 {
            return None;
        }

        let x0 = (doc_x - he).floor() as i32;
        let y0 = (doc_y - he).floor() as i32;
        let x1 = (doc_x + he).ceil() as i32;
        let y1 = (doc_y + he).ceil() as i32;
        let cx0 = x0.clamp(0, doc_w);
        let cy0 = y0.clamp(0, doc_h);
        let cx1 = x1.clamp(0, doc_w);
        let cy1 = y1.clamp(0, doc_h);

        let comp_buf = if cx1 > cx0 && cy1 > cy0 {
            Some(photocraft_compose::render(doc.as_ref(), Rect::new(cx0, cy0, cx1, cy1)))
        } else {
            None
        };
        let sel_ref = doc.selection.as_ref();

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
                if sx < 0 || sy < 0 || sx >= doc_w || sy >= doc_h {
                    rgba[di] = 26;
                    rgba[di + 1] = 27;
                    rgba[di + 2] = 34;
                    rgba[di + 3] = 255;
                    continue;
                }
                let chk = (((px / 6) + (py / 6)) & 1) == 0;
                let bg_v = if chk { 0.82f32 } else { 0.64f32 };
                let mut acc_r = bg_v;
                let mut acc_g = bg_v;
                let mut acc_b = bg_v;

                if let Some(ref buf) = comp_buf {
                    if sx >= buf.rect.x0
                        && sx < buf.rect.x1
                        && sy >= buf.rect.y0
                        && sy < buf.rect.y1
                    {
                        let rw = buf.rect.width().max(1) as usize;
                        let bi = ((sy - buf.rect.y0) as usize) * rw + ((sx - buf.rect.x0) as usize);
                        if let Some(&c) = buf.px.get(bi) {
                            let a = safe_clamp_f32(c[3], 0.0, 1.0, 0.0);
                            if a > 0.002 {
                                let inv = 1.0 - a;
                                acc_r = safe_clamp_f32(c[0], 0.0, 1.0, 0.0) * a + acc_r * inv;
                                acc_g = safe_clamp_f32(c[1], 0.0, 1.0, 0.0) * a + acc_g * inv;
                                acc_b = safe_clamp_f32(c[2], 0.0, 1.0, 0.0) * a + acc_b * inv;
                            }
                        }
                    }
                }

                if let Some(sel) = sel_ref {
                    let sel_a = safe_clamp_f32(sel.sample_channel(sx, sy, 0), 0.0, 1.0, 0.0);
                    if sel_a > 0.004 {
                        let tint_a = 0.28 * sel_a;
                        let inv = 1.0 - tint_a;
                        acc_r = (58.0 / 255.0) * tint_a + acc_r * inv;
                        acc_g = (130.0 / 255.0) * tint_a + acc_g * inv;
                        acc_b = (246.0 / 255.0) * tint_a + acc_b * inv;
                    }
                }

                rgba[di] = (safe_clamp_f32(acc_r, 0.0, 1.0, 0.0) * 255.0).round() as u8;
                rgba[di + 1] = (safe_clamp_f32(acc_g, 0.0, 1.0, 0.0) * 255.0).round() as u8;
                rgba[di + 2] = (safe_clamp_f32(acc_b, 0.0, 1.0, 0.0) * 255.0).round() as u8;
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

    pub fn update_proxy_color_to_alpha_pro(
        &self,
        color_hex: String,
        trans_thresh: f32,
        opac_thresh: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_heavy_locked(&mut guard)?;
        let params = json!({
            "color": color_hex,
            "transparencyThreshold": f64::from(safe_clamp_f32(trans_thresh, 0.0, 0.98, 0.0)),
            "opacityThreshold": f64::from(safe_clamp_f32(opac_thresh, 0.02, 1.0, 1.0))
        });
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut fresh = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
            execute_filter_cmd_with_target(&mut fresh, all_layers, "filter.other.colorToAlpha", params, None)?;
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
            "transparencyThreshold": f64::from(safe_clamp_f32(trans_thresh, 0.0, 0.98, 0.0)),
            "opacityThreshold": f64::from(safe_clamp_f32(opac_thresh, 0.02, 1.0, 1.0))
        });
        guard
            .session
            .execute("filter.other.colorToAlpha", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
        let f = safe_clamp_f32(fps, 1.0, 60.0, 12.0);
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
        let f = safe_clamp_f32(fps, 1.0, 60.0, 12.0);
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
        guard.session.execute("timeline.setFrame", json!({ "frame": frame as u64 })).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
            guard.cached_proxy_base = None;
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
                ps.execute(
                    "layer.setProps",
                    json!({ "layer": lid, "opacity": safe_clamp_f32(opacity, 0.0, 1.0, 1.0) }),
                ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
                ps.execute(
                    "layer.setProps",
                    json!({ "layer": lid, "opacity": safe_clamp_f32(opacity, 0.0, 1.0, 1.0) as f64 }),
                ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
                    l.opacity = safe_clamp_f32(opacity, 0.0, 1.0, 1.0);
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
            "fuzziness": safe_clamp_f32(fuzziness, 0.0, 200.0, 0.0) as f64,
            "invert": invert,
            "sampleAllLayers": sample_all_layers,
            "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
        });
        if valid_preset == "sampledColors" && !color_hex.trim().is_empty() {
            params["color"] = json!(color_hex.trim());
        }
        ps.execute("select.colorRange", params).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
        ps.execute(
            "select.focusArea",
            json!({
                "range": safe_clamp_f32(range_pct / 100.0, 0.0, 1.0, 0.0) as f64,
                "noise": safe_clamp_f32(noise_pct / 100.0, 0.0, 1.0, 0.0) as f64,
                "sampleAllLayers": sample_all_layers,
                "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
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
        ensure_proxy_preview_locked(&mut guard)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let safe_ang = safe_clamp_f32(angle_deg, -180.0, 180.0, 0.0);
        if safe_ang.abs() > 0.05 {
            ps.execute(
                "image.rotation.arbitrary",
                json!({ "angle": safe_ang as f64 }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
        ensure_proxy_preview_locked(&mut guard)?;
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
        let alpha = safe_clamp_f32(opacity_pct, 0.0, 100.0, 100.0) / 100.0;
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
                "opacity": safe_clamp_f32(opacity_pct, 0.0, 100.0, 100.0) as f64,
                "mode": blend_mode
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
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
                json!({ "layer": layer_id, "opacity": safe_clamp_f32(opacity, 0.0, 1.0, 1.0) as f64 }),
            ) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        collapse_history_since(&mut guard.session, before_past, Some("Yerleşik LUT"));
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
        params.insert("x".into(), json!(safe_f32(x, 0.0) as f64));
        params.insert("y".into(), json!(safe_f32(y, 0.0) as f64));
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
        params.insert("solidity".into(), json!(safe_clamp_f32(solidity, 0.0, 100.0, 0.0) as f64));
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

    /// Phase 6: 60 FPS Live Proxy Preview for Shadows & Highlights (`image.adjustments.shadowsHighlights`).
    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_shadows_highlights(
        &self,
        shadow_amount: f32,
        shadow_tone: f32,
        shadow_radius: f32,
        highlight_amount: f32,
        highlight_tone: f32,
        highlight_radius: f32,
        color: f32,
        midtone: f32,
        black_clip: f32,
        white_clip: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let scale = safe_clamp_f32(proxy.scale, 0.01, 1.0, 1.0);
            let params = json!({
                "shadowAmount": f64::from(safe_clamp_f32(shadow_amount, 0.0, 100.0, 0.0)),
                "shadowTone": f64::from(safe_clamp_f32(shadow_tone, 0.0, 100.0, 0.0)),
                "shadowRadius": f64::from(safe_clamp_f32(shadow_radius * scale, 0.0, 2500.0, 100.0)),
                "highlightAmount": f64::from(safe_clamp_f32(highlight_amount, 0.0, 100.0, 0.0)),
                "highlightTone": f64::from(safe_clamp_f32(highlight_tone, 0.0, 100.0, 0.0)),
                "highlightRadius": f64::from(safe_clamp_f32(highlight_radius * scale, 0.0, 2500.0, 100.0)),
                "color": f64::from(safe_clamp_f32(color, -100.0, 100.0, 0.0)),
                "midtone": f64::from(safe_clamp_f32(midtone, -100.0, 100.0, 0.0)),
                "blackClip": f64::from(safe_clamp_f32(black_clip, 0.0, 50.0, 0.0)),
                "whiteClip": f64::from(safe_clamp_f32(white_clip, 0.0, 50.0, 0.0)),
            });
            let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
            execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "image.adjustments.shadowsHighlights",
                params,
                None,
            )?;
            proxy.session = ps;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    /// Phase 6: Commits Shadows & Highlights (`image.adjustments.shadowsHighlights`) at full resolution.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_shadows_highlights(
        &self,
        shadow_amount: f32,
        shadow_tone: f32,
        shadow_radius: f32,
        highlight_amount: f32,
        highlight_tone: f32,
        highlight_radius: f32,
        color: f32,
        midtone: f32,
        black_clip: f32,
        white_clip: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = json!({
            "shadowAmount": f64::from(safe_clamp_f32(shadow_amount, 0.0, 100.0, 0.0)),
            "shadowTone": f64::from(safe_clamp_f32(shadow_tone, 0.0, 100.0, 0.0)),
            "shadowRadius": f64::from(safe_clamp_f32(shadow_radius, 0.0, 2500.0, 0.0)),
            "highlightAmount": f64::from(safe_clamp_f32(highlight_amount, 0.0, 100.0, 0.0)),
            "highlightTone": f64::from(safe_clamp_f32(highlight_tone, 0.0, 100.0, 0.0)),
            "highlightRadius": f64::from(safe_clamp_f32(highlight_radius, 0.0, 2500.0, 0.0)),
            "color": f64::from(safe_clamp_f32(color, -100.0, 100.0, 0.0)),
            "midtone": f64::from(safe_clamp_f32(midtone, -100.0, 100.0, 0.0)),
            "blackClip": f64::from(safe_clamp_f32(black_clip, 0.0, 50.0, 0.0)),
            "whiteClip": f64::from(safe_clamp_f32(white_clip, 0.0, 50.0, 0.0)),
        });
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "image.adjustments.shadowsHighlights",
            params,
            Some("Gölgeler & Parlaklıklar"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Phase 6 (v3.1.2): 60 FPS Live Proxy Preview for Replace Color (`image.adjustments.replaceColor`)
    /// with multi-sample `points`, `subtractPoints`, and `order` support.
    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_replace_color(
        &self,
        color_hex: String,
        fuzziness: f32,
        hue: f32,
        saturation: f32,
        lightness: f32,
        localized: bool,
        range: f32,
        sample_x: f32,
        sample_y: f32,
        add_points_xy: Vec<f32>,
        subtract_points_xy: Vec<f32>,
        sample_order: Vec<String>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let scale = safe_clamp_f32(proxy.scale, 0.01, 1.0, 1.0);
            let params = build_replace_color_params(
                &color_hex,
                fuzziness,
                hue,
                saturation,
                lightness,
                localized,
                range,
                sample_x,
                sample_y,
                &add_points_xy,
                &subtract_points_xy,
                &sample_order,
                scale,
            );
            let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
            execute_filter_cmd_with_target(
                &mut ps,
                all_layers,
                "image.adjustments.replaceColor",
                params,
                None,
            )?;
            proxy.session = ps;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    /// Phase 6 (v3.1.2): Commits Replace Color (`image.adjustments.replaceColor`) at full resolution
    /// with multi-sample `points`, `subtractPoints`, and `order` support.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_replace_color(
        &self,
        color_hex: String,
        fuzziness: f32,
        hue: f32,
        saturation: f32,
        lightness: f32,
        localized: bool,
        range: f32,
        sample_x: f32,
        sample_y: f32,
        add_points_xy: Vec<f32>,
        subtract_points_xy: Vec<f32>,
        sample_order: Vec<String>,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = build_replace_color_params(
            &color_hex,
            fuzziness,
            hue,
            saturation,
            lightness,
            localized,
            range,
            sample_x,
            sample_y,
            &add_points_xy,
            &subtract_points_xy,
            &sample_order,
            1.0,
        );
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "image.adjustments.replaceColor",
            params,
            Some("Renk Değiştir"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Phase 6 (v3.1.1): 60 FPS Live Proxy Preview for Match Color (`image.adjustments.matchColor`).
    /// `source_layer_id`: `-1` = None (self/neutralize), `-2` = Merged Document, `>= 0` = specific LayerId.
    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_match_color(
        &self,
        source_layer_id: i64,
        luminance: f32,
        intensity: f32,
        fade: f32,
        neutralize: bool,
        use_selection_in_source: bool,
        use_selection_in_target: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
            run_match_color_with_target(
                &mut ps,
                all_layers,
                source_layer_id,
                luminance,
                intensity,
                fade,
                neutralize,
                use_selection_in_source,
                use_selection_in_target,
                None,
            )?;
            proxy.session = ps;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    /// Phase 6 (v3.1.1): Commits Match Color (`image.adjustments.matchColor`) at full resolution
    /// with isolated read-only source snapshot when `all_layers = true`.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_match_color(
        &self,
        source_layer_id: i64,
        luminance: f32,
        intensity: f32,
        fade: f32,
        neutralize: bool,
        use_selection_in_source: bool,
        use_selection_in_target: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        run_match_color_with_target(
            &mut guard.session,
            all_layers,
            source_layer_id,
            luminance,
            intensity,
            fade,
            neutralize,
            use_selection_in_source,
            use_selection_in_target,
            Some("Renk Eşleştir"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Phase 6: One-tap Histogram Equalize (`image.adjustments.equalize`).
    pub fn apply_equalize(&self, selected_area_only: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "image.adjustments.equalize",
            json!({ "selectedAreaOnly": selected_area_only }),
            Some("Histogram Eşitle"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Phase 6: One-tap HSL Desaturate (`image.adjustments.desaturate`).
    pub fn apply_desaturate(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        execute_filter_cmd_with_target(
            &mut guard.session,
            all_layers,
            "image.adjustments.desaturate",
            json!({}),
            Some("Doygunluğu Kaldır"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Phase 6 (v3.1.1): Direct destructive Color Lookup (`image.adjustments.colorLookup`)
    /// with full WYSIWYG `opacity_pct` parity via upstream `edit.fade` collapsed into a single Undo step.
    pub fn apply_direct_color_lookup(
        &self,
        look_id: String,
        file_name: String,
        lut_text: String,
        opacity_pct: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let op = safe_clamp_f32(opacity_pct, 0.0, 100.0, 100.0);
        let trimmed_id = look_id.trim();
        let params = if !trimmed_id.is_empty() {
            json!({ "lut": trimmed_id })
        } else if !lut_text.trim().is_empty() {
            let fname = if file_name.trim().is_empty() {
                "custom.cube"
            } else {
                file_name.trim()
            };
            json!({
                "data": lut_text,
                "fileName": fname,
                "lutFormat": "auto",
            })
        } else {
            return Err(EngineError::InvalidParams {
                detail: "Doğrudan LUT uygulamak için hazır LUT veya .cube verisi gerekli".into(),
            });
        };
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        if op <= 0.01 {
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        }
        let all_layers = guard.effect_target_all_layers;
        let fade_opt = if op < 99.9 { Some(op) } else { None };
        execute_filter_cmd_with_target_and_fade(
            &mut guard.session,
            all_layers,
            "image.adjustments.colorLookup",
            params,
            fade_opt,
            Some("Doğrudan 3D LUT"),
        )?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }
}

#[allow(clippy::too_many_arguments)]
fn run_match_color_with_target(
    session: &mut Session,
    all_layers: bool,
    source_layer_id: i64,
    luminance: f32,
    intensity: f32,
    fade: f32,
    neutralize: bool,
    use_selection_in_source: bool,
    use_selection_in_target: bool,
    history_label: Option<&str>,
) -> Result<(), EngineError> {
    let orig_idx = session.active_index().ok_or(EngineError::NoActiveDocument)?;
    let mut map = serde_json::Map::new();
    map.insert("luminance".into(), json!(f64::from(safe_clamp_f32(luminance, 1.0, 200.0, 1.0))));
    map.insert("intensity".into(), json!(f64::from(safe_clamp_f32(intensity, 1.0, 200.0, 1.0))));
    map.insert("fade".into(), json!(f64::from(safe_clamp_f32(fade, 0.0, 100.0, 0.0))));
    map.insert("neutralize".into(), json!(neutralize));
    map.insert("useSelectionInSource".into(), json!(use_selection_in_source));
    map.insert("useSelectionInTarget".into(), json!(use_selection_in_target));

    let needs_source = source_layer_id == -2 || source_layer_id >= 0;
    if all_layers && needs_source {
        let doc_clone = {
            let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
            (**ds.doc()).clone()
        };
        let src_idx = session.add_document(doc_clone, None);
        session.set_active(orig_idx);
        map.insert("source".into(), json!(src_idx));
        if source_layer_id >= 0 {
            map.insert("sourceLayer".into(), json!(source_layer_id as u64));
        }
        let res = execute_filter_cmd_with_target(
            session,
            all_layers,
            "image.adjustments.matchColor",
            Value::Object(map),
            history_label,
        );
        let _ = session.close(src_idx);
        session.set_active(orig_idx);
        return res;
    }

    if source_layer_id == -2 {
        map.insert("source".into(), json!(orig_idx));
    } else if source_layer_id >= 0 {
        map.insert("source".into(), json!(orig_idx));
        map.insert("sourceLayer".into(), json!(source_layer_id as u64));
    }
    execute_filter_cmd_with_target(
        session,
        all_layers,
        "image.adjustments.matchColor",
        Value::Object(map),
        history_label,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_replace_color_params(
    color_hex: &str,
    fuzziness: f32,
    hue: f32,
    saturation: f32,
    lightness: f32,
    localized: bool,
    range: f32,
    sample_x: f32,
    sample_y: f32,
    add_points_xy: &[f32],
    subtract_points_xy: &[f32],
    sample_order: &[String],
    scale: f32,
) -> Value {
    let hex = if color_hex.trim().starts_with('#') {
        color_hex.trim().to_string()
    } else {
        format!("#{}", color_hex.trim())
    };
    let add_pts: Vec<[f64; 2]> = add_points_xy
        .chunks_exact(2)
        .map(|c| [f64::from(c[0] * scale), f64::from(c[1] * scale)])
        .collect();
    let sub_pts: Vec<[f64; 2]> = subtract_points_xy
        .chunks_exact(2)
        .map(|c| [f64::from(c[0] * scale), f64::from(c[1] * scale)])
        .collect();
    let has_multi = !add_pts.is_empty() || !sub_pts.is_empty();
    let use_localized = if has_multi {
        localized && !add_pts.is_empty()
    } else {
        localized && sample_x >= 0.0 && sample_y >= 0.0
    };

    let mut map = serde_json::Map::new();
    map.insert("color".into(), json!(hex));
    map.insert("fuzziness".into(), json!(f64::from(safe_clamp_f32(fuzziness, 0.0, 200.0, 0.0))));
    map.insert("hue".into(), json!(f64::from(safe_clamp_f32(hue, -180.0, 180.0, 0.0))));
    map.insert("saturation".into(), json!(f64::from(safe_clamp_f32(saturation, -100.0, 100.0, 0.0))));
    map.insert("lightness".into(), json!(f64::from(safe_clamp_f32(lightness, -100.0, 100.0, 0.0))));
    map.insert("localized".into(), json!(use_localized));
    if use_localized {
        map.insert("range".into(), json!(f64::from(safe_clamp_f32(range, 0.0, 100.0, 0.0))));
    }
    if has_multi {
        if !add_pts.is_empty() {
            map.insert("points".into(), json!(add_pts));
        }
        if !sub_pts.is_empty() {
            map.insert("subtractPoints".into(), json!(sub_pts));
        }
        let plus_count = sample_order.iter().filter(|s| s.as_str() == "+").count();
        let minus_count = sample_order.iter().filter(|s| s.as_str() == "-").count();
        if sample_order.len() == add_pts.len() + sub_pts.len()
            && plus_count == add_pts.len()
            && minus_count == sub_pts.len()
        {
            map.insert("order".into(), json!(sample_order));
        }
    } else if use_localized {
        map.insert("points".into(), json!([[f64::from(sample_x * scale), f64::from(sample_y * scale)]]));
    }
    Value::Object(map)
}
