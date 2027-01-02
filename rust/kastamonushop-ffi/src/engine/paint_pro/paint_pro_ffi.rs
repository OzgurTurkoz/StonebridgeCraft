//! UniFFI export bridge for Faz 4 `paint_pro` features:
//! - Real-engine S-curve brush preset PNG previews (`render_brush_preset_preview_png`)
//! - Stroke Feel config (`set_paint_stroke_feel`, `get_paint_stroke_feel`)
//! - QuickShape 350ms hold detection & live stroke replacement
//! - Geometric Shapes, Centripetal Catmull-Rom Spline, Lasso Fill & Reference Gap-Closing Bucket Fill

use photocraft_color::PixelFormat;
use photocraft_doc::{LayerContent, LayerId};
use photocraft_geom::Rect;
use photocraft_paint::StrokePoint;
use photocraft_raster::Surface;
use serde_json::json;

use super::quick_shape::{QuickShapeResult, detect_and_snap_quick_shape};
use super::reference_fill::{
    composite_linear_premul_region, compute_gap_closed_fill_mask, compute_mask_bbox,
    write_rgba_f32_region, parse_hex_rgb_f32, smooth_binary_mask_aa,
};
use super::shape_spline_draw::{
    commit_analytical_shape_stroke, commit_arrow_active_brush_stroke, commit_polygon_fill,
    commit_polyline_stroke, ensure_active_raster_layer, sample_centripetal_catmull_rom,
    sample_shape_outline, samples_to_xy,
};
use super::stroke_dynamics::PaintStrokeFeelConfig;
use super::stroke_preview::render_brush_preset_preview;
use super::telemetry::{self, PaintTelemetrySnapshot};
use super::impasto::ImpastoConfig;
use super::perspective_guide::{ActiveGuideLock, PerspectiveGuideConfig};
use super::stroke_layer::LiveStrokeSummary;
use super::timelapse;
use super::wal_recovery;

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SwatchGroupSummary {
    pub name: String,
    pub colors_hex: Vec<String>,
}
use crate::engine::helpers::{buffer_to_rgba8_surface, collapse_history_since, history_past_len};
use crate::engine::types::{DocumentInfo, EngineError, StrokeSample};
use crate::engine::KastamonuEngine;

#[uniffi::export]
impl KastamonuEngine {
    /// Renders a genuine `photocraft-paint` S-curve stroke preview PNG for any built-in or custom/ABR preset.
    pub fn render_brush_preset_preview_png(
        &self,
        preset_name: String,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, EngineError> {
        let mut guard = self.core.lock();
        let crate::engine::EngineCore {
            ref session,
            ref mut brush_preview_cache,
            ..
        } = *guard;
        let (bytes, _) =
            render_brush_preset_preview(session, brush_preview_cache, &preset_name, width, height)?;
        Ok(bytes)
    }

    /// Updates live brush feel parameters (Stabilizer %0-%100, Pull-String, Taper, Velocity, Tilt, QuickShape).
    pub fn set_paint_stroke_feel(&self, cfg: PaintStrokeFeelConfig) {
        let mut guard = self.core.lock();
        guard.stroke_feel = cfg.sanitized();
    }

    /// Returns the currently active live brush feel configuration.
    pub fn get_paint_stroke_feel(&self) -> PaintStrokeFeelConfig {
        let guard = self.core.lock();
        guard.stroke_feel
    }

    /// Classifies a completed or held stroke into line/circle/ellipse/arc and returns snapped points.
    pub fn detect_and_snap_quick_shape(&self, samples: Vec<StrokeSample>) -> QuickShapeResult {
        detect_and_snap_quick_shape(&samples)
    }

    /// Replaces the currently active live stroke with QuickShape snapped samples so the canvas
    /// previews the locked geometric shape immediately before finger lift.
    pub fn replace_live_stroke_with_samples(
        &self,
        samples: Vec<StrokeSample>,
    ) -> Result<(), EngineError> {
        if samples.len() < 2 {
            return Ok(());
        }
        let mut guard = self.core.lock();
        let Some(prev) = guard.live_stroke.take() else {
            return Ok(());
        };
        let old_bounds = prev.live.bounds();
        let pts_json: Vec<serde_json::Value> = samples
            .iter()
            .map(|s| {
                json!({
                    "x": s.x,
                    "y": s.y,
                    "pressure": s.pressure.clamp(0.05, 1.0),
                    "tiltX": s.tilt_x,
                    "tiltY": s.tilt_y,
                    "rotation": s.twist,
                    "time": s.time_ms
                })
            })
            .collect();
        let mut params = json!({
            "points": [pts_json[0].clone()],
            "color": prev.color_hex
        });
        if prev.target_mask {
            params["target"] = json!("mask");
        } else if prev.is_eraser {
            params["mode"] = json!("clear");
        } else if prev.is_pencil {
            params["hardness"] = json!(1.0);
        }
        let mut live = photocraft_engine::brush_cmds::LiveStroke::begin(&guard.session, &params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let rest: Vec<StrokePoint> = samples[1..]
            .iter()
            .map(|s| StrokePoint {
                x: s.x as f64,
                y: s.y as f64,
                pressure: s.pressure.clamp(0.05, 1.0),
                tilt_x: s.tilt_x,
                tilt_y: s.tilt_y,
                rotation: s.twist.rem_euclid(360.0),
                time: if s.time_ms.is_finite() && s.time_ms >= 0.0 { s.time_ms } else { 0.0 },
                ..Default::default()
            })
            .collect();
        let new_bounds = live
            .push(&rest)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let last_xy = samples.last().map(|s| (s.x, s.y)).unwrap_or(prev.raw_last_xy);
        guard.live_stroke = Some(crate::engine::types::ActiveLiveStroke {
            live,
            points_json: pts_json,
            color_hex: prev.color_hex,
            is_eraser: prev.is_eraser,
            is_pencil: prev.is_pencil,
            target_mask: prev.target_mask,
            size: prev.size,
            smoother: prev.smoother,
            dynamics: prev.dynamics,
            raw_last_xy: last_xy,
            guide_lock: ActiveGuideLock::begin(last_xy.0, last_xy.1),
        });
        guard.mark_region_dirty(old_bounds);
        guard.mark_region_dirty(new_bounds);
        Ok(())
    }

    /// Commits a geometric shape (`line`, `arrow`, `rect`, `rounded_rect`, `ellipse`, `polygon`, `star`)
    /// with optional fill and active-brush or crisp contour stroke in a single undo step.
    pub fn apply_paint_shape_pro(
        &self,
        kind: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        sides: u32,
        inner_ratio: f32,
        fill_enabled: bool,
        stroke_enabled: bool,
        use_active_brush_stroke: bool,
        stroke_width_px: f32,
        color_hex: String,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();

        let clamped_w = stroke_width_px.clamp(1.0, 120.0);
        let (pts, is_closed) = sample_shape_outline(&kind, x0, y0, x1, y1, sides, inner_ratio, clamped_w);
        if pts.len() < 2 {
            return self.info_from_locked(&guard);
        }
        let before_past = history_past_len(&guard.session);
        let eff_hex = if color_hex.trim().is_empty() {
            "#FFFFFF"
        } else {
            color_hex.trim()
        };

        let mut dirty_region: Option<Rect> = None;
        if fill_enabled && is_closed {
            let r = commit_polygon_fill(&mut guard.session, &pts, eff_hex, opacity, "Şekil Çiz")?;
            dirty_region = Some(r);
        }
        if stroke_enabled || !is_closed {
            if !use_active_brush_stroke {
                let r = commit_analytical_shape_stroke(
                    &mut guard.session,
                    &kind,
                    x0,
                    y0,
                    x1,
                    y1,
                    sides,
                    inner_ratio,
                    clamped_w,
                    eff_hex,
                    opacity,
                    "Şekil Çiz",
                )?;
                dirty_region = Some(match dirty_region {
                    Some(prev) => prev.union(&r),
                    None => r,
                });
            } else if kind.trim().eq_ignore_ascii_case("arrow") {
                commit_arrow_active_brush_stroke(
                    &mut guard.session,
                    x0,
                    y0,
                    x1,
                    y1,
                    clamped_w,
                    eff_hex,
                    opacity,
                    "Şekil Çiz",
                )?;
                dirty_region = None;
            } else {
                commit_polyline_stroke(
                    &mut guard.session,
                    &pts,
                    eff_hex,
                    true,
                    Some(clamped_w),
                    opacity,
                    is_closed,
                    "Şekil Çiz",
                )?;
                dirty_region = None;
            }
        }
        collapse_history_since(&mut guard.session, before_past, Some("Şekil Çiz"));
        if let Some(r) = dirty_region {
            guard.mark_region_dirty(r);
        } else {
            guard.mark_full_dirty();
        }
        self.info_from_locked(&guard)
    }

    /// Evaluates a centripetal Catmull-Rom spline from control points and strokes or fills it in 1 undo step.
    pub fn apply_paint_spline_pro(
        &self,
        points: Vec<StrokeSample>,
        closed: bool,
        fill_enabled: bool,
        stroke_enabled: bool,
        stroke_width_px: Option<f32>,
        color_hex: String,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();

        let ctrl = samples_to_xy(&points);
        if ctrl.len() < 2 {
            return Err(EngineError::InvalidParams {
                detail: "Eğri için en az 2 kontrol noktası gerekli".into(),
            });
        }
        let sampled = sample_centripetal_catmull_rom(&ctrl, closed, 16);
        let before_past = history_past_len(&guard.session);
        let eff_hex = if color_hex.trim().is_empty() {
            "#FFFFFF"
        } else {
            color_hex.trim()
        };

        if fill_enabled && sampled.len() >= 3 {
            commit_polygon_fill(&mut guard.session, &sampled, eff_hex, opacity, "Eğri Dolgu")?;
        }
        if stroke_enabled || !fill_enabled {
            commit_polyline_stroke(&mut guard.session, &sampled, eff_hex, true, stroke_width_px, opacity, closed, "Eğri Çiz")?;
        }
        collapse_history_since(&mut guard.session, before_past, Some("Eğri / Spline"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Fills a freehand closed lasso polygon on the active raster layer in 1 undo step.
    pub fn apply_lasso_fill_pro(
        &self,
        points: Vec<StrokeSample>,
        color_hex: String,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();

        let poly = samples_to_xy(&points);
        let eff_hex = if color_hex.trim().is_empty() {
            "#FFFFFF"
        } else {
            color_hex.trim()
        };
        commit_polygon_fill(&mut guard.session, &poly, eff_hex, opacity, "Kement Dolgu")?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Reference-layer, gap-closing (0..8 px), anti-gap expand (+0..4 px) flood fill
    /// with optional PhotoCraft pattern fill.
    pub fn apply_reference_flood_fill_pro(
        &self,
        x: i32,
        y: i32,
        color_hex: String,
        opacity: f32,
        tolerance: u32,
        gap_closing_px: u32,
        expand_px: u32,
        reference_layer_id: Option<String>,
        pattern_name: Option<String>,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();

        let before_past = history_past_len(&guard.session);
        ensure_active_raster_layer(&mut guard.session)?;

        let (w, h, active_id, ref_rgba) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman seçili değil".into(),
            })?;
            let w = doc.size.width as usize;
            let h = doc.size.height as usize;
            let rect = Rect::new(0, 0, w as i32, h as i32);
            let ref_id = reference_layer_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .and_then(|s| s.parse::<u64>().ok())
                .map(LayerId);

            let rgba = if let Some(rid) = ref_id {
                if let Some(surf) = doc.layer(rid).and_then(|l| l.surface()) {
                    super::shape_spline_draw::read_surface_rgba8(surf, rect)
                } else {
                    let flat = photocraft_compose::flatten(doc);
                    super::shape_spline_draw::read_surface_rgba8(&buffer_to_rgba8_surface(&flat), rect)
                }
            } else {
                let flat = photocraft_compose::flatten(doc);
                super::shape_spline_draw::read_surface_rgba8(&buffer_to_rgba8_surface(&flat), rect)
            };
            (w, h, aid, rgba)
        };

        if x < 0 || y < 0 || (x as usize) >= w || (y as usize) >= h {
            return self.info_from_locked(&guard);
        }

        let mask = compute_gap_closed_fill_mask(
            &ref_rgba,
            w,
            h,
            x as usize,
            y as usize,
            tolerance.min(255) as u8,
            gap_closing_px.min(8),
            expand_px.min(4),
        );
        let rect = Rect::new(0, 0, w as i32, h as i32);
        let pat_clean = pattern_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        if let Some(pat_id) = pat_clean {
            let mask_surf = Surface::from_interleaved(PixelFormat::GRAY8, rect, &mask);
            let prev_sel = guard.session.active().and_then(|ds| ds.doc().selection.clone());
            guard
                .session
                .edit("Desenli Dolgu", |doc, _active| {
                    doc.selection = Some(mask_surf.clone());
                    Ok(())
                })
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            let fill_res = guard.session.execute(
                "edit.fill",
                json!({
                    "contents": "pattern",
                    "pattern": pat_id,
                    "opacity": (opacity.clamp(0.01, 1.0) * 100.0)
                }),
            );
            let _ = guard.session.edit("Desenli Dolgu", |doc, _active| {
                doc.selection = prev_sel.clone();
                Ok(())
            });
            fill_res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        } else {
            let aa_mask = smooth_binary_mask_aa(&mask, w, h);
            if let Some((bx0, by0, bx1, by1)) = compute_mask_bbox(&aa_mask, w, h) {
                let fill_rect = Rect::new(bx0 as i32, by0 as i32, bx1 as i32, by1 as i32);
                let rw = bx1 - bx0;
                let rh = by1 - by0;
                let mut sub_mask = Vec::with_capacity(rw * rh);
                for py in by0..by1 {
                    sub_mask.extend_from_slice(&aa_mask[py * w + bx0..py * w + bx1]);
                }
                let src_rgb = parse_hex_rgb_f32(&color_hex);
                guard
                    .session
                    .edit("Referans Boya Kovası", |doc, _active| {
                        if let Some(layer) = doc.layer_mut(active_id) {
                            if let LayerContent::Raster(surf) = &mut layer.content {
                                let mut dst_px = vec![[0.0f32; 4]; rw * rh];
                                surf.read_rgba_into(fill_rect, &mut dst_px);
                                composite_linear_premul_region(&mut dst_px, &sub_mask, src_rgb, opacity);
                                write_rgba_f32_region(surf, fill_rect, &dst_px);
                            }
                        }
                        Ok(())
                    })
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                collapse_history_since(&mut guard.session, before_past, Some("Akıllı Boya Kovası"));
                guard.mark_region_dirty(fill_rect);
                return self.info_from_locked(&guard);
            }
        }

        collapse_history_since(&mut guard.session, before_past, Some("Akıllı Boya Kovası"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Initializes the lock-free background stroke WAL directory for crash recovery.
    pub fn init_stroke_wal(&self, dir_path: String) {
        wal_recovery::init_stroke_wal_dir(dir_path);
    }

    /// Returns true if unrecovered stroke WAL entries exist from a previous crashed session.
    pub fn has_pending_stroke_wal(&self) -> bool {
        wal_recovery::has_pending_stroke_wal()
    }

    /// Replays all pending WAL stroke entries onto the current document (verifying doc dimensions
    /// and restoring exact brush size/opacity/hardness + target layer) and clears the WAL.
    pub fn replay_and_clear_stroke_wal(&self) -> Result<u32, EngineError> {
        let entries = wal_recovery::read_and_clear_pending_wal();
        if entries.is_empty() {
            return Ok(0);
        }
        let mut guard = self.core.lock();
        let Some(ds) = guard.session.active() else {
            return Err(EngineError::NoActiveDocument);
        };
        let cur_w = ds.doc().size.width;
        let cur_h = ds.doc().size.height;
        if let Some(first) = entries.first() {
            if first.doc_w > 0 && first.doc_h > 0 && (first.doc_w != cur_w || first.doc_h != cur_h) {
                return Err(EngineError::CommandFailed {
                    detail: format!(
                        "Kurtarma kaydı farklı boyutlu bir belgeye ait ({}x{} != {}x{})",
                        first.doc_w, first.doc_h, cur_w, cur_h
                    ),
                });
            }
        }
        guard.live_stroke = None;
        guard.gpu_stroke_overlay = None;
        let mut replayed: u32 = 0;
        for entry in entries {
            if let Some(lid) = entry.layer_id {
                let _ = guard.session.execute("layer.select", json!({ "id": lid }));
            }
            let mut params = json!({
                "points": entry.points,
                "color": entry.color_hex,
                "seed": entry.seed,
                "size": entry.brush_size.clamp(1.0, 500.0),
                "opacity": entry.brush_opacity.clamp(0.01, 1.0),
                "hardness": if entry.is_pencil { 1.0 } else { entry.brush_hardness.clamp(0.0, 1.0) }
            });
            if entry.target_mask {
                params["target"] = json!("mask");
            } else if entry.is_eraser {
                params["mode"] = json!("clear");
            }
            let cmd = if entry.cmd_id == "paint.pencil" { "paint.pencil" } else { "paint.stroke" };
            if guard.session.execute(cmd, params).is_ok() {
                replayed = replayed.saturating_add(1);
            }
        }
        if replayed > 0 {
            guard.mark_full_dirty();
        }
        Ok(replayed)
    }

    /// Discards any pending WAL crash-recovery journal cleanly.
    pub fn discard_stroke_wal(&self) {
        wal_recovery::clear_stroke_wal();
    }

    /// Returns a snapshot of recent paint input/CPU/GPU frame-time telemetry.
    pub fn get_paint_telemetry(&self) -> PaintTelemetrySnapshot {
        telemetry::snapshot()
    }

    /// Resets the paint telemetry ring buffer counters.
    pub fn reset_paint_telemetry(&self) {
        telemetry::reset();
    }

    // === Phase 5: Non-Destructive Live Stroke Layer ===
    pub fn toggle_live_stroke_layer(&self, enabled: bool) -> bool {
        let mut guard = self.core.lock();
        guard.stroke_layer.enabled = enabled;
        if enabled && guard.stroke_layer.base_snapshot.is_none() {
            let snap = guard.session.active().and_then(|ds| {
                let active_id = ds.active_layer?;
                let layer = ds.doc().layer(active_id)?;
                if let LayerContent::Raster(surf) = &layer.content {
                    Some((active_id, surf.clone()))
                } else {
                    None
                }
            });
            if let Some((active_id, surf_clone)) = snap {
                guard.stroke_layer.target_layer_id = Some(active_id);
                guard.stroke_layer.base_snapshot = Some(surf_clone);
            }
        }
        guard.stroke_layer.enabled
    }

    pub fn list_live_strokes(&self) -> Vec<LiveStrokeSummary> {
        self.core.lock().stroke_layer.list_summaries()
    }

    pub fn update_live_stroke_style(
        &self,
        stroke_index: u32,
        size: f32,
        opacity: f32,
        color_hex: String,
        preset_id: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(dirty) = guard
            .stroke_layer
            .update_style(stroke_index as usize, size, opacity, color_hex, preset_id)
        else {
            return Err(EngineError::CommandFailed { detail: "Geçersiz vuruş indeksi".into() });
        };
        recomposite_live_stroke_layer_dirty(&mut guard, dirty)?;
        self.info_from_locked(&guard)
    }

    pub fn delete_live_stroke(&self, stroke_index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(dirty) = guard.stroke_layer.delete_record(stroke_index as usize) else {
            return Err(EngineError::CommandFailed { detail: "Geçersiz vuruş indeksi".into() });
        };
        recomposite_live_stroke_layer_dirty(&mut guard, dirty)?;
        self.info_from_locked(&guard)
    }

    pub fn bake_live_stroke_layer(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.stroke_layer.clear();
        guard.stroke_layer.enabled = false;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // === Phase 5: Impasto ===
    pub fn set_impasto_config(&self, enabled: bool, depth: f32, gloss: f32, light_angle_deg: f32) {
        let mut guard = self.core.lock();
        guard.impasto.set_config(ImpastoConfig { enabled, depth, gloss, light_angle_deg });
        guard.mark_full_dirty();
    }

    pub fn get_impasto_config(&self) -> ImpastoConfig {
        self.core.lock().impasto.config
    }

    pub fn dry_wet_canvas(&self) {
        let mut guard = self.core.lock();
        guard.impasto.dry_wet_canvas(0.0);
        guard.mark_full_dirty();
    }

    // === Phase 5: Perspective & Isometric Drawing Assist ===
    pub fn set_perspective_guide(&self, cfg: PerspectiveGuideConfig) {
        self.core.lock().perspective_guide = cfg;
    }

    pub fn get_perspective_guide(&self) -> PerspectiveGuideConfig {
        self.core.lock().perspective_guide.clone()
    }

    // === Phase 5: Custom Swatch Groups (PhotoCraft swatches.* bridge) ===
    pub fn list_swatch_groups(&self) -> Vec<SwatchGroupSummary> {
        let mut guard = self.core.lock();
        let Ok(val) = guard.session.execute("swatches.list", json!({})) else {
            return Vec::new();
        };
        let Some(groups) = val.get("groups").and_then(|v| v.as_array()) else {
            return Vec::new();
        };
        groups
            .iter()
            .filter_map(|g| {
                let name = g.get("name")?.as_str()?.to_string();
                let colors_hex = g
                    .get("swatches")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|s| s.get("hex").and_then(|h| h.as_str()).map(|h| h.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                Some(SwatchGroupSummary { name, colors_hex })
            })
            .collect()
    }

    pub fn create_swatch_group(&self, name: String) -> Result<Vec<SwatchGroupSummary>, EngineError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(EngineError::CommandFailed { detail: "Palet adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let _ = guard.session.execute("swatches.newGroup", json!({ "name": trimmed }));
        drop(guard);
        Ok(self.list_swatch_groups())
    }

    pub fn add_color_to_swatch_group(
        &self,
        group_name: String,
        color_hex: String,
        swatch_name: String,
    ) -> Result<Vec<SwatchGroupSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute(
                "swatches.add",
                json!({
                    "group": group_name.trim(),
                    "color": color_hex.trim(),
                    "name": if swatch_name.trim().is_empty() { color_hex.trim() } else { swatch_name.trim() }
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        drop(guard);
        Ok(self.list_swatch_groups())
    }

    pub fn delete_swatch_group(&self, group_name: String) -> Result<Vec<SwatchGroupSummary>, EngineError> {
        let mut guard = self.core.lock();
        guard
            .session
            .execute("swatches.deleteGroup", json!({ "group": group_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        drop(guard);
        Ok(self.list_swatch_groups())
    }

    // === Phase 5: Time-Lapse Recorder & GIF Export ===
    pub fn init_timelapse_dir(&self, dir_path: String) {
        timelapse::init_timelapse_dir(dir_path);
    }

    pub fn set_timelapse_enabled(&self, enabled: bool) {
        timelapse::set_timelapse_enabled(enabled);
    }

    pub fn get_timelapse_frame_count(&self) -> u32 {
        timelapse::get_timelapse_frame_count()
    }

    pub fn export_timelapse_gif_bytes(&self, fps: u8) -> Result<Vec<u8>, EngineError> {
        timelapse::export_timelapse_gif_bytes(fps)
    }

    pub fn clear_timelapse(&self) {
        timelapse::clear_timelapse();
    }
}

/// Restores only the affected `dirty` rectangle from `base_snapshot` using `Surface::write_region`
/// and replays all surviving `NonDestructiveStrokeLayer` records intersecting `dirty`.
fn recomposite_live_stroke_layer_dirty(
    guard: &mut crate::engine::EngineCore,
    dirty: Rect,
) -> Result<(), EngineError> {
    let Some(base_surf) = guard.stroke_layer.base_snapshot.clone() else {
        return Ok(());
    };
    let Some(target_id) = guard.stroke_layer.target_layer_id else {
        return Ok(());
    };
    let doc_rect = guard
        .session
        .active()
        .map(|ds| Rect::new(0, 0, ds.doc().size.width as i32, ds.doc().size.height as i32))
        .unwrap_or(Rect::EMPTY);
    let clip = dirty.intersect(&doc_rect);
    if clip.is_empty() {
        return Ok(());
    }
    let rw = clip.width() as usize;
    let rh = clip.height() as usize;
    let mut base_px = vec![[0.0f32; 4]; rw * rh];
    base_surf.read_rgba_into(clip, &mut base_px);

    guard
        .session
        .edit("Canlı Fırça Katmanı Güncelle", |doc, _active| {
            if let Some(layer) = doc.layer_mut(target_id) {
                if let LayerContent::Raster(surf) = &mut layer.content {
                    write_rgba_f32_region(surf, clip, &base_px);
                }
            }
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

    let records = guard.stroke_layer.records.clone();
    let _ = guard.session.execute("layer.select", json!({ "id": target_id.0 }));
    for rec in records {
        if rec.bounds().intersect(&clip).is_empty() {
            continue;
        }
        let mut params = json!({
            "points": rec.stroke.to_points_json(),
            "color": rec.color_hex,
            "seed": rec.stroke.seed,
            "size": rec.size,
            "opacity": rec.opacity,
            "hardness": if rec.is_pencil { 1.0 } else { rec.hardness }
        });
        if rec.is_eraser {
            params["mode"] = json!("clear");
        }
        let cmd = if rec.is_pencil { "paint.pencil" } else { "paint.stroke" };
        let _ = guard.session.execute(cmd, params);
    }
    guard.mark_region_dirty(clip);
    Ok(())
}
