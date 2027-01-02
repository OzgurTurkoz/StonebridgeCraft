use photocraft_color::PixelFormat;
use photocraft_doc::LayerContent;
use photocraft_engine::brush_cmds::{LiveStroke, live_color_replacement};
use photocraft_engine::brush_cmds::mixer_live::LiveMixer;
use photocraft_engine::retouch_cmds::{LiveDab, LiveRetouch};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use photocraft_paint::StrokePoint;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{AbrBrushSummary, ActiveLiveClone, ActiveLiveDab, ActiveLiveMixer, ActiveLivePaintEraser, ActiveLiveStroke, DocumentInfo, EngineError, RadialSymmetryConfig, SelectionBounds, StrokeSample};
use super::helpers::{collapse_history_since, ensure_paint_target_unlocked_locked, find_primary_photo_raster_layer, history_past_len, ks_b64_encode, rollback_history_to, safe_clamp_f32, safe_f32};
use super::proxy::ensure_proxy_preview_locked;


use super::brush_paint::{sample_to_json, sample_to_stroke_point, transform_stroke_points_json};

#[uniffi::export]
impl KastamonuEngine {
    pub fn begin_live_dab(
        &self,
        tool: String,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        strength: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_all_live_sessions();

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Rötuş uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let clamped_size = safe_clamp_f32(size, 1.0, 400.0, 1.0);
        let clamped_hard = (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round();
        let clamped_str = safe_clamp_f32(strength, 5.0, 100.0, 5.0);
        let adaptive_spacing = if clamped_size > 160.0 {
            38.0
        } else if clamped_size > 100.0 {
            28.0
        } else {
            18.0
        };
        let pt_json = json!([sample.x as f64, sample.y as f64, safe_clamp_f32(sample.pressure, 0.05, 1.0, 1.0) as f64]);

        let (cmd, mut base_params) = match tool.as_str() {
            "smudge" => (
                "paint.smudge".to_string(),
                json!({
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "spacing": adaptive_spacing,
                    "strength": clamped_str,
                    "sampleAllLayers": false
                }),
            ),
            "dodge" => (
                "paint.dodge".to_string(),
                json!({
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "spacing": adaptive_spacing,
                    "range": "midtones",
                    "exposure": clamped_str,
                    "protectTones": true
                }),
            ),
            "burn" => (
                "paint.burn".to_string(),
                json!({
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "spacing": adaptive_spacing,
                    "range": "midtones",
                    "exposure": clamped_str,
                    "protectTones": true
                }),
            ),
            "sponge_saturate" => {
                let sp = if clamped_size > 160.0 { 48.0 } else if clamped_size > 100.0 { 36.0 } else if clamped_size > 50.0 { 26.0 } else { 18.0 };
                (
                    "paint.sponge".to_string(),
                    json!({
                        "size": clamped_size,
                        "hardness": clamped_hard,
                        "spacing": sp,
                        "mode": "saturate",
                        "flow": clamped_str,
                        "vibrance": true
                    }),
                )
            }
            "sponge_desaturate" => {
                let sp = if clamped_size > 160.0 { 48.0 } else if clamped_size > 100.0 { 36.0 } else if clamped_size > 50.0 { 26.0 } else { 18.0 };
                (
                    "paint.sponge".to_string(),
                    json!({
                        "size": clamped_size,
                        "hardness": clamped_hard,
                        "spacing": sp,
                        "mode": "desaturate",
                        "flow": clamped_str,
                        "vibrance": true
                    }),
                )
            }
            "blur_brush" => {
                let sp = if clamped_size > 160.0 { 62.0 } else if clamped_size > 100.0 { 48.0 } else if clamped_size > 50.0 { 36.0 } else { 24.0 };
                (
                    "paint.blur".to_string(),
                    json!({
                        "size": clamped_size,
                        "hardness": clamped_hard,
                        "spacing": sp,
                        "strength": clamped_str
                    }),
                )
            }
            "sharpen_brush" => {
                let sp = if clamped_size > 160.0 { 62.0 } else if clamped_size > 100.0 { 48.0 } else if clamped_size > 50.0 { 36.0 } else { 24.0 };
                (
                    "paint.sharpen".to_string(),
                    json!({
                        "size": clamped_size,
                        "hardness": clamped_hard,
                        "spacing": sp,
                        "strength": clamped_str
                    }),
                )
            }
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Canlı rötuş desteklenmeyen araç: {other}"),
                })
            }
        };
        base_params["points"] = json!([pt_json.clone()]);

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }

        let live = match LiveDab::begin(&guard.session, &cmd, &base_params) {
            Ok(l) => l,
            Err(e) => {
                if was_locked {
                    let _ = guard.session.execute("edit.undo", json!({}));
                }
                if prev_active.is_some() {
                    guard.session.set_active_layer(prev_active);
                }
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };

        let dmg = live.bounds();
        guard.live_dab = Some(ActiveLiveDab {
            live,
            cmd,
            base_params,
            points_json: vec![pt_json],
            target_id,
            prev_active,
            was_locked,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn push_live_dab(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(active) = guard.live_dab.as_mut() else {
            return Ok(());
        };
        let pts: Vec<StrokePoint> = samples.iter().map(sample_to_stroke_point).collect();
        let dmg = active
            .live
            .push(&pts)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        for s in &samples {
            active.points_json.push(json!([safe_f32(s.x, 0.0) as f64, safe_f32(s.y, 0.0) as f64, safe_clamp_f32(s.pressure, 0.05, 1.0, 1.0) as f64]));
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_dab(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_dab.take() else {
            return self.info_from_locked(&guard);
        };
        let bounds = active.live.bounds();
        let mut params = active.base_params;
        params["points"] = Value::Array(active.points_json);

        let _ = guard.session.offer_live_dab(active.live);
        let res = guard.session.execute(&active.cmd, params);
        let relock_res = if active.was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": active.target_id.0, "locks": { "pixels": true } }))
        } else { Ok(Value::Null) };
        if active.prev_active.is_some() { guard.session.set_active_layer(active.prev_active); }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        relock_res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_region_dirty(bounds);
        self.info_from_locked(&guard)
    }

    pub fn cancel_live_dab(&self) {
        let mut guard = self.core.lock();
        if let Some(active) = guard.live_dab.take() {
            let bounds = active.live.bounds();
            if active.was_locked {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            if active.prev_active.is_some() {
                guard.session.set_active_layer(active.prev_active);
            }
            guard.mark_region_dirty(bounds);
        }
    }

    pub fn begin_live_clone(
        &self,
        sample: StrokeSample,
        source_x: f32,
        source_y: f32,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let clamped_size = safe_clamp_f32(size, 1.0, 400.0, 1.0);
        let clamped_hard = (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round();
        let clamped_op = (safe_clamp_f32(opacity, 0.05, 1.0, 1.0) * 100.0).round();
        let base_params = json!({
            "source": [safe_f32(source_x, 0.0) as f64, safe_f32(source_y, 0.0) as f64],
            "size": clamped_size,
            "hardness": clamped_hard,
            "opacity": clamped_op,
            "aligned": true,
            "sampleLayer": "current"
        });
        self.begin_live_retouch_cmd("paint.cloneStamp", base_params, sample)
    }

    pub fn push_live_clone(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(active) = guard.live_clone.as_mut() else {
            return Ok(());
        };
        let pts: Vec<StrokePoint> = samples.iter().map(sample_to_stroke_point).collect();
        let dmg = active
            .live
            .push(&pts)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        for s in &samples {
            active.points_json.push(json!([safe_f32(s.x, 0.0) as f64, safe_f32(s.y, 0.0) as f64, safe_clamp_f32(s.pressure, 0.05, 1.0, 1.0) as f64]));
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_clone(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_clone.take() else {
            return self.info_from_locked(&guard);
        };
        let bounds = active.live.bounds();
        let mut params = active.base_params;
        params["points"] = Value::Array(active.points_json);

        let _ = guard.session.offer_live_retouch(active.live);
        let res = guard.session.execute(&active.cmd, params);
        let relock_res = if active.was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": active.target_id.0, "locks": { "pixels": true } }))
        } else { Ok(Value::Null) };
        if active.prev_active.is_some() { guard.session.set_active_layer(active.prev_active); }
        if let Err(e) = res {
            if active.was_locked {
                rollback_history_to(&mut guard.session, active.before_past_len);
            }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Err(e) = relock_res {
            rollback_history_to(&mut guard.session, active.before_past_len);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if active.was_locked {
            collapse_history_since(&mut guard.session, active.before_past_len, None);
        }
        guard.mark_region_dirty(bounds);
        self.info_from_locked(&guard)
    }

    pub fn cancel_live_clone(&self) {
        let mut guard = self.core.lock();
        if let Some(active) = guard.live_clone.take() {
            let bounds = active.live.bounds();
            if active.was_locked {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            if active.prev_active.is_some() {
                guard.session.set_active_layer(active.prev_active);
            }
            guard.mark_region_dirty(bounds);
        }
    }

    pub fn begin_live_mixer(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        wet: f32,
        load: f32,
        mix: f32,
        flow: f32,
        color_hex: String,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.live_mixer = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Karıştırıcı fırça uygulanacak piksel katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }

        let clamped_size = safe_clamp_f32(size, 1.0, 500.0, 1.0);
        let mixer_spacing = if clamped_size > 160.0 {
            0.48
        } else if clamped_size > 100.0 {
            0.38
        } else if clamped_size > 50.0 {
            0.30
        } else {
            0.22
        };
        let pt_json = sample_to_json(&sample);
        let params = json!({
            "points": [pt_json],
            "size": clamped_size,
            "brush": {
                "size": clamped_size,
                "hardness": safe_clamp_f32(hardness, 0.0, 1.0, 1.0),
                "spacing": mixer_spacing,
                "spacingEnabled": true
            },
            "wet": safe_clamp_f32(wet, 0.0, 100.0, 0.0),
            "load": safe_clamp_f32(load, 0.0, 100.0, 0.0),
            "mix": safe_clamp_f32(mix, 0.0, 100.0, 0.0),
            "flow": safe_clamp_f32(flow, 1.0, 100.0, 1.0),
            "color": color_hex,
            "sampleAllLayers": sample_all_layers,
            "loadAfterStroke": true,
            "cleanAfterStroke": false
        });

        let live = match LiveMixer::begin(&guard.session, &params) {
            Ok(l) => l,
            Err(e) => {
                if was_locked {
                    let _ = guard.session.execute("edit.undo", json!({}));
                }
                if prev_active.is_some() {
                    guard.session.set_active_layer(prev_active);
                }
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };

        let dmg = live.bounds();
        guard.live_mixer = Some(ActiveLiveMixer {
            live,
            target_id,
            prev_active,
            was_locked,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn push_live_mixer(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(active) = guard.live_mixer.as_mut() else {
            return Ok(());
        };
        let pts: Vec<StrokePoint> = samples.iter().map(sample_to_stroke_point).collect();
        let dmg = active
            .live
            .push(&pts)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_mixer(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_mixer.take() else {
            return self.info_from_locked(&guard);
        };
        let params = active
            .live
            .prepare_commit(&mut guard.session)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let res = guard.session.execute("paint.mixerBrush", params);
        let relock_res = if active.was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": active.target_id.0, "locks": { "pixels": true } }))
        } else { Ok(Value::Null) };
        if active.prev_active.is_some() { guard.session.set_active_layer(active.prev_active); }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        relock_res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn begin_live_color_replacement(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        color_hex: String,
        mode: String,
        tolerance: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.live_mixer = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Renk değiştirme uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let safe_mode = match mode.as_str() {
            "hue" | "saturation" | "color" | "luminosity" => mode,
            _ => "color".to_string(),
        };
        let clamped_size = safe_clamp_f32(size, 1.0, 400.0, 1.0);
        let crepl_spacing = if clamped_size > 160.0 {
            0.45
        } else if clamped_size > 100.0 {
            0.35
        } else if clamped_size > 50.0 {
            0.28
        } else {
            0.20
        };
        let pt_json = sample_to_json(&sample);
        let base_params = json!({
            "points": [pt_json.clone()],
            "size": clamped_size,
            "brush": {
                "size": clamped_size,
                "hardness": safe_clamp_f32(hardness, 0.0, 1.0, 1.0),
                "spacing": crepl_spacing,
                "spacingEnabled": true
            },
            "color": color_hex,
            "mode": safe_mode,
            "sampling": "continuous",
            "limits": "discontiguous",
            "tolerance": safe_clamp_f32(tolerance, 1.0, 100.0, 1.0),
            "antiAlias": true
        });

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }

        let live = match live_color_replacement(&guard.session, &base_params) {
            Ok(l) => l,
            Err(e) => {
                if was_locked {
                    let _ = guard.session.execute("edit.undo", json!({}));
                }
                if prev_active.is_some() {
                    guard.session.set_active_layer(prev_active);
                }
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };

        let dmg = live.bounds();
        guard.live_dab = Some(ActiveLiveDab {
            live,
            cmd: "paint.colorReplacement".to_string(),
            base_params,
            points_json: vec![pt_json],
            target_id,
            prev_active,
            was_locked,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn apply_patch_tool(
        &self,
        dx: i32,
        dy: i32,
        mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Yama uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let safe_mode = if mode == "destination" { "destination" } else { "source" };
        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        let res = guard.session.execute("paint.patch", json!({ "offset": [dx, dy], "mode": safe_mode }));
        let relock_res = if was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }))
        } else { Ok(Value::Null) };
        if prev_active.is_some() { guard.session.set_active_layer(prev_active); }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Err(e) = relock_res {
            rollback_history_to(&mut guard.session, before_past_unlock);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_red_eye(
        &self,
        x: f32,
        y: f32,
        pupil_size: f32,
        darken: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Kırmızı göz düzeltilecek fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        let res = guard.session.execute(
            "paint.redEye",
            json!({
                "x": safe_f32(x, 0.0).round() as i32,
                "y": safe_f32(y, 0.0).round() as i32,
                "pupilSize": safe_clamp_f32(pupil_size, 1.0, 100.0, 1.0),
                "darken": safe_clamp_f32(darken, 0.0, 100.0, 0.0)
            }),
        );
        let relock_res = if was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }))
        } else { Ok(Value::Null) };
        if prev_active.is_some() { guard.session.set_active_layer(prev_active); }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Err(e) = relock_res {
            rollback_history_to(&mut guard.session, before_past_unlock);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn begin_live_background_eraser(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        tolerance: f32,
        limits: String,
        protect_foreground: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Silinecek fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pt_json = json!([sample.x as f64, sample.y as f64, safe_clamp_f32(sample.pressure, 0.05, 1.0, 1.0) as f64]);
        let lim = match limits.as_str() {
            "discontiguous" | "contiguous" | "findEdges" => limits.as_str(),
            _ => "contiguous",
        };
        let base_params = json!({
            "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64,
            "hardness": safe_clamp_f32(hardness, 0.0, 1.0, 1.0) as f64,
            "sampling": "continuous",
            "limits": lim,
            "tolerance": safe_clamp_f32(tolerance, 1.0, 100.0, 1.0) as f64,
            "protectForegroundColor": protect_foreground
        });
        let mut init_params = base_params.clone();
        init_params["points"] = json!([pt_json.clone()]);
        let live = photocraft_engine::eraser_cmds::live_background_eraser(&guard.session, &init_params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let dmg = live.bounds();
        guard.live_dab = Some(ActiveLiveDab {
            live,
            cmd: "paint.backgroundEraser".to_string(),
            base_params,
            points_json: vec![pt_json],
            target_id,
            prev_active,
            was_locked: false,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn configure_clone_source(
        &self,
        slot: u32,
        scale_x: f32,
        scale_y: f32,
        rotation_deg: f32,
        flip_h: bool,
        flip_v: bool,
        show_overlay: bool,
        overlay_opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let idx = slot.min(4);
        guard.session.execute("cloneSource.select", json!({ "index": idx })).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.session.execute(
            "cloneSource.set",
            json!({
                "index": idx,
                "scale": [safe_clamp_f32(scale_x, 10.0, 400.0, 100.0) as f64, safe_clamp_f32(scale_y, 10.0, 400.0, 100.0) as f64],
                "rotation": safe_clamp_f32(rotation_deg, -180.0, 180.0, 0.0) as f64,
                "flipH": flip_h,
                "flipV": flip_v,
                "select": true
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.session.execute(
            "cloneSource.overlay",
            json!({
                "show": show_overlay,
                "opacity": safe_clamp_f32(overlay_opacity, 5.0, 100.0, 100.0) as f64
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn reset_clone_source_transform(&self, slot: u32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.session.execute("cloneSource.resetTransform", json!({ "index": slot.min(4) })).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

}
