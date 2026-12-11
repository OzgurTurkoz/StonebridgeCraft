use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::{Rect, Size};
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::{EngineCore, KastamonuEngine};
use super::types::{DocumentInfo, EngineError, HistoryPanelData, HistorySnapshotItem, HistoryStateItem, SelectionBounds, StrokeSample};
use super::helpers::{clear_live_sessions_on_doc_switch, collapse_history_since, downscale_rgba_bilinear, exact_layer_bounds_locked, find_primary_photo_raster_layer, history_past_len, ks_b64_decode, ks_b64_encode, rollback_history_to, sync_color_blindness_gpu_locked, unlock_initial_background_layer};
use super::proxy::{ensure_proxy_preview_locked, ensure_proxy_preview_sized_locked};

pub(super) fn commit_generated_doc_into_active(
    guard: &mut EngineCore,
    orig_doc_count: usize,
    generated_idx: usize,
    history_label: &str,
) -> Result<(), EngineError> {
    let new_doc = guard
        .session
        .documents()
        .get(generated_idx)
        .map(|ds| (**ds.doc()).clone())
        .ok_or_else(|| EngineError::CommandFailed {
            detail: "Oluşturulan belge okunamadı".into(),
        })?;
    while guard.session.documents().len() > orig_doc_count {
        let _ = guard.session.close(orig_doc_count);
    }
    if orig_doc_count > 0 {
        let _ = guard.session.set_active(orig_doc_count - 1);
        guard
            .session
            .edit(history_label, |doc, active| {
                *doc = new_doc.clone();
                *active = doc.layers.last().map(|l| l.id);
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let top_id = guard
            .session
            .active()
            .and_then(|ds| ds.doc().layers.last().map(|l| l.id));
        guard.session.set_active_layer(top_id);
    } else {
        let idx = guard.session.add_document(new_doc, None);
        guard.session.set_active(idx);
    }
    Ok(())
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

impl KastamonuEngine {
    pub(super) fn new_document_impl(&self, name: String, width: u32, height: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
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

    pub(super) fn export_document_bytes_impl(&self, format_ext: String) -> Result<Vec<u8>, EngineError> {
        let doc = {
            let guard = self.core.lock();
            guard.active_document().ok_or(EngineError::NoActiveDocument)?
        };
        let export_name = format!("export.{}", format_ext.trim_start_matches('.'));
        let result = photocraft_io::export(&doc, &export_name, &photocraft_io::ExportOptions::default())
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        Ok(result.bytes)
    }

    pub(super) fn resize_image_impl(&self, width: u32, height: u32, resample: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let w = width.clamp(16, 8192);
        let h = height.clamp(16, 8192);
        let method = match resample.as_str() {
            "lanczos" | "bicubic" | "bicubicSharper" | "bicubicSmoother" | "preserveDetails" | "bilinear" | "nearest" => resample.as_str(),
            _ => "lanczos",
        };
        guard
            .session
            .execute("image.imageSize", json!({ "width": w, "height": h, "resample": method }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Perspective Crop (`image.perspectiveCrop`): warps a 4-corner convex quad (TL, TR, BR, BL)
    /// into a flat upright rectangle in one undo step.
    pub(super) fn perspective_crop_impl(
        &self,
        tl_x: f32,
        tl_y: f32,
        tr_x: f32,
        tr_y: f32,
        br_x: f32,
        br_y: f32,
        bl_x: f32,
        bl_y: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.live_adjustment = None;
        guard.live_filter = None;
        guard
            .session
            .execute(
                "image.perspectiveCrop",
                json!({
                    "corners": [
                        [tl_x as f64, tl_y as f64],
                        [tr_x as f64, tr_y as f64],
                        [br_x as f64, br_y as f64],
                        [bl_x as f64, bl_y as f64]
                    ],
                    "interpolation": "bicubic"
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn crop_canvas_impl(&self, x: i32, y: i32, width: i32, height: i32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.live_filter = None;
        guard
            .session
            .execute(
                "image.crop",
                json!({
                    "x": x.max(0),
                    "y": y.max(0),
                    "width": width.max(1),
                    "height": height.max(1)
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// 4-corner Perspective Crop (`image.perspectiveCrop`) rectifying a skewed quad onto an upright canvas.
    pub(super) fn apply_perspective_crop_pro_impl(
        &self,
        corners_json: String,
        width: Option<u32>,
        height: Option<u32>,
        interpolation: String,
        flatten_unsupported: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let corners_val: Value = serde_json::from_str(&corners_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        if flatten_unsupported {
            guard
                .session
                .execute("layer.flattenImage", json!({}))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        let mut params = json!({
            "corners": corners_val,
            "interpolation": match interpolation.as_str() {
                "bilinear" | "nearest" | "bicubic" => interpolation.as_str(),
                _ => "bicubic",
            }
        });
        if let Some(w) = width {
            if w >= 16 {
                params["width"] = json!(w);
            }
        }
        if let Some(h) = height {
            if h >= 16 {
                params["height"] = json!(h);
            }
        }
        guard
            .session
            .execute("image.perspectiveCrop", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Crop & Straighten Photos (`file.automate.cropAndStraightenPhotos`) — commits result as an Undoable step.
    pub(super) fn crop_and_straighten_pro_impl(&self) -> Result<u32, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let orig_count = guard.session.documents().len();
        let res = guard
            .session
            .execute("file.automate.cropAndStraightenPhotos", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let photos = res
            .get("photos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if photos.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Tekdüze arka plan üzerinde fotoğraf bulunamadı".into(),
            });
        }
        let first_idx = photos[0]
            .get("document")
            .and_then(Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or(orig_count);
        commit_generated_doc_into_active(&mut guard, orig_count, first_idx, "Oto Kırp & Düzleştir")?;
        guard.mark_full_dirty();
        Ok(photos.len() as u32)
    }

    pub(super) fn export_animated_gif_bytes_impl(
        &self,
        fps: f32,
        max_dim: u32,
        loop_forever: bool,
        use_layers_as_frames: bool,
    ) -> Result<Vec<u8>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let base_doc = (**ds.doc()).clone();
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

        let mut frames_rgba: Vec<Vec<u8>> = Vec::new();
        self.cancel_requested.store(false, std::sync::atomic::Ordering::SeqCst);
        if use_layers_as_frames && base_doc.layers.len() >= 1 {
            for target_idx in 0..base_doc.layers.len() {
                if self.cancel_requested.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err(EngineError::CommandFailed { detail: "İşlem kullanıcı tarafından iptal edildi".into() });
                }
                let mut frame_doc = base_doc.clone();
                for (i, l) in frame_doc.layers.iter_mut().enumerate() {
                    l.visible = i == target_idx;
                }
                let flat = photocraft_compose::flatten(&frame_doc);
                let scaled = downscale_rgba_bilinear(&flat.px, sw, sh, dw, dh);
                frames_rgba.push(scaled);
            }
        } else {
            let duration = base_doc.timeline.as_ref().map(|t| t.duration).unwrap_or(1).clamp(1, 120);
            let mut sim = Session::new();
            sim.add_document(base_doc, None);
            sim.set_active(0);
            for f in 0..duration {
                if self.cancel_requested.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err(EngineError::CommandFailed { detail: "İşlem kullanıcı tarafından iptal edildi".into() });
                }
                let _ = sim.execute("timeline.setFrame", json!({ "frame": f as u64 }));
                if let Some(sds) = sim.active() {
                    let flat = photocraft_compose::flatten(sds.doc());
                    let scaled = downscale_rgba_bilinear(&flat.px, sw, sh, dw, dh);
                    frames_rgba.push(scaled);
                }
            }
        }

        if frames_rgba.is_empty() {
            return Err(EngineError::CommandFailed { detail: "GIF için dışa aktarılacak kare bulunamadı".into() });
        }
        let delay_cs = (100.0 / fps.clamp(1.0, 60.0)).round().clamp(2.0, 500.0) as u16;
        Ok(encode_gif89a_frames(&frames_rgba, dw as u16, dh as u16, delay_cs, loop_forever))
    }

    pub(super) fn paste_lorem_ipsum_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        guard
            .session
            .execute("type.pasteLoremIpsum", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Lorem Ipsum"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn set_history_limit_impl(&self, max_states: u32) {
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

    pub(super) fn undo_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.selection_generation = guard.selection_generation.wrapping_add(1);
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
        guard
            .session
            .execute("edit.undo", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn redo_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.selection_generation = guard.selection_generation.wrapping_add(1);
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_adjustment = None;
        guard.proxy_preview = None;
        guard.live_liquify = None;
        guard.live_filter = None;
        guard
            .session
            .execute("edit.redo", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn get_document_info_impl(&self) -> Result<DocumentInfo, EngineError> {
        let guard = self.core.lock();
        self.info_from_locked(&guard)
    }

    /// Copies the active selection onto a brand-new independent layer (`layer.new.layerViaCopy`)
    /// so it can immediately be moved, scaled, rotated, or styled with `fx`!
    pub(super) fn layer_via_copy_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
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
        if let Some(tid) = target_id {
            guard.session.set_active_layer(Some(tid));
        }
        guard
            .session
            .execute("layer.new.layerViaCopy", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let _ = guard.session.execute("select.deselect", json!({}));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Softens active selection edges (`select.modify.feather`) for seamless cutouts and masks.
    pub(super) fn feather_selection_impl(&self, radius: f32) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("select.modify.feather", json!({ "radius": radius.clamp(0.5, 100.0) as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    pub(super) fn select_layer_impl(&self, layer_id: u64) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.session.set_active_layer(Some(LayerId(layer_id)));
        if guard.proxy_preview.is_some() {
            guard.proxy_preview = None;
            guard.mark_full_dirty();
        }
        Ok(())
    }

    pub(super) fn get_selection_bounds_impl(&self) -> Option<SelectionBounds> {
        let guard = self.core.lock();
        let doc = guard.active_document()?;
        let sel = doc.selection.as_ref()?;
        let b = sel.content_bounds();
        if b.is_empty() {
            None
        } else {
            Some(SelectionBounds {
                x0: b.x0,
                y0: b.y0,
                x1: b.x1,
                y1: b.y1,
            })
        }
    }

    pub(super) fn select_rect_impl(
        &self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        ellipse: bool,
        mode: String,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let m = if mode.is_empty() { "replace" } else { mode.as_str() };
        guard
            .session
            .execute(
                "select.rect",
                json!({
                    "x": x,
                    "y": y,
                    "width": width.max(1),
                    "height": height.max(1),
                    "ellipse": ellipse,
                    "mode": m
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Smart Object-Aware Wand: taps an object (`select.object` point mode) to detect its real
    /// boundary instead of raw RGB flood-fill, falling back to edge-aware `select.quick` if needed.
    pub(super) fn select_object_at_point_impl(
        &self,
        x: i32,
        y: i32,
        mode: String,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let m = if mode.is_empty() { "replace" } else { mode.as_str() };
        let obj_res = guard.session.execute(
            "select.object",
            json!({
                "point": [x as f64, y as f64],
                "sampleAllLayers": true,
                "hardEdge": false,
                "mode": m
            }),
        );
        let has_sel = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
            .unwrap_or(false);
        if obj_res.is_err() || !has_sel {
            let quick_mode = if m == "subtract" { "subtract" } else if m == "add" { "add" } else { "replace" };
            guard
                .session
                .execute(
                    "select.quick",
                    json!({
                        "points": [[x as f64, y as f64]],
                        "size": 44.0,
                        "mode": quick_mode,
                        "sampleAllLayers": true,
                        "enhanceEdge": true
                    }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    pub(super) fn select_magic_wand_impl(
        &self,
        x: i32,
        y: i32,
        tolerance: u32,
        contiguous: bool,
        mode: String,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let m = if mode.is_empty() { "replace" } else { mode.as_str() };
        guard
            .session
            .execute(
                "select.magicWand",
                json!({
                    "x": x,
                    "y": y,
                    "tolerance": tolerance.min(255),
                    "contiguous": contiguous,
                    "antiAlias": true,
                    "sampleAllLayers": true,
                    "mode": m
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        // Smooth tiny 1px jagged speckles for cleaner selection edges
        let _ = guard.session.execute("select.modify.smooth", json!({ "radius": 2 }));
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// One-tap automatic Subject selection (`select.subject`).
    pub(super) fn select_subject_impl(&self) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute(
                "select.subject",
                json!({
                    "sampleAllLayers": true,
                    "mode": "replace"
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    pub(super) fn select_inverse_impl(&self) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("select.inverse", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    pub(super) fn select_deselect_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let _ = guard.session.execute("select.deselect", json!({}));
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn clear_selection_pixels_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let (target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let active = ds.active_layer();
            let chosen = active
                .and_then(|id| ds.doc().layers.iter().find(|l| l.id == id))
                .filter(|l| matches!(l.content, LayerContent::Raster(_)));
            match chosen {
                Some(l) => (l.id, l.locks.pixels),
                None => find_primary_photo_raster_layer(ds.doc(), active).ok_or_else(|| {
                    EngineError::CommandFailed { detail: "Silinecek piksel katmanı bulunamadı".into() }
                })?,
            }
        };
        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute("edit.clear", json!({}));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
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

    pub(super) fn fill_selection_pixels_impl(&self, color_hex: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let (target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let active = ds.active_layer();
            let chosen = active
                .and_then(|id| ds.doc().layers.iter().find(|l| l.id == id))
                .filter(|l| matches!(l.content, LayerContent::Raster(_)));
            match chosen {
                Some(l) => (l.id, l.locks.pixels),
                None => find_primary_photo_raster_layer(ds.doc(), active).ok_or_else(|| {
                    EngineError::CommandFailed { detail: "Doldurulacak piksel katmanı bulunamadı".into() }
                })?,
            }
        };
        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard
            .session
            .execute("edit.fill", json!({ "contents": "color", "color": color_hex }));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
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

    pub(super) fn reveal_selection_mask_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                .map(|(id, _)| id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Maske eklenecek fotoğraf katmanı bulunamadı".into(),
                })?
        };
        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute("layer.layerMask.revealSelection", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn copy_active_layer_style_impl(&self) -> Result<u32, EngineError> {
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

    pub(super) fn paste_layer_style_to_active_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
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

    pub(super) fn select_lasso_impl(
        &self,
        points: Vec<StrokeSample>,
        mode: String,
        feather: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.len() < 3 {
            return Err(EngineError::InvalidParams { detail: "Kement seçimi için en az 3 nokta gerekli".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64])).collect();
        guard
            .session
            .execute(
                "select.lasso",
                json!({
                    "points": pts,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                    "feather": feather.clamp(0.0, 250.0) as f64,
                    "antiAlias": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn select_magnetic_lasso_impl(
        &self,
        points: Vec<StrokeSample>,
        width: f32,
        contrast: f32,
        mode: String,
        feather: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.len() < 3 {
            return Err(EngineError::InvalidParams { detail: "Manyetik kement için en az 3 nokta gerekli".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64])).collect();
        guard
            .session
            .execute(
                "select.magneticLasso",
                json!({
                    "points": pts,
                    "width": width.clamp(1.0, 256.0) as f64,
                    "contrast": contrast.clamp(1.0, 100.0) as f64,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                    "feather": feather.clamp(0.0, 250.0) as f64,
                    "antiAlias": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn select_sky_impl(
        &self,
        threshold: f32,
        softness: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute(
                "select.sky",
                json!({
                    "threshold": threshold.clamp(0.0, 100.0) as f64,
                    "softness": softness.clamp(0.0, 100.0) as f64,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn select_color_range_impl(
        &self,
        preset: String,
        color_hex: String,
        fuzziness: f32,
        invert: bool,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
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
        guard
            .session
            .execute("select.colorRange", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn select_focus_area_impl(
        &self,
        range_pct: f32,
        noise_pct: f32,
        mode: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute(
                "select.focusArea",
                json!({
                    "range": (range_pct / 100.0).clamp(0.0, 1.0) as f64,
                    "noise": (noise_pct / 100.0).clamp(0.0, 1.0) as f64,
                    "sampleAllLayers": sample_all_layers,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn modify_selection_impl(&self, op: String, radius: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = match op.as_str() {
            "expand" => "select.modify.expand",
            "contract" => "select.modify.contract",
            "border" => "select.modify.border",
            "smooth" => "select.modify.smooth",
            "feather" => "select.modify.feather",
            _ => return Err(EngineError::InvalidParams { detail: format!("Geçersiz seçim işlemi: {op}") }),
        };
        let r = if op == "border" {
            radius.clamp(1.0, 200.0)
        } else {
            radius.clamp(1.0, 500.0)
        };
        guard
            .session
            .execute(cmd, json!({ "radius": r as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn grow_or_similar_selection_impl(
        &self,
        similar: bool,
        tolerance: f32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = if similar { "select.similar" } else { "select.grow" };
        guard
            .session
            .execute(
                cmd,
                json!({
                    "tolerance": tolerance.clamp(0.0, 255.0).round() as u32,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_select_sky_impl(
        &self,
        threshold: f32,
        softness: f32,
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
            "select.sky",
            json!({
                "threshold": threshold.clamp(0.0, 100.0) as f64,
                "softness": softness.clamp(0.0, 100.0) as f64,
                "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                "sampleAllLayers": sample_all_layers
            }),
        );
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }

    /// v2.0.1: Live coalesced proxy preview for Görsel Boyutlandır (Image Resize) before Uygula.
    pub(super) fn update_proxy_image_resize_impl(
        &self,
        width: u32,
        height: u32,
        resample: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let orig_w = proxy.real_size.0.max(1) as f32;
        let orig_h = proxy.real_size.1.max(1) as f32;
        let req_w = width.clamp(16, 8192) as f32;
        let req_h = height.clamp(16, 8192) as f32;
        let scale_x = req_w / orig_w;
        let scale_y = req_h / orig_h;
        let base_w = proxy.base_doc.size.width.max(1) as f32;
        let base_h = proxy.base_doc.size.height.max(1) as f32;
        let mut pw = (base_w * scale_x).round().max(16.0);
        let mut ph = (base_h * scale_y).round().max(16.0);
        let max_side = pw.max(ph);
        if max_side > 1024.0 {
            let k = 1024.0 / max_side;
            pw = (pw * k).round().max(16.0);
            ph = (ph * k).round().max(16.0);
        }
        let method = match resample.as_str() {
            "lanczos" | "bicubic" | "bicubicSharper" | "bicubicSmoother" | "preserveDetails" | "bilinear" | "nearest" => resample.as_str(),
            _ => "lanczos",
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute(
            "image.imageSize",
            json!({
                "width": pw as u32,
                "height": ph as u32,
                "resample": method,
                "constrainProportions": false
            }),
        );
        proxy.real_size = (width.clamp(16, 8192), height.clamp(16, 8192));
        proxy.session = ps;
        Ok(())
    }

    /// v2.0.1: Live coalesced proxy preview for Seçimi Değiştir (Expand/Contract/Border/Smooth/Feather) before Uygula.
    pub(super) fn update_proxy_modify_selection_impl(
        &self,
        op: String,
        radius: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let cmd = match op.as_str() {
            "expand" => "select.modify.expand",
            "contract" => "select.modify.contract",
            "border" => "select.modify.border",
            "smooth" => "select.modify.smooth",
            "feather" => "select.modify.feather",
            _ => return Ok(()),
        };
        let scaled_r = (radius * proxy.scale).clamp(1.0, 200.0);
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute(cmd, json!({ "radius": scaled_r as f64 }));
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }

    pub(super) fn flatten_image_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.mask_view_mode = None;
        guard.session.execute("layer.flattenImage", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn mask_hide_selection_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.layerMask.hideSelection", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update_proxy_refine_edge_impl(
        &self,
        radius: f32,
        smart_radius: bool,
        smooth: f32,
        feather: f32,
        contrast: f32,
        shift_edge: f32,
        decontaminate: bool,
        decontaminate_amount: f32,
        output: String,
        view_mode: String,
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
        let preview_output = if view_mode == "transparent" { "layerMask" } else { "selection" };
        let _ = ps.execute(
            "select.refineEdge",
            json!({
                "radius": (radius.clamp(0.0, 250.0) * scale) as f64,
                "smartRadius": smart_radius,
                "smooth": smooth.clamp(0.0, 100.0) as f64,
                "feather": (feather.clamp(0.0, 250.0) * scale) as f64,
                "contrast": contrast.clamp(0.0, 100.0) as f64,
                "shiftEdge": shift_edge.clamp(-100.0, 100.0) as f64,
                "decontaminate": decontaminate && view_mode == "transparent",
                "amount": decontaminate_amount.clamp(0.0, 100.0) as f64,
                "output": preview_output
            }),
        );
        let _ = output;
        match view_mode.as_str() {
            "overlay" => {
                // Render refined alpha mask as live 60 FPS GPU ruby-red overlay
                if let Some(sel_surf) = ps.active().and_then(|ds| ds.doc().selection.clone()) {
                    let mut overlay_doc = (*proxy.base_doc).clone();
                    overlay_doc.quick_mask = Some(photocraft_doc::AlphaChannel::new("Refine Overlay", sel_surf));
                    let mut ov_ps = Session::new();
                    let _ = ov_ps.open_document(overlay_doc, None);
                    proxy.session = ov_ps;
                } else {
                    proxy.session = ps;
                }
                proxy.selection_only = true;
            }
            "gray" => {
                // Render pure black-and-white matte of refined selection
                if let Some(ds) = ps.active() {
                    let d = ds.doc();
                    if let Some(sel_surf) = d.selection.as_ref() {
                        let rect = d.bounds();
                        let w = rect.width().max(1) as usize;
                        let h = rect.height().max(1) as usize;
                        let raw = sel_surf.read_region(rect);
                        let stride = sel_surf.channels().max(1) as usize;
                        let mut rgba_f32 = vec![0.0f32; w * h * 4];
                        for i in 0..(w * h) {
                            let v = raw.get(i * stride).copied().unwrap_or(0.0).clamp(0.0, 1.0);
                            rgba_f32[i * 4] = v;
                            rgba_f32[i * 4 + 1] = v;
                            rgba_f32[i * 4 + 2] = v;
                            rgba_f32[i * 4 + 3] = 1.0;
                        }
                        let mut gray_surf = Surface::new(PixelFormat::RGBA8);
                        gray_surf.write_region(rect, &rgba_f32);
                        let mut gray_doc = Document::new("Refine Matte".to_string(), d.size, ColorMode::Rgb, SampleType::U8);
                        gray_doc.layers.push(Layer::new("Matte", LayerContent::Raster(gray_surf)));
                        let mut g_ps = Session::new();
                        let _ = g_ps.open_document(gray_doc, None);
                        proxy.session = g_ps;
                    } else {
                        proxy.session = ps;
                    }
                } else {
                    proxy.session = ps;
                }
                proxy.selection_only = false;
            }
            "transparent" => {
                proxy.session = ps;
                proxy.selection_only = false;
            }
            _ => {
                // "outline"
                proxy.session = ps;
                proxy.selection_only = true;
            }
        }
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_refine_edge_pro_impl(
        &self,
        radius: f32,
        smart_radius: bool,
        smooth: f32,
        feather: f32,
        contrast: f32,
        shift_edge: f32,
        decontaminate: bool,
        decontaminate_amount: f32,
        output: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "select.refineEdge",
            json!({
                "radius": radius.clamp(0.0, 250.0) as f64,
                "smartRadius": smart_radius,
                "smooth": smooth.clamp(0.0, 100.0) as f64,
                "feather": feather.clamp(0.0, 250.0) as f64,
                "contrast": contrast.clamp(0.0, 100.0) as f64,
                "shiftEdge": shift_edge.clamp(-100.0, 100.0) as f64,
                "decontaminate": decontaminate,
                "amount": decontaminate_amount.clamp(0.0, 100.0) as f64,
                "output": output
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn select_object_at_impl(
        &self,
        x: f32,
        y: f32,
        mode: String,
        sample_all: bool,
        hard_edge: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(
            "select.object",
            json!({
                "point": [x as f64, y as f64],
                "mode": mode,
                "sampleAllLayers": sample_all,
                "hardEdge": hard_edge
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn select_object_rect_impl(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        mode: String,
        sample_all: bool,
        hard_edge: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute(
            "select.object",
            json!({
                "rect": [x as f64, y as f64, w.max(4.0) as f64, h.max(4.0) as f64],
                "mode": mode,
                "sampleAllLayers": sample_all,
                "hardEdge": hard_edge
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn select_all_canvas_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("select.all", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update_proxy_transform_selection_impl(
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
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(ds) = ps.active() {
            if let Some(sel) = ds.doc().selection.as_ref() {
                let b = sel.content_bounds();
                let rect = [b.x0 as f64, b.y0 as f64, b.x1 as f64, b.y1 as f64];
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
                    "select.transformSelection",
                    json!({ "rect": rect, "quad": quad }),
                );
            }
        }
        proxy.session = ps;
        proxy.selection_only = true;
        guard.mark_selection_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_transform_selection_impl(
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
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let rect = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let sel = ds.doc().selection.as_ref().ok_or_else(|| EngineError::CommandFailed { detail: "no selection".into() })?;
            let b = sel.content_bounds();
            [b.x0 as f64, b.y0 as f64, b.x1 as f64, b.y1 as f64]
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
            "select.transformSelection",
            json!({ "rect": rect, "quad": quad }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn crop_canvas_with_angle_impl(&self, x: i32, y: i32, width: i32, height: i32, angle_deg: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "image.crop",
            json!({
                "x": x,
                "y": y,
                "width": width.max(1),
                "height": height.max(1),
                "angle": angle_deg.clamp(-45.0, 45.0) as f64,
                "deleteCroppedPixels": true
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn canvas_size_pro_impl(&self, width: u32, height: u32, anchor: String, extension: String, color_hex: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut p = json!({
            "width": width.clamp(16, 12000),
            "height": height.clamp(16, 12000),
            "units": "px",
            "anchor": anchor,
            "extension": extension
        });
        if extension == "color" {
            p["color"] = json!(color_hex);
        }
        guard.session.execute("image.canvasSize", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn trim_canvas_impl(&self, based_on: String) -> Result<DocumentInfo, EngineError> {
        let bo = match based_on.as_str() {
            "transparent" | "topLeft" | "bottomRight" => based_on.as_str(),
            _ => "transparent",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute(
            "image.trim",
            json!({ "basedOn": bo, "top": true, "bottom": true, "left": true, "right": true }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn rotate_canvas_arbitrary_impl(&self, angle_deg: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute("image.rotation.arbitrary", json!({ "angle": angle_deg.clamp(-180.0, 180.0) as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_canvas_size_impl(
        &self,
        width: u32,
        height: u32,
        anchor: String,
        extension: String,
        color_hex: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05) as f64;
        let pw = ((width as f64) * scale).round().clamp(16.0, 1024.0) as u32;
        let ph = ((height as f64) * scale).round().clamp(16.0, 1024.0) as u32;
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        let mut p = json!({
            "width": pw,
            "height": ph,
            "units": "px",
            "anchor": anchor,
            "extension": extension
        });
        if extension == "color" {
            p["color"] = json!(color_hex);
        }
        let _ = ps.execute("image.canvasSize", p);
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn select_history_state_impl(&self, state_index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute("history.selectState", json!({ "state": state_index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn create_history_snapshot_impl(&self, name: String) -> Result<HistoryPanelData, EngineError> {
        let mut guard = self.core.lock();
        let p = if name.trim().is_empty() { json!({}) } else { json!({ "name": name.trim() }) };
        guard.session.execute("history.newSnapshot", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Self::build_history_panel_data(&guard)
    }

    pub(super) fn select_history_snapshot_impl(&self, snapshot_id: u64) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute("history.selectSnapshot", json!({ "snapshot": snapshot_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn delete_history_snapshot_impl(&self, snapshot_id: u64) -> Result<HistoryPanelData, EngineError> {
        let mut guard = self.core.lock();
        guard.session.execute("history.deleteSnapshot", json!({ "snapshot": snapshot_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Self::build_history_panel_data(&guard)
    }

    pub(super) fn export_document_pro_impl(&self, format_ext: String, quality: u8, scale_pct: u32) -> Result<Vec<u8>, EngineError> {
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
        let mut opts = photocraft_io::ExportOptions::default();
        let q = quality.clamp(10, 100);
        opts.encode.jpeg_quality = q;
        opts.encode.webp_quality = q;
        opts.tiff_layers = ext == "tiff" || ext == "tif";
        let result = photocraft_io::export(&export_doc, &export_name, &opts)
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        Ok(result.bytes)
    }

    pub(super) fn estimate_export_size_bytes_impl(&self, format_ext: String, quality: u8, scale_pct: u32) -> Result<u64, EngineError> {
        let bytes = self.export_document_pro(format_ext, quality, scale_pct)?;
        Ok(bytes.len() as u64)
    }

    pub(super) fn export_layer_bytes_impl(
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

    pub(super) fn import_swatches_bytes_impl(&self, bytes: Vec<u8>, format: String) -> Result<String, EngineError> {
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

    pub(super) fn export_swatches_bytes_impl(&self, format: String, group: String) -> Result<Vec<u8>, EngineError> {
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

    pub(super) fn list_document_presets_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("document.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn save_document_preset_pro_impl(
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
                        "resolution": resolution_ppi.clamp(72.0, 600.0) as f64,
                        "mode": "rgb"
                    }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn delete_document_preset_pro_impl(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("document.presets.delete", json!({ "name": name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn import_gradient_grd_bytes_impl(&self, bytes: Vec<u8>, group_name: String) -> Result<String, EngineError> {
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

    pub(super) fn import_pattern_pat_bytes_impl(&self, bytes: Vec<u8>) -> Result<String, EngineError> {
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

    pub(super) fn export_pattern_pat_bytes_impl(&self) -> Result<Vec<u8>, EngineError> {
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

    pub(super) fn actions_import_atn_bytes_impl(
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

    pub(super) fn actions_export_atn_bytes_impl(&self, set_name: String) -> Result<Vec<u8>, EngineError> {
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

    pub(super) fn save_style_preset_pro_impl(&self, name: String, group_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("name".into(), json!(if name.trim().is_empty() { "Özel Stil" } else { name.trim() }));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        let val = guard
            .session
            .execute("style.presets.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn switch_document_tab_pro_impl(&self, index: u32) -> Result<DocumentInfo, EngineError> {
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

    pub(super) fn close_document_tab_pro_impl(&self, index: u32) -> Result<DocumentInfo, EngineError> {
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

    pub(super) fn new_document_tab_pro_impl(
        &self,
        name: String,
        width: u32,
        height: u32,
        bg_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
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

    pub(super) fn list_export_presets_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("file.export.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn save_export_preset_pro_impl(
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
                        "scale": (scale_pct.clamp(1.0, 1000.0)) as f64,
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

    pub(super) fn rename_export_preset_pro_impl(&self, name: String, new_name: String) -> Result<String, EngineError> {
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

    pub(super) fn delete_export_preset_pro_impl(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("file.export.presets.delete", json!({ "name": name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn list_recent_canvas_sizes_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("document.recent.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn record_recent_canvas_size_pro_impl(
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
                        "resolution": dpi.clamp(36.0, 1200.0) as f64,
                        "background": bg,
                        "unit": "px"
                    }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn rename_document_preset_pro_impl(&self, name: String, new_name: String) -> Result<String, EngineError> {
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

    pub(super) fn rename_history_snapshot_pro_impl(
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

    pub(super) fn delete_history_state_pro_impl(&self, state_index: Option<u32>) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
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

    pub(super) fn new_document_from_history_pro_impl(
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

    pub(super) fn clear_history_states_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("history.clear", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        self.info_from_locked(&guard)
    }

    pub(super) fn float_selection_pro_impl(&self, copy: bool, dx: i32, dy: i32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("select.float", json!({ "copy": copy, "dx": dx, "dy": dy }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn drop_floating_selection_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("select.drop", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn select_tool_preset_pro_impl(&self, preset_name: String) -> Result<String, EngineError> {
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

    pub(super) fn save_tool_preset_pro_impl(&self, name: String, tool: String) -> Result<String, EngineError> {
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

    pub(super) fn save_variable_dataset_pro_impl(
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

    pub(super) fn save_selection_as_channel_pro_impl(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let mut params = serde_json::Map::new();
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        guard
            .session
            .execute("select.saveSelection", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn load_channel_as_selection_pro_impl(&self, channel_name: String, invert: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("select.loadSelection", json!({ "channel": channel_name.trim(), "invert": invert }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn save_gradient_preset_pro_impl(&self, name: String, stops_hex: Vec<String>) -> Result<String, EngineError> {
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

    pub(super) fn new_smart_object_via_copy_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.smartObjects.newSmartObjectViaCopy", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Restores the last deselected selection (`select.reselect`) in one tap.
    pub(super) fn reselect_pro_impl(&self) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        guard
            .session
            .execute("select.reselect", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Loads composite image luminosity as a soft selection (`select.loadLuminosity`) for glow/highlight grading.
    pub(super) fn load_luminosity_selection_pro_impl(&self) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        guard
            .session
            .execute("select.loadLuminosity", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Cuts the active selection onto a new layer (`layer.new.layerViaCut`), respecting non-background layer locks
    /// and collapsing Background conversion + cut + deselect into a single Undo step.
    pub(super) fn layer_via_cut_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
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
        if let Err(e) = guard.session.execute("select.deselect", json!({})) {
            eprintln!("[layer_via_cut_pro] select.deselect warning: {e}");
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmana Kes"));
        guard.mark_selection_dirty();
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn export_patterns_pat_pro_impl(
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
    pub(super) fn copy_merged_to_new_layer_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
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
        let _ = guard.session.execute("select.deselect", json!({}));
        collapse_history_since(&mut guard.session, before_past, Some("Birleştirip Kopyala"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Duplicates the active document into a new tab (`image.duplicate`) so the user can experiment
    /// without touching the original document.
    pub(super) fn duplicate_document_pro_impl(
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
    pub(super) fn purge_history_ram_pro_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.proxy_preview = None;
        guard.live_stroke = None;
        guard.live_dab = None;
        let val = guard
            .session
            .execute("edit.purge.histories", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let bytes = val.get("bytes").and_then(Value::as_u64).unwrap_or(0);
        if bytes >= 1_048_576 {
            Ok(format!("{:.1} MB geçmiş belleği temizlendi", bytes as f64 / 1_048_576.0))
        } else if bytes >= 1024 {
            Ok(format!("{} KB geçmiş belleği temizlendi", bytes / 1024))
        } else {
            Ok("Geçmiş önbelleği temizlendi".to_string())
        }
    }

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
