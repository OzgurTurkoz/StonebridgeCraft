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
use super::proxy::ensure_proxy_preview_sized_locked;

pub(super) fn transform_stroke_points_json(
    points_json: &[Value],
    cx: f64,
    cy: f64,
    angle_rad: f64,
    mirror_axis_rad: Option<f64>,
) -> Vec<Value> {
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    let mirror_dir = mirror_axis_rad.map(|a| (a.cos(), a.sin()));
    points_json
        .iter()
        .map(|v| {
            let mut arr = match v.as_array() {
                Some(a) if a.len() >= 2 => a.clone(),
                _ => return v.clone(),
            };
            let x0 = arr[0].as_f64().unwrap_or(0.0);
            let y0 = arr[1].as_f64().unwrap_or(0.0);
            let mut dx = x0 - cx;
            let mut dy = y0 - cy;
            if let Some((ux, uy)) = mirror_dir {
                let along = dx * ux + dy * uy;
                dx = 2.0 * along * ux - dx;
                dy = 2.0 * along * uy - dy;
            }
            let rx = cx + dx * cos_a - dy * sin_a;
            let ry = cy + dx * sin_a + dy * cos_a;
            arr[0] = json!(rx);
            arr[1] = json!(ry);
            Value::Array(arr)
        })
        .collect()
}

pub(super) fn sample_to_json(pt: &StrokeSample) -> Value {
    json!({
        "x": safe_f32(pt.x, 0.0),
        "y": safe_f32(pt.y, 0.0),
        "pressure": safe_clamp_f32(pt.pressure, 0.01, 1.0, 1.0),
        "tiltX": safe_f32(pt.tilt_x, 0.0),
        "tiltY": safe_f32(pt.tilt_y, 0.0)
    })
}

pub(super) fn sample_to_stroke_point(pt: &StrokeSample) -> StrokePoint {
    StrokePoint {
        x: safe_f32(pt.x, 0.0) as f64,
        y: safe_f32(pt.y, 0.0) as f64,
        pressure: safe_clamp_f32(pt.pressure, 0.01, 1.0, 1.0),
        tilt_x: safe_f32(pt.tilt_x, 0.0),
        tilt_y: safe_f32(pt.tilt_y, 0.0),
        ..Default::default()
    }
}

#[uniffi::export]
impl KastamonuEngine {
    /// Applies a native PhotoCraft retouch stroke (`spot_heal`, `smudge`, `dodge`, `burn`)
    /// by automatically targeting the primary photo raster layer and restoring its lock afterward.
    pub fn apply_retouch_stroke(
        &self,
        tool: String,
        samples: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        strength: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if samples.is_empty() {
            let guard = self.core.lock();
            return self.info_from_locked(&guard);
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;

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

        // retouch_cmds.rs expects points as [[x, y, pressure], ...] arrays and hardness in 0..100%
        let pts_json: Vec<Value> = samples
            .iter()
            .map(|pt| json!([pt.x as f64, pt.y as f64, safe_clamp_f32(pt.pressure, 0.05, 1.0, 1.0) as f64]))
            .collect();
        let clamped_size = if tool == "spot_heal" {
            safe_clamp_f32(size, 1.0, 140.0, 1.0)
        } else {
            safe_clamp_f32(size, 1.0, 400.0, 1.0)
        };
        let clamped_hard = (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round();
        let clamped_str = safe_clamp_f32(strength, 5.0, 100.0, 5.0);

        let (cmd, params) = match tool.as_str() {
            "spot_heal" => (
                "paint.spotHealing",
                json!({
                    "points": pts_json,
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "type": "proximityMatch",
                    "sampleAllLayers": false
                }),
            ),
            "smudge" => (
                "paint.smudge",
                json!({
                    "points": pts_json,
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "strength": clamped_str,
                    "sampleAllLayers": false
                }),
            ),
            "dodge" => (
                "paint.dodge",
                json!({
                    "points": pts_json,
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "range": "midtones",
                    "exposure": clamped_str,
                    "protectTones": true
                }),
            ),
            "burn" => (
                "paint.burn",
                json!({
                    "points": pts_json,
                    "size": clamped_size,
                    "hardness": clamped_hard,
                    "range": "midtones",
                    "exposure": clamped_str,
                    "protectTones": true
                }),
            ),
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen rötuş aracı: {other}"),
                })
            }
        };

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        let res = guard.session.execute(cmd, params);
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
        if was_locked { collapse_history_since(&mut guard.session, before_past_unlock, None); }
        let pad = (clamped_size * 1.4).ceil() as i32;
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for s in &samples {
            let sx = s.x.round() as i32;
            let sy = s.y.round() as i32;
            min_x = min_x.min(sx - pad);
            min_y = min_y.min(sy - pad);
            max_x = max_x.max(sx + pad);
            max_y = max_y.max(sy + pad);
        }
        if min_x < max_x && min_y < max_y {
            guard.mark_region_dirty(Rect::new(min_x, min_y, max_x, max_y));
        } else {
            guard.mark_full_dirty();
        }
        self.info_from_locked(&guard)
    }

    pub fn set_symmetry(&self, mode: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let m = mode.trim().to_ascii_lowercase();
        if m.is_empty() || m == "off" {
            let _ = guard.session.execute("paint.symmetryDisable", json!({}));
            return Ok(());
        }
        guard
            .session
            .execute("paint.setSymmetry", json!({ "mode": m }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    /// Native Paint Bucket (`paint.bucket`) flood-fill at `(x, y)` with tolerance & contiguous option.
    pub fn apply_paint_bucket(
        &self,
        x: i32,
        y: i32,
        color_hex: String,
        tolerance: u32,
        contiguous: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        guard
            .session
            .execute(
                "paint.bucket",
                json!({
                    "x": x,
                    "y": y,
                    "color": color_hex,
                    "tolerance": tolerance.min(255),
                    "contiguous": contiguous,
                    "antiAlias": true,
                    "sampleAllLayers": true,
                    "opacity": 100.0
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Full Painting Symmetry Pro: vertical, horizontal, dual, diagonal (with movable center & rotation) + radial & mandala (2..16 arms).
    pub fn set_symmetry_pro(
        &self,
        mode: String,
        center_x: f32,
        center_y: f32,
        rotation_deg: f32,
        segments: u32,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let m = mode.trim().to_ascii_lowercase();
        if m.is_empty() || m == "off" || m == "none" {
            guard.radial_symmetry = None;
            let _ = guard.session.execute("paint.symmetryDisable", json!({}));
            guard.mark_full_dirty();
            return Ok("off".into());
        }
        if m == "radial" || m == "mandala" {
            let _ = guard.session.execute("paint.symmetryDisable", json!({}));
            let segs = if m == "mandala" {
                segments.clamp(2, 12)
            } else {
                segments.clamp(2, 16)
            };
            guard.radial_symmetry = Some(RadialSymmetryConfig {
                is_mandala: m == "mandala",
                center_x: f64::from(safe_f32(center_x, 0.0)),
                center_y: f64::from(safe_f32(center_y, 0.0)),
                rotation_deg: f64::from(safe_f32(rotation_deg, 0.0)),
                segments: segs,
            });
            guard.mark_full_dirty();
            return Ok(m);
        }
        guard.radial_symmetry = None;
        let valid = match m.as_str() {
            "vertical" | "horizontal" | "dual" | "diagonal" => m.as_str(),
            _ => "vertical",
        };
        guard
            .session
            .execute(
                "paint.setSymmetry",
                json!({
                    "mode": valid,
                    "center": [f64::from(center_x), f64::from(center_y)],
                    "rotation": f64::from(rotation_deg)
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(valid.to_string())
    }

    /// Symmetry from Path (`paint.symmetryFromPath`): mirrors brush/pencil/eraser strokes across a Bezier work or layer path.
    pub fn set_symmetry_from_path(&self, path_name: String) -> Result<u32, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.radial_symmetry = None;
        let target = if path_name.trim().is_empty() {
            "work".to_string()
        } else {
            path_name.trim().to_string()
        };
        let res = guard
            .session
            .execute("paint.symmetryFromPath", json!({ "name": target }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(res.get("segments").and_then(Value::as_u64).unwrap_or(1) as u32)
    }

    pub fn set_mask_paint_mode(&self, enabled: bool) {
        let mut guard = self.core.lock();
        guard.mask_paint_mode = enabled;
    }

    pub fn set_brush(
        &self,
        size: f32,
        hardness: f32,
        opacity: f32,
        flow: f32,
        color_hex: String,
    ) -> Result<(), EngineError> {
        let clamped_size = safe_clamp_f32(size, 1.0, 1000.0, 1.0);
        let adaptive_spacing = if clamped_size > 180.0 {
            0.36
        } else if clamped_size > 100.0 {
            0.22
        } else if clamped_size > 50.0 {
            0.15
        } else if clamped_size <= 4.0 {
            0.25
        } else {
            0.10
        };
        let mut guard = self.core.lock();
        let use_spacing = if guard.custom_brush_spacing {
            guard.session.tools.brush.spacing
        } else {
            adaptive_spacing
        };
        if !color_hex.trim().is_empty() {
            guard.session.execute("tools.setColors", json!({ "foreground": color_hex.trim() })).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.session.tools.brush.size = clamped_size;
        guard.session.tools.brush.hardness = safe_clamp_f32(hardness, 0.0, 1.0, 1.0);
        guard.session.tools.brush.opacity = safe_clamp_f32(opacity, 0.01, 1.0, 1.0);
        guard.session.tools.brush.flow = safe_clamp_f32(flow, 0.01, 1.0, 1.0);
        guard.session.tools.brush.spacing = use_spacing;
        guard.session.tools.brush.spacing_enabled = true;
        Ok(())
    }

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
        let pt_json = sample_to_json(&sample);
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
        guard.live_stroke = Some(ActiveLiveStroke {
            live,
            points_json: vec![pt_json],
            color_hex: effective_color,
            is_eraser,
            is_pencil: false,
            target_mask,
            size: guard.session.tools.brush.size.clamp(1.0, 400.0),
        });
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn push_live_stroke(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(active) = guard.live_stroke.as_mut() else {
            return Ok(());
        };
        // v2.4.2 Performance: thin dense sub-pixel touch points for large brushes (250px+)
        let min_step = (active.size * 0.10).clamp(2.0, 20.0);
        let min_step2 = min_step * min_step;
        let mut thinned: Vec<&StrokeSample> = Vec::with_capacity(samples.len());
        let mut last_xy: Option<(f32, f32)> = active.points_json.last().and_then(|v| {
            Some((v.get(0)?.as_f64()? as f32, v.get(1)?.as_f64()? as f32))
        });
        for (idx, s) in samples.iter().enumerate() {
            let is_last = idx + 1 == samples.len();
            if is_last || last_xy.map_or(true, |(lx, ly)| {
                let dx = s.x - lx; let dy = s.y - ly; dx * dx + dy * dy >= min_step2
            }) {
                thinned.push(s);
                last_xy = Some((s.x, s.y));
            }
        }
        let pts: Vec<StrokePoint> = thinned.iter().map(|s| sample_to_stroke_point(s)).collect();
        let dmg = active
            .live
            .push(&pts)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        for s in thinned {
            active.points_json.push(sample_to_json(s));
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub fn finish_live_stroke(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_stroke.take() else {
            return self.info_from_locked(&guard);
        };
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
        guard
            .session
            .execute(cmd_id, params.clone())
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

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
        if let Some(active) = guard.live_stroke.take() {
            let bounds = active.live.bounds();
            guard.mark_region_dirty(bounds);
        }
    }

    /// Real-time 60 FPS incremental retouching (`smudge`, `dodge`, `burn`) using PhotoCraft's native `LiveDab` + dirty-rect compositing.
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
        guard.live_stroke = None;
        guard.live_dab = None;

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

    /// Edge-aware Quick Selection Brush (`select.quick`, defaults to `enhanceEdge: true`).
    pub fn select_quick_stroke(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        self.select_quick_stroke_pro(samples, size, subtract, true)
    }

    /// Quick Selection Brush with configurable `enhanceEdge` (true = soft/refined edge, false = crisp hard edge for graphics/icons).
    /// v4.0.6: High-res documents (>1280px) run on a 1280px working copy (reusing `cached_proxy_base` when warm)
    /// and bilinearly upscale only the resulting selection bounding box, cutting 12MP latency ~10x while reporting progress.
    pub fn select_quick_stroke_pro(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
        enhance_edge: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        if samples.is_empty() {
            return Ok(self.get_selection_bounds());
        }
        let _progress_guard = self.start_progress_scope();
        self.set_progress_permille(50);

        let mut guard = self.core.lock();
        guard.live_stroke = None;

        let (real_doc, active_id) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (std::sync::Arc::clone(ds.doc()), ds.active_layer())
        };
        let doc_w = real_doc.size.width.max(1);
        let doc_h = real_doc.size.height.max(1);
        let is_multilayer = real_doc.layers.len() > 1;
        let mode = if subtract { "subtract" } else { "add" };
        let clamped_size = safe_clamp_f32(size, 1.0, 400.0, 1.0);
        const MAX_QUICK_DIM: u32 = 1280;

        if doc_w.max(doc_h) <= MAX_QUICK_DIM {
            self.set_progress_permille(200);
            let pts: Vec<Value> = samples
                .iter()
                .map(|s| json!([s.x as f64, s.y as f64]))
                .collect();
            guard
                .session
                .execute(
                    "select.quick",
                    json!({
                        "points": pts,
                        "size": clamped_size as f64,
                        "mode": mode,
                        "sampleAllLayers": is_multilayer,
                        "enhanceEdge": enhance_edge
                    }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            self.set_progress_permille(950);
            guard.dismiss_compare();
            guard.mark_selection_dirty();
        } else {
            let mut qs = Session::new();
            let mut needs_sel_resample = false;
            let reused_cache = guard
                .cached_proxy_base
                .as_ref()
                .filter(|c| {
                    c.render_generation == guard.render_generation
                        && c.active_layer == active_id
                        && c.real_size == (doc_w, doc_h)
                        && c.base_doc.size.width.max(c.base_doc.size.height) >= 768
                })
                .map(|c| {
                    let sel_stale = c.selection_generation != guard.selection_generation;
                    (std::sync::Arc::clone(&c.base_doc), sel_stale)
                });

            if let Some((cached_doc, sel_stale)) = reused_cache {
                qs.add_document((*cached_doc).clone(), None);
                qs.set_active(0);
                if active_id.is_some() {
                    qs.set_active_layer(active_id);
                }
                needs_sel_resample = sel_stale;
            } else {
                let scale = MAX_QUICK_DIM as f32 / doc_w.max(doc_h) as f32;
                let qw = ((doc_w as f32 * scale).round() as u32).clamp(1, MAX_QUICK_DIM);
                let qh = ((doc_h as f32 * scale).round() as u32).clamp(1, MAX_QUICK_DIM);
                qs.add_document((*real_doc).clone(), None);
                qs.set_active(0);
                if active_id.is_some() {
                    qs.set_active_layer(active_id);
                }
                qs.execute(
                    "image.imageSize",
                    json!({ "width": qw, "height": qh, "resample": "bilinear" }),
                )
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                needs_sel_resample = real_doc.selection.is_some();
            }

            let (qw, qh) = qs
                .active()
                .map(|ds| (ds.doc().size.width.max(1), ds.doc().size.height.max(1)))
                .ok_or(EngineError::NoActiveDocument)?;
            let sx = qw as f32 / doc_w as f32;
            let sy = qh as f32 / doc_h as f32;

            if needs_sel_resample {
                let resampled = real_doc.selection.as_ref().and_then(|orig_sel| {
                    let ob = orig_sel.content_bounds();
                    if ob.is_empty() {
                        return None;
                    }
                    let qx0 = ((ob.x0 as f32 * sx).floor() as i32).clamp(0, qw as i32);
                    let qy0 = ((ob.y0 as f32 * sy).floor() as i32).clamp(0, qh as i32);
                    let qx1 = ((ob.x1 as f32 * sx).ceil() as i32).clamp(qx0, qw as i32);
                    let qy1 = ((ob.y1 as f32 * sy).ceil() as i32).clamp(qy0, qh as i32);
                    let qrect = Rect::new(qx0, qy0, qx1, qy1);
                    if qrect.is_empty() {
                        return None;
                    }
                    let src_w = ob.width() as usize;
                    let src_h = ob.height() as usize;
                    let src_buf = orig_sel.read_region(ob);
                    if src_buf.len() < src_w * src_h {
                        return None;
                    }
                    let dst_w = qrect.width() as usize;
                    let dst_h = qrect.height() as usize;
                    let mut dst_buf = vec![0.0f32; dst_w * dst_h];
                    let inv_sx = doc_w as f32 / qw as f32;
                    let inv_sy = doc_h as f32 / qh as f32;
                    for dy in 0..dst_h {
                        let fy = ((qy0 + dy as i32) as f32 + 0.5) * inv_sy - 0.5 - ob.y0 as f32;
                        let y0 = (fy.floor() as i32).clamp(0, src_h.saturating_sub(1) as i32) as usize;
                        let y1 = (y0 + 1).min(src_h.saturating_sub(1));
                        let ty = (fy - y0 as f32).clamp(0.0, 1.0);
                        for dx in 0..dst_w {
                            let fx = ((qx0 + dx as i32) as f32 + 0.5) * inv_sx - 0.5 - ob.x0 as f32;
                            let x0 = (fx.floor() as i32).clamp(0, src_w.saturating_sub(1) as i32) as usize;
                            let x1 = (x0 + 1).min(src_w.saturating_sub(1));
                            let tx = (fx - x0 as f32).clamp(0.0, 1.0);
                            let v00 = src_buf[y0 * src_w + x0];
                            let v10 = src_buf[y0 * src_w + x1];
                            let v01 = src_buf[y1 * src_w + x0];
                            let v11 = src_buf[y1 * src_w + x1];
                            let top = v00 + (v10 - v00) * tx;
                            let bot = v01 + (v11 - v01) * tx;
                            dst_buf[dy * dst_w + dx] = (top + (bot - top) * ty).clamp(0.0, 1.0);
                        }
                    }
                    let mut surf = Surface::new(PixelFormat::GRAY8);
                    surf.write_region(qrect, &dst_buf);
                    Some(surf)
                });
                if let Some(ds) = qs.active_mut() {
                    std::sync::Arc::make_mut(ds.doc_mut()).selection = resampled;
                }
            }

            self.set_progress_permille(200);
            let q_pts: Vec<Value> = samples
                .iter()
                .map(|s| json!([(s.x * sx) as f64, (s.y * sy) as f64]))
                .collect();
            let q_size = (clamped_size * sx.min(sy)).clamp(1.0, 400.0);
            qs.execute(
                "select.quick",
                json!({
                    "points": q_pts,
                    "size": q_size as f64,
                    "mode": mode,
                    "sampleAllLayers": is_multilayer,
                    "enhanceEdge": enhance_edge
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

            self.set_progress_permille(750);
            let upscaled_sel = qs
                .active()
                .and_then(|ds| ds.doc().selection.as_ref())
                .and_then(|q_sel| {
                    let qb = q_sel.content_bounds();
                    if qb.is_empty() {
                        return None;
                    }
                    let inv_sx = doc_w as f32 / qw as f32;
                    let inv_sy = doc_h as f32 / qh as f32;
                    let tx0 = ((qb.x0 as f32 * inv_sx).floor() as i32).clamp(0, doc_w as i32);
                    let ty0 = ((qb.y0 as f32 * inv_sy).floor() as i32).clamp(0, doc_h as i32);
                    let tx1 = ((qb.x1 as f32 * inv_sx).ceil() as i32).clamp(tx0, doc_w as i32);
                    let ty1 = ((qb.y1 as f32 * inv_sy).ceil() as i32).clamp(ty0, doc_h as i32);
                    let target_bbox = Rect::new(tx0, ty0, tx1, ty1);
                    if target_bbox.is_empty() {
                        return None;
                    }
                    let qw_b = qb.width() as usize;
                    let qh_b = qb.height() as usize;
                    let q_buf = q_sel.read_region(qb);
                    if q_buf.len() < qw_b * qh_b {
                        return None;
                    }
                    let tw = target_bbox.width() as usize;
                    let th = target_bbox.height() as usize;
                    let mut out = vec![0.0f32; tw * th];
                    for dy in 0..th {
                        let fy = ((ty0 + dy as i32) as f32 + 0.5) * sy - 0.5 - qb.y0 as f32;
                        let y0 = (fy.floor() as i32).clamp(0, qh_b.saturating_sub(1) as i32) as usize;
                        let y1 = (y0 + 1).min(qh_b.saturating_sub(1));
                        let ty_f = (fy - y0 as f32).clamp(0.0, 1.0);
                        for dx in 0..tw {
                            let fx = ((tx0 + dx as i32) as f32 + 0.5) * sx - 0.5 - qb.x0 as f32;
                            let x0 = (fx.floor() as i32).clamp(0, qw_b.saturating_sub(1) as i32) as usize;
                            let x1 = (x0 + 1).min(qw_b.saturating_sub(1));
                            let tx_f = (fx - x0 as f32).clamp(0.0, 1.0);
                            let v00 = q_buf[y0 * qw_b + x0];
                            let v10 = q_buf[y0 * qw_b + x1];
                            let v01 = q_buf[y1 * qw_b + x0];
                            let v11 = q_buf[y1 * qw_b + x1];
                            let top = v00 + (v10 - v00) * tx_f;
                            let bot = v01 + (v11 - v01) * tx_f;
                            out[dy * tw + dx] = (top + (bot - top) * ty_f).clamp(0.0, 1.0);
                        }
                    }
                    let mut surf = Surface::new(PixelFormat::GRAY8);
                    surf.write_region(target_bbox, &out);
                    Some(surf)
                });

            self.set_progress_permille(950);
            let before_past = history_past_len(&guard.session);
            let mut sel_holder = upscaled_sel;
            guard
                .session
                .edit("Hızlı Seçim", |doc, _| {
                    doc.selection = sel_holder.take();
                    Ok(())
                })
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            collapse_history_since(&mut guard.session, before_past, Some("Hızlı Seçim"));
            guard.dismiss_compare();
            guard.mark_selection_dirty();
        }

        let b = guard
            .active_document()
            .and_then(|d| d.selection.as_ref().map(|s| s.content_bounds()))
            .filter(|r| !r.is_empty())
            .map(|r| SelectionBounds { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 });
        Ok(b)
    }

    /// Instant manual selection brush: paint directly onto `doc.selection` to add (`subtract = false`)
    /// or erase (`subtract = true`) any area by hand with smooth edges.
    pub fn paint_selection_stroke(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        if samples.is_empty() {
            return Ok(self.get_selection_bounds());
        }
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let radius = (safe_clamp_f32(size, 1.0, 400.0, 1.0) * 0.5).max(0.5);
        let pad = radius.ceil() as i32 + 2;
        let label = if subtract { "Seçim Silgisi" } else { "Seçim Fırçası" };

        guard
            .session
            .edit(label, |doc, _| {
                let canvas = doc.bounds();
                if subtract && doc.selection.is_none() {
                    return Ok(());
                }
                let mut min_x = i32::MAX;
                let mut min_y = i32::MAX;
                let mut max_x = i32::MIN;
                let mut max_y = i32::MIN;
                for s in &samples {
                    let sx = s.x.round() as i32;
                    let sy = s.y.round() as i32;
                    min_x = min_x.min(sx - pad);
                    min_y = min_y.min(sy - pad);
                    max_x = max_x.max(sx + pad);
                    max_y = max_y.max(sy + pad);
                }
                let roi = Rect::new(min_x, min_y, max_x, max_y).intersect(&canvas);
                if roi.is_empty() {
                    return Ok(());
                }

                let sel = doc
                    .selection
                    .get_or_insert_with(|| Surface::new(PixelFormat::GRAY8));
                let rw = roi.width() as usize;
                let rh = roi.height() as usize;
                let mut buf = sel.read_region(roi);
                if buf.len() < rw * rh {
                    return Ok(());
                }

                // Stamp smooth circular dabs along stroke segments
                let mut stamp_disc = |cx: f32, cy: f32| {
                    let x0 = ((cx - radius - 1.0).floor() as i32).max(roi.x0);
                    let x1 = ((cx + radius + 1.0).ceil() as i32).min(roi.x1 - 1);
                    let y0 = ((cy - radius - 1.0).floor() as i32).max(roi.y0);
                    let y1 = ((cy + radius + 1.0).ceil() as i32).min(roi.y1 - 1);
                    for py in y0..=y1 {
                        let dy = (py as f32 + 0.5) - cy;
                        let row = (py - roi.y0) as usize * rw;
                        for px in x0..=x1 {
                            let dx = (px as f32 + 0.5) - cx;
                            let dist = (dx * dx + dy * dy).sqrt();
                            let hit_r = radius.max(0.75);
                            if dist <= hit_r {
                                let edge = if radius <= 1.5 { 1.0 } else { safe_clamp_f32((radius - dist) * 0.5, 0.0, 1.0, 0.0) };
                                let idx = row + (px - roi.x0) as usize;
                                if subtract {
                                    buf[idx] = safe_clamp_f32(buf[idx] * (1.0 - edge), 0.0, 1.0, 0.0);
                                } else {
                                    buf[idx] = buf[idx].max(edge);
                                }
                            }
                        }
                    }
                };

                let step = (radius * 0.35).max(0.5);
                stamp_disc(samples[0].x, samples[0].y);
                for win in samples.windows(2) {
                    let (a, b) = (&win[0], &win[1]);
                    let d = ((b.x - a.x).hypot(b.y - a.y)).max(0.001);
                    let n = (d / step).ceil() as i32;
                    for i in 1..=n {
                        let t = i as f32 / n as f32;
                        stamp_disc(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                    }
                }

                sel.write_region(roi, &buf);
                if subtract && sel.content_bounds().is_empty() {
                    doc.selection = None;
                }
                Ok(())
            })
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

    /// Real-time 60 FPS Clone Stamp (`paint.cloneStamp`) using PhotoCraft's native `LiveRetouch`.
    pub fn begin_live_clone(
        &self,
        sample: StrokeSample,
        source_x: f32,
        source_y: f32,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Klonlanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let clamped_size = safe_clamp_f32(size, 1.0, 400.0, 1.0);
        let clamped_hard = (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round();
        let clamped_op = (safe_clamp_f32(opacity, 0.05, 1.0, 1.0) * 100.0).round();
        let pt_json = json!([safe_f32(sample.x, 0.0) as f64, safe_f32(sample.y, 0.0) as f64, safe_clamp_f32(sample.pressure, 0.05, 1.0, 1.0) as f64]);

        let mut base_params = json!({
            "source": [safe_f32(source_x, 0.0) as f64, safe_f32(source_y, 0.0) as f64],
            "size": clamped_size,
            "hardness": clamped_hard,
            "opacity": clamped_op,
            "aligned": true,
            "sampleLayer": "current",
            "points": [pt_json.clone()]
        });

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": false } }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }

        let live = match LiveRetouch::begin(&guard.session, "paint.cloneStamp", &base_params) {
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
        base_params["points"] = Value::Array(Vec::new());
        guard.live_clone = Some(ActiveLiveClone {
            live,
            base_params,
            points_json: vec![pt_json],
            target_id,
            prev_active,
            was_locked,
        });
        guard.mark_region_dirty(dmg);
        Ok(())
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
        let res = guard.session.execute("paint.cloneStamp", params);
        let relock_res = if active.was_locked {
            guard.session.execute("layer.setProps", json!({ "layer": active.target_id.0, "locks": { "pixels": true } }))
        } else { Ok(Value::Null) };
        if active.prev_active.is_some() { guard.session.set_active_layer(active.prev_active); }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        relock_res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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

    pub fn set_brush_dynamics(
        &self,
        spacing: f32,
        scatter: f32,
        size_jitter: f32,
        angle_jitter: f32,
        opacity_jitter: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let sp = safe_clamp_f32(spacing, 0.05, 2.0, 1.0);
        guard.custom_brush_spacing = (sp - 0.15).abs() > 0.01
            || scatter > 0.001
            || size_jitter > 0.001
            || angle_jitter > 0.001
            || opacity_jitter > 0.001;
        let b = &mut guard.session.tools.brush;
        b.spacing = sp;
        b.spacing_enabled = true;

        let sc = safe_clamp_f32(scatter, 0.0, 5.0, 0.0);
        b.scattering.enabled = sc > 0.001;
        b.scattering.scatter.jitter = sc;
        b.scattering.both_axes = true;
        b.scattering.count = if sc > 0.001 { 2 } else { 1 };

        let sj = safe_clamp_f32(size_jitter, 0.0, 1.0, 0.0);
        let aj = safe_clamp_f32(angle_jitter, 0.0, 1.0, 0.0);
        b.shape_dynamics.enabled = sj > 0.001 || aj > 0.001;
        b.shape_dynamics.size.jitter = sj;
        b.shape_dynamics.angle.jitter = aj;

        let oj = safe_clamp_f32(opacity_jitter, 0.0, 1.0, 1.0);
        b.transfer.enabled = oj > 0.001;
        b.transfer.opacity.jitter = oj;
        guard.session.tools.brush_changed();
        Ok(())
    }

    /// Configures advanced PhotoCraft brush engine dynamics: Smoothing (Pulled String), Roundness (Calligraphy),
    /// Wet Edges (Watercolor), Brush Noise, Color Dynamics (Hue/Sat/Bright jitter), and Dual Brush.
    #[allow(clippy::too_many_arguments)]
    pub fn set_brush_pro_engine_dynamics(
        &self,
        smoothing: f32,
        pulled_string: bool,
        roundness: f32,
        wet_edges: bool,
        noise: bool,
        hue_jitter: f32,
        saturation_jitter: f32,
        brightness_jitter: f32,
        dual_brush_enabled: bool,
        dual_brush_size: f32,
        dual_brush_scatter: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let b = &mut guard.session.tools.brush;

        let sm = safe_clamp_f32(smoothing, 0.0, 1.0, 0.0);
        b.smoothing.amount = sm;
        b.smoothing.enabled = sm > 0.001;
        b.smoothing.pulled_string = pulled_string && sm > 0.001;

        b.roundness = safe_clamp_f32(roundness, 0.05, 1.0, 1.0);
        b.wet_edges = wet_edges;
        b.noise = noise;

        let hj = safe_clamp_f32(hue_jitter, 0.0, 1.0, 0.0);
        let sj = safe_clamp_f32(saturation_jitter, 0.0, 1.0, 0.0);
        let bj = safe_clamp_f32(brightness_jitter, 0.0, 1.0, 0.0);
        b.color_dynamics.enabled = hj > 0.001 || sj > 0.001 || bj > 0.001;
        b.color_dynamics.per_tip = true;
        b.color_dynamics.hue_jitter = hj;
        b.color_dynamics.saturation_jitter = sj;
        b.color_dynamics.brightness_jitter = bj;

        b.dual_brush.enabled = dual_brush_enabled;
        if dual_brush_enabled {
            b.dual_brush.size = safe_clamp_f32(dual_brush_size, 2.0, 200.0, 2.0);
            b.dual_brush.scatter = safe_clamp_f32(dual_brush_scatter, 0.0, 5.0, 0.0);
            b.dual_brush.both_axes = true;
            b.dual_brush.hardness = 0.65;
            b.dual_brush.spacing = 0.35;
            b.dual_brush.count = if b.dual_brush.scatter > 0.05 { 3 } else { 2 };
        }
        guard.session.tools.brush_changed();
        Ok(())
    }

    pub fn import_abr_bytes(
        &self,
        file_name: String,
        bytes: Vec<u8>,
    ) -> Result<Vec<AbrBrushSummary>, EngineError> {
        let group = file_name
            .trim_end_matches(".abr")
            .trim_end_matches(".ABR")
            .trim();
        let group_name = if group.is_empty() { "İçe Aktarılan Fırçalar" } else { group };
        let b64 = photocraft_paint::tile::b64_encode(&bytes);
        let mut guard = self.core.lock();
        guard
            .session
            .execute("brush.presets.importAbr", json!({ "data": b64, "group": group_name }))
            .map_err(|e| EngineError::IoFailed { detail: e.to_string() })?;
        Ok(Self::summarize_presets(&guard.session.tools.presets))
    }

    pub fn get_brush_presets(&self) -> Result<Vec<AbrBrushSummary>, EngineError> {
        let guard = self.core.lock();
        Ok(Self::summarize_presets(&guard.session.tools.presets))
    }

    pub fn select_brush_preset(&self, name: String) -> Result<AbrBrushSummary, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("tools.setBrush", json!({ "preset": name }))
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        guard.custom_brush_spacing = true;
        let (idx, preset_name, preset_group) = guard
            .session
            .tools
            .presets
            .iter()
            .enumerate()
            .find(|(_, p)| p.name.eq_ignore_ascii_case(&name))
            .map(|(i, p)| (i as u32, p.name.clone(), p.group.clone()))
            .unwrap_or((0, name, String::new()));
        let brush = &guard.session.tools.brush;
        Ok(AbrBrushSummary {
            index: idx,
            name: preset_name,
            group: preset_group,
            size: brush.size.clamp(1.0, 1000.0),
            hardness: brush.hardness.clamp(0.0, 1.0),
            spacing: brush.spacing.clamp(0.05, 2.0),
            has_sampled_tip: !matches!(*brush.tip, photocraft_paint::TipShape::Round),
        })
    }

    pub fn reset_brush_to_round(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let prev_size = guard.session.tools.brush.size.clamp(1.0, 1000.0);
        let prev_hard = guard.session.tools.brush.hardness.clamp(0.0, 1.0);
        let prev_op = guard.session.tools.brush.opacity.clamp(0.01, 1.0);
        let prev_flow = guard.session.tools.brush.flow.clamp(0.01, 1.0);
        guard
            .session
            .execute("tools.setBrush", json!({ "reset": true }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.session.execute(
            "tools.setBrush",
            json!({
                "size": prev_size as f64,
                "hardness": prev_hard as f64,
                "opacity": prev_op as f64,
                "flow": prev_flow as f64
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.custom_brush_spacing = false;
        Ok(())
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
        let pt_json = sample_to_json(&sample);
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
        });
        guard.mark_region_dirty(dmg);
        Ok(())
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

    pub fn set_symmetry_mode(&self, mode: String, rotation_deg: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let m = mode.as_str();
        if m == "off" || m == "none" || m.is_empty() {
            let _ = guard.session.execute("paint.symmetryDisable", json!({}));
            guard.mark_full_dirty();
            return Ok("off".into());
        }
        let valid = match m {
            "vertical" | "horizontal" | "dual" | "diagonal" => m,
            _ => "vertical",
        };
        guard
            .session
            .execute(
                "paint.setSymmetry",
                json!({
                    "mode": valid,
                    "rotation": safe_clamp_f32(rotation_deg, -180.0, 180.0, 0.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(valid.into())
    }

    pub fn apply_pencil_stroke(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        opacity: f32,
        color_hex: String,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Kalem noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Çizim yapılacak katman bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.pencil",
            json!({
                "points": pts,
                "size": safe_clamp_f32(size, 1.0, 400.0, 1.0) as f64,
                "opacity": safe_clamp_f32(opacity, 0.01, 1.0, 1.0) as f64,
                "color": if color_hex.trim().is_empty() { "#000000" } else { color_hex.trim() }
            }),
        );
        let relock_res = if was_locked { guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) } else { Ok(Value::Null) };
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

    pub fn apply_magic_eraser(
        &self,
        x: f32,
        y: f32,
        tolerance: f32,
        contiguous: bool,
        sample_all_layers: bool,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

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
        let res = guard.session.execute(
            "paint.magicEraser",
            json!({
                "x": safe_f32(x, 0.0).round() as i32,
                "y": safe_f32(y, 0.0).round() as i32,
                "tolerance": safe_clamp_f32(tolerance, 0.0, 255.0, 0.0).round() as u32,
                "antiAlias": true,
                "contiguous": contiguous,
                "sampleAllLayers": sample_all_layers,
                "opacity": safe_clamp_f32(opacity * 100.0, 1.0, 100.0, 100.0) as f64
            }),
        );
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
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

    pub fn apply_background_eraser(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        tolerance: f32,
        limits: String,
        protect_foreground: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Arka plan silgisi noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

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
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64]))
            .collect();
        let lim = match limits.as_str() {
            "discontiguous" | "contiguous" | "findEdges" => limits.as_str(),
            _ => "contiguous",
        };
        let res = guard.session.execute(
            "paint.backgroundEraser",
            json!({
                "points": pts,
                "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64,
                "hardness": safe_clamp_f32(hardness, 0.0, 1.0, 1.0) as f64,
                "sampling": "continuous",
                "limits": lim,
                "tolerance": safe_clamp_f32(tolerance, 1.0, 100.0, 1.0) as f64,
                "protectForegroundColor": protect_foreground
            }),
        );
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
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

    pub fn apply_adjustment_brush(
        &self,
        points: Vec<StrokeSample>,
        kind: String,
        subtract: bool,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Ayar fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let valid_kind = match kind.as_str() {
            "levels" | "curves" | "exposure" | "hueSaturation" | "colorBalance"
            | "blackWhite" | "photoFilter" | "posterize" | "invert" => kind.as_str(),
            _ => "exposure",
        };
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64]))
            .collect();
        guard
            .session
            .execute(
                "paint.adjustmentBrush",
                json!({
                    "kind": valid_kind,
                    "subtract": subtract,
                    "points": pts,
                    "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64,
                    "hardness": safe_clamp_f32(hardness, 0.0, 1.0, 1.0) as f64,
                    "opacity": safe_clamp_f32(opacity, 0.05, 1.0, 1.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_history_brush(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Geçmiş fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        if !guard.session.is_enabled("edit.undo") {
            return Err(EngineError::CommandFailed {
                detail: "Geçmiş fırçası için önce fotoğrafta bir boyama veya filtre uygula (ilk halini geri boyar)".into(),
            });
        }
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Geçmiş fırçası için fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.historyBrush",
            json!({
                "points": pts,
                "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64,
                "hardness": safe_clamp_f32(hardness, 0.0, 1.0, 1.0) as f64,
                "opacity": safe_clamp_f32(opacity, 0.05, 1.0, 1.0) as f64
            }),
        );
        let relock_res = if was_locked { guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) } else { Ok(Value::Null) };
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

    /// v2.9.39 — Boya Silgisi (Resmi Koru): runs `paint.historyBrush` with `eraseToHistory: true`
    /// so painted brush/pencil strokes are erased back to original pixels without punching transparent holes.
    pub fn apply_paint_eraser_stroke(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Boya silgisi darbesi boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let layer = ds.doc().layer(aid).ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let is_bg = ds.doc().background().map(|l| l.id) == Some(aid);
            if !is_bg && (layer.locks.pixels || layer.locks.all) {
                return Err(EngineError::CommandFailed {
                    detail: "Katman kilitli — çizim için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            if !matches!(layer.content, LayerContent::Raster(_)) {
                return Err(EngineError::CommandFailed {
                    detail: "Aktif katman raster değil — üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            aid
        };

        if history_past_len(&guard.session) == 0 {
            return Err(EngineError::CommandFailed {
                detail: "Düz JPG'de eski çizim katmanı yok — yalnızca bu oturumdaki çizimler silinebilir".into(),
            });
        }

        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64]))
            .collect();
        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(
                "paint.historyBrush",
                json!({
                    "points": pts,
                    "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64,
                    "hardness": safe_clamp_f32(hardness, 0.0, 1.0, 1.0) as f64,
                    "opacity": (safe_clamp_f32(opacity, 0.05, 1.0, 1.0) * 100.0) as f64,
                    "eraseToHistory": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// v2.9.54 — Real-time live Boya Silgisi: erases painted strokes immediately during drag
    /// and collapses the entire drag into a single Undo step on lift.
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
        guard.proxy_preview = None;

        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let layer = ds.doc().layer(aid).ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman bulunamadı".into(),
            })?;
            let is_bg = ds.doc().background().map(|l| l.id) == Some(aid);
            if !is_bg && (layer.locks.pixels || layer.locks.all) {
                return Err(EngineError::CommandFailed {
                    detail: "Katman kilitli — çizim için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            if !matches!(layer.content, LayerContent::Raster(_)) {
                return Err(EngineError::CommandFailed {
                    detail: "Aktif katman raster değil — üstüne yeni çizim katmanı ekleyin".into(),
                });
            }
            aid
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
        let p = safe_clamp_f32(sample.pressure, 0.1, 1.0, 1.0);

        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(
                "paint.historyBrush",
                json!({
                    "points": [[sample.x as f64, sample.y as f64, p as f64]],
                    "size": clamped_size as f64,
                    "hardness": clamped_hard as f64,
                    "opacity": (clamped_op * 100.0) as f64,
                    "eraseToHistory": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past_len, Some("Boya Silgisi"));

        let pad = (clamped_size * 0.75 + 8.0).ceil() as i32;
        let cx = sample.x.round() as i32;
        let cy = sample.y.round() as i32;
        guard.mark_region_dirty(Rect::new(cx - pad, cy - pad, pad * 2, pad * 2));

        guard.live_paint_eraser = Some(ActiveLivePaintEraser {
            target_id,
            size: clamped_size,
            hardness: clamped_hard,
            opacity: clamped_op,
            last_x: sample.x,
            last_y: sample.y,
            last_pressure: p,
            before_past_len,
        });
        Ok(())
    }

    pub fn push_live_paint_eraser(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(st) = guard.live_paint_eraser.as_ref() else {
            return Ok(());
        };
        let target_id = st.target_id;
        let size = st.size;
        let hardness = st.hardness;
        let opacity = st.opacity;
        let before_past_len = st.before_past_len;
        let mut min_x = st.last_x;
        let mut max_x = st.last_x;
        let mut min_y = st.last_y;
        let mut max_y = st.last_y;

        let mut pts: Vec<Value> = Vec::with_capacity(samples.len() + 1);
        pts.push(json!([st.last_x as f64, st.last_y as f64, st.last_pressure as f64]));
        for s in &samples {
            let sx = safe_f32(s.x, st.last_x);
            let sy = safe_f32(s.y, st.last_y);
            let p = safe_clamp_f32(s.pressure, 0.1, 1.0, 1.0);
            pts.push(json!([sx as f64, sy as f64, p as f64]));
            if sx < min_x { min_x = sx; }
            if sx > max_x { max_x = sx; }
            if sy < min_y { min_y = sy; }
            if sy > max_y { max_y = sy; }
        }
        let last = &samples[samples.len() - 1];
        let last_x = safe_f32(last.x, st.last_x);
        let last_y = safe_f32(last.y, st.last_y);
        let last_p = safe_clamp_f32(last.pressure, 0.1, 1.0, 1.0);

        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(
                "paint.historyBrush",
                json!({
                    "points": pts,
                    "size": size as f64,
                    "hardness": hardness as f64,
                    "opacity": (opacity * 100.0) as f64,
                    "eraseToHistory": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past_len, Some("Boya Silgisi"));

        if let Some(st_mut) = guard.live_paint_eraser.as_mut() {
            st_mut.last_x = last_x;
            st_mut.last_y = last_y;
            st_mut.last_pressure = last_p;
        }
        let pad = (size * 0.75 + 8.0).ceil() as i32;
        let x0 = min_x.floor() as i32 - pad;
        let y0 = min_y.floor() as i32 - pad;
        let x1 = max_x.ceil() as i32 + pad;
        let y1 = max_y.ceil() as i32 + pad;
        guard.mark_region_dirty(Rect::new(x0, y0, (x1 - x0).max(1), (y1 - y0).max(1)));
        Ok(())
    }

    pub fn finish_live_paint_eraser(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        if let Some(st) = guard.live_paint_eraser.take() {
            collapse_history_since(&mut guard.session, st.before_past_len, Some("Boya Silgisi"));
            guard.mark_full_dirty();
        }
        self.info_from_locked(&guard)
    }

    pub fn cancel_live_paint_eraser(&self) {
        let mut guard = self.core.lock();
        if let Some(st) = guard.live_paint_eraser.take() {
            rollback_history_to(&mut guard.session, st.before_past_len);
            guard.mark_full_dirty();
        }
    }

    pub fn apply_art_history_brush(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        opacity: f32,
        style: String,
        area: f32,
        tolerance: f32,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Sanat geçmişi fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Sanat geçmişi için fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([p.x as f64, p.y as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64]))
            .collect();
        let valid_style = match style.as_str() {
            "tightShort" | "tightMedium" | "tightLong" | "looseMedium" | "looseLong"
            | "dab" | "tightCurl" | "looseCurl" => style.as_str(),
            _ => "tightMedium",
        };
        let res = guard.session.execute(
            "paint.artHistoryBrush",
            json!({
                "points": pts,
                "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64,
                "hardness": safe_clamp_f32(hardness, 0.0, 1.0, 1.0) as f64,
                "opacity": safe_clamp_f32(opacity, 0.05, 1.0, 1.0) as f64,
                "style": valid_style,
                "area": safe_clamp_f32(area, 1.0, 200.0, 1.0) as f64,
                "tolerance": safe_clamp_f32(tolerance, 0.0, 100.0, 0.0) as f64
            }),
        );
        let relock_res = if was_locked { guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) } else { Ok(Value::Null) };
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

    #[allow(clippy::too_many_arguments)]
    pub fn apply_healing_brush_pro(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        src_x: f32,
        src_y: f32,
        aligned: bool,
        sample_layer: String,
        mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Onarım darbesi boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Onarım katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let sample_str = match sample_layer.as_str() {
            "all" | "currentAndBelow" => sample_layer.as_str(),
            _ => "current",
        };
        let mode_str = match mode.as_str() {
            "replace" | "multiply" | "screen" | "darken" | "lighten" | "color" => mode.as_str(),
            _ => "normal",
        };
        let pts: Vec<Value> = points.iter().map(|p| json!([safe_f32(p.x, 0.0) as f64, safe_f32(p.y, 0.0) as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64])).collect();
        let res = guard.session.execute(
            "paint.healingBrush",
            json!({
                "points": pts,
                "source": [safe_f32(src_x, 0.0) as f64, safe_f32(src_y, 0.0) as f64],
                "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64,
                "hardness": (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round() as f64,
                "aligned": aligned,
                "sampleLayer": sample_str,
                "mode": mode_str
            }),
        );
        let relock_res = if was_locked { guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) } else { Ok(Value::Null) };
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

    pub fn apply_spot_healing_pro(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        spot_type: String,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Nokta düzeltme darbesi boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Fotoğraf katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let stype = match spot_type.as_str() {
            "createTexture" | "proximityMatch" => spot_type.as_str(),
            _ => "contentAware",
        };
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64])).collect();
        let res = guard.session.execute(
            "paint.spotHealing",
            json!({
                "points": pts,
                "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64,
                "hardness": (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round() as f64,
                "type": stype,
                "sampleAllLayers": sample_all_layers
            }),
        );
        let relock_res = if was_locked { guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) } else { Ok(Value::Null) };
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

    #[allow(clippy::too_many_arguments)]
    pub fn apply_patch_tool_pro(
        &self,
        dx: i32,
        dy: i32,
        mode: String,
        content_aware: bool,
        structure: u32,
        color: u32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Yama katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let safe_mode = if mode == "destination" { "destination" } else { "source" };
        let res = guard.session.execute(
            "paint.patch",
            json!({
                "offset": [dx, dy],
                "mode": safe_mode,
                "contentAware": content_aware,
                "structure": structure.clamp(1, 7),
                "color": color.clamp(0, 10),
                "sampleAllLayers": sample_all_layers
            }),
        );
        let relock_res = if was_locked { guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) } else { Ok(Value::Null) };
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

    #[allow(clippy::too_many_arguments)]
    pub fn apply_retouch_pro(
        &self,
        tool: String,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        strength: f32,
        range: String,
        protect_tones: bool,
        finger_painting: bool,
        protect_detail: bool,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Rötuş darbesi boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Rötuş katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64])).collect();
        let range_str = match range.as_str() {
            "shadows" | "highlights" => range.as_str(),
            _ => "midtones",
        };
        let s_pct = safe_clamp_f32(strength, 1.0, 100.0, 1.0) as f64;
        let (cmd, params) = match tool.as_str() {
            "dodge" => ("paint.dodge", json!({ "points": pts, "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64, "hardness": (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round() as f64, "range": range_str, "exposure": s_pct, "protectTones": protect_tones })),
            "burn" => ("paint.burn", json!({ "points": pts, "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64, "hardness": (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round() as f64, "range": range_str, "exposure": s_pct, "protectTones": protect_tones })),
            "smudge" => ("paint.smudge", json!({ "points": pts, "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64, "hardness": (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round() as f64, "strength": s_pct, "fingerPainting": finger_painting, "sampleAllLayers": sample_all_layers })),
            "sharpen_brush" => ("paint.sharpen", json!({ "points": pts, "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64, "hardness": (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round() as f64, "strength": s_pct, "protectDetail": protect_detail, "sampleAllLayers": sample_all_layers })),
            _ => ("paint.blur", json!({ "points": pts, "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64, "hardness": (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round() as f64, "strength": s_pct, "sampleAllLayers": sample_all_layers })),
        };
        let res = guard.session.execute(cmd, params);
        let relock_res = if was_locked { guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) } else { Ok(Value::Null) };
        if prev_active.is_some() { guard.session.set_active_layer(prev_active); }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        relock_res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_healing_brush(
        &self,
        points: Vec<StrokeSample>,
        size: f32,
        hardness: f32,
        src_x: f32,
        src_y: f32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if points.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Düzeltme fırçası noktası boş".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Düzeltme fırçası için fotoğraf katmanı bulunamadı".into() }
            })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let pts: Vec<Value> = points
            .iter()
            .map(|p| json!([safe_f32(p.x, 0.0) as f64, safe_f32(p.y, 0.0) as f64, safe_clamp_f32(p.pressure, 0.1, 1.0, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.healingBrush",
            json!({
                "points": pts,
                "size": safe_clamp_f32(size, 4.0, 400.0, 4.0) as f64,
                "hardness": (safe_clamp_f32(hardness, 0.0, 1.0, 1.0) * 100.0).round() as f64,
                "source": [safe_f32(src_x, 0.0) as f64, safe_f32(src_y, 0.0) as f64],
                "aligned": true,
                "sampleLayer": if sample_all_layers { "all" } else { "current" }
            }),
        );
        let relock_res = if was_locked { guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) } else { Ok(Value::Null) };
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

    pub fn update_proxy_stroke_pro(
        &self,
        width_px: f32,
        color_hex: String,
        location: String,
        opacity_pct: f32,
        blend_mode: String,
    ) -> Result<(), EngineError> {
        let loc = match location.as_str() {
            "inside" | "center" | "outside" => location.as_str(),
            _ => "inside",
        };
        let mut guard = self.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        let target = ps.active().and_then(|ds| find_primary_photo_raster_layer(ds.doc(), active_id));
        if let Some((tid, was_locked)) = target {
            ps.set_active_layer(Some(tid));
            if was_locked {
                ps.execute("layer.setProps", json!({ "layer": tid.0, "locks": { "pixels": false } }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            // If there is no active selection, select all on proxy so the user sees the canvas border stroke live!
            if ps.active().map(|ds| ds.doc().selection.is_none()).unwrap_or(false) {
                ps.execute("select.all", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            ps.execute(
                "edit.stroke",
                json!({
                    "width": safe_clamp_f32(width_px * scale, 1.0, 120.0, 1.0) as f64,
                    "color": color_hex,
                    "location": loc,
                    "opacity": safe_clamp_f32(opacity_pct, 1.0, 100.0, 100.0) as f64,
                    "mode": blend_mode
                }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn apply_stroke_pro(
        &self,
        width_px: f32,
        color_hex: String,
        location: String,
        opacity_pct: f32,
        blend_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let loc = match location.as_str() {
            "inside" | "center" | "outside" => location.as_str(),
            _ => "center",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let before_past = history_past_len(&guard.session);
        let had_sel = guard.session.active().map(|ds| ds.doc().selection.is_some()).unwrap_or(false);
        if !had_sel {
            if let Err(e) = guard.session.execute("select.all", json!({})) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute(
            "edit.stroke",
            json!({
                "width": safe_clamp_f32(width_px, 1.0, 250.0, 1.0) as f64,
                "color": color_hex,
                "location": loc,
                "opacity": safe_clamp_f32(opacity_pct, 1.0, 100.0, 100.0) as f64,
                "mode": blend_mode
            }),
        ) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Kontur (Stroke)"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn import_brush_abr_bytes(
        &self,
        bytes: Vec<u8>,
        group_name: String,
        select_first: bool,
    ) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: ".abr fırça dosyası boş".into() });
        }
        let mut guard = self.core.lock();
        let grp = if group_name.trim().is_empty() { "İçe Aktarılan Fırçalar" } else { group_name.trim() };
        let val = guard
            .session
            .execute(
                "brush.presets.importAbr",
                json!({
                    "data": ks_b64_encode(&bytes),
                    "group": grp,
                    "replace": false,
                    "select": select_first
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn import_brush_image_bytes(
        &self,
        bytes: Vec<u8>,
        file_name: String,
        brush_name: String,
    ) -> Result<String, EngineError> {
        if bytes.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Fırça görseli boş".into() });
        }
        let mut guard = self.core.lock();
        let fnm = if file_name.trim().is_empty() { "brush.png" } else { file_name.trim() };
        let mut params = serde_json::Map::new();
        params.insert("data".into(), json!(ks_b64_encode(&bytes)));
        params.insert("fileName".into(), json!(fnm));
        params.insert("select".into(), json!(true));
        if !brush_name.trim().is_empty() {
            params.insert("name".into(), json!(brush_name.trim()));
        }
        let val = guard
            .session
            .execute("brush.presets.importImage", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn set_brush_texture_pattern_pro(
        &self,
        pattern_id: String,
        scale: f32,
        enabled: bool,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        if !enabled {
            guard.session.tools.brush.texture.enabled = false;
            guard.session.tools.brush_changed();
            return Ok(json!({"enabled": false}).to_string());
        }
        let val = guard
            .session
            .execute(
                "brush.texturePattern",
                json!({
                    "pattern": pattern_id.trim(),
                    "scale": safe_clamp_f32(scale, 1.0, 1000.0, 100.0) as f64,
                    "enabled": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.session.tools.brush_changed();
        Ok(val.to_string())
    }

    pub fn rotate_brush_tip_pro(&self, degrees: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("tools.rotateBrush", json!({ "degrees": safe_clamp_f32(degrees, -360.0, 360.0, 0.0) as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_brush_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("brush.presets.list", json!({ "full": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn select_brush_preset_pro(&self, name: String) -> Result<String, EngineError> {
        let nm = name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Fırça şablonu adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let val = guard
            .session
            .execute("tools.setBrush", json!({ "preset": nm }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.custom_brush_spacing = true;
        Ok(val.to_string())
    }

    pub fn apply_pattern_stamp_stroke(
        &self,
        samples: Vec<StrokeSample>,
        pattern_id: String,
        scale: f32,
        angle: f32,
        aligned: bool,
        impressionist: bool,
        size_px: f32,
        hardness: f32,
        opacity: f32,
        blend_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        if samples.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Desen damgası için en az 1 nokta gerekli".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        let pts_json: Vec<Value> = samples
            .iter()
            .map(|pt| json!([pt.x as f64, pt.y as f64, safe_clamp_f32(pt.pressure, 0.01, 1.0, 1.0) as f64]))
            .collect();
        let mut params = serde_json::Map::new();
        params.insert("points".into(), Value::Array(pts_json));
        params.insert("size".into(), json!(safe_clamp_f32(size_px, 1.0, 500.0, 1.0) as f64));
        params.insert("hardness".into(), json!(safe_clamp_f32(hardness, 0.0, 1.0, 1.0) as f64));
        params.insert("opacity".into(), json!(safe_clamp_f32(opacity, 0.01, 1.0, 1.0) as f64));
        params.insert("scale".into(), json!(safe_clamp_f32(scale, 1.0, 1000.0, 100.0) as f64));
        params.insert("angle".into(), json!(safe_clamp_f32(angle, -180.0, 180.0, 0.0) as f64));
        params.insert("aligned".into(), json!(aligned));
        params.insert("impressionist".into(), json!(impressionist));
        params.insert("mode".into(), json!(if blend_mode.trim().is_empty() { "normal" } else { blend_mode.trim() }));
        if !pattern_id.trim().is_empty() {
            params.insert("pattern".into(), json!(pattern_id.trim()));
        }
        guard
            .session
            .execute("paint.patternStamp", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn stamp_visible_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.stampVisible", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn stamp_down_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.proxy_preview = None;
        guard
            .session
            .execute("layer.stampDown", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_clone_sources_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("cloneSource.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn mixer_brush_load_color_pro(&self, color_hex: Option<String>) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let params = match color_hex.filter(|s| !s.trim().is_empty()) {
            Some(hex) => json!({"color": hex}),
            None => json!({}),
        };
        guard
            .session
            .execute("brush.mixer.load", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn mixer_brush_load_from_canvas_pro(
        &self,
        x: f32,
        y: f32,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute(
                "paint.mixerLoad",
                json!({
                    "x": safe_f32(x, 0.0) as f64,
                    "y": safe_f32(y, 0.0) as f64,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn mixer_brush_clean_pro(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("brush.mixer.clean", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn mixer_brush_sample_stroke_pro(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let Some(pt) = samples.last() else {
            return Ok(());
        };
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute(
                "brush.mixer.sample",
                json!({
                    "points": [[pt.x as f64, pt.y as f64]],
                    "size": safe_clamp_f32(size, 1.0, 500.0, 1.0) as f64,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn mixer_brush_toggle_pro(
        &self,
        setting: String,
        on: Option<bool>,
    ) -> Result<bool, EngineError> {
        let cmd = match setting.as_str() {
            "autoLoad" => "brush.mixer.autoLoad",
            "autoClean" => "brush.mixer.autoClean",
            "sampleAllLayers" => "brush.mixer.sampleAllLayers",
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen karıştırıcı fırça ayarı: {setting}"),
                });
            }
        };
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let params = match on {
            Some(v) => json!({"on": v}),
            None => json!({}),
        };
        let res = guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(res.get("on").and_then(Value::as_bool).unwrap_or(false))
    }

    pub fn save_brush_preset_pro(
        &self,
        name: String,
        capture_size: bool,
        tool_settings: bool,
        capture_color: bool,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute(
                "brush.presets.save",
                json!({
                    "name": name,
                    "captureSize": capture_size,
                    "toolSettings": tool_settings,
                    "color": capture_color
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let list_val = guard
            .session
            .execute("brush.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&list_val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub fn update_brush_preset_pro(&self, name: Option<String>) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let params = match name {
            Some(n) if !n.trim().is_empty() => json!({"name": n}),
            _ => json!({}),
        };
        guard
            .session
            .execute("brush.presets.update", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn rename_brush_preset_pro(&self, name: String, new_name: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("brush.presets.rename", json!({"name": name, "newName": new_name}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn delete_brush_preset_pro(&self, name: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("brush.presets.delete", json!({"name": name}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn move_brush_preset_pro(
        &self,
        name: String,
        target_group: Option<String>,
        before_name: Option<String>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let mut map = serde_json::Map::new();
        map.insert("name".into(), json!(name));
        if let Some(g) = target_group {
            map.insert("group".into(), json!(g));
        }
        if let Some(b) = before_name.filter(|s| !s.trim().is_empty()) {
            map.insert("before".into(), json!(b));
        }
        guard
            .session
            .execute("brush.presets.move", Value::Object(map))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn brush_preset_group_action_pro(
        &self,
        action: String,
        group: String,
        new_name_or_target: Option<String>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let (cmd, params) = match action.as_str() {
            "renameGroup" => (
                "brush.presets.renameGroup",
                json!({
                    "group": group,
                    "newName": new_name_or_target.unwrap_or_default()
                }),
            ),
            "moveGroup" => {
                let mut map = serde_json::Map::new();
                map.insert("group".into(), json!(group));
                if let Some(b) = new_name_or_target.filter(|s| !s.trim().is_empty()) {
                    map.insert("before".into(), json!(b));
                }
                ("brush.presets.moveGroup", Value::Object(map))
            }
            "deleteGroup" => ("brush.presets.deleteGroup", json!({"group": group})),
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen fırça grup aksiyonu: {action}"),
                });
            }
        };
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub fn get_brush_settings_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("brush.get", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub fn reset_brush_settings_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("tools.setBrush", json!({"reset": true}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let val = guard
            .session
            .execute("brush.get", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub fn paint_gradient_pro(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        style: String,
        stops_json: String,
        reverse: bool,
        dither: bool,
        opacity_pct: f32,
        blend_mode: String,
        target: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();

        let clean_style = if style.trim().is_empty() { "linear".to_string() } else { style };
        let clean_mode = if blend_mode.trim().is_empty() { "normal".to_string() } else { blend_mode };
        let clean_target = if target.trim().is_empty() { "pixels".to_string() } else { target };

        let is_locked = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Boyanacak aktif katman seçili değil".into(),
            })?;
            ds.doc()
                .layers
                .iter()
                .find(|l| l.id == aid)
                .map(|l| {
                    if clean_target == "pixels" {
                        l.locks.pixels || l.locks.all
                    } else {
                        l.locks.all
                    }
                })
                .unwrap_or(false)
        };
        if is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — degrade boyamak için önce Katmanlar panelinden kilidi açın".into(),
            });
        }

        let mut map = serde_json::Map::new();
        map.insert("from".into(), json!([safe_f32(x0, 0.0) as f64, safe_f32(y0, 0.0) as f64]));
        map.insert("to".into(), json!([safe_f32(x1, 0.0) as f64, safe_f32(y1, 0.0) as f64]));
        map.insert("style".into(), json!(clean_style));
        map.insert("reverse".into(), json!(reverse));
        map.insert("dither".into(), json!(dither));
        map.insert("opacity".into(), json!(safe_clamp_f32(opacity_pct, 1.0, 100.0, 100.0) as f64));
        map.insert("mode".into(), json!(clean_mode));
        map.insert("target".into(), json!(clean_target));
        if !stops_json.trim().is_empty() {
            let stops_val: Value = serde_json::from_str(&stops_json)
                .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
            map.insert("stops".into(), stops_val);
        }

        guard
            .session
            .execute("paint.gradient", Value::Object(map))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Defines a reusable brush/signature/watermark stamp from the active selection (or canvas)
    /// via `brush.defineFromSelection` and selects it immediately.
    pub fn define_brush_from_selection_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let clean_name = {
            let t = name.trim();
            if t.is_empty() { "Özel Damga Fırça".to_string() } else { t.to_string() }
        };
        guard
            .session
            .execute("brush.defineFromSelection", json!({ "name": clean_name }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard
            .session
            .execute("tools.setBrush", json!({ "preset": clean_name }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.custom_brush_spacing = true;
        Ok(clean_name)
    }
}

impl KastamonuEngine {
    pub(super) fn summarize_presets(presets: &[photocraft_paint::BrushPreset]) -> Vec<AbrBrushSummary> {
        presets
            .iter()
            .enumerate()
            .map(|(i, p)| AbrBrushSummary {
                index: i as u32,
                name: p.name.clone(),
                group: p.group.clone(),
                size: p.brush.size.clamp(1.0, 1000.0),
                hardness: p.brush.hardness.clamp(0.0, 1.0),
                spacing: p.brush.spacing.clamp(0.05, 2.0),
                has_sampled_tip: !matches!(*p.brush.tip, photocraft_paint::TipShape::Round),
            })
            .collect()
    }
}
