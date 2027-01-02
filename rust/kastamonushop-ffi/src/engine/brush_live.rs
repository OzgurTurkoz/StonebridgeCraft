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
    pub fn begin_live_stroke(
        &self,
        sample: StrokeSample,
        color_hex: String,
        is_eraser: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let target_mask = guard.mask_paint_mode
            && guard.session.active().is_some_and(|ds| {
                ds.active_layer()
                    .and_then(|aid| ds.doc().layer(aid))
                    .is_some_and(|l| l.mask.is_some())
            });
        // Fix #2 (v2.8.1): If user paints with Brush/Pencil while a Type/Shape/Fill/Smart layer is active
        // (and not painting a mask), automatically create a new transparent raster layer above it!
        if !target_mask && !is_eraser {
            let needs_raster = guard.session.active().is_some_and(|ds| {
                ds.active_layer()
                    .and_then(|aid| ds.doc().layer(aid))
                    .is_some_and(|l| !matches!(l.content, LayerContent::Raster(_)))
            });
            if needs_raster {
                guard
                    .session
                    .execute("layer.new.layer", json!({ "name": "Çizim Katmanı" }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        }
        let feel = guard.stroke_feel;
        let mut dynamics = crate::engine::paint_pro::stroke_dynamics::LiveStrokeDynamics::new(feel);
        let dyn_first = dynamics.process_live(&sample).unwrap_or_else(|| sample.clone());
        let mut smoother = crate::engine::paint_pro::smooth_ink::OnlineInkSmoother::new(feel.stabilizer);
        let first_sample = smoother.push(&dyn_first);
        let pt_json = sample_to_json(&first_sample);
        let effective_color = if target_mask && is_eraser {
            "#000000".to_string()
        } else {
            color_hex
        };
        let mut params = json!({
            "points": [pt_json.clone()],
            "color": effective_color
        });
        if target_mask {
            params["target"] = json!("mask");
        } else if is_eraser {
            params["mode"] = json!("clear");
        }
        let live = LiveStroke::begin(&guard.session, &params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let dmg = live.bounds();
        let b = &guard.session.tools.brush;
        let is_round = matches!(*b.tip, photocraft_paint::TipShape::Round);
        let gpu_ok = crate::engine::paint_pro::gpu_brush::is_gpu_analytical_eligible(
            &crate::engine::paint_pro::gpu_brush::GpuBrushEligibility {
                is_round_analytical: is_round && !b.noise && !b.color_dynamics.enabled,
                has_custom_tip: !is_round, has_texture: b.texture.enabled, has_scatter: b.scattering.enabled,
                has_dual_brush: b.dual_brush.enabled, is_mixer_or_wet: b.wet_edges, is_eraser_or_mask: is_eraser || target_mask,
            },
        );
        let use_pressure_size = b.pressure_size
            || (b.shape_dynamics.enabled
                && b.shape_dynamics.size.control == photocraft_paint::Control::PenPressure);
        let min_size_ratio = if use_pressure_size {
            b.shape_dynamics.size.minimum.clamp(0.0, 1.0)
        } else {
            1.0
        };
        guard.gpu_stroke_overlay = if gpu_ok {
            Some(crate::engine::paint_pro::gpu_brush::ActiveGpuStrokeOverlay::begin(
                [first_sample.x, first_sample.y], first_sample.pressure, &effective_color, b.size, b.hardness, b.opacity, b.flow, use_pressure_size, min_size_ratio,
            ))
        } else { None };
        guard.live_stroke = Some(ActiveLiveStroke {
            live,
            points_json: vec![pt_json],
            color_hex: effective_color,
            is_eraser,
            is_pencil: false,
            target_mask,
            size: guard.session.tools.brush.size.clamp(1.0, 400.0),
            smoother,
            dynamics,
            raw_last_xy: (sample.x, sample.y),
            guide_lock: crate::engine::paint_pro::perspective_guide::ActiveGuideLock::begin(sample.x, sample.y),
        });
        if guard.impasto.config.enabled {
            if let Some(ds) = guard.session.active() {
                let (dw, dh) = (ds.doc().size.width, ds.doc().size.height);
                let brush_r = (guard.session.tools.brush.size * 0.5).clamp(1.0, 256.0);
                for s in &smoothed_batch {
                    guard.impasto.deposit_impasto_dab_region(s.x, s.y, brush_r, s.pressure, 0.7, dw, dh);
                }
            }
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn push_live_stroke(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let (min_step, mut raw_last_xy) = match guard.live_stroke.as_ref() {
            Some(a) => ((a.size * 0.15).clamp(0.25, 4.0), a.raw_last_xy),
            None => return Ok(()),
        };
        let min_step2 = min_step * min_step;
        let mut smoothed_batch: Vec<StrokeSample> = Vec::with_capacity(samples.len());
        let guide_cfg = guard.perspective_guide.clone();
        let Some(active) = guard.live_stroke.as_mut() else { return Ok(()); };
        for (idx, s) in samples.iter().enumerate() {
            let is_last = idx + 1 == samples.len();
            let (gx, gy) = active.guide_lock.apply(s.x, s.y, &guide_cfg);
            let mut snapped = s.clone();
            snapped.x = gx;
            snapped.y = gy;
            let dx = snapped.x - raw_last_xy.0;
            let dy = snapped.y - raw_last_xy.1;
            if is_last || dx * dx + dy * dy >= min_step2 {
                raw_last_xy = (snapped.x, snapped.y);
                if let Some(ds) = active.dynamics.process_live(&snapped) { smoothed_batch.push(active.smoother.push(&ds)); }
            }
        }
        active.raw_last_xy = raw_last_xy;
        if smoothed_batch.is_empty() { return Ok(()); }
        let t0 = std::time::Instant::now();
        let pts: Vec<StrokePoint> = smoothed_batch.iter().map(sample_to_stroke_point).collect();
        let dmg = active.live.push(&pts).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        crate::engine::paint_pro::telemetry::record_cpu_dab(t0.elapsed().as_secs_f32() * 1000.0, 0.0);
        for s in &smoothed_batch {
            active.points_json.push(sample_to_json(s));
        }
        let flow = guard.session.tools.brush.flow;
        if let Some(ov) = guard.gpu_stroke_overlay.as_mut() {
            let pts_xy: Vec<([f32; 2], f32)> = smoothed_batch.iter().map(|s| ([s.x, s.y], s.pressure)).collect();
            ov.push_samples(&pts_xy, flow);
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_stroke(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.gpu_stroke_overlay = None;
        let Some(mut active) = guard.live_stroke.take() else {
            return self.info_from_locked(&guard);
        };
        crate::engine::paint_pro::stroke_dynamics::apply_end_taper_to_points_json(&mut active.points_json, active.dynamics.config().taper_end);
        let seed = active.live.seed;
        let bounds = active.live.bounds();
        let mut params = json!({
            "points": active.points_json,
            "color": active.color_hex,
            "seed": seed
        });
        if active.target_mask {
            params["target"] = json!("mask");
        } else if active.is_eraser {
            params["mode"] = json!("clear");
        }
        let cmd_id = if active.is_pencil {
            params["hardness"] = json!(1.0);
            "paint.pencil"
        } else {
            let _ = guard.session.offer_live_stroke(active.live);
            "paint.stroke"
        };
        guard.session.execute(cmd_id, params.clone()).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let (doc_name, doc_w, doc_h, active_lid) = guard.session.active().map(|ds| (ds.doc().name.clone(), ds.doc().size.width, ds.doc().size.height, ds.active_layer.map(|l| l.0))).unwrap_or_default();
        let b_size = guard.session.tools.brush.size;
        let b_op = guard.session.tools.brush.opacity;
        let b_hard = guard.session.tools.brush.hardness;
        let b_preset = guard.session.tools.current_preset.clone();
        crate::engine::paint_pro::wal_recovery::append_stroke_wal_nonblocking(crate::engine::paint_pro::wal_recovery::StrokeWalEntry {
            cmd_id: cmd_id.to_string(),
            color_hex: active.color_hex.clone(),
            is_eraser: active.is_eraser,
            is_pencil: active.is_pencil,
            target_mask: active.target_mask,
            seed,
            points: active.points_json.clone(),
            doc_name,
            doc_w,
            doc_h,
            layer_id: active_lid,
            brush_size: b_size,
            brush_opacity: b_op,
            brush_hardness: b_hard,
            brush_preset_id: b_preset.clone(),
        });
        if guard.stroke_layer.enabled && !active.target_mask {
            let rec = crate::engine::paint_pro::stroke_layer::LiveStrokeRecord {
                stroke: crate::engine::paint_pro::stroke_layer::NonDestructiveStroke::from_points_json(&active.points_json, seed),
                brush_preset_id: b_preset.unwrap_or_else(|| "Round".to_string()),
                size: b_size,
                opacity: b_op,
                hardness: b_hard,
                color_hex: active.color_hex.clone(),
                blend_mode: "normal".to_string(),
                is_eraser: active.is_eraser,
                is_pencil: active.is_pencil,
            };
            guard.stroke_layer.push_record(rec);
        }
        if let Some(ds) = guard.session.active() {
            crate::engine::paint_pro::timelapse::maybe_capture_doc_frame(ds.doc());
        }

        if let Some(cfg) = guard.radial_symmetry.clone() {
            let n = cfg.segments.clamp(2, 16);
            let axis_rad = cfg.rotation_deg.to_radians();
            for k in 0..n {
                let rot_rad = (k as f64) * std::f64::consts::TAU / (n as f64);
                if k > 0 {
                    let mut p = params.clone();
                    p["points"] = Value::Array(transform_stroke_points_json(
                        &active.points_json,
                        cfg.center_x,
                        cfg.center_y,
                        rot_rad,
                        None,
                    ));
                    guard
                        .session
                        .execute(cmd_id, p)
                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                }
                if cfg.is_mandala {
                    let mut pm = params.clone();
                    pm["points"] = Value::Array(transform_stroke_points_json(
                        &active.points_json,
                        cfg.center_x,
                        cfg.center_y,
                        rot_rad,
                        Some(axis_rad),
                    ));
                    guard
                        .session
                        .execute(cmd_id, pm)
                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                }
            }
            guard.mark_full_dirty();
        } else if active.is_pencil || guard.session.active().is_some_and(|ds| ds.symmetry.is_some()) {
            guard.mark_full_dirty();
        } else {
            guard.mark_region_dirty(bounds);
        }
        self.info_from_locked(&guard)
    }

    pub fn cancel_live_stroke(&self) {
        let mut guard = self.core.lock();
        guard.gpu_stroke_overlay = None;
        if let Some(active) = guard.live_stroke.take() {
            let bounds = active.live.bounds();
            guard.mark_region_dirty(bounds);
        }
    }

    pub fn begin_live_pencil(
        &self,
        sample: StrokeSample,
        color_hex: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let needs_raster = guard.session.active().is_some_and(|ds| {
            ds.active_layer()
                .and_then(|aid| ds.doc().layer(aid))
                .is_some_and(|l| !matches!(l.content, LayerContent::Raster(_)))
        });
        if needs_raster {
            guard
                .session
                .execute("layer.new.layer", json!({ "name": "Çizim Katmanı" }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.dismiss_compare();
        let feel = guard.stroke_feel;
        let mut dynamics = crate::engine::paint_pro::stroke_dynamics::LiveStrokeDynamics::new(feel);
        let dyn_first = dynamics.process_live(&sample).unwrap_or_else(|| sample.clone());
        let mut smoother = crate::engine::paint_pro::smooth_ink::OnlineInkSmoother::new(feel.stabilizer);
        let first_sample = smoother.push(&dyn_first);
        let pt_json = sample_to_json(&first_sample);
        let eff_color = if color_hex.trim().is_empty() { "#000000".to_string() } else { color_hex.trim().to_string() };
        let params = json!({
            "points": [pt_json.clone()],
            "color": eff_color,
            "hardness": 1.0
        });
        let live = LiveStroke::begin(&guard.session, &params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let dmg = live.bounds();
        guard.live_stroke = Some(ActiveLiveStroke {
            live,
            points_json: vec![pt_json],
            color_hex: eff_color,
            is_eraser: false,
            is_pencil: true,
            target_mask: false,
            size: guard.session.tools.brush.size.clamp(1.0, 400.0),
            smoother,
            dynamics,
            raw_last_xy: (sample.x, sample.y),
            guide_lock: crate::engine::paint_pro::perspective_guide::ActiveGuideLock::begin(sample.x, sample.y),
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn begin_live_paint_eraser(
        &self,
        sample: StrokeSample,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.live_mixer = None;
        guard.live_paint_eraser = None;
        guard.clear_proxy_preview();

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let layer = ds.doc().layer(aid).ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let is_bg = ds.doc().background().map(|l| l.id) == Some(aid);
            let locked = layer.locks.pixels || layer.locks.all;
            if !is_bg && locked {
                return Err(EngineError::CommandFailed {
                    detail: "Katman kilitli — çizim için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            if !matches!(layer.content, LayerContent::Raster(_)) {
                return Err(EngineError::CommandFailed {
                    detail: "Aktif katman raster değil — üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            (ds.active_layer(), aid, is_bg && locked)
        };

        let before_past_len = history_past_len(&guard.session);
        if before_past_len == 0 {
            return Err(EngineError::CommandFailed {
                detail: "Düz JPG'de eski çizim katmanı yok — yalnızca bu oturumdaki çizimler silinebilir".into(),
            });
        }

        let clamped_size = safe_clamp_f32(size, 4.0, 400.0, 4.0);
        let clamped_hard = safe_clamp_f32(hardness, 0.0, 1.0, 1.0);
        let clamped_op = safe_clamp_f32(opacity, 0.05, 1.0, 1.0);
        let sx = safe_f32(sample.x, 0.0);
        let sy = safe_f32(sample.y, 0.0);
        let p = safe_clamp_f32(sample.pressure, 0.1, 1.0, 1.0);
        let pt_json = json!([sx as f64, sy as f64, p as f64]);
        let mut base_params = json!({
            "points": [pt_json.clone()],
            "size": clamped_size as f64,
            "hardness": clamped_hard as f64,
            "opacity": (clamped_op * 100.0) as f64,
            "eraseToHistory": true
        });

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            guard
                .session
                .execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }

        let live = match LiveRetouch::begin(&guard.session, "paint.historyBrush", &base_params) {
            Ok(l) => l,
            Err(e) => {
                if was_locked {
                    rollback_history_to(&mut guard.session, before_past_len);
                }
                if prev_active.is_some() {
                    guard.session.set_active_layer(prev_active);
                }
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };

        let dmg = live.bounds();
        base_params["points"] = Value::Array(Vec::new());
        guard.live_paint_eraser = Some(ActiveLivePaintEraser {
            live,
            base_params,
            points_json: vec![pt_json],
            target_id,
            prev_active,
            was_locked,
            before_past_len,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn push_live_paint_eraser(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(active) = guard.live_paint_eraser.as_mut() else {
            return Ok(());
        };
        let pts: Vec<StrokePoint> = samples.iter().map(sample_to_stroke_point).collect();
        let dmg = active
            .live
            .push(&pts)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        for s in &samples {
            active.points_json.push(json!([
                safe_f32(s.x, 0.0) as f64,
                safe_f32(s.y, 0.0) as f64,
                safe_clamp_f32(s.pressure, 0.1, 1.0, 1.0) as f64
            ]));
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_paint_eraser(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_paint_eraser.take() else {
            return self.info_from_locked(&guard);
        };
        let bounds = active.live.bounds();
        let mut params = active.base_params;
        params["points"] = Value::Array(active.points_json);

        let _ = guard.session.offer_live_retouch(active.live);
        let res = guard.session.execute("paint.historyBrush", params);
        let relock_res = if active.was_locked {
            guard
                .session
                .execute("layer.setProps", json!({ "layer": active.target_id.0, "locks": { "pixels": true } }))
        } else {
            Ok(Value::Null)
        };
        if active.prev_active.is_some() {
            guard.session.set_active_layer(active.prev_active);
        }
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
            collapse_history_since(&mut guard.session, active.before_past_len, Some("Boya Silgisi"));
        }
        guard.mark_region_dirty(bounds);
        self.info_from_locked(&guard)
    }

    pub fn cancel_live_paint_eraser(&self) {
        let mut guard = self.core.lock();
        if let Some(active) = guard.live_paint_eraser.take() {
            let bounds = active.live.bounds();
            if active.was_locked {
                rollback_history_to(&mut guard.session, active.before_past_len);
            }
            if active.prev_active.is_some() {
                guard.session.set_active_layer(active.prev_active);
            }
            guard.mark_region_dirty(bounds);
        }
    }

}
