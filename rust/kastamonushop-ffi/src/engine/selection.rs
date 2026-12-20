use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use rayon::prelude::*;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{CachedRefineEdgeState, DocumentInfo, EngineError, SelectionBounds, StrokeSample};
use super::helpers::{collapse_history_since, commit_generated_doc_into_active, find_primary_photo_raster_layer, history_past_len, rollback_history_to, safe_clamp_f32, safe_f32};
use super::proxy::ensure_proxy_preview_locked;

#[uniffi::export]
impl KastamonuEngine {
    pub fn resize_image(&self, width: u32, height: u32, resample: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        ensure_proxy_preview_locked(&mut guard)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let s_gen = guard.selection_generation;
        let (scale, proxy_size, base_doc) = {
            let proxy = guard.proxy_preview.as_ref().ok_or(EngineError::NoActiveDocument)?;
            (proxy.scale.max(0.05), (proxy.base_doc.size.width, proxy.base_doc.size.height), Arc::clone(&proxy.base_doc))
        };
        let base_doc_ptr = Arc::as_ptr(&base_doc) as usize;
        let rad_c = safe_clamp_f32(radius, 0.0, 250.0, 0.0);
        let smooth_c = safe_clamp_f32(smooth, 0.0, 100.0, 0.0);
        let feather_c = safe_clamp_f32(feather, 0.0, 250.0, 0.0);
        let contrast_c = safe_clamp_f32(contrast, 0.0, 100.0, 0.0);
        let shift_c = safe_clamp_f32(shift_edge, -100.0, 100.0, 0.0);
        let decon_amt_c = safe_clamp_f32(decontaminate_amount, 0.0, 100.0, 0.0);
        let is_transparent = view_mode == "transparent";
        let decontaminate_eff = decontaminate && is_transparent;

        let mut hasher = DefaultHasher::new();
        base_doc_ptr.hash(&mut hasher);
        s_gen.hash(&mut hasher);
        active_id.map(|id| id.0).hash(&mut hasher);
        proxy_size.hash(&mut hasher);
        rad_c.to_bits().hash(&mut hasher);
        smart_radius.hash(&mut hasher);
        smooth_c.to_bits().hash(&mut hasher);
        feather_c.to_bits().hash(&mut hasher);
        contrast_c.to_bits().hash(&mut hasher);
        shift_c.to_bits().hash(&mut hasher);
        decontaminate_eff.hash(&mut hasher);
        decon_amt_c.to_bits().hash(&mut hasher);
        is_transparent.hash(&mut hasher);
        let key_hash = hasher.finish();

        let refined_doc = if let Some(ref c) = guard.cached_refine_edge {
            if c.key_hash == key_hash {
                Arc::clone(&c.refined_doc)
            } else {
                let mut ps = Session::new();
                let _ = ps.open_document(base_doc.as_ref().clone(), None);
                if let Some(aid) = active_id {
                    ps.set_active_layer(Some(aid));
                }
                let preview_output = if is_transparent { "layerMask" } else { "selection" };
                ps.execute(
                    "select.refineEdge",
                    json!({
                        "radius": (rad_c * scale) as f64,
                        "smartRadius": smart_radius,
                        "smooth": smooth_c as f64,
                        "feather": (feather_c * scale) as f64,
                        "contrast": contrast_c as f64,
                        "shiftEdge": shift_c as f64,
                        "decontaminate": decontaminate_eff,
                        "amount": decon_amt_c as f64,
                        "output": preview_output
                    }),
                ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                let rd = ps.active().map(|ds| Arc::clone(ds.doc())).ok_or(EngineError::NoActiveDocument)?;
                guard.cached_refine_edge = Some(CachedRefineEdgeState { key_hash, refined_doc: Arc::clone(&rd) });
                rd
            }
        } else {
            let mut ps = Session::new();
            let _ = ps.open_document(base_doc.as_ref().clone(), None);
            if let Some(aid) = active_id {
                ps.set_active_layer(Some(aid));
            }
            let preview_output = if is_transparent { "layerMask" } else { "selection" };
            ps.execute(
                "select.refineEdge",
                json!({
                    "radius": (rad_c * scale) as f64,
                    "smartRadius": smart_radius,
                    "smooth": smooth_c as f64,
                    "feather": (feather_c * scale) as f64,
                    "contrast": contrast_c as f64,
                    "shiftEdge": shift_c as f64,
                    "decontaminate": decontaminate_eff,
                    "amount": decon_amt_c as f64,
                    "output": preview_output
                }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            let rd = ps.active().map(|ds| Arc::clone(ds.doc())).ok_or(EngineError::NoActiveDocument)?;
            guard.cached_refine_edge = Some(CachedRefineEdgeState { key_hash, refined_doc: Arc::clone(&rd) });
            rd
        };
        let _ = output;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        match view_mode.as_str() {
            "overlay" => {
                if let Some(sel_surf) = refined_doc.selection.clone() {
                    let mut overlay_doc = (*base_doc).clone();
                    overlay_doc.quick_mask = Some(photocraft_doc::AlphaChannel::new("Refine Overlay", sel_surf));
                    let mut ov_ps = Session::new();
                    let _ = ov_ps.open_document(overlay_doc, None);
                    proxy.session = ov_ps;
                } else {
                    let mut ov_ps = Session::new();
                    let _ = ov_ps.open_document((*refined_doc).clone(), None);
                    proxy.session = ov_ps;
                }
                proxy.selection_only = true;
            }
            "gray" | "matte" => {
                if let Some(sel_surf) = refined_doc.selection.as_ref() {
                    let rect = refined_doc.bounds();
                    let w = rect.width().max(1) as usize;
                    let h = rect.height().max(1) as usize;
                    let raw = sel_surf.read_region(rect);
                    let stride = sel_surf.channels().max(1) as usize;
                    let mut rgba_f32 = vec![0.0f32; w * h * 4];
                    rgba_f32.par_chunks_mut(4).enumerate().for_each(|(i, px)| {
                        let v = safe_clamp_f32(raw.get(i * stride).copied().unwrap_or(0.0), 0.0, 1.0, 0.0);
                        px[0] = v;
                        px[1] = v;
                        px[2] = v;
                        px[3] = 1.0;
                    });
                    let mut gray_surf = Surface::new(PixelFormat::RGBA8);
                    gray_surf.write_region(rect, &rgba_f32);
                    let mut gray_doc = Document::new("Refine Matte".to_string(), refined_doc.size, ColorMode::Rgb, SampleType::U8);
                    gray_doc.layers.push(Layer::new("Matte", LayerContent::Raster(gray_surf)));
                    let mut g_ps = Session::new();
                    let _ = g_ps.open_document(gray_doc, None);
                    proxy.session = g_ps;
                } else {
                    let mut g_ps = Session::new();
                    let _ = g_ps.open_document((*refined_doc).clone(), None);
                    proxy.session = g_ps;
                }
                proxy.selection_only = false;
            }
            "transparent" => {
                let mut t_ps = Session::new();
                let _ = t_ps.open_document((*refined_doc).clone(), None);
                proxy.session = t_ps;
                proxy.selection_only = false;
            }
            _ => {
                let mut o_ps = Session::new();
                let _ = o_ps.open_document((*refined_doc).clone(), None);
                proxy.session = o_ps;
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
        guard.clear_proxy_preview();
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
        ensure_proxy_preview_locked(&mut guard)?;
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        ensure_proxy_preview_locked(&mut guard)?;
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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
        guard.clear_proxy_preview();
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

    /// AI-guided Smart Selection Eraser: snaps spillover background selection cleanly to the
    /// subject boundary using the cached U2-NetP saliency mask + local composite color continuity.
    pub fn ai_smart_erase_selection_stroke_pro(
        &self,
        samples: Vec<StrokeSample>,
        brush_size_px: f32,
        ai_mask_l8: Vec<u8>,
        mask_w: u32,
        mask_h: u32,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        if !brush_size_px.is_finite() || brush_size_px <= 0.0 {
            return Err(EngineError::InvalidParams {
                detail: "Fırça boyutu sonlu ve pozitif olmalıdır.".into(),
            });
        }
        if samples.is_empty() {
            return Err(EngineError::InvalidParams {
                detail: "AI Akıllı Silgi için geçerli darbe örneği bulunamadı.".into(),
            });
        }
        for s in &samples {
            if !s.x.is_finite() || !s.y.is_finite() {
                return Err(EngineError::InvalidParams {
                    detail: "AI Akıllı Silgi koordinatları geçersiz (NaN/Inf).".into(),
                });
            }
        }
        let has_ai_mask = !ai_mask_l8.is_empty();
        if has_ai_mask {
            let expected = (mask_w as usize).saturating_mul(mask_h as usize);
            if mask_w == 0 || mask_h == 0 || ai_mask_l8.len() != expected {
                return Err(EngineError::InvalidParams {
                    detail: "AI maske boyutları bayt uzunluğuyla uyuşmuyor.".into(),
                });
            }
        }

        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();

        let (doc_w, doc_h, roi, comp_px, sel_vals) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let Some(sel) = doc.selection.as_ref() else {
                return Ok(None);
            };
            if sel.content_bounds().is_empty() {
                return Ok(None);
            }
            let dw = doc.size.width.max(1) as i32;
            let dh = doc.size.height.max(1) as i32;
            let radius = safe_clamp_f32(brush_size_px * 0.5, 2.0, 240.0, 14.0);
            let mut min_x = f32::INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for s in &samples {
                min_x = min_x.min(s.x);
                min_y = min_y.min(s.y);
                max_x = max_x.max(s.x);
                max_y = max_y.max(s.y);
            }
            let margin = (radius * 2.5 + 24.0).clamp(24.0, 220.0);
            let x0 = ((min_x - margin).floor() as i32).clamp(0, dw);
            let y0 = ((min_y - margin).floor() as i32).clamp(0, dh);
            let x1 = ((max_x + margin).ceil() as i32).clamp(0, dw);
            let y1 = ((max_y + margin).ceil() as i32).clamp(0, dh);
            if x1 <= x0 || y1 <= y0 {
                let b = sel.content_bounds();
                return Ok((!b.is_empty()).then_some(SelectionBounds {
                    x0: b.x0,
                    y0: b.y0,
                    x1: b.x1,
                    y1: b.y1,
                }));
            }
            let roi = Rect::new(x0, y0, x1, y1);
            let comp = photocraft_compose::render(doc, roi);
            let sel_vals = sel.read_region(roi);
            (dw, dh, roi, comp.px.clone(), sel_vals)
        };

        let rw = roi.width().max(1) as usize;
        let rh = roi.height().max(1) as usize;
        let n = rw * rh;
        if sel_vals.len() < n || comp_px.len() < n {
            return Ok(None);
        }

        let sample_ai_prob = |doc_x: i32, doc_y: i32| -> f32 {
            if !has_ai_mask {
                return 0.0;
            }
            let u = ((doc_x as f32 + 0.5) / (doc_w as f32) * (mask_w as f32) - 0.5)
                .clamp(0.0, (mask_w - 1) as f32);
            let v = ((doc_y as f32 + 0.5) / (doc_h as f32) * (mask_h as f32) - 0.5)
                .clamp(0.0, (mask_h - 1) as f32);
            let x0 = u.floor() as usize;
            let y0 = v.floor() as usize;
            let x1 = (x0 + 1).min(mask_w as usize - 1);
            let y1 = (y0 + 1).min(mask_h as usize - 1);
            let fx = u - x0 as f32;
            let fy = v - y0 as f32;
            let mw = mask_w as usize;
            let v00 = ai_mask_l8[y0 * mw + x0] as f32 / 255.0;
            let v10 = ai_mask_l8[y0 * mw + x1] as f32 / 255.0;
            let v01 = ai_mask_l8[y1 * mw + x0] as f32 / 255.0;
            let v11 = ai_mask_l8[y1 * mw + x1] as f32 / 255.0;
            let top = v00 + (v10 - v00) * fx;
            let bot = v01 + (v11 - v01) * fx;
            (top + (bot - top) * fy).clamp(0.0, 1.0)
        };

        // Rasterize stroke core seeds & compute seed average RGB and AI subject probability
        let radius = safe_clamp_f32(brush_size_px * 0.5, 2.0, 240.0, 14.0);
        let core_r = (radius * 0.65).max(1.5);
        let mut is_seed = vec![false; n];
        let mut in_brush = vec![false; n];
        let mut mark_disc = |cx: f32, cy: f32| {
            let bx0 = ((cx - radius - 1.0).floor() as i32).max(roi.x0);
            let bx1 = ((cx + radius + 1.0).ceil() as i32).min(roi.x1 - 1);
            let by0 = ((cy - radius - 1.0).floor() as i32).max(roi.y0);
            let by1 = ((cy + radius + 1.0).ceil() as i32).min(roi.y1 - 1);
            let r2 = radius * radius;
            let cr2 = core_r * core_r;
            for py in by0..=by1 {
                let dy = (py as f32 + 0.5) - cy;
                let row = (py - roi.y0) as usize * rw;
                for px in bx0..=bx1 {
                    let dx = (px as f32 + 0.5) - cx;
                    let d2 = dx * dx + dy * dy;
                    if d2 <= r2 {
                        let idx = row + (px - roi.x0) as usize;
                        in_brush[idx] = true;
                        if d2 <= cr2 && sel_vals[idx] > 0.05 {
                            is_seed[idx] = true;
                        }
                    }
                }
            }
        };

        let step = (radius * 0.35).max(0.75);
        mark_disc(samples[0].x, samples[0].y);
        for win in samples.windows(2) {
            let (a, b) = (&win[0], &win[1]);
            let d = (b.x - a.x).hypot(b.y - a.y).max(0.001);
            let steps = (d / step).ceil() as i32;
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                mark_disc(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            }
        }

        let mut seed_r = 0.0f64;
        let mut seed_g = 0.0f64;
        let mut seed_b = 0.0f64;
        let mut seed_ai_sum = 0.0f64;
        let mut seed_count = 0usize;
        for ly in 0..rh {
            let row = ly * rw;
            for lx in 0..rw {
                let idx = row + lx;
                if is_seed[idx] {
                    let c = comp_px[idx];
                    seed_r += c[0].clamp(0.0, 1.0) as f64;
                    seed_g += c[1].clamp(0.0, 1.0) as f64;
                    seed_b += c[2].clamp(0.0, 1.0) as f64;
                    seed_ai_sum += sample_ai_prob(roi.x0 + lx as i32, roi.y0 + ly as i32) as f64;
                    seed_count += 1;
                }
            }
        }
        if seed_count == 0 {
            let b = guard
                .active_document()
                .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
                .filter(|r| !r.is_empty())
                .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
            return Ok(b);
        }

        let mean_rgb = [
            (seed_r / seed_count as f64) as f32,
            (seed_g / seed_count as f64) as f32,
            (seed_b / seed_count as f64) as f32,
        ];
        let seed_ai_prob = (seed_ai_sum / seed_count as f64) as f32;
        let spillover_mode = !has_ai_mask || seed_ai_prob < 0.55;

        #[derive(Copy, Clone)]
        struct QueueNode {
            cost: f32,
            idx: usize,
        }
        impl PartialEq for QueueNode {
            fn eq(&self, other: &Self) -> bool {
                self.cost.to_bits() == other.cost.to_bits() && self.idx == other.idx
            }
        }
        impl Eq for QueueNode {}
        impl PartialOrd for QueueNode {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }
        impl Ord for QueueNode {
            fn cmp(&self, other: &Self) -> Ordering {
                other
                    .cost
                    .total_cmp(&self.cost)
                    .then_with(|| self.idx.cmp(&other.idx))
            }
        }

        let max_cost = if spillover_mode { 0.48f32 } else { 0.30f32 };
        let mut best_cost = vec![f32::INFINITY; n];
        let mut erase_mask = vec![0.0f32; n];
        let mut heap: BinaryHeap<QueueNode> = BinaryHeap::new();

        for idx in 0..n {
            if is_seed[idx] {
                let lx = (idx % rw) as i32;
                let ly = (idx / rw) as i32;
                let ai_p = sample_ai_prob(roi.x0 + lx, roi.y0 + ly);
                if spillover_mode && has_ai_mask && ai_p > 0.65 {
                    continue;
                }
                best_cost[idx] = 0.0;
                heap.push(QueueNode { cost: 0.0, idx });
            }
        }

        while let Some(node) = heap.pop() {
            if node.cost > best_cost[node.idx] || node.cost > max_cost {
                continue;
            }
            erase_mask[node.idx] = 1.0;
            let lx = node.idx % rw;
            let ly = node.idx / rw;
            let cur_c = comp_px[node.idx];

            let neighbors: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
            for (dx, dy) in neighbors {
                let nx = lx as isize + dx;
                let ny = ly as isize + dy;
                if nx < 0 || ny < 0 || nx >= rw as isize || ny >= rh as isize {
                    continue;
                }
                let n_idx = (ny as usize) * rw + (nx as usize);
                if sel_vals[n_idx] <= 0.05 {
                    continue;
                }
                if !spillover_mode && !in_brush[n_idx] {
                    continue;
                }
                let ai_p = sample_ai_prob(roi.x0 + nx as i32, roi.y0 + ny as i32);
                let ai_barrier = if spillover_mode && has_ai_mask {
                    if ai_p > 0.65 {
                        1.5
                    } else if ai_p > 0.48 {
                        (ai_p - 0.48) * 1.8
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                if ai_barrier >= max_cost {
                    continue;
                }
                let nc = comp_px[n_idx];
                let d_seed = ((nc[0] - mean_rgb[0]).powi(2)
                    + (nc[1] - mean_rgb[1]).powi(2)
                    + (nc[2] - mean_rgb[2]).powi(2))
                .sqrt()
                    * 0.58;
                let d_step = ((nc[0] - cur_c[0]).powi(2)
                    + (nc[1] - cur_c[1]).powi(2)
                    + (nc[2] - cur_c[2]).powi(2))
                .sqrt()
                    * 0.45;
                let next_cost = node.cost * 0.85 + d_seed * 0.55 + d_step * 0.55 + ai_barrier;
                if next_cost < max_cost && next_cost < best_cost[n_idx] {
                    best_cost[n_idx] = next_cost;
                    heap.push(QueueNode {
                        cost: next_cost,
                        idx: n_idx,
                    });
                }
            }
        }

        // 1px soft anti-aliased edge transition around erased boundary
        let mut soft_erase = erase_mask.clone();
        for ly in 0..rh {
            let row = ly * rw;
            for lx in 0..rw {
                let idx = row + lx;
                if erase_mask[idx] >= 0.99 || sel_vals[idx] <= 0.05 {
                    continue;
                }
                let mut adj = 0u32;
                if lx > 0 && erase_mask[idx - 1] > 0.5 {
                    adj += 1;
                }
                if lx + 1 < rw && erase_mask[idx + 1] > 0.5 {
                    adj += 1;
                }
                if ly > 0 && erase_mask[idx - rw] > 0.5 {
                    adj += 1;
                }
                if ly + 1 < rh && erase_mask[idx + rw] > 0.5 {
                    adj += 1;
                }
                if adj > 0 {
                    let ai_p = sample_ai_prob(roi.x0 + lx as i32, roi.y0 + ly as i32);
                    if !spillover_mode || !has_ai_mask || ai_p <= 0.65 {
                        soft_erase[idx] = (adj as f32 * 0.18).min(0.65);
                    }
                }
            }
        }

        let mut new_sel = sel_vals;
        let mut any_modified = false;
        for i in 0..n {
            let e = soft_erase[i];
            if e > 0.001 && new_sel[i] > 0.001 {
                new_sel[i] = safe_clamp_f32(new_sel[i] * (1.0 - e), 0.0, 1.0, 0.0);
                any_modified = true;
            }
        }

        if any_modified {
            guard
                .session
                .edit("AI Akıllı Silgi", |doc, _| {
                    if let Some(sel) = doc.selection.as_mut() {
                        sel.write_region(roi, &new_sel);
                        if sel.content_bounds().is_empty() {
                            doc.selection = None;
                        }
                    }
                    Ok(())
                })
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            guard.mark_selection_dirty();
        }

        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }
}
