use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent};
use photocraft_engine::Session;
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError, SelectionBounds, StrokeSample};
use super::helpers::{collapse_history_since, commit_generated_doc_into_active, find_primary_photo_raster_layer, history_past_len, rollback_history_to, safe_clamp_f32, safe_f32};
use super::proxy::{ensure_proxy_preview_locked, ensure_proxy_preview_sized_locked};

#[uniffi::export]
impl KastamonuEngine {
    pub fn resize_image(&self, width: u32, height: u32, resample: String) -> Result<DocumentInfo, EngineError> {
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
    pub fn perspective_crop(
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
        if ![tl_x, tl_y, tr_x, tr_y, br_x, br_y, bl_x, bl_y].iter().all(|v| v.is_finite()) {
            return Err(EngineError::InvalidParams { detail: "Geçersiz perspektif köşe koordinatı".into() });
        }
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

    pub fn crop_canvas(&self, x: i32, y: i32, width: i32, height: i32) -> Result<DocumentInfo, EngineError> {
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
    pub fn apply_perspective_crop_pro(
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
    pub fn crop_and_straighten_pro(&self) -> Result<u32, EngineError> {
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

    /// Softens active selection edges (`select.modify.feather`) for seamless cutouts and masks.
    pub fn feather_selection(&self, radius: f32) -> Result<Option<SelectionBounds>, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("select.modify.feather", json!({ "radius": safe_clamp_f32(radius, 0.5, 100.0, 0.5) as f64 }))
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

    pub fn get_selection_bounds(&self) -> Option<SelectionBounds> {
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

    pub fn select_rect(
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
    pub fn select_object_at_point(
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
                "point": [safe_f32(x, 0.0) as f64, safe_f32(y, 0.0) as f64],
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

    pub fn select_magic_wand(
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
        if guard.active_document().and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty())).unwrap_or(false) { guard.session.execute("select.modify.smooth", json!({ "radius": 2 })).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?; }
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
    pub fn select_subject(&self) -> Result<Option<SelectionBounds>, EngineError> {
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

    pub fn select_inverse(&self) -> Result<Option<SelectionBounds>, EngineError> {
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

    pub fn select_deselect(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let _ = guard.session.execute("select.deselect", json!({}));
        guard.dismiss_compare();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn clear_selection_pixels(&self) -> Result<DocumentInfo, EngineError> {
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
            guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        let res = guard.session.execute("edit.clear", json!({}));
        let relock_res = if was_locked {
            guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            )
        } else { Ok(Value::Null) };
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        relock_res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn fill_selection_pixels(&self, color_hex: String) -> Result<DocumentInfo, EngineError> {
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
            guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        let res = guard
            .session
            .execute("edit.fill", json!({ "contents": "color", "color": color_hex }));
        let relock_res = if was_locked {
            guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            )
        } else { Ok(Value::Null) };
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        relock_res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn reveal_selection_mask(&self) -> Result<DocumentInfo, EngineError> {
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

    pub fn select_lasso(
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
                    "feather": safe_clamp_f32(feather, 0.0, 250.0, 0.0) as f64,
                    "antiAlias": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_magnetic_lasso(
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
                    "width": safe_clamp_f32(width, 1.0, 256.0, 1.0) as f64,
                    "contrast": safe_clamp_f32(contrast, 1.0, 100.0, 1.0) as f64,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                    "feather": safe_clamp_f32(feather, 0.0, 250.0, 0.0) as f64,
                    "antiAlias": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_sky(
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
                    "threshold": safe_clamp_f32(threshold, 0.0, 100.0, 0.0) as f64,
                    "softness": safe_clamp_f32(softness, 0.0, 100.0, 0.0) as f64,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_color_range(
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
            "fuzziness": safe_clamp_f32(fuzziness, 0.0, 200.0, 0.0) as f64,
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

    pub fn select_focus_area(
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
                    "range": safe_clamp_f32(range_pct / 100.0, 0.0, 1.0, 0.0) as f64,
                    "noise": safe_clamp_f32(noise_pct / 100.0, 0.0, 1.0, 0.0) as f64,
                    "sampleAllLayers": sample_all_layers,
                    "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn modify_selection(&self, op: String, radius: f32) -> Result<DocumentInfo, EngineError> {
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
            safe_clamp_f32(radius, 1.0, 200.0, 1.0)
        } else {
            safe_clamp_f32(radius, 1.0, 500.0, 1.0)
        };
        guard
            .session
            .execute(cmd, json!({ "radius": r as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn grow_or_similar_selection(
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
                    "tolerance": safe_clamp_f32(tolerance, 0.0, 255.0, 0.0).round() as u32,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_select_sky(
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
        ps.execute(
            "select.sky",
            json!({
                "threshold": safe_clamp_f32(threshold, 0.0, 100.0, 0.0) as f64,
                "softness": safe_clamp_f32(softness, 0.0, 100.0, 0.0) as f64,
                "mode": match mode.as_str() { "add" | "subtract" | "intersect" => mode.as_str(), _ => "replace" },
                "sampleAllLayers": sample_all_layers
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }

    /// v2.0.1: Live coalesced proxy preview for Görsel Boyutlandır (Image Resize) before Uygula.
    pub fn update_proxy_image_resize(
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
        ps.execute(
            "image.imageSize",
            json!({
                "width": pw as u32,
                "height": ph as u32,
                "resample": method,
                "constrainProportions": false
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        proxy.real_size = (width.clamp(16, 8192), height.clamp(16, 8192));
        proxy.session = ps;
        Ok(())
    }

    /// v2.0.1: Live coalesced proxy preview for Seçimi Değiştir (Expand/Contract/Border/Smooth/Feather) before Uygula.
    pub fn update_proxy_modify_selection(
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
        let scaled_r = safe_clamp_f32(radius * proxy.scale, 1.0, 200.0, 100.0);
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        ps.execute(cmd, json!({ "radius": scaled_r as f64 })).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        proxy.selection_only = true;
        proxy.session = ps;
        guard.mark_selection_dirty();
        Ok(())
    }

    pub fn mask_hide_selection(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("layer.layerMask.hideSelection", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_refine_edge(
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
        ps.execute(
            "select.refineEdge",
            json!({
                "radius": (safe_clamp_f32(radius, 0.0, 250.0, 0.0) * scale) as f64,
                "smartRadius": smart_radius,
                "smooth": safe_clamp_f32(smooth, 0.0, 100.0, 0.0) as f64,
                "feather": (safe_clamp_f32(feather, 0.0, 250.0, 0.0) * scale) as f64,
                "contrast": safe_clamp_f32(contrast, 0.0, 100.0, 0.0) as f64,
                "shiftEdge": safe_clamp_f32(shift_edge, -100.0, 100.0, 0.0) as f64,
                "decontaminate": decontaminate && view_mode == "transparent",
                "amount": safe_clamp_f32(decontaminate_amount, 0.0, 100.0, 0.0) as f64,
                "output": preview_output
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
                            let v = safe_clamp_f32(raw.get(i * stride).copied().unwrap_or(0.0), 0.0, 1.0, 0.0);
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
    pub fn apply_refine_edge_pro(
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
                "radius": safe_clamp_f32(radius, 0.0, 250.0, 0.0) as f64,
                "smartRadius": smart_radius,
                "smooth": safe_clamp_f32(smooth, 0.0, 100.0, 0.0) as f64,
                "feather": safe_clamp_f32(feather, 0.0, 250.0, 0.0) as f64,
                "contrast": safe_clamp_f32(contrast, 0.0, 100.0, 1.0) as f64,
                "shiftEdge": safe_clamp_f32(shift_edge, -100.0, 100.0, 0.0) as f64,
                "decontaminate": decontaminate,
                "amount": safe_clamp_f32(decontaminate_amount, 0.0, 100.0, 0.0) as f64,
                "output": output
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_object_at(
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
                "point": [safe_f32(x, 0.0) as f64, safe_f32(y, 0.0) as f64],
                "mode": mode,
                "sampleAllLayers": sample_all,
                "hardEdge": hard_edge
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_object_rect(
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
                "rect": [safe_f32(x, 0.0) as f64, safe_f32(y, 0.0) as f64, safe_f32(w, 0.0).max(4.0) as f64, safe_f32(h, 0.0).max(4.0) as f64],
                "mode": mode,
                "sampleAllLayers": sample_all,
                "hardEdge": hard_edge
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn select_all_canvas(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.session.execute("select.all", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_transform_selection(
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
                ps.execute(
                    "select.transformSelection",
                    json!({ "rect": rect, "quad": quad }),
                ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        }
        proxy.session = ps;
        proxy.selection_only = true;
        guard.mark_selection_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_transform_selection(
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

    pub fn crop_canvas_with_angle(&self, x: i32, y: i32, width: i32, height: i32, angle_deg: f32) -> Result<DocumentInfo, EngineError> {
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
                "angle": safe_clamp_f32(angle_deg, -45.0, 45.0, 0.0) as f64,
                "deleteCroppedPixels": true
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn canvas_size_pro(&self, width: u32, height: u32, anchor: String, extension: String, color_hex: String) -> Result<DocumentInfo, EngineError> {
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

    pub fn trim_canvas(&self, based_on: String) -> Result<DocumentInfo, EngineError> {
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

    pub fn rotate_canvas_arbitrary(&self, angle_deg: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard.session.execute("image.rotation.arbitrary", json!({ "angle": safe_clamp_f32(angle_deg, -180.0, 180.0, 0.0) as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_canvas_size(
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
        ps.execute("image.canvasSize", p).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn float_selection_pro(&self, copy: bool, dx: i32, dy: i32) -> Result<DocumentInfo, EngineError> {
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

    pub fn drop_floating_selection_pro(&self) -> Result<DocumentInfo, EngineError> {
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

    pub fn save_selection_as_channel_pro(&self, name: String) -> Result<DocumentInfo, EngineError> {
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

    pub fn load_channel_as_selection_pro(&self, channel_name: String, invert: bool) -> Result<DocumentInfo, EngineError> {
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

    /// Restores the last deselected selection (`select.reselect`) in one tap.
    pub fn reselect_pro(&self) -> Result<Option<SelectionBounds>, EngineError> {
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
    pub fn load_luminosity_selection_pro(&self) -> Result<Option<SelectionBounds>, EngineError> {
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
}
