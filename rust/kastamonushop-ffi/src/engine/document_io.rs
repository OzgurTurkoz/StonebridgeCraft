use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::{Rect, Size};
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::{EngineCore, KastamonuEngine};
use super::types::{DocumentInfo, EngineError, HistogramData, HistoryPanelData, HistorySnapshotItem, HistoryStateItem, SampledColorInfo, VectorscopeData};
use super::helpers::{buffer_to_rgba8_surface, clear_live_sessions_on_doc_switch, collapse_history_since, exact_layer_bounds_locked, find_primary_photo_raster_layer, history_past_len, ks_b64_decode, ks_b64_encode, rollback_history_to, safe_clamp_f32, safe_div_f32, safe_f32, sync_color_blindness_gpu_locked, unlock_initial_background_layer};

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

pub(super) fn build_gif_global_palette() -> Vec<u8> {
    // 6x6x6 RGB cube (216 colors) + 40 grayscale ramp = 256 colors
    let mut pal = Vec::with_capacity(256 * 3);
    for r in 0..6u8 {
        for g in 0..6u8 {
            for b in 0..6u8 {
                pal.push((r as u16 * 255 / 5) as u8);
                pal.push((g as u16 * 255 / 5) as u8);
                pal.push((b as u16 * 255 / 5) as u8);
            }
        }
    }
    for i in 0..40u8 {
        let v = (i as u16 * 255 / 39) as u8;
        pal.push(v);
        pal.push(v);
        pal.push(v);
    }
    pal
}

pub(super) fn quantize_rgba_to_gif_indices(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let n = w * h;
    let mut out = vec![0u8; n];
    for i in 0..n {
        let b = i * 4;
        if b + 3 >= rgba.len() { break; }
        let a = rgba[b + 3];
        if a < 16 {
            out[i] = 215; // white fallback for transparent background
            continue;
        }
        let r = rgba[b] as u16;
        let g = rgba[b + 1] as u16;
        let bl = rgba[b + 2] as u16;
        let ri = ((r * 5 + 127) / 255).min(5);
        let gi = ((g * 5 + 127) / 255).min(5);
        let bi = ((bl * 5 + 127) / 255).min(5);
        out[i] = (ri * 36 + gi * 6 + bi) as u8;
    }
    out
}

pub(super) fn lzw_encode_gif(indices: &[u8], min_code_size: u8) -> Vec<u8> {
    let clear_code: u16 = 1 << min_code_size;
    let eoi_code: u16 = clear_code + 1;
    let mut code_size: u8 = min_code_size + 1;
    let mut next_code: u16 = eoi_code + 1;

    let mut bytes = Vec::with_capacity(indices.len() / 2 + 64);
    let mut bit_buf: u32 = 0;
    let mut bit_cnt: u8 = 0;

    let mut emit = |code: u16, width: u8, out: &mut Vec<u8>| {
        bit_buf |= (code as u32) << bit_cnt;
        bit_cnt += width;
        while bit_cnt >= 8 {
            out.push((bit_buf & 0xFF) as u8);
            bit_buf >>= 8;
            bit_cnt -= 8;
        }
    };

    // Trie/hash table: (prefix_code, byte) -> code
    let mut dict: std::collections::HashMap<u32, u16> = std::collections::HashMap::with_capacity(4096);
    emit(clear_code, code_size, &mut bytes);

    if let Some(&first) = indices.first() {
        let mut prefix: u16 = first as u16;
        for &k in &indices[1..] {
            let key = ((prefix as u32) << 8) | (k as u32);
            if let Some(&found) = dict.get(&key) {
                prefix = found;
            } else {
                emit(prefix, code_size, &mut bytes);
                if next_code < 4096 {
                    dict.insert(key, next_code);
                    next_code += 1;
                    if next_code > (1u16 << code_size) && code_size < 12 {
                        code_size += 1;
                    }
                } else {
                    emit(clear_code, code_size, &mut bytes);
                    dict.clear();
                    code_size = min_code_size + 1;
                    next_code = eoi_code + 1;
                }
                prefix = k as u16;
            }
        }
        emit(prefix, code_size, &mut bytes);
    }

    emit(eoi_code, code_size, &mut bytes);
    if bit_cnt > 0 {
        bytes.push((bit_buf & 0xFF) as u8);
    }
    bytes
}

pub(super) fn encode_gif89a_frames(
    frames_rgba: &[Vec<u8>],
    width: u16,
    height: u16,
    delay_cs: u16,
    loop_forever: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(frames_rgba.len() * (width as usize * height as usize / 3) + 1024);
    // Header
    out.extend_from_slice(b"GIF89a");
    // Logical Screen Descriptor
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.push(0xF7); // Global color table flag=1, color res=7, sort=0, size=7 (256 colors)
    out.push(0x00); // Background color index
    out.push(0x00); // Pixel aspect ratio
    // Global Color Table (256 * 3 bytes)
    out.extend_from_slice(&build_gif_global_palette());

    // NETSCAPE2.0 looping extension
    if loop_forever {
        out.extend_from_slice(&[
            0x21, 0xFF, 0x0B,
            b'N', b'E', b'T', b'S', b'C', b'A', b'P', b'E', b'2', b'.', b'0',
            0x03, 0x01, 0x00, 0x00, // loop count 0 = infinite
            0x00,
        ]);
    }

    let w = width as usize;
    let h = height as usize;
    for frame in frames_rgba {
        // Graphic Control Extension
        out.extend_from_slice(&[0x21, 0xF9, 0x04, 0x04]); // disposal=1 (do not dispose), no trans
        out.extend_from_slice(&delay_cs.to_le_bytes());
        out.extend_from_slice(&[0x00, 0x00]);

        // Image Descriptor
        out.push(0x2C);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.push(0x00); // no local color table

        // LZW Image Data
        let min_code_size: u8 = 8;
        out.push(min_code_size);
        let indices = quantize_rgba_to_gif_indices(frame, w, h);
        let lzw = lzw_encode_gif(&indices, min_code_size);
        for chunk in lzw.chunks(255) {
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
        out.push(0x00); // block terminator
    }
    out.push(0x3B); // GIF trailer
    out
}

fn restore_selection_if_cleared_locked(
    session: &mut photocraft_engine::Session,
    saved_sel: Option<photocraft_raster::Surface>,
) -> Result<(), EngineError> {
    let Some(sel) = saved_sel else {
        return Ok(());
    };
    if session.active().is_some_and(|ds| ds.doc().selection.is_none()) {
        let mut sel_holder = Some(sel);
        session
            .edit("Seçimi Koru", |doc, _| {
                doc.selection = sel_holder.take();
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    }
    Ok(())
}

#[uniffi::export]
impl KastamonuEngine {
    pub fn sample_color_hex(&self, x: f32, y: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let out = guard
            .session
            .execute(
                "document.sampleColor",
                json!({ "x": safe_f32(x, 0.0) as f64, "y": safe_f32(y, 0.0) as f64, "size": 3 }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let arr = out
            .as_array()
            .filter(|a| a.len() >= 3)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Geçersiz renk örneği".into() })?;
        let r = (arr[0].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (arr[1].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (arr[2].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        Ok(format!("#{r:02X}{g:02X}{b:02X}"))
    }

    /// v2.3.0 Parça 2: Fast 64-bin RGB + Luma histogram & clipping readout.
    /// Performance Rule #8/#9: Uses the <=1024px proxy when active, or stride-samples the document
    /// without ever allocating a full 50MP flatten buffer.
    pub fn get_active_histogram(&self) -> Result<HistogramData, EngineError> {
        let doc = {
            let guard = self.core.lock();
            if let Some(ref p) = guard.proxy_preview {
                p.session.active().map(|ds| Arc::clone(ds.doc()))
            } else {
                guard.session.active().map(|ds| Arc::clone(ds.doc()))
            }
        }
        .ok_or(EngineError::NoActiveDocument)?;

        let buf = photocraft_compose::thumbnail_buffer(doc.as_ref(), 512);
        let hist = photocraft_algo::histogram::RgbHistogram::from_rgba(&buf.px);

        let mut r_bins = [0u64; 64];
        let mut g_bins = [0u64; 64];
        let mut b_bins = [0u64; 64];
        let mut l_bins = [0u64; 64];

        if hist.samples == 0 {
            return Ok(HistogramData {
                luma: vec![0.0; 64],
                red: vec![0.0; 64],
                green: vec![0.0; 64],
                blue: vec![0.0; 64],
                shadow_clip_pct: 0.0,
                highlight_clip_pct: 0.0,
            });
        }

        for i in 0..64 {
            let base = i * 4;
            for k in 0..4 {
                r_bins[i] = r_bins[i].saturating_add(hist.channels[0][base + k]);
                g_bins[i] = g_bins[i].saturating_add(hist.channels[1][base + k]);
                b_bins[i] = b_bins[i].saturating_add(hist.channels[2][base + k]);
            }
        }

        let mut shadow_clip = 0u64;
        let mut high_clip = 0u64;
        for px in &buf.px {
            if px[3].is_finite() && px[3] > 0.0 && px.iter().all(|v| v.is_finite()) {
                let l = ((0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0) * 255.0).round() as u32;
                l_bins[(l >> 2).min(63) as usize] += 1;
                if l <= 2 {
                    shadow_clip += 1;
                }
                if l >= 253 {
                    high_clip += 1;
                }
            }
        }

        let norm = |bins: &[u64; 64]| -> Vec<f32> {
            let peak = bins.iter().copied().max().unwrap_or(1).max(1) as f32;
            bins.iter().map(|&c| (c as f32 / peak).clamp(0.0, 1.0)).collect()
        };
        let denom = hist.samples.max(1) as f32;
        Ok(HistogramData {
            luma: norm(&l_bins),
            red: norm(&r_bins),
            green: norm(&g_bins),
            blue: norm(&b_bins),
            shadow_clip_pct: (shadow_clip as f32 * 100.0 / denom).clamp(0.0, 100.0),
            highlight_clip_pct: (high_clip as f32 * 100.0 / denom).clamp(0.0, 100.0),
        })
    }

    /// v2.3.0 Parça 2: Ultra-fast (<0.05ms) 5x5 pixel neighborhood sampler at normalized (0..1) coordinates.
    /// Powers BOTH HSL Targeted Adjustment Tool (TAT) and Curves Black/Gray/White Eyedropper.
    pub fn sample_color_at_norm(&self, nx: f32, ny: f32) -> Result<SampledColorInfo, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let dw = doc.size.width.max(1) as i32;
        let dh = doc.size.height.max(1) as i32;
        let cx = ((safe_clamp_f32(nx, 0.0, 1.0, 0.5) * (dw - 1) as f32).round() as i32).clamp(0, dw - 1);
        let cy = ((safe_clamp_f32(ny, 0.0, 1.0, 0.5) * (dh - 1) as f32).round() as i32).clamp(0, dh - 1);
        let x0 = (cx - 2).clamp(0, dw - 1);
        let y0 = (cy - 2).clamp(0, dh - 1);
        let x1 = (cx + 3).clamp(x0 + 1, dw);
        let y1 = (cy + 3).clamp(y0 + 1, dh);

        let mut sr = 0.0f32;
        let mut sg = 0.0f32;
        let mut sb = 0.0f32;
        let mut cnt = 0.0f32;

        if let Some((lid, _)) = find_primary_photo_raster_layer(doc, ds.active_layer()) {
            if let Some(layer) = doc.layer(lid) {
                if let LayerContent::Raster(surf) = &layer.content {
                    let ch = (surf.channels() as usize).max(3);
                    let data = surf.read_region(Rect { x0, y0, x1, y1 });
                    let px_count = data.len() / ch;
                    for i in 0..px_count {
                        let base = i * ch;
                        let a = if ch >= 4 { data[base + 3] } else { 1.0 };
                        if a > 0.05 {
                            sr += data[base].clamp(0.0, 1.0);
                            sg += data[base + 1].clamp(0.0, 1.0);
                            sb += data[base + 2].clamp(0.0, 1.0);
                            cnt += 1.0;
                        }
                    }
                }
            }
        }
        let (rf, gf, bf) = if cnt > 0.0 { (sr / cnt, sg / cnt, sb / cnt) } else { (0.5, 0.5, 0.5) };
        let r = (rf * 255.0).round().clamp(0.0, 255.0) as u8;
        let g = (gf * 255.0).round().clamp(0.0, 255.0) as u8;
        let b = (bf * 255.0).round().clamp(0.0, 255.0) as u8;
        let luma = ((0.2126 * rf + 0.7152 * gf + 0.0722 * bf) * 255.0).round().clamp(0.0, 255.0) as u8;

        // Map RGB -> Hue (0..360) -> 8 HSL bands: 0=Red,1=Orange,2=Yellow,3=Green,4=Cyan,5=Blue,6=Purple,7=Magenta
        let max_c = rf.max(gf).max(bf);
        let min_c = rf.min(gf).min(bf);
        let delta = max_c - min_c;
        let hue = if delta < 1e-4 {
            0.0
        } else if (max_c - rf).abs() < 1e-6 {
            60.0 * (((gf - bf) / delta).rem_euclid(6.0))
        } else if (max_c - gf).abs() < 1e-6 {
            60.0 * (((bf - rf) / delta) + 2.0)
        } else {
            60.0 * (((rf - gf) / delta) + 4.0)
        };
        let hsl_band: u32 = if hue < 20.0 || hue >= 340.0 {
            0 // Red
        } else if hue < 45.0 {
            1 // Orange
        } else if hue < 75.0 {
            2 // Yellow
        } else if hue < 155.0 {
            3 // Green
        } else if hue < 200.0 {
            4 // Cyan
        } else if hue < 255.0 {
            5 // Blue
        } else if hue < 295.0 {
            6 // Purple
        } else {
            7 // Magenta
        };
        Ok(SampledColorInfo { r, g, b, luma, hsl_band })
    }

    pub fn get_history_panel_data(&self) -> Result<HistoryPanelData, EngineError> {
        let guard = self.core.lock();
        Self::build_history_panel_data(&guard)
    }

    pub fn place_image_bytes(&self, file_name: String, bytes: Vec<u8>) -> Result<DocumentInfo, EngineError> {
        let imported = photocraft_io::import(&file_name, &bytes)
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        let flat = photocraft_compose::flatten(&imported.document);
        let src_w = imported.document.size.width.max(1);
        let src_h = imported.document.size.height.max(1);

        let mut guard = self.core.lock();
        guard.clear_all_live_sessions();
        guard.dismiss_compare();

        let (doc_w, doc_h, doc_fmt) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (ds.doc().size.width.max(1), ds.doc().size.height.max(1), ds.doc().pixel_format())
        };

        let scale = (doc_w as f32 / src_w as f32).min(doc_h as f32 / src_h as f32).min(1.0);
        let dst_w = ((src_w as f32 * scale).round() as u32).clamp(1, doc_w);
        let dst_h = ((src_h as f32 * scale).round() as u32).clamp(1, doc_h);
        let ox = ((doc_w.saturating_sub(dst_w)) / 2) as i32;
        let oy = ((doc_h.saturating_sub(dst_h)) / 2) as i32;

        let src_surf = buffer_to_rgba8_surface(&flat);
        // [DUVAR-17B] Skip Lanczos when unscaled (scale >= 0.999) to avoid ringing
        let resized = if scale < 0.999 {
            photocraft_algo::resample::resize_surface(
                &src_surf,
                f64::from(scale),
                f64::from(scale),
                photocraft_algo::resample::Resample::Lanczos,
            )
        } else {
            src_surf
        };
        let placed = if ox != 0 || oy != 0 {
            let rb = resized.content_bounds();
            if rb.is_empty() {
                resized
            } else {
                resized.translated(ox, oy, rb)
            }
        } else {
            resized
        };
        // [DUVAR-17A] Convert to document's pixel format (16-bit / Grayscale compatible)
        let target_fmt = PixelFormat::new(doc_fmt.mode, doc_fmt.sample, true);
        let surf = if placed.format() == target_fmt {
            placed
        } else {
            placed.convert(target_fmt)
        };
        let clean_name = std::path::Path::new(&file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Katman")
            .to_string();

        let mut new_id = None;
        guard
            .session
            .edit("Katman Ekle", |doc, active| {
                let layer = Layer::new(clean_name.clone(), LayerContent::Raster(surf.clone()));
                let id = layer.id;
                let insert_pos = active
                    .and_then(|aid| doc.layers.iter().position(|l| l.id == aid).map(|i| i + 1))
                    .unwrap_or(doc.layers.len());
                doc.layers.insert(insert_pos.min(doc.layers.len()), layer);
                *active = Some(id);
                new_id = Some(id);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if let Some(id) = new_id {
            guard.session.set_active_layer(Some(id));
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn place_image_into_frame_pro(
        &self,
        rgba_bytes: Vec<u8>,
        img_w: u32,
        img_h: u32,
        rect_x: i32,
        rect_y: i32,
        rect_w: i32,
        rect_h: i32,
        shape: String,
    ) -> Result<DocumentInfo, EngineError> {
        if img_w == 0 || img_h == 0 || rgba_bytes.len() < (img_w as usize * img_h as usize * 4) {
            return Err(EngineError::InvalidParams { detail: "Geçersiz görsel verisi".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);

        // 1) Reuse active Frame layer (and its real x/y/w/h bounds) if selected, otherwise create new Frame
        let existing_info = guard.session.execute("layer.frame.info", json!({})).ok();
        let (frame_id, target_x, target_y, target_w, target_h) = if let Some(ref info_val) = existing_info {
            let fid = info_val
                .get("layer")
                .and_then(Value::as_u64)
                .or_else(|| guard.session.active().and_then(|ds| ds.active_layer().map(|l| l.0)))
                .ok_or_else(|| EngineError::CommandFailed { detail: "Mevcut çerçeve katmanı okunamadı".into() })?;
            let (fx, fy, fw, fh) = info_val
                .get("frame")
                .and_then(Value::as_array)
                .filter(|arr| arr.len() >= 4)
                .map(|arr| {
                    let x = arr[0].as_i64().unwrap_or(rect_x as i64) as i32;
                    let y = arr[1].as_i64().unwrap_or(rect_y as i64) as i32;
                    let w = (arr[2].as_i64().unwrap_or(rect_w as i64) as i32).max(16);
                    let h = (arr[3].as_i64().unwrap_or(rect_h as i64) as i32).max(16);
                    (x, y, w, h)
                })
                .unwrap_or((rect_x, rect_y, rect_w.max(16), rect_h.max(16)));
            (fid, fx, fy, fw, fh)
        } else {
            let shp = if shape == "ellipse" { "ellipse" } else { "rectangle" };
            let rw = rect_w.max(16);
            let rh = rect_h.max(16);
            let res = guard
                .session
                .execute(
                    "layer.new.frame",
                    json!({
                        "x": rect_x,
                        "y": rect_y,
                        "width": rw,
                        "height": rh,
                        "shape": shp
                    }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            let fid = res
                .get("layer")
                .and_then(Value::as_u64)
                .or_else(|| guard.session.active().and_then(|ds| ds.active_layer().map(|l| l.0)))
                .ok_or_else(|| {
                    rollback_history_to(&mut guard.session, before_past);
                    EngineError::CommandFailed { detail: "Çerçeve katmanı oluşturulamadı".into() }
                })?;
            (fid, rect_x, rect_y, rw, rh)
        };

        // 2) Bilinear center-crop cover fit into (target_w x target_h)
        let fw = target_w.max(16) as usize;
        let fh = target_h.max(16) as usize;
        let sw = img_w as usize;
        let sh = img_h as usize;
        let scale = (fw as f32 / sw as f32).max(fh as f32 / sh as f32);
        let scaled_w = (sw as f32 * scale).max(1.0);
        let scaled_h = (sh as f32 * scale).max(1.0);
        let off_x = (scaled_w - fw as f32) * 0.5;
        let off_y = (scaled_h - fh as f32) * 0.5;
        let max_sx = (sw - 1) as f32;
        let max_sy = (sh - 1) as f32;

        let mut fit_u8 = vec![0u8; fw * fh * 4];
        for y in 0..fh {
            let fy = ((y as f32 + 0.5 + off_y) / scale - 0.5).clamp(0.0, max_sy);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(sh - 1);
            let wy = fy - y0 as f32;
            let wy0 = 1.0 - wy;
            let row = y * fw;
            let srow0 = y0 * sw;
            let srow1 = y1 * sw;
            for x in 0..fw {
                let fx = ((x as f32 + 0.5 + off_x) / scale - 0.5).clamp(0.0, max_sx);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(sw - 1);
                let wx = fx - x0 as f32;
                let wx0 = 1.0 - wx;
                let w00 = wx0 * wy0;
                let w10 = wx * wy0;
                let w01 = wx0 * wy;
                let w11 = wx * wy;
                let i00 = (srow0 + x0) * 4;
                let i10 = (srow0 + x1) * 4;
                let i01 = (srow1 + x0) * 4;
                let i11 = (srow1 + x1) * 4;
                let di = (row + x) * 4;
                for c in 0..4 {
                    let v = rgba_bytes[i00 + c] as f32 * w00
                        + rgba_bytes[i10 + c] as f32 * w10
                        + rgba_bytes[i01 + c] as f32 * w01
                        + rgba_bytes[i11 + c] as f32 * w11;
                    fit_u8[di + c] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        let rect = Rect::new(target_x, target_y, target_x + fw as i32, target_y + fh as i32);
        let surf = Surface::from_interleaved(fmt, rect, &fit_u8);

        let mut src_layer_id: u64 = 0;
        if let Err(e) = guard.session.edit("Çerçeve Görseli Hazırla", |doc, active| {
            let l = Layer::new("Çerçeve İçeriği", LayerContent::Raster(surf.clone()));
            src_layer_id = l.id.0;
            doc.layers.push(l);
            *active = Some(LayerId(frame_id));
            Ok(())
        }) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }

        // 3) Place the raster layer inside the frame via upstream layer.frame.setContent
        if let Err(e) = guard.session.execute(
            "layer.frame.setContent",
            json!({
                "layer": frame_id,
                "content": src_layer_id,
                "copy": false
            }),
        ) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }

        // Collapse layer.new.frame + edit + layer.frame.setContent into a single atomic Undo step
        collapse_history_since(&mut guard.session, before_past, Some("Çerçeveye Fotoğraf Yerleştir"));

        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn rename_tool_preset_pro(&self, name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "tool.presets.edit",
                json!({ "action": "rename", "preset": name.trim(), "name": new_name.trim() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_tool_preset_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "tool.presets.edit",
                json!({ "action": "delete", "preset": name.trim() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn open_document_bytes(&self, file_name: String, bytes: Vec<u8>) -> Result<DocumentInfo, EngineError> {
        crate::engine::paint_pro::wal_recovery::clear_stroke_wal();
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
        guard.clear_all_live_sessions();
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
    pub fn open_rgba_bytes(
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
        guard.clear_all_live_sessions();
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

    pub fn export_artboards_pdf_bytes(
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

    pub fn export_document_svg_bytes(&self) -> Result<Vec<u8>, EngineError> {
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

    pub fn list_open_documents_json(&self) -> Result<String, EngineError> {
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

    pub fn new_document(&self, name: String, width: u32, height: u32) -> Result<DocumentInfo, EngineError> {
        crate::engine::paint_pro::wal_recovery::clear_stroke_wal();
        let mut guard = self.core.lock();
        guard.clear_all_live_sessions();
        while guard.session.close(0).is_some() {}
        guard
            .session
            .execute(
                "file.new",
                json!({
                    "name": name,
                    "width": width.max(1),
                    "height": height.max(1),
                    "resolution": 300.0,
                    "background": "white"
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        unlock_initial_background_layer(&mut guard.session);
        guard.capture_original_snapshot();
        sync_color_blindness_gpu_locked(&guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn export_document_bytes(&self, format_ext: String) -> Result<Vec<u8>, EngineError> {
        crate::engine::paint_pro::wal_recovery::clear_stroke_wal();
        let doc = {
            let guard = self.core.lock();
            guard.active_document().ok_or(EngineError::NoActiveDocument)?
        };
        let export_name = format!("export.{}", format_ext.trim_start_matches('.'));
        ensure_export_headroom(&doc, &export_name)?;
        let result = photocraft_io::export(&doc, &export_name, &photocraft_io::ExportOptions::default())
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        Ok(result.bytes)
    }

    pub fn export_animated_gif_bytes(
        &self,
        fps: f32,
        max_dim: u32,
        loop_forever: bool,
        use_layers_as_frames: bool,
    ) -> Result<Vec<u8>, EngineError> {
        let base_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (**ds.doc()).clone()
        };
        let sw = base_doc.size.width.max(1) as usize;
        let sh = base_doc.size.height.max(1) as usize;
        let cap = max_dim.clamp(64, 1080) as usize;
        let (dw, dh) = if sw.max(sh) > cap {
            if sw >= sh {
                (cap, ((sh as f32 * cap as f32 / sw as f32).round() as usize).max(1))
            } else {
                (((sw as f32 * cap as f32 / sh as f32).round() as usize).max(1), cap)
            }
        } else {
            (sw, sh)
        };

        let k = (sw.max(sh) / cap.max(1)) as u32;
        let work_doc = if k >= 2 && photocraft_compose::proxy::proxy_faithful(&base_doc) {
            photocraft_compose::proxy::proxy_document(&base_doc, k)
        } else {
            base_doc
        };

        let buf_to_rgba8 = |buf: &photocraft_compose::Buffer| -> Vec<u8> {
            let mut out = Vec::with_capacity(buf.px.len() * 4);
            for p in &buf.px {
                out.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
                out.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
                out.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
                out.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            out
        };

        let mut frames_rgba: Vec<Vec<u8>> = Vec::new();
        self.cancel_requested.store(false, std::sync::atomic::Ordering::SeqCst);
        if use_layers_as_frames && work_doc.layers.len() >= 1 {
            for target_idx in 0..work_doc.layers.len() {
                if self.cancel_requested.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err(EngineError::CommandFailed { detail: "İşlem kullanıcı tarafından iptal edildi".into() });
                }
                let mut frame_doc = work_doc.clone();
                for (i, l) in frame_doc.layers.iter_mut().enumerate() {
                    l.visible = i == target_idx;
                }
                let reduced = photocraft_compose::render_reduced(&frame_doc, dw as u32, dh as u32);
                frames_rgba.push(buf_to_rgba8(&reduced));
            }
        } else {
            let duration = work_doc.timeline.as_ref().map(|t| t.duration).unwrap_or(1).clamp(1, 120);
            let mut sim = Session::new();
            sim.add_document(work_doc, None);
            sim.set_active(0);
            for f in 0..duration {
                if self.cancel_requested.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err(EngineError::CommandFailed { detail: "İşlem kullanıcı tarafından iptal edildi".into() });
                }
                let _ = sim.execute("timeline.setFrame", json!({ "frame": f as u64 }));
                if let Some(sds) = sim.active() {
                    let reduced = photocraft_compose::render_reduced(sds.doc(), dw as u32, dh as u32);
                    frames_rgba.push(buf_to_rgba8(&reduced));
                }
            }
        }

        if frames_rgba.is_empty() {
            return Err(EngineError::CommandFailed { detail: "GIF için dışa aktarılacak kare bulunamadı".into() });
        }
        let delay_cs = safe_clamp_f32(safe_div_f32(100.0, safe_clamp_f32(fps, 1.0, 60.0, 1.0), 10.0).round(), 2.0, 500.0, 2.0) as u16;
        Ok(encode_gif89a_frames(&frames_rgba, dw as u16, dh as u16, delay_cs, loop_forever))
    }

    pub fn paste_lorem_ipsum_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        guard
            .session
            .execute("type.pasteLoremIpsum", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Lorem Ipsum"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_history_limit(&self, max_states: u32) {
        let mut guard = self.core.lock();
        let states = max_states.clamp(20, 250);
        let mem_mb = match states {
            0..=40 => 256,
            41..=75 => 512,
            76..=120 => 768,
            _ => 1024,
        };
        guard.session.edit_prefs(|p| {
            p.performance.history_states = states;
            p.performance.memory_usage_mb = mem_mb;
        });
    }

    pub fn undo(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.selection_generation = guard.selection_generation.wrapping_add(1);
        guard.clear_all_live_sessions();
        guard
            .session
            .execute("edit.undo", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn redo(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.selection_generation = guard.selection_generation.wrapping_add(1);
        guard.clear_all_live_sessions();
        guard
            .session
            .execute("edit.redo", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn get_document_info(&self) -> Result<DocumentInfo, EngineError> {
        let guard = self.core.lock();
        self.info_from_locked(&guard)
    }

    /// Copies the active selection onto a brand-new independent layer (`layer.new.layerViaCopy`)
    /// so it can immediately be moved, scaled, rotated, or styled with `fx`!
    pub fn layer_via_copy(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.clear_all_live_sessions();
        let has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce yeni katmana kopyalanacak bir alan seç".into(),
            });
        }
        // If active layer is empty (like untouched Çizim Katmanı), target primary photo layer so copy grabs pixels
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let active = ds.active_layer();
            let active_has_px = active
                .and_then(|id| ds.doc().layers.iter().find(|l| l.id == id))
                .is_some_and(|l| match &l.content {
                    LayerContent::Raster(s) => !s.content_bounds().is_empty(),
                    _ => true,
                });
            if active_has_px {
                active
            } else {
                find_primary_photo_raster_layer(ds.doc(), active).map(|(id, _)| id)
            }
        };
        let saved_sel = guard.active_document().and_then(|d| d.selection.clone());
        let before_past = history_past_len(&guard.session);
        if let Some(tid) = target_id {
            guard.session.set_active_layer(Some(tid));
        }
        guard
            .session
            .execute("layer.new.layerViaCopy", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if let Err(e) = restore_selection_if_cleared_locked(&mut guard.session, saved_sel) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(e);
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmana Kopyala"));
        guard.mark_selection_dirty();
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_layer(&self, layer_id: u64) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.session.set_active_layer(Some(LayerId(layer_id)));
        if guard.proxy_preview.is_some() {
            guard.clear_proxy_preview();
            guard.mark_full_dirty();
        }
        Ok(())
    }

    pub fn copy_active_layer_style(&self) -> Result<u32, EngineError> {
        let mut guard = self.core.lock();
        let cloned = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman seçili değil".into(),
            })?;
            let layer = ds.doc().layer(aid).ok_or_else(|| EngineError::CommandFailed {
                detail: "Katman bulunamadı".into(),
            })?;
            layer.effects.clone()
        };
        let count = cloned.items.len() as u32;
        if count == 0 {
            return Err(EngineError::CommandFailed {
                detail: "Bu katmanda kopyalanacak fx stili yok. Çözüm: Önce Katman Stilleri (fx) panelinden bir efekt uygulayın.".into(),
            });
        }
        guard.copied_effects = Some(cloned);
        Ok(count)
    }

    pub fn paste_layer_style_to_active(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_all_live_sessions();
        let copied = guard.copied_effects.clone().filter(|e| !e.items.is_empty()).ok_or_else(|| {
            EngineError::CommandFailed {
                detail: "Önce bir katmandan stil kopyalamalısınız. Çözüm: Kaynak katmanda 'Stili Kopyala'ya dokunun.".into(),
            }
        })?;
        guard
            .session
            .edit("Katman Stili Yapıştır", |doc, active| {
                let id = active.ok_or_else(|| photocraft_engine::EngineError::BadParams {
                    cmd: "layer.layerStyle.paste".into(),
                    msg: "Aktif katman seçili değil".into(),
                })?;
                if doc.effective_locks(id).all {
                    return Err(photocraft_engine::EngineError::Other(
                        "Katman tamamen kilitli — stil yapıştırmak için önce Katmanlar panelinden kilidi açın".into(),
                    ));
                }
                let layer = doc
                    .layer_mut(id)
                    .ok_or(photocraft_engine::EngineError::NoLayer(id))?;
                let mut next = copied.clone();
                next.enabled = true;
                layer.effects = next;
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn flatten_image(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.mask_view_mode = None;
        guard.session.execute("layer.flattenImage", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_history_state(&self, state_index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard.session.execute("history.selectState", json!({ "state": state_index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn create_history_snapshot(&self, name: String) -> Result<HistoryPanelData, EngineError> {
        let mut guard = self.core.lock();
        let p = if name.trim().is_empty() { json!({}) } else { json!({ "name": name.trim() }) };
        guard.session.execute("history.newSnapshot", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Self::build_history_panel_data(&guard)
    }

    pub fn select_history_snapshot(&self, snapshot_id: u64) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard.session.execute("history.selectSnapshot", json!({ "snapshot": snapshot_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_history_snapshot(&self, snapshot_id: u64) -> Result<HistoryPanelData, EngineError> {
        let mut guard = self.core.lock();
        guard.session.execute("history.deleteSnapshot", json!({ "snapshot": snapshot_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Self::build_history_panel_data(&guard)
    }

    pub fn export_document_pro(&self, format_ext: String, quality: u8, scale_pct: u32) -> Result<Vec<u8>, EngineError> {
        crate::engine::paint_pro::wal_recovery::clear_stroke_wal();
        let doc = {
            let guard = self.core.lock();
            guard.active_document().ok_or(EngineError::NoActiveDocument)?
        };
        let export_doc = if scale_pct > 0 && scale_pct < 100 {
            let nw = ((doc.size.width as f32 * (scale_pct as f32 / 100.0)).round() as u32).max(16);
            let nh = ((doc.size.height as f32 * (scale_pct as f32 / 100.0)).round() as u32).max(16);
            let mut ps = Session::new();
            ps.add_document(doc.as_ref().clone(), None);
            ps.set_active(0);
            let _ = ps.execute("image.imageSize", json!({ "width": nw, "height": nh, "resample": "lanczos" }));
            ps.active().map(|ds| Arc::clone(ds.doc())).unwrap_or(doc)
        } else {
            doc
        };
        let ext = format_ext.trim_start_matches('.').to_lowercase();
        let export_name = format!("export.{ext}");
        ensure_export_headroom(&export_doc, &export_name)?;
        let mut opts = photocraft_io::ExportOptions::default();
        let q = quality.clamp(10, 100);
        opts.encode.jpeg_quality = q;
        opts.encode.webp_quality = q;
        opts.tiff_layers = ext == "tiff" || ext == "tif";
        let result = photocraft_io::export(&export_doc, &export_name, &opts)
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        Ok(result.bytes)
    }

    pub fn estimate_export_size_bytes(&self, format_ext: String, quality: u8, scale_pct: u32) -> Result<u64, EngineError> {
        let doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            Arc::clone(ds.doc())
        };
        let ext = format_ext.trim().trim_start_matches('.').to_ascii_lowercase();
        let norm_ext = match ext.as_str() {
            "jpeg" => "jpg",
            "tif" => "tiff",
            "jpg" | "png" | "webp" | "psd" | "psb" | "pcraft" | "tiff" => ext.as_str(),
            _ => "png",
        };
        let export_name = format!("estimate.{norm_ext}");
        // RAM guardrail via PhotoCraft's export_estimate (measures RAM, never returned as disk size)
        let ram_need = photocraft_io::export_estimate::estimate_export_bytes(&doc, &export_name);
        if ram_need > (4u64 << 30) {
            return Err(EngineError::IoFailed {
                detail: "Belge dışa aktarma bellek üst sınırını aşıyor".into(),
            });
        }

        let sc = (scale_pct.clamp(10, 200) as f64) / 100.0;
        let doc_w = doc.size.width.max(1) as f64;
        let doc_h = doc.size.height.max(1) as f64;

        if matches!(norm_ext, "psd" | "psb" | "pcraft" | "tiff") {
            let tile_px = (photocraft_geom::TILE_SIZE as u64) * (photocraft_geom::TILE_SIZE as u64);
            let bpp = (doc.pixel_format().bytes_per_pixel().max(1)) as u64;
            let mut raw_bytes = 0u64;
            for (_, _, layer) in doc.walk() {
                let tiles = layer.surface().map_or(0, |s| s.tile_count())
                    + layer.mask.as_ref().map_or(0, |m| m.surface.tile_count());
                raw_bytes = raw_bytes.saturating_add((tiles as u64).saturating_mul(tile_px).saturating_mul(bpp));
            }
            if raw_bytes == 0 {
                raw_bytes = ((doc_w * doc_h) as u64).saturating_mul(bpp);
            }
            let ratio = match norm_ext {
                "pcraft" => 0.45,
                "tiff" => 0.65,
                _ => 0.55,
            };
            let est = ((raw_bytes as f64) * ratio * sc * sc).round().max(1024.0) as u64;
            return Ok(est);
        }

        // Flat formats (jpg / webp / png): fast 512px thumbnail encode + power-law area scaling
        let thumb = photocraft_compose::thumbnail_buffer(&doc, 512);
        let sample_w = thumb.rect.width().max(1) as u32;
        let sample_h = thumb.rect.height().max(1) as u32;
        let sample_surf = buffer_to_rgba8_surface(&thumb);
        let mut sample_doc = Document::new(
            "Estimate".to_string(),
            Size::new(sample_w, sample_h),
            ColorMode::Rgb,
            SampleType::U8,
        );
        sample_doc.layers.push(Layer::new("Composite", LayerContent::Raster(sample_surf)));

        let q = quality.clamp(10, 100);
        let mut opts = photocraft_io::ExportOptions::default();
        opts.encode.jpeg_quality = q;
        opts.encode.webp_quality = q;
        let res = photocraft_io::export(&sample_doc, &export_name, &opts)
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        let encoded_bytes = res.bytes.len().max(1) as f64;
        let target_area = (doc_w * sc).max(1.0) * (doc_h * sc).max(1.0);
        let sample_area = (f64::from(sample_w) * f64::from(sample_h)).max(1.0);
        let est = (encoded_bytes * (target_area / sample_area).powf(0.88)).round().max(1.0) as u64;
        Ok(est)
    }

    pub fn export_layer_bytes(
        &self,
        layer_id: u64,
        format_ext: String,
    ) -> Result<Vec<u8>, EngineError> {
        let (doc, target_id) = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let tid = if layer_id != 0 {
                LayerId(layer_id)
            } else {
                ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                    detail: "Dışa aktarılacak katman seçili değil".into(),
                })?
            };
            (Arc::clone(ds.doc()), tid)
        };
        let layer_orig = doc
            .layer(target_id)
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Katman bulunamadı".into(),
            })?;
        let mut layer_vis = layer_orig.clone();
        layer_vis.visible = true;

        let canvas = doc.bounds();
        let mut crop = photocraft_compose::layer_bounds(&layer_vis, canvas);
        if !crop.is_empty() {
            // Dynamic margin from active effects (dropShadow distance+size, outerGlow, stroke, etc.), min 48px
            let fx_margin = photocraft_compose::effects::margin(&layer_vis).max(48);
            crop = crop.inflate(fx_margin).intersect(&canvas);
        }
        if crop.is_empty() {
            crop = exact_layer_bounds_locked(&doc, &layer_vis).unwrap_or(canvas);
        }
        if crop.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Seçili katman boş olduğu için dışa aktarılamadı".into(),
            });
        }
        let buf = photocraft_compose::render_layer_in(&doc, &layer_vis, crop);
        if buf.rect.is_empty() || buf.px.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Katman piksel verisi oluşturulamadı".into(),
            });
        }
        let rw = buf.rect.width().max(1) as usize;
        let rh = buf.rect.height().max(1) as usize;
        // Trim transparent border tightly
        let mut min_x = rw;
        let mut min_y = rh;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        for y in 0..rh {
            let row = y * rw;
            for x in 0..rw {
                if buf.px[row + x][3] > 0.004 {
                    if x < min_x { min_x = x; }
                    if y < min_y { min_y = y; }
                    if x + 1 > max_x { max_x = x + 1; }
                    if y + 1 > max_y { max_y = y + 1; }
                }
            }
        }
        if min_x >= max_x || min_y >= max_y {
            return Err(EngineError::CommandFailed {
                detail: "Seçili katmanda görünür piksel yok (tamamen şeffaf). Çözüm: İçeriği olan bir katman seçip tekrar deneyin.".into(),
            });
        }
        let tw = (max_x - min_x).max(1);
        let th = (max_y - min_y).max(1);
        let mut rgba = vec![0u8; tw * th * 4];
        for y in 0..th {
            let srow = (min_y + y) * rw + min_x;
            let drow = y * tw;
            for x in 0..tw {
                let p = buf.px[srow + x];
                let o = (drow + x) * 4;
                rgba[o] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[o + 3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        let surf = Surface::from_interleaved(fmt, Rect::new(0, 0, tw as i32, th as i32), &rgba);
        let mut out_doc = Document::new(
            &layer_orig.name,
            Size::new(tw as u32, th as u32),
            ColorMode::Rgb,
            SampleType::U8,
        );
        out_doc
            .layers
            .push(Layer::new(layer_orig.name.clone(), LayerContent::Raster(surf)));

        let ext = format_ext.trim().trim_start_matches('.').to_lowercase();
        let ext = if ext.is_empty() { "png".to_string() } else { ext };
        let export_name = format!("layer_export.{ext}");
        let res = photocraft_io::export(&out_doc, &export_name, &photocraft_io::ExportOptions::default())
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        Ok(res.bytes)
    }

    pub fn import_swatches_bytes(&self, bytes: Vec<u8>, format: String) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Kartela dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let mut params = json!({
            "data": ks_b64_encode(&bytes),
            "mode": "append"
        });
        let fmt = format.trim().trim_start_matches('.').to_lowercase();
        if matches!(fmt.as_str(), "aco" | "act" | "ase" | "gpl") {
            params["format"] = json!(fmt);
        }
        let val = guard
            .session
            .execute("swatches.import", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn export_swatches_bytes(&self, format: String, group: String) -> Result<Vec<u8>, EngineError> {
        let mut guard = self.core.lock();
        let fmt = match format.trim().trim_start_matches('.').to_lowercase().as_str() {
            "ase" => "ase",
            "gpl" => "gpl",
            "css" => "css",
            "act" => "act",
            _ => "aco",
        };
        let mut params = json!({ "format": fmt });
        if !group.trim().is_empty() {
            params["group"] = json!(group.trim());
        }
        let val = guard
            .session
            .execute("swatches.export", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let data_b64 = val
            .get("data")
            .and_then(Value::as_str)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Kartela dışa aktarım verisi alınamadı".into() })?;
        ks_b64_decode(data_b64)
    }

    pub fn list_document_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("document.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn save_document_preset_pro(
        &self,
        name: String,
        width: u32,
        height: u32,
        resolution_ppi: f32,
    ) -> Result<String, EngineError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Şablon adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "document.presets.save",
                json!({
                    "name": trimmed,
                    "settings": {
                        "width": width.clamp(64, 8192),
                        "height": height.clamp(64, 8192),
                        "resolution": safe_clamp_f32(resolution_ppi, 72.0, 600.0, 72.0) as f64,
                        "mode": "rgb"
                    }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_document_preset_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("document.presets.delete", json!({ "name": name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn import_gradient_grd_bytes(&self, bytes: Vec<u8>, group_name: String) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: ".grd degrade dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let grp = if group_name.trim().is_empty() { "İçe Aktarılan Degrade" } else { group_name.trim() };
        let val = guard
            .session
            .execute(
                "gradient.presets.importGrd",
                json!({
                    "data": ks_b64_encode(&bytes),
                    "group": grp,
                    "replace": false
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn import_pattern_pat_bytes(&self, bytes: Vec<u8>) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: ".pat desen dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("pattern.import", json!({ "data": ks_b64_encode(&bytes) }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn export_pattern_pat_bytes(&self) -> Result<Vec<u8>, EngineError> {
        let guard = self.core.lock();
        let s = &guard.session;
        let mut pats: Vec<photocraft_doc::Pattern> = Vec::with_capacity(s.patterns.items.len());
        for p in &s.patterns.items {
            if s.patterns.stored.contains_key(&p.id) {
                let st = s.preset_store.as_ref().ok_or_else(|| EngineError::CommandFailed {
                    detail: format!("Desen '{}' yüklenemedi: preset deposu yok", p.name),
                })?;
                let mut full_pat = st.load_pattern(&p.id).map_err(|e| EngineError::CommandFailed {
                    detail: format!("Desen '{}' yüklenemedi: {}", p.name, e),
                })?;
                full_pat.name = p.name.clone();
                pats.push(full_pat);
            } else {
                pats.push(p.clone());
            }
        }
        if pats.is_empty() {
            return Err(EngineError::CommandFailed { detail: "Dışa aktarılacak desen bulunamadı".into() });
        }
        let bytes = photocraft_io::pattern_map::write_pat(&pats)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if bytes.is_empty() {
            return Err(EngineError::CommandFailed { detail: "Dışa aktarılacak desen bulunamadı".into() });
        }
        Ok(bytes)
    }

    pub fn actions_import_atn_bytes(
        &self,
        bytes: Vec<u8>,
        set_override: String,
        replace: bool,
    ) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: ".atn eylem dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("data".into(), json!(ks_b64_encode(&bytes)));
        params.insert("replace".into(), json!(replace));
        if !set_override.trim().is_empty() {
            params.insert("set".into(), json!(set_override.trim()));
        }
        let val = guard
            .session
            .execute("actions.load", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_export_atn_bytes(&self, set_name: String) -> Result<Vec<u8>, EngineError> {
        let mut guard = self.core.lock();
        let params = if set_name.trim().is_empty() {
            json!({})
        } else {
            json!({ "set": set_name.trim() })
        };
        let val = guard
            .session
            .execute("actions.save", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let b64 = val
            .get("data")
            .and_then(|v| v.as_str())
            .ok_or_else(|| EngineError::CommandFailed { detail: ".atn verisi üretilemedi".into() })?;
        let out = ks_b64_decode(b64)?;
        if out.is_empty() {
            return Err(EngineError::CommandFailed { detail: "Dışa aktarılacak eylem bulunamadı".into() });
        }
        Ok(out)
    }

    pub fn switch_document_tab_pro(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let idx = index as usize;
        if idx >= guard.session.documents().len() {
            return Err(EngineError::InvalidParams { detail: "Geçersiz belge sekmesi".into() });
        }
        if !guard.session.set_active(idx) {
            return Err(EngineError::CommandFailed { detail: "Belge sekmesine geçilemedi".into() });
        }
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn close_document_tab_pro(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        crate::engine::paint_pro::wal_recovery::clear_stroke_wal();
        let mut guard = self.core.lock();
        let count = guard.session.documents().len();
        if count <= 1 {
            return Err(EngineError::InvalidParams { detail: "Son açık belge kapatılamaz".into() });
        }
        let idx = index as usize;
        if idx >= count {
            return Err(EngineError::InvalidParams { detail: "Geçersiz belge sekmesi".into() });
        }
        if guard.session.close(idx).is_none() {
            return Err(EngineError::CommandFailed { detail: "Belge sekmesi kapatılamadı".into() });
        }
        if guard.session.active().is_none() && !guard.session.documents().is_empty() {
            let next_idx = idx.min(guard.session.documents().len() - 1);
            if !guard.session.set_active(next_idx) {
                return Err(EngineError::CommandFailed { detail: "Kalan belge sekmesi etkinleştirilemedi".into() });
            }
        }
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn new_document_tab_pro(
        &self,
        name: String,
        width: u32,
        height: u32,
        bg_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        crate::engine::paint_pro::wal_recovery::clear_stroke_wal();
        let w = width.clamp(16, 8192);
        let h = height.clamp(16, 8192);
        let bg = match bg_mode.as_str() {
            "black" => "black",
            "transparent" => "transparent",
            _ => "white",
        };
        let mut guard = self.core.lock();
        let title = if name.trim().is_empty() {
            format!("Belge {}", guard.session.documents().len() + 1)
        } else {
            name.trim().to_string()
        };
        guard
            .session
            .execute(
                "file.new",
                json!({
                    "name": title,
                    "width": w,
                    "height": h,
                    "resolution": 72.0,
                    "background": bg
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        unlock_initial_background_layer(&mut guard.session);
        clear_live_sessions_on_doc_switch(&mut guard);
        if let Err(err) = guard.session.execute(
            "document.recent.add",
            json!({
                "settings": {
                    "width": w,
                    "height": h,
                    "resolution": 72.0,
                    "background": bg,
                    "unit": "px"
                }
            }),
        ) {
            eprintln!("[StonebridgeCraft] document.recent.add warning: {err}");
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_export_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("file.export.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn save_export_preset_pro(
        &self,
        name: String,
        format: String,
        quality: u32,
        scale_pct: f32,
    ) -> Result<String, EngineError> {
        let nm = name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Şablon adı boş olamaz".into() });
        }
        let fmt = match format.to_ascii_lowercase().as_str() {
            "jpeg" | "jpg" => "jpg",
            "png" => "png",
            "webp" => "webp",
            "tiff" | "tif" => "tif",
            "tga" => "tga",
            "ico" => "ico",
            _ => "png",
        };
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "file.export.presets.save",
                json!({
                    "name": nm,
                    "settings": {
                        "format": fmt,
                        "quality": quality.clamp(1, 100),
                        "scale": (safe_clamp_f32(scale_pct, 1.0, 1000.0, 100.0)) as f64,
                        "sizing": "scale",
                        "metadata": "none",
                        "profile": "srgb",
                        "resample": "bicubicAutomatic"
                    }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_export_preset_pro(&self, name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "file.export.presets.rename",
                json!({ "name": name.trim(), "newName": new_name.trim() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_export_preset_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("file.export.presets.delete", json!({ "name": name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_recent_canvas_sizes_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("document.recent.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn record_recent_canvas_size_pro(
        &self,
        width: u32,
        height: u32,
        dpi: f32,
        bg_mode: String,
    ) -> Result<String, EngineError> {
        let bg = match bg_mode.as_str() {
            "black" => "black",
            "transparent" => "transparent",
            _ => "white",
        };
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "document.recent.add",
                json!({
                    "settings": {
                        "width": width.clamp(16, 16384),
                        "height": height.clamp(16, 16384),
                        "resolution": safe_clamp_f32(dpi, 36.0, 1200.0, 100.0) as f64,
                        "background": bg,
                        "unit": "px"
                    }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_document_preset_pro(&self, name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "document.presets.rename",
                json!({ "name": name.trim(), "newName": new_name.trim() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_history_snapshot_pro(
        &self,
        snapshot_id: u64,
        new_name: String,
    ) -> Result<HistoryPanelData, EngineError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Anlık görüntü adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard
            .session
            .execute(
                "history.renameSnapshot",
                json!({ "snapshot": snapshot_id, "name": trimmed }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Self::build_history_panel_data(&guard)
    }

    pub fn delete_history_state_pro(&self, state_index: Option<u32>) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let params = match state_index {
            Some(idx) => json!({ "state": idx }),
            None => json!({}),
        };
        guard
            .session
            .execute("history.deleteState", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn new_document_from_history_pro(
        &self,
        state_index: Option<u32>,
        name: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        if let Some(idx) = state_index {
            params.insert("state".into(), json!(idx));
        }
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        guard
            .session
            .execute("history.newDocument", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn clear_history_states_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("history.clear", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        self.info_from_locked(&guard)
    }

    pub fn select_tool_preset_pro(&self, preset_name: String) -> Result<String, EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Araç şablonu adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("tool.presets.select", json!({ "preset": nm }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn save_tool_preset_pro(&self, name: String, tool: String) -> Result<String, EngineError> {
        let nm = name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Araç şablonu adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("name".into(), json!(nm));
        if !tool.trim().is_empty() {
            params.insert("tool".into(), json!(tool.trim()));
        }
        let val = guard
            .session
            .execute("tool.presets.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn save_variable_dataset_pro(
        &self,
        dataset_name: String,
        var_name: String,
        kind: String,
        value: String,
    ) -> Result<String, EngineError> {
        let ds_nm = dataset_name.trim();
        let v_nm = var_name.trim();
        if ds_nm.is_empty() || v_nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Veri kümesi ve değişken adı gerekli".into() });
        }
        let k = match kind.as_str() {
            "visibility" => "visibility",
            "pixels" => "pixels",
            _ => "text",
        };
        let val_json: Value = if k == "visibility" {
            json!(matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1" | "evet" | "acik"))
        } else {
            json!(value)
        };
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute(
                "image.variables.dataSets",
                json!({
                    "append": true,
                    "dataSets": [{
                        "name": ds_nm,
                        "values": [{ "variable": v_nm, "kind": k, "value": val_json }]
                    }]
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn save_gradient_preset_pro(&self, name: String, stops_hex: Vec<String>) -> Result<String, EngineError> {
        if stops_hex.len() < 2 {
            return Err(EngineError::InvalidParams { detail: "Degrade için en az 2 renk durağı gerekli".into() });
        }
        let mut guard = self.core.lock();
        let n = (stops_hex.len() - 1).max(1) as f64;
        let stops: Vec<Value> = stops_hex
            .iter()
            .enumerate()
            .map(|(i, hx)| json!([(i as f64) / n, hx.trim()]))
            .collect();
        let val = guard
            .session
            .execute(
                "gradient.presets.new",
                json!({
                    "name": if name.trim().is_empty() { "Özel Degrade" } else { name.trim() },
                    "stops": stops
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn new_smart_object_via_copy(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.smartObjects.newSmartObjectViaCopy", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Cuts the active selection onto a new layer (`layer.new.layerViaCut`), respecting non-background layer locks
    /// and collapsing Background conversion + cut + deselect into a single Undo step.
    pub fn layer_via_cut_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.clear_all_live_sessions();
        guard.dismiss_compare();
        let has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce yeni katmana kesilecek bir alan seç".into(),
            });
        }
        let (target_id, is_default_bg, is_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let active = ds.active_layer();
            let active_layer_ref = active.and_then(|id| doc.layers.iter().find(|l| l.id == id));
            if let Some(l) = active_layer_ref {
                if !matches!(l.content, LayerContent::Raster(_)) {
                    return Err(EngineError::CommandFailed {
                        detail: "Metin, Şekil veya Akıllı katman doğrudan kesilemez — önce katmanı rasterleştirin veya piksel katmanı seçin".into(),
                    });
                }
            }
            let active_has_px = active_layer_ref
                .is_some_and(|l| match &l.content {
                    LayerContent::Raster(s) => !s.content_bounds().is_empty(),
                    _ => false,
                });
            let tid = if active_has_px {
                active
            } else {
                find_primary_photo_raster_layer(doc, active).map(|(id, _)| id)
            }
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Kesilecek piksel katmanı bulunamadı".into(),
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
                detail: "Katman kilitli — kesmek için önce Katmanlar panelinden kilidi açın".into(),
            });
        }
        let saved_sel = guard.active_document().and_then(|d| d.selection.clone());
        let before_past = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if is_default_bg {
            if let Err(e) = guard.session.execute("layer.new.layerFromBackground", json!({})) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute("layer.new.layerViaCut", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Err(e) = restore_selection_if_cleared_locked(&mut guard.session, saved_sel) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(e);
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmana Kes"));
        guard.mark_selection_dirty();
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn export_patterns_pat_pro(
        &self,
        out_path: String,
        pattern_names: Vec<String>,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let params = if pattern_names.is_empty() {
            json!({"path": out_path})
        } else {
            json!({"path": out_path, "patterns": pattern_names})
        };
        let val = guard
            .session
            .execute("pattern.export", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    /// Copies the merged visible composite (`edit.copyMerged`) and pastes it as a new layer (`edit.paste`)
    /// in a single Undo step, preserving all underlying layers untouched.
    pub fn copy_merged_to_new_layer_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.clear_all_live_sessions();
        guard.dismiss_compare();
        let saved_sel = guard.active_document().and_then(|d| d.selection.clone());
        let before_past = history_past_len(&guard.session);
        if let Err(e) = guard.session.execute("edit.copyMerged", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        // Ensure composite pixel target on multi-channel docs so paste always creates a new layer instead of targeting a channel/mask
        let is_multichannel = guard
            .active_document()
            .is_some_and(|d| !matches!(d.mode, ColorMode::Grayscale | ColorMode::Bitmap));
        if is_multichannel {
            if let Err(e) = guard.session.execute("channel.target.composite", json!({})) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute("edit.pasteSpecial.pasteInPlace", json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Err(e) = restore_selection_if_cleared_locked(&mut guard.session, saved_sel) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(e);
        }
        collapse_history_since(&mut guard.session, before_past, Some("Birleştirip Kopyala"));
        guard.mark_selection_dirty();
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Duplicates the active document into a new tab (`image.duplicate`) so the user can experiment
    /// without touching the original document.
    pub fn duplicate_document_pro(
        &self,
        name: String,
        merged_only: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let clean_name = {
            let t = name.trim();
            if t.is_empty() {
                let base = guard
                    .active_document()
                    .map(|d| d.name.clone())
                    .unwrap_or_else(|| "Belge".to_string());
                format!("{base} Kopya")
            } else {
                t.to_string()
            }
        };
        guard
            .session
            .execute(
                "image.duplicate",
                json!({ "name": clean_name, "mergedOnly": merged_only }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        clear_live_sessions_on_doc_switch(&mut guard);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Purges undo/history RAM caches (`edit.purge.histories`) to reclaim mobile memory on large documents.
    pub fn purge_history_ram_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.clear_all_live_sessions();
        let val = guard
            .session
            .execute("edit.purge.histories", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let fx_bytes = photocraft_compose::purge_effect_cache() as u64;
        let bytes = val.get("bytes").and_then(Value::as_u64).unwrap_or(0).saturating_add(fx_bytes);
        if bytes >= 1_048_576 {
            Ok(format!("{:.1} MB geçmiş belleği temizlendi", bytes as f64 / 1_048_576.0))
        } else if bytes >= 1024 {
            Ok(format!("{} KB geçmiş belleği temizlendi", bytes / 1024))
        } else {
            Ok("Geçmiş önbelleği temizlendi".to_string())
        }
    }

    /// Phase 6 (v3.1.1): Exports active document's adjustment stack as a 3D `.cube` LUT (`file.export.colorLookupTables`).
    /// When `layer_ids` is non-empty, passes `"layers"` and omits `"scope"` per upstream `export.rs:389`.
    pub fn export_color_lookup_table_cube(
        &self,
        size: u32,
        title: String,
        scope: String,
        layer_ids: Vec<u64>,
    ) -> Result<String, EngineError> {
        if !(2..=129).contains(&size) {
            return Err(EngineError::InvalidParams {
                detail: format!("LUT ızgara boyutu 2..=129 aralığında olmalıdır (verilen: {size})"),
            });
        }
        let scope_clean = if scope == "selected" { "selected" } else { "all" };
        let title_clean = if title.trim().is_empty() {
            "StonebridgeCraft LUT"
        } else {
            title.trim()
        };
        let params = if !layer_ids.is_empty() {
            json!({
                "size": size,
                "title": title_clean,
                "layers": layer_ids,
            })
        } else {
            json!({
                "size": size,
                "title": title_clean,
                "scope": scope_clean,
            })
        };
        let mut guard = self.core.lock();
        let out = guard
            .session
            .execute("file.export.colorLookupTables", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        out.get("cube")
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "3D LUT (.cube) çıktısı üretilemedi".into(),
            })
    }

    /// v4.3.2 (#22a): Native hue/saturation Vectorscope (128x64) computed off-lock on a <=256px thumbnail.
    pub fn compute_vectorscope(&self) -> Result<VectorscopeData, EngineError> {
        let doc = {
            let guard = self.core.lock();
            guard.active_document().ok_or(EngineError::NoActiveDocument)?
        };
        let buf = photocraft_compose::thumbnail_buffer(&doc, 256);
        let vs = photocraft_algo::vectorscope::Vectorscope::from_rgba(&buf.px);
        let max_count = vs.counts.iter().copied().max().unwrap_or(0);
        Ok(VectorscopeData {
            hues: photocraft_algo::vectorscope::HUES as u32,
            saturations: photocraft_algo::vectorscope::SATURATIONS as u32,
            samples: vs.samples,
            max_count,
            counts: vs.counts,
        })
    }

    /// v4.3.2 (#22c): Selects a PhotoCraft Proof Setup simulation kind (CMYK plates, legacy Mac RGB, color blindness, profile).
    pub fn set_proof_setup_kind(&self, kind_id: String) -> Result<String, EngineError> {
        let kind = photocraft_engine::proof_sim::ProofKind::from_id(kind_id.trim()).ok_or_else(|| {
            EngineError::InvalidParams {
                detail: format!("Geçersiz prova türü: '{kind_id}'"),
            }
        })?;
        let mut guard = self.core.lock();
        let val = photocraft_engine::proof_sim::set_kind(&mut guard.session, kind)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        sync_color_blindness_gpu_locked(&guard);
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    /// v4.3.2 (#22c): Returns active soft-proofing 3D LUT readiness & metadata for upcoming GPU LUT binding.
    pub fn get_proof_display_lut_info(&self, lut_size: u32) -> Result<String, EngineError> {
        let size = lut_size.clamp(9, 33) as usize;
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let pv = guard.session.color.proof(doc.id);
        let lut_opt = photocraft_engine::proof_sim::display_lut(&guard.session.color, doc, size)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(json!({
            "proofKind": pv.setup.kind.id(),
            "profile": pv.setup.profile.description,
            "proofEnabled": pv.enabled,
            "lutSize": size,
            "hasDisplayLut": lut_opt.is_some(),
        })
        .to_string())
    }
}

impl KastamonuEngine {
    pub(super) fn build_history_panel_data(guard: &EngineCore) -> Result<HistoryPanelData, EngineError> {
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let inspected = photocraft_engine::inspect::document(ds);
        let past = ds.history.past_len();
        let mut states = Vec::new();
        if let Some(arr) = inspected.get("history").and_then(Value::as_array) {
            for (i, v) in arr.iter().enumerate() {
                let label = v.as_str().unwrap_or("Adım").to_string();
                states.push(HistoryStateItem {
                    index: i as u32,
                    label,
                    is_current: i == past,
                    is_redo: i > past,
                });
            }
        }
        let mut snapshots = Vec::new();
        if let Some(arr) = inspected.get("snapshots").and_then(Value::as_array) {
            for v in arr {
                if let (Some(id), Some(name)) = (v.get("id").and_then(Value::as_u64), v.get("name").and_then(Value::as_str)) {
                    snapshots.push(HistorySnapshotItem { id, name: name.to_string() });
                }
            }
        }
        let can_fade = guard.session.edit_state.fade.is_some();
        Ok(HistoryPanelData { states, snapshots, can_fade })
    }
}

fn ensure_export_headroom(doc: &Document, export_name: &str) -> Result<(), EngineError> {
    let est = photocraft_io::export_estimate::estimate_export_bytes(doc, export_name);
    if photocraft_raster::headroom::ensure(est).is_err() {
        let _ = photocraft_compose::purge_effect_cache();
        if photocraft_raster::headroom::ensure(est).is_err() {
            return Err(EngineError::CommandFailed {
                detail: "Yetersiz bellek nedeniyle dışa aktarma başlatılamadı. Çözüm: Ölçeği düşürün veya Geçmiş Belleğini Temizle seçeneğini kullanın.".into(),
            });
        }
    }
    Ok(())
}
