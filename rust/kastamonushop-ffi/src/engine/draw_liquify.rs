use std::sync::Arc;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::brush_cmds::{LiveStroke, live_color_replacement};
use photocraft_engine::brush_cmds::mixer_live::LiveMixer;
use photocraft_engine::retouch_cmds::{LiveDab, LiveRetouch};
use photocraft_engine::Session;
use photocraft_geom::{Rect, Size};
use photocraft_raster::Surface;
use photocraft_paint::StrokePoint;
use photocraft_algo::liquify::{LiquifyField, LiquifyStroke, LiquifyTool, ProxyImage as LiquifyProxyImage, apply_liquify, auto_cell};
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{AbrBrushSummary, ActiveLiquifySession, ActiveLiveClone, ActiveLiveDab, ActiveLiveMixer, ActiveLivePaintEraser, ActiveLiveStroke, CafSamplingStrokeInput, DocumentInfo, EngineError, LiquifyHistoryState, PuppetPinPoint, RadialSymmetryConfig, SelectionBounds, StrokeSample};
use super::helpers::{auto_unlock_background_if_active, collapse_history_since, collect_visible_content_layers, exact_layer_bounds_locked, find_primary_photo_raster_layer, flatten_to_surface, history_past_len, is_layer_effectively_editable, ks_b64_encode, rollback_history_to, set_only_layer_visible_recursive};
use super::proxy::{ensure_proxy_preview_locked, ensure_proxy_preview_sized_locked, execute_filter_cmd_with_target, execute_single_layer_filter_with_fallback, prepare_commit_targets_for_filter, prepare_proxy_session_for_target};
use super::filters::run_hsl_mixer_on_doc;

pub(super) fn parse_liquify_tool(name: &str) -> LiquifyTool {
    match name {
        "bloat" => LiquifyTool::Bloat,
        "pucker" => LiquifyTool::Pucker,
        "twirlCw" => LiquifyTool::TwirlCw,
        "twirlCcw" => LiquifyTool::TwirlCcw,
        "smooth" => LiquifyTool::Smooth,
        "reconstruct" => LiquifyTool::Reconstruct,
        "pushLeft" => LiquifyTool::PushLeft,
        "freeze" => LiquifyTool::Freeze,
        "thaw" => LiquifyTool::Thaw,
        _ => LiquifyTool::ForwardWarp,
    }
}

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

pub(super) fn ensure_paint_target_unlocked_locked(
    session: &mut Session,
    target_id: LayerId,
    before_past: usize,
) -> Result<(), EngineError> {
    let (is_default_bg, is_locked) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let is_bg = doc.background().map(|l| l.id) == Some(target_id);
        let locked = doc
            .layer(target_id)
            .map(|l| l.locks.pixels || l.locks.all)
            .unwrap_or(false);
        (is_bg, locked)
    };
    if !is_default_bg && is_locked {
        return Err(EngineError::CommandFailed {
            detail: "Katman kilitli — boyamak için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
        });
    }
    session.set_active_layer(Some(target_id));
    if is_default_bg {
        if let Err(e) = session.execute("layer.new.layerFromBackground", json!({})) {
            rollback_history_to(session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
    }
    Ok(())
}

pub(super) fn sample_to_json(pt: &StrokeSample) -> Value {
    json!({
        "x": pt.x,
        "y": pt.y,
        "pressure": pt.pressure.clamp(0.01, 1.0),
        "tiltX": pt.tilt_x,
        "tiltY": pt.tilt_y
    })
}

pub(super) fn sample_to_stroke_point(pt: &StrokeSample) -> StrokePoint {
    StrokePoint {
        x: pt.x as f64,
        y: pt.y as f64,
        pressure: pt.pressure.clamp(0.01, 1.0),
        tilt_x: pt.tilt_x,
        tilt_y: pt.tilt_y,
        ..Default::default()
    }
}

pub(super) fn run_puppet_warp_all_layers_on_session(
    session: &mut Session,
    warp: &photocraft_algo::puppet::PuppetWarp,
    iterations: usize,
    interp: photocraft_algo::transform::Interp,
    history_label: Option<&str>,
) -> Result<(), EngineError> {
    let prev_active = session.active().and_then(|ds| ds.active_layer());
    let (targets, union_bounds, doc_w, doc_h, doc_clone_opt) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let targets = collect_visible_content_layers(doc);
        if targets.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Kukla bükme uygulanacak görünür katman bulunamadı".into(),
            });
        }
        let mut union_rect: Option<Rect> = None;
        for &lid in &targets {
            if let Some(layer) = doc.layer(lid) {
                if let Some(b) = exact_layer_bounds_locked(doc, layer) {
                    if !b.is_empty() {
                        union_rect = Some(match union_rect {
                            Some(cur) => Rect::new(
                                cur.x0.min(b.x0),
                                cur.y0.min(b.y0),
                                cur.x1.max(b.x1),
                                cur.y1.max(b.y1),
                            ),
                            None => b,
                        });
                    }
                }
            }
        }
        let ub = union_rect.unwrap_or_else(|| Rect::new(0, 0, 0, 0));
        let dw = doc.size.width.max(1);
        let dh = doc.size.height.max(1);
        let doc_opt = if ub.is_empty() { None } else { Some((**doc).clone()) };
        (targets, ub, dw, dh, doc_opt)
    };
    if union_bounds.is_empty() {
        return Ok(());
    }
    let Some(doc_clone) = doc_clone_opt else {
        return Ok(());
    };
    let max_side = doc_w.max(doc_h);
    let (solver, deformed, order) = if max_side <= 1024 {
        let flat = flatten_to_surface(&doc_clone);
        photocraft_algo::puppet::deform(&flat, union_bounds, warp, iterations)
    } else {
        let scale = 1024.0 / (max_side as f64);
        let sw = ((doc_w as f64) * scale).round().clamp(16.0, 1024.0) as u32;
        let sh = ((doc_h as f64) * scale).round().clamp(16.0, 1024.0) as u32;
        let sx = (sw as f64) / (doc_w as f64);
        let sy = (sh as f64) / (doc_h as f64);
        let mut tmp_s = Session::new();
        let _ = tmp_s.open_document(doc_clone, None);
        tmp_s
            .execute(
                "image.imageSize",
                json!({ "width": sw, "height": sh, "resample": "bilinear" }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let resized_dims = tmp_s.active().map(|ds| (ds.doc().size.width, ds.doc().size.height));
        if resized_dims != Some((sw, sh)) {
            return Err(EngineError::CommandFailed {
                detail: format!(
                    "Önizleme ölçekleme boyutu uyuşmadı: beklenen {}x{}, alınan {:?}",
                    sw, sh, resized_dims
                ),
            });
        }
        let small_flat = tmp_s
            .active()
            .map(|ds| flatten_to_surface(ds.doc()))
            .ok_or(EngineError::NoActiveDocument)?;
        let scaled_ub = Rect::new(
            ((union_bounds.x0 as f64) * sx).floor().clamp(0.0, (sw as f64) - 1.0) as i32,
            ((union_bounds.y0 as f64) * sy).floor().clamp(0.0, (sh as f64) - 1.0) as i32,
            ((union_bounds.x1 as f64) * sx).ceil().clamp(1.0, sw as f64) as i32,
            ((union_bounds.y1 as f64) * sy).ceil().clamp(1.0, sh as f64) as i32,
        );
        let scaled_warp = photocraft_algo::puppet::PuppetWarp {
            pins: warp
                .pins
                .iter()
                .map(|p| photocraft_algo::puppet::PuppetPin {
                    src: [p.src[0] * sx, p.src[1] * sy],
                    dst: [p.dst[0] * sx, p.dst[1] * sy],
                    rotate: p.rotate,
                    depth: p.depth,
                })
                .collect(),
            mode: warp.mode,
            density: warp.density,
            expansion: warp.expansion * scale,
        };
        let (mut s_solver, mut s_def, s_ord) =
            photocraft_algo::puppet::deform(&small_flat, scaled_ub, &scaled_warp, iterations);
        let inv_sx = 1.0 / sx;
        let inv_sy = 1.0 / sy;
        for v in &mut s_solver.mesh.verts {
            v[0] *= inv_sx;
            v[1] *= inv_sy;
        }
        s_solver.mesh.spacing /= scale;
        for v in &mut s_def {
            v[0] *= inv_sx;
            v[1] *= inv_sy;
        }
        (s_solver, s_def, s_ord)
    };
    let before_past = history_past_len(session);
    for lid in targets {
        let needs_rasterize = session
            .active()
            .and_then(|ds| {
                ds.doc().layer(lid).map(|l| {
                    matches!(
                        l.content,
                        LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_)
                    )
                })
            })
            .unwrap_or(false);
        if needs_rasterize {
            session.set_active_layer(Some(lid));
            auto_unlock_background_if_active(session);
            if let Err(e) = session.execute("layer.rasterize.layer", json!({})) {
                session.set_active_layer(prev_active);
                rollback_history_to(session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = session.edit("Kukla Bükme", |doc, _| {
            if let Some(layer) = doc.layer_mut(lid) {
                if let LayerContent::Raster(ref surf) = layer.content {
                    let warped = photocraft_algo::puppet::render(
                        surf,
                        union_bounds,
                        &solver.mesh,
                        &deformed,
                        &order,
                        interp,
                    );
                    layer.content = LayerContent::Raster(warped);
                }
                if let Some(ref mut mask) = layer.mask {
                    if mask.linked {
                        mask.surface = photocraft_algo::puppet::render_mask(
                            &mask.surface,
                            &solver.mesh,
                            &deformed,
                            &order,
                            interp,
                        );
                    }
                }
            }
            Ok(())
        }) {
            session.set_active_layer(prev_active);
            rollback_history_to(session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
    }
    session.set_active_layer(prev_active);
    collapse_history_since(session, before_past, history_label);
    Ok(())
}

pub(super) fn paint_cas_protect_channel(sess: &mut Session, strokes: &[CafSamplingStrokeInput], sc: f32) -> bool {
    if strokes.is_empty() || strokes.iter().all(|s| s.points.is_empty()) {
        return false;
    }
    if sess.execute("channel.new", json!({ "name": "__cas_protect" })).is_err() {
        return false;
    }
    if let Some(ds) = sess.active_mut() {
        let doc = Arc::make_mut(ds.doc_mut());
        let dw = doc.size.width.max(1) as i32;
        let dh = doc.size.height.max(1) as i32;
        if let Some(ch) = doc.channels.iter_mut().find(|c| c.name == "__cas_protect") {
            for st in strokes {
                let rad = ((st.size * sc * 0.5).clamp(2.0, 220.0)).ceil() as i32;
                let r2 = (rad * rad) as f32;
                let val = if st.add { 1.0f32 } else { 0.0f32 };
                for pt in &st.points {
                    let cx = (pt.x * sc).round() as i32;
                    let cy = (pt.y * sc).round() as i32;
                    let x0 = (cx - rad).clamp(0, dw - 1);
                    let y0 = (cy - rad).clamp(0, dh - 1);
                    let x1 = (cx + rad + 1).clamp(x0 + 1, dw);
                    let y1 = (cy + rad + 1).clamp(y0 + 1, dh);
                    let rw = (x1 - x0) as usize;
                    let rh = (y1 - y0) as usize;
                    let rect = Rect::new(x0, y0, x1, y1);
                    let mut buf = ch.surface.read_region(rect);
                    let cstride = (ch.surface.channels() as usize).max(1);
                    if buf.len() >= rw * rh * cstride {
                        for dy in 0..rh {
                            let py = y0 + dy as i32;
                            for dx in 0..rw {
                                let px = x0 + dx as i32;
                                let d2 = ((px - cx) * (px - cx) + (py - cy) * (py - cy)) as f32;
                                if d2 <= r2 {
                                    buf[(dy * rw + dx) * cstride] = val;
                                }
                            }
                        }
                        ch.surface.write_region(rect, &buf);
                    }
                }
            }
            return true;
        }
    }
    false
}

impl KastamonuEngine {
    /// 60 FPS live proxy preview for PhotoCraft Puppet Warp (`edit.puppetWarp`).
    /// Scales pin coordinates into the 512px proxy space and warps target layer(s) smoothly.
    pub(super) fn update_proxy_puppet_warp_impl(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let scale = proxy.scale as f64;
        let any_changed = pins.iter().any(|p| {
            (p.dst_x - p.src_x).hypot(p.dst_y - p.src_y) > 0.5
                || p.rotate_deg.is_some_and(|r| r.abs() > 0.1)
        });
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        if !pins.is_empty() && any_changed {
            if all_layers {
                let warp = photocraft_algo::puppet::PuppetWarp {
                    pins: pins
                        .iter()
                        .map(|p| photocraft_algo::puppet::PuppetPin {
                            src: [(p.src_x as f64) * scale, (p.src_y as f64) * scale],
                            dst: [(p.dst_x as f64) * scale, (p.dst_y as f64) * scale],
                            rotate: p.rotate_deg.filter(|r| r.abs() > 0.05).map(|r| r as f64),
                            depth: p.depth,
                        })
                        .collect(),
                    mode: photocraft_algo::puppet::PuppetMode::parse(&mode)
                        .unwrap_or(photocraft_algo::puppet::PuppetMode::Normal),
                    density: photocraft_algo::puppet::PuppetDensity::parse(&density)
                        .unwrap_or(photocraft_algo::puppet::PuppetDensity::Normal),
                    expansion: ((expansion as f64) * scale).clamp(-20.0, 60.0),
                };
                let _ = run_puppet_warp_all_layers_on_session(
                    &mut ps,
                    &warp,
                    6,
                    photocraft_algo::transform::Interp::Bilinear,
                    None,
                );
            } else {
                let mode_str = match mode.as_str() {
                    "rigid" | "distort" | "normal" => mode.as_str(),
                    _ => "normal",
                };
                let dens_str = match density.as_str() {
                    "fewer" | "more" | "normal" => density.as_str(),
                    _ => "normal",
                };
                let pin_json: Vec<Value> = pins
                    .iter()
                    .map(|p| {
                        let mut obj = serde_json::Map::new();
                        obj.insert("src".into(), json!([(p.src_x as f64) * scale, (p.src_y as f64) * scale]));
                        obj.insert("dst".into(), json!([(p.dst_x as f64) * scale, (p.dst_y as f64) * scale]));
                        if let Some(rot) = p.rotate_deg {
                            if rot.abs() > 0.05 {
                                obj.insert("rotate".into(), json!(rot as f64));
                            }
                        }
                        if p.depth != 0 {
                            obj.insert("depth".into(), json!(p.depth));
                        }
                        Value::Object(obj)
                    })
                    .collect();
                if let Some(tid) = ps.active().and_then(|ds| ds.active_layer()) {
                    ps.set_active_layer(Some(tid));
                    let _ = ps.execute(
                        "edit.puppetWarp",
                        json!({
                            "pins": pin_json,
                            "mode": mode_str,
                            "density": dens_str,
                            "expansion": ((expansion as f64) * scale).clamp(-20.0, 60.0),
                        }),
                    );
                }
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn get_puppet_mesh_segments_impl(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<Vec<f32>, EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let all_layers = guard.effect_target_all_layers;
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_ref() else {
            return Ok(Vec::new());
        };
        let scale = proxy.scale as f64;
        let inv_scale = if scale > 1e-5 { 1.0 / scale } else { 1.0 };
        let ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let Some(ds) = ps.active() else {
            return Ok(Vec::new());
        };
        let doc = ds.doc();
        let flat_holder;
        let (surf, bounds): (&Surface, Rect) = if all_layers {
            flat_holder = flatten_to_surface(doc);
            let ub = flat_holder.content_bounds();
            if ub.is_empty() {
                return Ok(Vec::new());
            }
            (&flat_holder, ub)
        } else {
            let Some(tid) = ds.active_layer() else {
                return Ok(Vec::new());
            };
            let Some(layer) = doc.layer(tid) else {
                return Ok(Vec::new());
            };
            let LayerContent::Raster(ref s) = layer.content else {
                return Ok(Vec::new());
            };
            (s, doc.bounds())
        };
        let warp = photocraft_algo::puppet::PuppetWarp {
            pins: pins
                .iter()
                .map(|p| photocraft_algo::puppet::PuppetPin {
                    src: [(p.src_x as f64) * scale, (p.src_y as f64) * scale],
                    dst: [(p.dst_x as f64) * scale, (p.dst_y as f64) * scale],
                    rotate: p.rotate_deg.filter(|r| r.abs() > 0.05).map(|r| r as f64),
                    depth: p.depth,
                })
                .collect(),
            mode: photocraft_algo::puppet::PuppetMode::parse(&mode).unwrap_or(photocraft_algo::puppet::PuppetMode::Normal),
            density: photocraft_algo::puppet::PuppetDensity::parse(&density).unwrap_or(photocraft_algo::puppet::PuppetDensity::Normal),
            expansion: ((expansion as f64) * scale).clamp(-20.0, 60.0),
        };
        let (verts, tris) = if warp.pins.is_empty() || warp.is_identity() {
            let mesh = photocraft_algo::puppet::build_mesh(surf, bounds, warp.density, warp.expansion);
            (mesh.verts, mesh.tris)
        } else {
            let (solver, deformed, _) = photocraft_algo::puppet::deform(surf, bounds, &warp, 8);
            (deformed, solver.mesh.tris)
        };
        let mut seen = std::collections::HashSet::with_capacity(tris.len() * 2);
        let mut out = Vec::with_capacity(tris.len() * 8);
        for [a, b, c] in tris {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                let key = if u < v { (u, v) } else { (v, u) };
                if seen.insert(key) {
                    if let (Some(p0), Some(p1)) = (verts.get(u), verts.get(v)) {
                        out.push((p0[0] * inv_scale) as f32);
                        out.push((p0[1] * inv_scale) as f32);
                        out.push((p1[0] * inv_scale) as f32);
                        out.push((p1[1] * inv_scale) as f32);
                    }
                }
            }
        }
        Ok(out)
    }

    pub(super) fn apply_puppet_warp_impl(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let any_changed = pins.iter().any(|p| {
            (p.dst_x - p.src_x).hypot(p.dst_y - p.src_y) > 0.5
                || p.rotate_deg.is_some_and(|r| r.abs() > 0.1)
        });
        if pins.is_empty() || !any_changed {
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        }
        let mode_str = match mode.as_str() {
            "rigid" | "distort" | "normal" => mode.as_str(),
            _ => "normal",
        };
        let dens_str = match density.as_str() {
            "fewer" | "more" | "normal" => density.as_str(),
            _ => "normal",
        };
        let pin_json: Vec<Value> = pins
            .iter()
            .map(|p| {
                let mut obj = serde_json::Map::new();
                obj.insert("src".into(), json!([p.src_x as f64, p.src_y as f64]));
                obj.insert("dst".into(), json!([p.dst_x as f64, p.dst_y as f64]));
                if let Some(rot) = p.rotate_deg {
                    if rot.abs() > 0.05 {
                        obj.insert("rotate".into(), json!(rot as f64));
                    }
                }
                if p.depth != 0 {
                    obj.insert("depth".into(), json!(p.depth));
                }
                Value::Object(obj)
            })
            .collect();
        let all_layers = guard.effect_target_all_layers;
        if all_layers {
            let warp = photocraft_algo::puppet::PuppetWarp {
                pins: pins
                    .iter()
                    .map(|p| photocraft_algo::puppet::PuppetPin {
                        src: [p.src_x as f64, p.src_y as f64],
                        dst: [p.dst_x as f64, p.dst_y as f64],
                        rotate: p.rotate_deg.filter(|r| r.abs() > 0.05).map(|r| r as f64),
                        depth: p.depth,
                    })
                    .collect(),
                mode: photocraft_algo::puppet::PuppetMode::parse(mode_str)
                    .unwrap_or(photocraft_algo::puppet::PuppetMode::Normal),
                density: photocraft_algo::puppet::PuppetDensity::parse(dens_str)
                    .unwrap_or(photocraft_algo::puppet::PuppetDensity::Normal),
                expansion: (expansion as f64).clamp(-20.0, 60.0),
            };
            run_puppet_warp_all_layers_on_session(
                &mut guard.session,
                &warp,
                8,
                photocraft_algo::transform::Interp::Bicubic,
                Some("Kukla Bükme"),
            )?;
        } else {
            execute_filter_cmd_with_target(
                &mut guard.session,
                false,
                "edit.puppetWarp",
                json!({
                    "pins": pin_json,
                    "mode": mode_str,
                    "density": dens_str,
                    "expansion": (expansion as f64).clamp(-20.0, 60.0),
                }),
                Some("Kukla Bükme"),
            )?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Applies a native PhotoCraft retouch stroke (`spot_heal`, `smudge`, `dodge`, `burn`)
    /// by automatically targeting the primary photo raster layer and restoring its lock afterward.
    pub(super) fn apply_retouch_stroke_impl(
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
            .map(|pt| json!([pt.x as f64, pt.y as f64, pt.pressure.clamp(0.05, 1.0) as f64]))
            .collect();
        let clamped_size = if tool == "spot_heal" {
            size.clamp(1.0, 140.0)
        } else {
            size.clamp(1.0, 400.0)
        };
        let clamped_hard = (hardness.clamp(0.0, 1.0) * 100.0).round();
        let clamped_str = strength.clamp(5.0, 100.0);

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
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }

        let res = guard.session.execute(cmd, params);

        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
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

    pub(super) fn set_symmetry_impl(&self, mode: String) -> Result<(), EngineError> {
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

    /// Starts a 60 FPS incremental dirty-rect Liquify session using PhotoCraft's native
    /// `LiquifyField` + `ProxyImage` (640px proxy, <1ms per finger move).
    pub(super) fn begin_liquify_session_impl(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.proxy_preview = None;
        guard.dismiss_compare();

        let all_layers = guard.effect_target_all_layers;
        let (target_id, bounds, real_size, proxy, full_doc_clone) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let bounds = doc.bounds();
            let real_size = (doc.size.width.max(1), doc.size.height.max(1));
            if all_layers {
                let targets = collect_visible_content_layers(doc);
                let first_id = targets.first().copied().ok_or_else(|| EngineError::CommandFailed {
                    detail: "Sıvılaştırma uygulanacak görünür katman bulunamadı".into(),
                })?;
                let side = bounds.width().max(bounds.height()).max(1) as f64;
                let scale = (side / 640.0).max(1.0).ceil();
                let pw = ((f64::from(bounds.width()) / scale).ceil() as usize).max(1);
                let ph = ((f64::from(bounds.height()) / scale).ceil() as usize).max(1);
                let small_surf = if pw as u32 == real_size.0 && ph as u32 == real_size.1 {
                    flatten_to_surface(doc)
                } else {
                    let mut tmp_s = Session::new();
                    let _ = tmp_s.open_document((**doc).clone(), None);
                    tmp_s
                        .execute(
                            "image.imageSize",
                            json!({ "width": pw as u32, "height": ph as u32, "resample": "bilinear" }),
                        )
                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                    let resized_dims = tmp_s.active().map(|d| (d.doc().size.width, d.doc().size.height));
                    if resized_dims != Some((pw as u32, ph as u32)) {
                        return Err(EngineError::CommandFailed {
                            detail: format!(
                                "Sıvılaştırma önizleme boyutu uyuşmadı: beklenen {}x{}, alınan {:?}",
                                pw, ph, resized_dims
                            ),
                        });
                    }
                    tmp_s
                        .active()
                        .map(|d| flatten_to_surface(d.doc()))
                        .ok_or(EngineError::NoActiveDocument)?
                };
                let mut lp = LiquifyProxyImage::new(
                    &small_surf,
                    Rect::new(0, 0, pw as i32, ph as i32),
                    pw.max(ph),
                );
                lp.bounds = bounds;
                lp.scale = scale;
                (first_id, bounds, real_size, lp, (**doc).clone())
            } else {
                let tid = match ds.active_layer() {
                    Some(aid) => {
                        let l = doc.layer(aid).ok_or_else(|| EngineError::CommandFailed {
                            detail: "Seçili katman bulunamadı".into(),
                        })?;
                        if is_layer_effectively_editable(&doc.layers, aid) != Some(true) {
                            return Err(EngineError::CommandFailed {
                                detail: "Seçili katman gizli veya kilitli — Sıvılaştırma uygulanamaz".into(),
                            });
                        }
                        if matches!(l.content, LayerContent::Group(_) | LayerContent::Adjustment(_)) {
                            return Err(EngineError::CommandFailed {
                                detail: "Seçili katman sıvılaştırılamaz".into(),
                            });
                        }
                        aid
                    }
                    None => collect_visible_content_layers(doc).last().copied().ok_or_else(|| {
                        EngineError::CommandFailed {
                            detail: "Sıvılaştırma uygulanacak katman bulunamadı".into(),
                        }
                    })?,
                };
                let layer = doc.layer(tid).ok_or(EngineError::NoActiveDocument)?;
                let target_surf = match &layer.content {
                    LayerContent::Raster(s) => s.clone(),
                    LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_) => {
                        let mut tmp_doc = (**doc).clone();
                        set_only_layer_visible_recursive(&mut tmp_doc.layers, tid);
                        let mut tmp_s = Session::new();
                        let _ = tmp_s.open_document(tmp_doc, None);
                        tmp_s.set_active_layer(Some(tid));
                        tmp_s
                            .execute("layer.rasterize.layer", json!({}))
                            .map_err(|_| EngineError::CommandFailed {
                                detail: "Seçili katman sıvılaştırma için rasterleştirilemedi".into(),
                            })?;
                        tmp_s
                            .active()
                            .and_then(|d| d.doc().layer(tid))
                            .and_then(|l| match &l.content {
                                LayerContent::Raster(rs) => Some(rs.clone()),
                                _ => None,
                            })
                            .ok_or_else(|| EngineError::CommandFailed {
                                detail: "Seçili katman sıvılaştırma için rasterleştirilemedi".into(),
                            })?
                    }
                    _ => {
                        return Err(EngineError::CommandFailed {
                            detail: "Seçili katman piksel katmanı değil".into(),
                        });
                    }
                };
                let lp = LiquifyProxyImage::new(&target_surf, bounds, 640);
                (tid, bounds, real_size, lp, (**doc).clone())
            }
        };

        let cell = auto_cell(bounds);
        let field = LiquifyField::new(bounds, cell);
        let pw = proxy.w.max(1);
        let ph = proxy.h.max(1);
        let mut proxy_rgba = vec![[0u8; 4]; pw * ph];
        proxy.render(&field, [0, 0, pw, ph], &mut proxy_rgba);

        let mut flat = Vec::with_capacity(pw * ph * 4);
        for p in &proxy_rgba {
            flat.extend_from_slice(p);
        }
        let preview_surf = Surface::from_interleaved(
            PixelFormat::RGBA8,
            Rect::new(0, 0, pw as i32, ph as i32),
            &flat,
        );
        let preview_doc = if all_layers {
            let mut d = Document::new(
                "Liquify Preview".to_string(),
                Size::new(pw as u32, ph as u32),
                ColorMode::Rgb,
                SampleType::U8,
            );
            let mut l = Layer::new("Liquify", LayerContent::Raster(preview_surf.clone()));
            l.id = target_id;
            d.layers.push(l);
            d
        } else {
            let mut ps_liq = Session::new();
            let _ = ps_liq.open_document(full_doc_clone, None);
            if pw as u32 != real_size.0 || ph as u32 != real_size.1 {
                let _ = ps_liq.execute(
                    "image.imageSize",
                    json!({ "width": pw as u32, "height": ph as u32, "resample": "bilinear" }),
                );
            }
            let mut d = ps_liq
                .active()
                .map(|ds| (**ds.doc()).clone())
                .unwrap_or_else(|| {
                    let mut d = Document::new(
                        "Liquify Preview".to_string(),
                        Size::new(pw as u32, ph as u32),
                        ColorMode::Rgb,
                        SampleType::U8,
                    );
                    let mut l = Layer::new("Liquify", LayerContent::Raster(preview_surf.clone()));
                    l.id = target_id;
                    d.layers.push(l);
                    d
                });
            if let Some(target_layer) = d.layer_mut(target_id) {
                target_layer.content = LayerContent::Raster(preview_surf);
            } else {
                let mut l = Layer::new("Liquify", LayerContent::Raster(preview_surf));
                l.id = target_id;
                d.layers.push(l);
            }
            d
        };

        guard.live_liquify = Some(ActiveLiquifySession {
            target_layer_id: target_id,
            all_layers,
            bounds,
            cell,
            field,
            proxy,
            proxy_rgba,
            preview_doc,
            real_size,
            last_point: None,
            current_stroke: LiquifyStroke::new(LiquifyTool::ForwardWarp, 120.0),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            pin_edges: true,
        });
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn liquify_stroke_begin_impl(
        &self,
        tool: String,
        size: f32,
        pressure: f32,
        density: f32,
        x: f32,
        y: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(());
        };
        if !liq.all_layers
            && is_layer_effectively_editable(&liq.preview_doc.layers, liq.target_layer_id) != Some(true)
        {
            return Ok(());
        }
        let mut st = LiquifyStroke::new(parse_liquify_tool(&tool), size.clamp(12.0, 600.0) as f64);
        st.pressure = pressure.clamp(5.0, 100.0) as f64;
        st.density = density.clamp(10.0, 100.0) as f64;
        st.rate = pressure.clamp(5.0, 100.0) as f64;
        if liq.undo_stack.len() >= _max_liq_cap {
            liq.undo_stack.remove(0);
        }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let pt = [x as f64, y as f64, 1.0];
        let dirty = liq.field.stroke_begin(&st, pt);
        liq.current_stroke = st;
        liq.last_point = Some(pt);
        if !dirty.is_empty() {
            let pr = liq.proxy.proxy_rect(dirty);
            liq.proxy.render(&liq.field, pr, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(pr);
            guard.mark_region_dirty(Rect::new(pr[0] as i32, pr[1] as i32, pr[2] as i32, pr[3] as i32));
        }
        Ok(())
    }

    pub(super) fn liquify_stroke_move_impl(&self, x: f32, y: f32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(());
        };
        if !liq.all_layers
            && is_layer_effectively_editable(&liq.preview_doc.layers, liq.target_layer_id) != Some(true)
        {
            return Ok(());
        }
        let pt = [x as f64, y as f64, 1.0];
        let prev = liq.last_point.unwrap_or(pt);
        let dirty = liq.field.stroke_segment(&liq.current_stroke, prev, pt);
        liq.apply_pin_edges_if_enabled();
        liq.last_point = Some(pt);
        if !dirty.is_empty() {
            let pr = liq.proxy.proxy_rect(dirty);
            liq.proxy.render(&liq.field, pr, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(pr);
            guard.mark_region_dirty(Rect::new(pr[0] as i32, pr[1] as i32, pr[2] as i32, pr[3] as i32));
        }
        Ok(())
    }

    pub(super) fn liquify_stroke_end_impl(&self) {
        let mut guard = self.core.lock();
        if let Some(liq) = guard.live_liquify.as_mut() {
            liq.last_point = None;
        }
    }

    pub(super) fn liquify_stroke_begin_pro_impl(
        &self,
        tool: String,
        size: f32,
        pressure: f32,
        density: f32,
        rate: f32,
        x: f32,
        y: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(());
        };
        if !liq.all_layers
            && is_layer_effectively_editable(&liq.preview_doc.layers, liq.target_layer_id) != Some(true)
        {
            return Ok(());
        }
        let mut st = LiquifyStroke::new(parse_liquify_tool(&tool), size.clamp(12.0, 600.0) as f64);
        st.pressure = pressure.clamp(5.0, 100.0) as f64;
        st.density = density.clamp(10.0, 100.0) as f64;
        st.rate = rate.clamp(5.0, 100.0) as f64;
        if liq.undo_stack.len() >= _max_liq_cap {
            liq.undo_stack.remove(0);
        }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let pt = [x as f64, y as f64, 1.0];
        let dirty = liq.field.stroke_begin(&st, pt);
        liq.apply_pin_edges_if_enabled();
        liq.current_stroke = st;
        liq.last_point = Some(pt);
        if !dirty.is_empty() {
            let pr = liq.proxy.proxy_rect(dirty);
            liq.proxy.render(&liq.field, pr, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(pr);
            guard.mark_region_dirty(Rect::new(pr[0] as i32, pr[1] as i32, pr[2] as i32, pr[3] as i32));
        }
        Ok(())
    }

    pub(super) fn set_liquify_pin_edges_impl(&self, pin: bool) {
        let mut guard = self.core.lock();
        if let Some(liq) = guard.live_liquify.as_mut() {
            liq.pin_edges = pin;
            if pin {
                liq.apply_pin_edges_if_enabled();
                let full = [0, 0, liq.proxy.w, liq.proxy.h];
                liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
                liq.sync_proxy_rect_to_preview_doc(full);
                guard.mark_full_dirty();
            }
        }
    }

    pub(super) fn liquify_mask_action_impl(&self, action: String) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        let tool = match action.as_str() {
            "freezeAll" => LiquifyTool::FreezeAll,
            "invertFreeze" => LiquifyTool::InvertFreeze,
            _ => LiquifyTool::ThawAll,
        };
        if liq.undo_stack.len() >= _max_liq_cap { liq.undo_stack.remove(0); }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let st = LiquifyStroke::new(tool, 1.0);
        let _ = liq.field.apply_stroke(&st);
        let full = [0, 0, liq.proxy.w, liq.proxy.h];
        liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
        liq.sync_proxy_rect_to_preview_doc(full);
        let state = LiquifyHistoryState { can_undo: !liq.undo_stack.is_empty(), can_redo: false };
        guard.mark_full_dirty();
        Ok(state)
    }

    pub(super) fn liquify_reconstruct_all_impl(&self, amount_pct: f32) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        if liq.undo_stack.len() >= _max_liq_cap { liq.undo_stack.remove(0); }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let mut st = LiquifyStroke::new(LiquifyTool::ReconstructAll, 1.0);
        st.amount = Some(amount_pct.clamp(0.0, 100.0) as f64);
        let _ = liq.field.apply_stroke(&st);
        let full = [0, 0, liq.proxy.w, liq.proxy.h];
        liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
        liq.sync_proxy_rect_to_preview_doc(full);
        let state = LiquifyHistoryState { can_undo: !liq.undo_stack.is_empty(), can_redo: false };
        guard.mark_full_dirty();
        Ok(state)
    }

    pub(super) fn liquify_lasso_mask_impl(&self, points: Vec<StrokeSample>, freeze: bool) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        if points.len() < 3 {
            return Ok(LiquifyHistoryState { can_undo: !liq.undo_stack.is_empty(), can_redo: !liq.redo_stack.is_empty() });
        }
        if liq.undo_stack.len() >= _max_liq_cap { liq.undo_stack.remove(0); }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let mut st = LiquifyStroke::new(LiquifyTool::LassoMask, 1.0);
        st.amount = Some(if freeze { 1.0 } else { 0.0 });
        st.points = points.iter().map(|p| vec![p.x as f64, p.y as f64]).collect();
        let _ = liq.field.apply_stroke(&st);
        let full = [0, 0, liq.proxy.w, liq.proxy.h];
        liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
        liq.sync_proxy_rect_to_preview_doc(full);
        let state = LiquifyHistoryState { can_undo: !liq.undo_stack.is_empty(), can_redo: false };
        guard.mark_full_dirty();
        Ok(state)
    }

    pub(super) fn reset_liquify_session_impl(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(());
        };
        if !liq.field.is_identity() {
            if liq.undo_stack.len() >= _max_liq_cap {
                liq.undo_stack.remove(0);
            }
            liq.undo_stack.push(liq.field.clone());
            liq.redo_stack.clear();
        }
        liq.field = LiquifyField::new(liq.bounds, liq.cell);
        liq.last_point = None;
        let full = [0, 0, liq.proxy.w, liq.proxy.h];
        liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
        liq.sync_proxy_rect_to_preview_doc(full);
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits the Liquify displacement field ONCE at full resolution using PhotoCraft's
    /// Catmull-Rom bicubic `apply_liquify` (premultiplied alpha, parallel tile-by-tile, undoable).
    pub(super) fn commit_liquify_session_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(liq) = guard.live_liquify.take() else {
            return self.info_from_locked(&guard);
        };
        guard.dismiss_compare();
        if !liq.field.is_identity() {
            if !liq.all_layers {
                let editable = guard
                    .session
                    .active()
                    .and_then(|ds| is_layer_effectively_editable(&ds.doc().layers, liq.target_layer_id))
                    == Some(true);
                if !editable {
                    guard.live_liquify = Some(liq);
                    return Err(EngineError::CommandFailed {
                        detail: "Seçili katman gizli veya kilitli — Sıvılaştırma uygulanamaz".into(),
                    });
                }
            }
            let field = liq.field;
            let prev_active = guard.session.active().and_then(|ds| ds.active_layer());
            let before_past = history_past_len(&guard.session);
            let targets = if liq.all_layers {
                let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                collect_visible_content_layers(ds.doc())
            } else {
                vec![liq.target_layer_id]
            };
            for lid in targets {
                let needs_rasterize = guard
                    .session
                    .active()
                    .and_then(|ds| {
                        ds.doc().layer(lid).map(|l| {
                            matches!(
                                l.content,
                                LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_)
                            )
                        })
                    })
                    .unwrap_or(false);
                if needs_rasterize {
                    guard.session.set_active_layer(Some(lid));
                    auto_unlock_background_if_active(&mut guard.session);
                    if let Err(e) = guard.session.execute("layer.rasterize.layer", json!({})) {
                        guard.session.set_active_layer(prev_active);
                        rollback_history_to(&mut guard.session, before_past);
                        return Err(EngineError::CommandFailed { detail: e.to_string() });
                    }
                }
                if let Err(e) = guard.session.edit("Sıvılaştırma", |doc, _| {
                    if let Some(layer) = doc.layer_mut(lid) {
                        if let LayerContent::Raster(surf) = &mut layer.content {
                            *surf = apply_liquify(surf, &field);
                        }
                        if let Some(ref mut mask) = layer.mask {
                            if mask.linked {
                                mask.surface = apply_liquify(&mask.surface, &field);
                            }
                        }
                    }
                    Ok(())
                }) {
                    guard.session.set_active_layer(prev_active);
                    rollback_history_to(&mut guard.session, before_past);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
            }
            guard.session.set_active_layer(prev_active);
            collapse_history_since(&mut guard.session, before_past, Some("Sıvılaştırma"));
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn liquify_undo_impl(&self) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        if let Some(prev) = liq.undo_stack.pop() {
            liq.redo_stack.push(liq.field.clone());
            liq.field = prev;
            liq.last_point = None;
            let full = [0, 0, liq.proxy.w, liq.proxy.h];
            liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(full);
            guard.mark_full_dirty();
        }
        let state = guard.live_liquify.as_ref().map(|l| LiquifyHistoryState {
            can_undo: !l.undo_stack.is_empty(),
            can_redo: !l.redo_stack.is_empty(),
        }).unwrap_or(LiquifyHistoryState { can_undo: false, can_redo: false });
        Ok(state)
    }

    pub(super) fn liquify_redo_impl(&self) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        if let Some(next) = liq.redo_stack.pop() {
            liq.undo_stack.push(liq.field.clone());
            liq.field = next;
            liq.last_point = None;
            let full = [0, 0, liq.proxy.w, liq.proxy.h];
            liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
            liq.sync_proxy_rect_to_preview_doc(full);
            guard.mark_full_dirty();
        }
        let state = guard.live_liquify.as_ref().map(|l| LiquifyHistoryState {
            can_undo: !l.undo_stack.is_empty(),
            can_redo: !l.redo_stack.is_empty(),
        }).unwrap_or(LiquifyHistoryState { can_undo: false, can_redo: false });
        Ok(state)
    }

    pub(super) fn get_liquify_history_state_impl(&self) -> LiquifyHistoryState {
        let guard = self.core.lock();
        guard.live_liquify.as_ref().map(|l| LiquifyHistoryState {
            can_undo: !l.undo_stack.is_empty(),
            can_redo: !l.redo_stack.is_empty(),
        }).unwrap_or(LiquifyHistoryState { can_undo: false, can_redo: false })
    }

    pub(super) fn cancel_liquify_session_impl(&self) {
        let mut guard = self.core.lock();
        if guard.live_liquify.take().is_some() {
            guard.mark_full_dirty();
        }
    }

    /// 60 FPS Live Proxy Preview for 8-Channel HSL Color Mixer (O(1) RAM, exact 1:1 parity with Uygula).
    pub(super) fn update_proxy_hsl_mixer_impl(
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
    pub(super) fn apply_hsl_mixer_impl(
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

    /// Native Paint Bucket (`paint.bucket`) flood-fill at `(x, y)` with tolerance & contiguous option.
    pub(super) fn apply_paint_bucket_impl(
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
    pub(super) fn set_symmetry_pro_impl(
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
                center_x: f64::from(center_x),
                center_y: f64::from(center_y),
                rotation_deg: f64::from(rotation_deg),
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
    pub(super) fn set_symmetry_from_path_impl(&self, path_name: String) -> Result<u32, EngineError> {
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

    pub(super) fn set_mask_paint_mode_impl(&self, enabled: bool) {
        let mut guard = self.core.lock();
        guard.mask_paint_mode = enabled;
    }

    pub(super) fn set_brush_impl(
        &self,
        size: f32,
        hardness: f32,
        opacity: f32,
        flow: f32,
        color_hex: String,
    ) -> Result<(), EngineError> {
        let clamped_size = size.clamp(1.0, 1000.0);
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
            let _ = guard.session.execute("tools.setColors", json!({ "foreground": color_hex.trim() }));
        }
        guard.session.tools.brush.size = clamped_size;
        guard.session.tools.brush.hardness = hardness.clamp(0.0, 1.0);
        guard.session.tools.brush.opacity = opacity.clamp(0.01, 1.0);
        guard.session.tools.brush.flow = flow.clamp(0.01, 1.0);
        guard.session.tools.brush.spacing = use_spacing;
        guard.session.tools.brush.spacing_enabled = true;
        Ok(())
    }

    pub(super) fn begin_live_stroke_impl(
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

    pub(super) fn push_live_stroke_impl(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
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

    pub(super) fn finish_live_stroke_impl(&self) -> Result<DocumentInfo, EngineError> {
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

    pub(super) fn cancel_live_stroke_impl(&self) {
        let mut guard = self.core.lock();
        if let Some(active) = guard.live_stroke.take() {
            let bounds = active.live.bounds();
            guard.mark_region_dirty(bounds);
        }
    }

    /// Real-time 60 FPS incremental retouching (`smudge`, `dodge`, `burn`) using PhotoCraft's native `LiveDab` + dirty-rect compositing.
    pub(super) fn begin_live_dab_impl(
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

        let clamped_size = size.clamp(1.0, 400.0);
        let clamped_hard = (hardness.clamp(0.0, 1.0) * 100.0).round();
        let clamped_str = strength.clamp(5.0, 100.0);
        let adaptive_spacing = if clamped_size > 160.0 {
            38.0
        } else if clamped_size > 100.0 {
            28.0
        } else {
            18.0
        };
        let pt_json = json!([sample.x as f64, sample.y as f64, sample.pressure.clamp(0.05, 1.0) as f64]);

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
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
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

    pub(super) fn push_live_dab_impl(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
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
            active
                .points_json
                .push(json!([s.x as f64, s.y as f64, s.pressure.clamp(0.05, 1.0) as f64]));
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub(super) fn finish_live_dab_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_dab.take() else {
            return self.info_from_locked(&guard);
        };
        let bounds = active.live.bounds();
        let mut params = active.base_params;
        params["points"] = Value::Array(active.points_json);

        let _ = guard.session.offer_live_dab(active.live);
        let res = guard.session.execute(&active.cmd, params);

        if active.was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": active.target_id.0, "locks": { "pixels": true } }),
            );
        }
        if active.prev_active.is_some() {
            guard.session.set_active_layer(active.prev_active);
        }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_region_dirty(bounds);
        self.info_from_locked(&guard)
    }

    pub(super) fn cancel_live_dab_impl(&self) {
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
    pub(super) fn select_quick_stroke_impl(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        self.select_quick_stroke_pro(samples, size, subtract, true)
    }

    /// Quick Selection Brush with configurable `enhanceEdge` (true = soft/refined edge, false = crisp hard edge for graphics/icons).
    pub(super) fn select_quick_stroke_pro_impl(
        &self,
        samples: Vec<StrokeSample>,
        size: f32,
        subtract: bool,
        enhance_edge: bool,
    ) -> Result<Option<SelectionBounds>, EngineError> {
        if samples.is_empty() {
            return Ok(self.get_selection_bounds());
        }
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        let pts: Vec<Value> = samples
            .iter()
            .map(|s| json!([s.x as f64, s.y as f64]))
            .collect();
        let mode = if subtract { "subtract" } else { "add" };
        guard
            .session
            .execute(
                "select.quick",
                json!({
                    "points": pts,
                    "size": size.clamp(1.0, 400.0) as f64,
                    "mode": mode,
                    "sampleAllLayers": true,
                    "enhanceEdge": enhance_edge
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

    /// Instant manual selection brush: paint directly onto `doc.selection` to add (`subtract = false`)
    /// or erase (`subtract = true`) any area by hand with smooth edges.
    pub(super) fn paint_selection_stroke_impl(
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
        let radius = (size.clamp(1.0, 400.0) * 0.5).max(0.5);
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
                                let edge = if radius <= 1.5 { 1.0 } else { ((radius - dist) * 0.5).clamp(0.0, 1.0) };
                                let idx = row + (px - roi.x0) as usize;
                                if subtract {
                                    buf[idx] = (buf[idx] * (1.0 - edge)).clamp(0.0, 1.0);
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

    /// Content-Aware Object Removal (`edit.deleteAndFillSelection`): seamlessly removes the
    /// selected object and fills the region from surrounding photo context.
    pub(super) fn content_aware_remove_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        let (target_id, was_locked, has_sel) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let has_sel = ds.doc().selection.as_ref().is_some_and(|s| !s.content_bounds().is_empty());
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).ok_or_else(|| {
                EngineError::CommandFailed { detail: "Nesne silinecek fotoğraf katmanı bulunamadı".into() }
            })?;
            (id, locked, has_sel)
        };
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce silmek istediğin nesneyi seç".into(),
            });
        }
        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute("edit.deleteAndFillSelection", json!({}));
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
        let _ = guard.session.execute("select.deselect", json!({}));
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    /// Real-time 60 FPS Clone Stamp (`paint.cloneStamp`) using PhotoCraft's native `LiveRetouch`.
    pub(super) fn begin_live_clone_impl(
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

        let clamped_size = size.clamp(1.0, 400.0);
        let clamped_hard = (hardness.clamp(0.0, 1.0) * 100.0).round();
        let clamped_op = (opacity.clamp(0.05, 1.0) * 100.0).round();
        let pt_json = json!([sample.x as f64, sample.y as f64, sample.pressure.clamp(0.05, 1.0) as f64]);

        let mut base_params = json!({
            "source": [source_x as f64, source_y as f64],
            "size": clamped_size,
            "hardness": clamped_hard,
            "opacity": clamped_op,
            "aligned": true,
            "sampleLayer": "current",
            "points": [pt_json.clone()]
        });

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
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

    pub(super) fn push_live_clone_impl(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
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
            active
                .points_json
                .push(json!([s.x as f64, s.y as f64, s.pressure.clamp(0.05, 1.0) as f64]));
        }
        guard.mark_region_dirty(dmg);
        Ok(())
    }

    pub(super) fn finish_live_clone_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_clone.take() else {
            return self.info_from_locked(&guard);
        };
        let bounds = active.live.bounds();
        let mut params = active.base_params;
        params["points"] = Value::Array(active.points_json);

        let _ = guard.session.offer_live_retouch(active.live);
        let res = guard.session.execute("paint.cloneStamp", params);

        if active.was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": active.target_id.0, "locks": { "pixels": true } }),
            );
        }
        if active.prev_active.is_some() {
            guard.session.set_active_layer(active.prev_active);
        }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_region_dirty(bounds);
        self.info_from_locked(&guard)
    }

    pub(super) fn cancel_live_clone_impl(&self) {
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

    pub(super) fn set_brush_dynamics_impl(
        &self,
        spacing: f32,
        scatter: f32,
        size_jitter: f32,
        angle_jitter: f32,
        opacity_jitter: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let sp = spacing.clamp(0.05, 2.0);
        guard.custom_brush_spacing = (sp - 0.15).abs() > 0.01
            || scatter > 0.001
            || size_jitter > 0.001
            || angle_jitter > 0.001
            || opacity_jitter > 0.001;
        let b = &mut guard.session.tools.brush;
        b.spacing = sp;
        b.spacing_enabled = true;

        let sc = scatter.clamp(0.0, 5.0);
        b.scattering.enabled = sc > 0.001;
        b.scattering.scatter.jitter = sc;
        b.scattering.both_axes = true;
        b.scattering.count = if sc > 0.001 { 2 } else { 1 };

        let sj = size_jitter.clamp(0.0, 1.0);
        let aj = angle_jitter.clamp(0.0, 1.0);
        b.shape_dynamics.enabled = sj > 0.001 || aj > 0.001;
        b.shape_dynamics.size.jitter = sj;
        b.shape_dynamics.angle.jitter = aj;

        let oj = opacity_jitter.clamp(0.0, 1.0);
        b.transfer.enabled = oj > 0.001;
        b.transfer.opacity.jitter = oj;
        guard.session.tools.brush_changed();
        Ok(())
    }

    /// Configures advanced PhotoCraft brush engine dynamics: Smoothing (Pulled String), Roundness (Calligraphy),
    /// Wet Edges (Watercolor), Brush Noise, Color Dynamics (Hue/Sat/Bright jitter), and Dual Brush.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn set_brush_pro_engine_dynamics_impl(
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

        let sm = smoothing.clamp(0.0, 1.0);
        b.smoothing.amount = sm;
        b.smoothing.enabled = sm > 0.001;
        b.smoothing.pulled_string = pulled_string && sm > 0.001;

        b.roundness = roundness.clamp(0.05, 1.0);
        b.wet_edges = wet_edges;
        b.noise = noise;

        let hj = hue_jitter.clamp(0.0, 1.0);
        let sj = saturation_jitter.clamp(0.0, 1.0);
        let bj = brightness_jitter.clamp(0.0, 1.0);
        b.color_dynamics.enabled = hj > 0.001 || sj > 0.001 || bj > 0.001;
        b.color_dynamics.per_tip = true;
        b.color_dynamics.hue_jitter = hj;
        b.color_dynamics.saturation_jitter = sj;
        b.color_dynamics.brightness_jitter = bj;

        b.dual_brush.enabled = dual_brush_enabled;
        if dual_brush_enabled {
            b.dual_brush.size = dual_brush_size.clamp(2.0, 200.0);
            b.dual_brush.scatter = dual_brush_scatter.clamp(0.0, 5.0);
            b.dual_brush.both_axes = true;
            b.dual_brush.hardness = 0.65;
            b.dual_brush.spacing = 0.35;
            b.dual_brush.count = if b.dual_brush.scatter > 0.05 { 3 } else { 2 };
        }
        guard.session.tools.brush_changed();
        Ok(())
    }

    pub(super) fn import_abr_bytes_impl(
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

    pub(super) fn get_brush_presets_impl(&self) -> Result<Vec<AbrBrushSummary>, EngineError> {
        let guard = self.core.lock();
        Ok(Self::summarize_presets(&guard.session.tools.presets))
    }

    pub(super) fn select_brush_preset_impl(&self, name: String) -> Result<AbrBrushSummary, EngineError> {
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

    pub(super) fn reset_brush_to_round_impl(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let prev_size = guard.session.tools.brush.size.clamp(1.0, 1000.0);
        let prev_hard = guard.session.tools.brush.hardness.clamp(0.0, 1.0);
        let prev_op = guard.session.tools.brush.opacity.clamp(0.01, 1.0);
        let prev_flow = guard.session.tools.brush.flow.clamp(0.01, 1.0);
        guard
            .session
            .execute("tools.setBrush", json!({ "reset": true }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let _ = guard.session.execute(
            "tools.setBrush",
            json!({
                "size": prev_size as f64,
                "hardness": prev_hard as f64,
                "opacity": prev_op as f64,
                "flow": prev_flow as f64
            }),
        );
        guard.custom_brush_spacing = false;
        Ok(())
    }

    pub(super) fn begin_live_mixer_impl(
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
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }

        let clamped_size = size.clamp(1.0, 500.0);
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
                "hardness": hardness.clamp(0.0, 1.0),
                "spacing": mixer_spacing,
                "spacingEnabled": true
            },
            "wet": wet.clamp(0.0, 100.0),
            "load": load.clamp(0.0, 100.0),
            "mix": mix.clamp(0.0, 100.0),
            "flow": flow.clamp(1.0, 100.0),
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

    pub(super) fn push_live_mixer_impl(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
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

    pub(super) fn finish_live_mixer_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        let Some(active) = guard.live_mixer.take() else {
            return self.info_from_locked(&guard);
        };
        let params = active
            .live
            .prepare_commit(&mut guard.session)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let res = guard.session.execute("paint.mixerBrush", params);
        if active.was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": active.target_id.0, "locks": { "pixels": true } }),
            );
        }
        if active.prev_active.is_some() {
            guard.session.set_active_layer(active.prev_active);
        }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn begin_live_color_replacement_impl(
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
        let clamped_size = size.clamp(1.0, 400.0);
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
                "hardness": hardness.clamp(0.0, 1.0),
                "spacing": crepl_spacing,
                "spacingEnabled": true
            },
            "color": color_hex,
            "mode": safe_mode,
            "sampling": "continuous",
            "limits": "discontiguous",
            "tolerance": tolerance.clamp(1.0, 100.0),
            "antiAlias": true
        });

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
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

    pub(super) fn apply_patch_tool_impl(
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
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute(
            "paint.patch",
            json!({
                "offset": [dx, dy],
                "mode": safe_mode
            }),
        );
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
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

    pub(super) fn apply_red_eye_impl(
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
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute(
            "paint.redEye",
            json!({
                "x": x.round() as i32,
                "y": y.round() as i32,
                "pupilSize": pupil_size.clamp(1.0, 100.0),
                "darken": darken.clamp(0.0, 100.0)
            }),
        );
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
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

    pub(super) fn update_proxy_content_aware_fill_impl(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        output: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let primary_target = guard
            .session
            .active()
            .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, primary_target.or(active_id), false, true);
        let _ = output;
        if primary_target.is_some() {
            let params = json!({
                "sampling": if sampling == "rectangular" { "rectangular" } else { "auto" },
                "colorAdaptation": match color_adaptation.as_str() {
                    "none" | "default" | "high" | "veryHigh" => color_adaptation.as_str(),
                    _ => "default",
                },
                "rotationAdaptation": match rotation_adaptation.as_str() {
                    "none" | "low" | "medium" | "high" | "full" => rotation_adaptation.as_str(),
                    _ => "none",
                },
                "scale": scale,
                "mirror": mirror,
                "sampleAllLayers": sample_all_layers,
                "output": "current",
            });
            auto_unlock_background_if_active(&mut ps);
            let _ = ps.execute("edit.contentAwareFill", params);
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_content_aware_fill_impl(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        output: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked, has_sel) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let has_sel = ds.doc().selection.is_some();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "İçerik duyarlı dolgu uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked, has_sel)
        };
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce doldurulacak alanı Seçim aracıyla seçin".into(),
            });
        }

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let params = json!({
            "sampling": if sampling == "rectangular" { "rectangular" } else { "auto" },
            "colorAdaptation": match color_adaptation.as_str() {
                "none" | "default" | "high" | "veryHigh" => color_adaptation.as_str(),
                _ => "default",
            },
            "rotationAdaptation": match rotation_adaptation.as_str() {
                "none" | "low" | "medium" | "high" | "full" => rotation_adaptation.as_str(),
                _ => "none",
            },
            "scale": scale,
            "mirror": mirror,
            "sampleAllLayers": sample_all_layers,
            "output": match output.as_str() {
                "current" | "new" | "duplicate" => output.as_str(),
                _ => "current",
            },
        });
        let res = guard.session.execute("edit.contentAwareFill", params);
        if was_locked && output == "current" {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
        if output == "current" && prev_active.is_some() {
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

    pub(super) fn apply_content_aware_move_impl(
        &self,
        dx: f32,
        dy: f32,
        mode: String,
        structure: u8,
        color: u8,
        scale_x: f32,
        scale_y: f32,
        rotate_deg: f32,
        sample_all_layers: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;
        guard.proxy_preview = None;

        let (prev_active, target_id, was_locked, has_sel) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let has_sel = ds.doc().selection.is_some();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "İçerik duyarlı taşıma uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked, has_sel)
        };
        if !has_sel {
            return Err(EngineError::CommandFailed {
                detail: "Önce taşınacak nesneyi Seçim aracıyla seçin".into(),
            });
        }

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute(
            "paint.contentAwareMove",
            json!({
                "offset": [dx.round() as i32, dy.round() as i32],
                "mode": if mode == "extend" { "extend" } else { "move" },
                "structure": structure.clamp(1, 7),
                "color": color.clamp(0, 10),
                "scaleX": scale_x.clamp(25.0, 300.0) as f64,
                "scaleY": scale_y.clamp(25.0, 300.0) as f64,
                "rotate": rotate_deg.clamp(-180.0, 180.0) as f64,
                "sampleAllLayers": sample_all_layers
            }),
        );
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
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
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn update_proxy_content_aware_scale_impl(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        let primary_target = if all_layers {
            None
        } else {
            guard
                .session
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id))
        };
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, primary_target.or(active_id), all_layers, !all_layers);
        let params = json!({
            "scaleX": scale_x.clamp(40.0, 200.0) as f64,
            "scaleY": scale_y.clamp(40.0, 200.0) as f64,
            "amount": amount.clamp(0.0, 100.0) as f64,
            "protectSkinTones": protect_skin_tones
        });
        if all_layers {
            let targets = ps.active().map(|ds| collect_visible_content_layers(ds.doc())).unwrap_or_default();
            for lid in targets {
                let _ = execute_single_layer_filter_with_fallback(&mut ps, lid, "edit.contentAwareScale", params.clone());
            }
        } else if primary_target.is_some() {
            auto_unlock_background_if_active(&mut ps);
            let _ = ps.execute("edit.contentAwareScale", params);
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_content_aware_scale_impl(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_mixer = None;
        guard.proxy_preview = None;

        let params = json!({
            "scaleX": scale_x.clamp(40.0, 200.0) as f64,
            "scaleY": scale_y.clamp(40.0, 200.0) as f64,
            "amount": amount.clamp(0.0, 100.0) as f64,
            "protectSkinTones": protect_skin_tones
        });

        if guard.effect_target_all_layers {
            let (prev_active, targets) = {
                let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                (ds.active_layer(), collect_visible_content_layers(ds.doc()))
            };
            if targets.is_empty() {
                return Err(EngineError::CommandFailed {
                    detail: "İçerik duyarlı ölçekleme uygulanacak görünür katman bulunamadı".into(),
                });
            }
            let before_past = history_past_len(&guard.session);
            for lid in targets {
                if let Err(e) = execute_single_layer_filter_with_fallback(
                    &mut guard.session,
                    lid,
                    "edit.contentAwareScale",
                    params.clone(),
                ) {
                    rollback_history_to(&mut guard.session, before_past);
                    guard.session.set_active_layer(prev_active);
                    return Err(e);
                }
            }
            guard.session.set_active_layer(prev_active);
            collapse_history_since(&mut guard.session, before_past, Some("İçerik Duyarlı Ölçekleme"));
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        }

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "İçerik duyarlı ölçekleme uygulanacak fotoğraf katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        let before_past_unlock = history_past_len(&guard.session);
        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }
        let res = guard.session.execute("edit.contentAwareScale", params);
        if was_locked {
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            );
        }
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

    /// v2.0.1: Live coalesced proxy preview for İçerik Duyarlı Taşıma (Content-Aware Move/Extend) before Uygula.
    pub(super) fn update_proxy_content_aware_move_impl(
        &self,
        dx: f32,
        dy: f32,
        mode: String,
        structure: u8,
        color: u8,
        scale_x: f32,
        scale_y: f32,
        rotate_deg: f32,
        sample_all_layers: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let (active_id, is_default_bg, is_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let aid = ds.active_layer();
            let is_bg = aid.is_some() && doc.background().map(|l| l.id) == aid;
            let locked = aid
                .and_then(|id| doc.layer(id))
                .map(|l| l.locks.pixels || l.locks.all)
                .unwrap_or(false);
            (aid, is_bg, locked)
        };
        if !is_default_bg && is_locked {
            return Err(EngineError::CommandFailed {
                detail: "Katman kilitli — boyamak için kilidi açın veya üstüne yeni çizim katmanı ekleyin".into(),
            });
        }
        let primary_target = guard
            .session
            .active()
            .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let p_scale = proxy.scale;
        let mut ps = prepare_proxy_session_for_target(proxy, primary_target.or(active_id), false, true);
        let valid_mode = if mode == "extend" { "extend" } else { "move" };
        let eff_dx = (dx * p_scale) as f64;
        let eff_dy = (dy * p_scale) as f64;
        let sx = scale_x.clamp(25.0, 250.0) as f64;
        let sy = scale_y.clamp(25.0, 250.0) as f64;
        let rot = rotate_deg.clamp(-180.0, 180.0) as f64;
        if primary_target.is_some() && (eff_dx.abs() >= 0.5 || eff_dy.abs() >= 0.5 || (sx - 100.0).abs() >= 0.5 || (sy - 100.0).abs() >= 0.5 || rot.abs() >= 0.5) {
            let params = json!({
                "offset": [eff_dx, eff_dy],
                "mode": valid_mode,
                "structure": structure.clamp(1, 7),
                "color": color.clamp(0, 10),
                "scaleX": sx,
                "scaleY": sy,
                "rotate": rot,
                "sampleAllLayers": sample_all_layers
            });
            let target_tid = ps.active().and_then(|ds| ds.active_layer());
            if let Some(id) = target_tid {
                ensure_paint_target_unlocked_locked(&mut ps, id, 0)?;
            }
            ps.execute("paint.contentAwareMove", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn begin_live_pencil_impl(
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

    pub(super) fn begin_live_background_eraser_impl(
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
        let pt_json = json!([sample.x as f64, sample.y as f64, sample.pressure.clamp(0.05, 1.0) as f64]);
        let lim = match limits.as_str() {
            "discontiguous" | "contiguous" | "findEdges" => limits.as_str(),
            _ => "contiguous",
        };
        let base_params = json!({
            "size": size.clamp(4.0, 400.0) as f64,
            "hardness": hardness.clamp(0.0, 1.0) as f64,
            "sampling": "continuous",
            "limits": lim,
            "tolerance": tolerance.clamp(1.0, 100.0) as f64,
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

    pub(super) fn set_symmetry_mode_impl(&self, mode: String, rotation_deg: f32) -> Result<String, EngineError> {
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
                    "rotation": rotation_deg.clamp(-180.0, 180.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(valid.into())
    }

    pub(super) fn apply_pencil_stroke_impl(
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
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.pencil",
            json!({
                "points": pts,
                "size": size.clamp(1.0, 400.0) as f64,
                "opacity": opacity.clamp(0.01, 1.0) as f64,
                "color": if color_hex.trim().is_empty() { "#000000" } else { color_hex.trim() }
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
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

    pub(super) fn apply_magic_eraser_impl(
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
                "x": x.round() as i32,
                "y": y.round() as i32,
                "tolerance": tolerance.clamp(0.0, 255.0).round() as u32,
                "antiAlias": true,
                "contiguous": contiguous,
                "sampleAllLayers": sample_all_layers,
                "opacity": (opacity * 100.0).clamp(1.0, 100.0) as f64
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

    pub(super) fn apply_background_eraser_impl(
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
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let lim = match limits.as_str() {
            "discontiguous" | "contiguous" | "findEdges" => limits.as_str(),
            _ => "contiguous",
        };
        let res = guard.session.execute(
            "paint.backgroundEraser",
            json!({
                "points": pts,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": hardness.clamp(0.0, 1.0) as f64,
                "sampling": "continuous",
                "limits": lim,
                "tolerance": tolerance.clamp(1.0, 100.0) as f64,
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

    pub(super) fn apply_adjustment_brush_impl(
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
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        guard
            .session
            .execute(
                "paint.adjustmentBrush",
                json!({
                    "kind": valid_kind,
                    "subtract": subtract,
                    "points": pts,
                    "size": size.clamp(4.0, 400.0) as f64,
                    "hardness": hardness.clamp(0.0, 1.0) as f64,
                    "opacity": opacity.clamp(0.05, 1.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn apply_history_brush_impl(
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
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.historyBrush",
            json!({
                "points": pts,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": hardness.clamp(0.0, 1.0) as f64,
                "opacity": opacity.clamp(0.05, 1.0) as f64
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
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

    /// v2.9.39 — Boya Silgisi (Resmi Koru): runs `paint.historyBrush` with `eraseToHistory: true`
    /// so painted brush/pencil strokes are erased back to original pixels without punching transparent holes.
    pub(super) fn apply_paint_eraser_stroke_impl(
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
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        guard.session.set_active_layer(Some(target_id));
        guard
            .session
            .execute(
                "paint.historyBrush",
                json!({
                    "points": pts,
                    "size": size.clamp(4.0, 400.0) as f64,
                    "hardness": hardness.clamp(0.0, 1.0) as f64,
                    "opacity": (opacity.clamp(0.05, 1.0) * 100.0) as f64,
                    "eraseToHistory": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// v2.9.54 — Real-time live Boya Silgisi: erases painted strokes immediately during drag
    /// and collapses the entire drag into a single Undo step on lift.
    pub(super) fn begin_live_paint_eraser_impl(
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

        let clamped_size = size.clamp(4.0, 400.0);
        let clamped_hard = hardness.clamp(0.0, 1.0);
        let clamped_op = opacity.clamp(0.05, 1.0);
        let p = sample.pressure.clamp(0.1, 1.0);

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

    pub(super) fn push_live_paint_eraser_impl(&self, samples: Vec<StrokeSample>) -> Result<(), EngineError> {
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
            let p = s.pressure.clamp(0.1, 1.0);
            pts.push(json!([s.x as f64, s.y as f64, p as f64]));
            if s.x < min_x { min_x = s.x; }
            if s.x > max_x { max_x = s.x; }
            if s.y < min_y { min_y = s.y; }
            if s.y > max_y { max_y = s.y; }
        }
        let last = &samples[samples.len() - 1];
        let last_x = last.x;
        let last_y = last.y;
        let last_p = last.pressure.clamp(0.1, 1.0);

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

    pub(super) fn finish_live_paint_eraser_impl(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        if let Some(st) = guard.live_paint_eraser.take() {
            collapse_history_since(&mut guard.session, st.before_past_len, Some("Boya Silgisi"));
            guard.mark_full_dirty();
        }
        self.info_from_locked(&guard)
    }

    pub(super) fn cancel_live_paint_eraser_impl(&self) {
        let mut guard = self.core.lock();
        if let Some(st) = guard.live_paint_eraser.take() {
            rollback_history_to(&mut guard.session, st.before_past_len);
            guard.mark_full_dirty();
        }
    }

    pub(super) fn apply_art_history_brush_impl(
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
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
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
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": hardness.clamp(0.0, 1.0) as f64,
                "opacity": opacity.clamp(0.05, 1.0) as f64,
                "style": valid_style,
                "area": area.clamp(1.0, 200.0) as f64,
                "tolerance": tolerance.clamp(0.0, 100.0) as f64
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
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

    pub(super) fn configure_clone_source_impl(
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
        let _ = guard.session.execute("cloneSource.select", json!({ "index": idx }));
        let _ = guard.session.execute(
            "cloneSource.set",
            json!({
                "index": idx,
                "scale": [scale_x.clamp(10.0, 400.0) as f64, scale_y.clamp(10.0, 400.0) as f64],
                "rotation": rotation_deg.clamp(-180.0, 180.0) as f64,
                "flipH": flip_h,
                "flipV": flip_v,
                "select": true
            }),
        );
        let _ = guard.session.execute(
            "cloneSource.overlay",
            json!({
                "show": show_overlay,
                "opacity": overlay_opacity.clamp(5.0, 100.0) as f64
            }),
        );
        Ok(())
    }

    pub(super) fn reset_clone_source_transform_impl(&self, slot: u32) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let _ = guard.session.execute("cloneSource.resetTransform", json!({ "index": slot.min(4) }));
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_healing_brush_pro_impl(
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
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64])).collect();
        let res = guard.session.execute(
            "paint.healingBrush",
            json!({
                "points": pts,
                "source": [src_x as f64, src_y as f64],
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64,
                "aligned": aligned,
                "sampleLayer": sample_str,
                "mode": mode_str
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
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

    pub(super) fn apply_spot_healing_pro_impl(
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
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64])).collect();
        let res = guard.session.execute(
            "paint.spotHealing",
            json!({
                "points": pts,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64,
                "type": stype,
                "sampleAllLayers": sample_all_layers
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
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

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_patch_tool_pro_impl(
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
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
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

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_retouch_pro_impl(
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
        let pts: Vec<Value> = points.iter().map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64])).collect();
        let range_str = match range.as_str() {
            "shadows" | "highlights" => range.as_str(),
            _ => "midtones",
        };
        let s_pct = strength.clamp(1.0, 100.0) as f64;
        let (cmd, params) = match tool.as_str() {
            "dodge" => ("paint.dodge", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "range": range_str, "exposure": s_pct, "protectTones": protect_tones })),
            "burn" => ("paint.burn", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "range": range_str, "exposure": s_pct, "protectTones": protect_tones })),
            "smudge" => ("paint.smudge", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "strength": s_pct, "fingerPainting": finger_painting, "sampleAllLayers": sample_all_layers })),
            "sharpen_brush" => ("paint.sharpen", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "strength": s_pct, "protectDetail": protect_detail, "sampleAllLayers": sample_all_layers })),
            _ => ("paint.blur", json!({ "points": pts, "size": size.clamp(4.0, 400.0) as f64, "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64, "strength": s_pct, "sampleAllLayers": sample_all_layers })),
        };
        let res = guard.session.execute(cmd, params);
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn update_proxy_content_aware_fill_pro_impl(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        sampling_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let primary_target = guard
            .session
            .active()
            .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id));
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let sc = proxy.scale;
        let mut ps = prepare_proxy_session_for_target(proxy, primary_target.or(active_id), false, true);
        if primary_target.is_some() {
            let has_add = sampling_strokes.iter().any(|st| st.add && !st.points.is_empty());
            let eff_sampling = if sampling == "custom" && has_add {
                "custom"
            } else if sampling == "rectangular" {
                "rectangular"
            } else {
                "auto"
            };
            let mut params = json!({
                "sampling": eff_sampling,
                "colorAdaptation": match color_adaptation.as_str() { "none" | "default" | "high" | "veryHigh" => color_adaptation.as_str(), _ => "default" },
                "rotationAdaptation": match rotation_adaptation.as_str() { "none" | "low" | "medium" | "high" | "full" => rotation_adaptation.as_str(), _ => "none" },
                "scale": scale,
                "mirror": mirror,
                "sampleAllLayers": sample_all_layers,
                "output": "current",
            });
            if !sampling_strokes.is_empty() {
                let strokes_json: Vec<Value> = sampling_strokes.iter().filter(|st| !st.points.is_empty()).map(|st| {
                    let pts: Vec<Value> = st.points.iter().map(|p| json!([(p.x * sc) as f64, (p.y * sc) as f64])).collect();
                    json!({ "add": st.add, "size": (st.size * sc).clamp(4.0, 300.0) as f64, "points": pts })
                }).collect();
                if !strokes_json.is_empty() {
                    params["samplingStrokes"] = Value::Array(strokes_json);
                }
            }
            auto_unlock_background_if_active(&mut ps);
            let _ = ps.execute("edit.contentAwareFill", params);
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_content_aware_fill_pro_impl(
        &self,
        sampling: String,
        color_adaptation: String,
        rotation_adaptation: String,
        scale: bool,
        mirror: bool,
        sample_all_layers: bool,
        output: String,
        sampling_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Dolgu katmanı bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let has_add = sampling_strokes.iter().any(|st| st.add && !st.points.is_empty());
        let eff_sampling = if sampling == "custom" && has_add {
            "custom"
        } else if sampling == "rectangular" {
            "rectangular"
        } else {
            "auto"
        };
        let out_str = match output.as_str() { "new" | "duplicate" => output.as_str(), _ => "current" };
        let mut params = json!({
            "sampling": eff_sampling,
            "colorAdaptation": match color_adaptation.as_str() { "none" | "default" | "high" | "veryHigh" => color_adaptation.as_str(), _ => "default" },
            "rotationAdaptation": match rotation_adaptation.as_str() { "none" | "low" | "medium" | "high" | "full" => rotation_adaptation.as_str(), _ => "none" },
            "scale": scale,
            "mirror": mirror,
            "sampleAllLayers": sample_all_layers,
            "output": out_str,
        });
        if !sampling_strokes.is_empty() {
            let strokes_json: Vec<Value> = sampling_strokes.iter().filter(|st| !st.points.is_empty()).map(|st| {
                let pts: Vec<Value> = st.points.iter().map(|p| json!([p.x as f64, p.y as f64])).collect();
                json!({ "add": st.add, "size": st.size.clamp(4.0, 500.0) as f64, "points": pts })
            }).collect();
            if !strokes_json.is_empty() {
                params["samplingStrokes"] = Value::Array(strokes_json);
            }
        }
        let res = guard.session.execute("edit.contentAwareFill", params);
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
        if out_str == "current" && prev_active.is_some() {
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

    pub(super) fn update_proxy_content_aware_scale_pro_impl(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
        protect_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        let primary_target = if all_layers {
            None
        } else {
            guard
                .session
                .active()
                .and_then(|ds| find_primary_photo_raster_layer(ds.doc(), ds.active_layer()).map(|(id, _)| id))
        };
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 480)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let sc = proxy.scale;
        let mut ps = prepare_proxy_session_for_target(proxy, primary_target.or(active_id), all_layers, !all_layers);
        if all_layers || primary_target.is_some() {
            let has_protect = paint_cas_protect_channel(&mut ps, &protect_strokes, sc);
            let mut params = json!({
                "scaleX": scale_x.clamp(40.0, 200.0) as f64,
                "scaleY": scale_y.clamp(40.0, 200.0) as f64,
                "amount": amount.clamp(0.0, 100.0) as f64,
                "protectSkinTones": protect_skin_tones
            });
            if has_protect {
                params["protect"] = json!("__cas_protect");
            }
            if all_layers {
                let targets = ps.active().map(|ds| collect_visible_content_layers(ds.doc())).unwrap_or_default();
                for lid in targets {
                    let _ = execute_single_layer_filter_with_fallback(&mut ps, lid, "edit.contentAwareScale", params.clone());
                }
            } else {
                auto_unlock_background_if_active(&mut ps);
                let _ = ps.execute("edit.contentAwareScale", params);
            }
        }
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_content_aware_scale_pro_impl(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
        protect_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;

        if guard.effect_target_all_layers {
            let (prev_active, targets) = {
                let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                (ds.active_layer(), collect_visible_content_layers(ds.doc()))
            };
            if targets.is_empty() {
                return Err(EngineError::CommandFailed {
                    detail: "Ölçeklenecek görünür katman bulunamadı".into(),
                });
            }
            let before_past = history_past_len(&guard.session);
            let has_protect = paint_cas_protect_channel(&mut guard.session, &protect_strokes, 1.0);
            let mut params = json!({
                "scaleX": scale_x.clamp(40.0, 200.0) as f64,
                "scaleY": scale_y.clamp(40.0, 200.0) as f64,
                "amount": amount.clamp(0.0, 100.0) as f64,
                "protectSkinTones": protect_skin_tones
            });
            if has_protect {
                params["protect"] = json!("__cas_protect");
            }
            let mut loop_err: Option<EngineError> = None;
            for lid in targets {
                if let Err(e) = execute_single_layer_filter_with_fallback(
                    &mut guard.session,
                    lid,
                    "edit.contentAwareScale",
                    params.clone(),
                ) {
                    loop_err = Some(e);
                    break;
                }
            }
            if has_protect {
                if let Some(ds) = guard.session.active_mut() {
                    let doc = Arc::make_mut(ds.doc_mut());
                    doc.channels.retain(|c| c.name != "__cas_protect");
                }
            }
            if let Some(e) = loop_err {
                rollback_history_to(&mut guard.session, before_past);
                guard.session.set_active_layer(prev_active);
                return Err(e);
            }
            guard.session.set_active_layer(prev_active);
            collapse_history_since(&mut guard.session, before_past, Some("İçerik Duyarlı Ölçekleme"));
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        }

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev)
                .ok_or_else(|| EngineError::CommandFailed { detail: "Ölçeklenecek katman bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let has_protect = paint_cas_protect_channel(&mut guard.session, &protect_strokes, 1.0);
        let mut params = json!({
            "scaleX": scale_x.clamp(40.0, 200.0) as f64,
            "scaleY": scale_y.clamp(40.0, 200.0) as f64,
            "amount": amount.clamp(0.0, 100.0) as f64,
            "protectSkinTones": protect_skin_tones
        });
        if has_protect {
            params["protect"] = json!("__cas_protect");
        }
        let res = guard.session.execute("edit.contentAwareScale", params);
        if has_protect {
            if let Some(ds) = guard.session.active_mut() {
                let doc = Arc::make_mut(ds.doc_mut());
                doc.channels.retain(|c| c.name != "__cas_protect");
            }
        }
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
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

    pub(super) fn apply_healing_brush_impl(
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
            .map(|p| json!([p.x as f64, p.y as f64, p.pressure.clamp(0.1, 1.0) as f64]))
            .collect();
        let res = guard.session.execute(
            "paint.healingBrush",
            json!({
                "points": pts,
                "size": size.clamp(4.0, 400.0) as f64,
                "hardness": (hardness.clamp(0.0, 1.0) * 100.0).round() as f64,
                "source": [src_x as f64, src_y as f64],
                "aligned": true,
                "sampleLayer": if sample_all_layers { "all" } else { "current" }
            }),
        );
        if was_locked {
            let _ = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } }));
        }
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

    pub(super) fn update_proxy_stroke_pro_impl(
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
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        // If there is no active selection, select all on proxy so the user sees the canvas border stroke live!
        if ps.active().map(|ds| ds.doc().selection.is_none()).unwrap_or(false) {
            let _ = ps.execute("select.all", json!({}));
        }
        let _ = ps.execute(
            "edit.stroke",
            json!({
                "width": (width_px * scale).clamp(1.0, 120.0) as f64,
                "color": color_hex,
                "location": loc,
                "opacity": opacity_pct.clamp(1.0, 100.0) as f64,
                "mode": blend_mode
            }),
        );
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn apply_stroke_pro_impl(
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
            let _ = guard.session.execute("select.all", json!({}));
        }
        if let Err(e) = guard.session.execute(
            "edit.stroke",
            json!({
                "width": width_px.clamp(1.0, 250.0) as f64,
                "color": color_hex,
                "location": loc,
                "opacity": opacity_pct.clamp(1.0, 100.0) as f64,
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

    pub(super) fn import_brush_abr_bytes_impl(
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

    pub(super) fn import_brush_image_bytes_impl(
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

    pub(super) fn set_brush_texture_pattern_pro_impl(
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
                    "scale": scale.clamp(1.0, 1000.0) as f64,
                    "enabled": true
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.session.tools.brush_changed();
        Ok(val.to_string())
    }

    pub(super) fn rotate_brush_tip_pro_impl(&self, degrees: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("tools.rotateBrush", json!({ "degrees": degrees.clamp(-360.0, 360.0) as f64 }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn list_brush_presets_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("brush.presets.list", json!({ "full": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn select_brush_preset_pro_impl(&self, name: String) -> Result<String, EngineError> {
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

    pub(super) fn apply_pattern_stamp_stroke_impl(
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
            .map(|pt| json!([pt.x as f64, pt.y as f64, pt.pressure.clamp(0.01, 1.0) as f64]))
            .collect();
        let mut params = serde_json::Map::new();
        params.insert("points".into(), Value::Array(pts_json));
        params.insert("size".into(), json!(size_px.clamp(1.0, 500.0) as f64));
        params.insert("hardness".into(), json!(hardness.clamp(0.0, 1.0) as f64));
        params.insert("opacity".into(), json!(opacity.clamp(0.01, 1.0) as f64));
        params.insert("scale".into(), json!(scale.clamp(1.0, 1000.0) as f64));
        params.insert("angle".into(), json!(angle.clamp(-180.0, 180.0) as f64));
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

    pub(super) fn stamp_visible_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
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

    pub(super) fn stamp_down_pro_impl(&self) -> Result<DocumentInfo, EngineError> {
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

    pub(super) fn list_clone_sources_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("cloneSource.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn mixer_brush_load_color_pro_impl(&self, color_hex: Option<String>) -> Result<(), EngineError> {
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

    pub(super) fn mixer_brush_load_from_canvas_pro_impl(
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
                    "x": x as f64,
                    "y": y as f64,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub(super) fn mixer_brush_clean_pro_impl(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("brush.mixer.clean", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub(super) fn mixer_brush_sample_stroke_pro_impl(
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
                    "size": size.clamp(1.0, 500.0) as f64,
                    "sampleAllLayers": sample_all_layers
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub(super) fn mixer_brush_toggle_pro_impl(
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

    pub(super) fn save_brush_preset_pro_impl(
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

    pub(super) fn update_brush_preset_pro_impl(&self, name: Option<String>) -> Result<(), EngineError> {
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

    pub(super) fn rename_brush_preset_pro_impl(&self, name: String, new_name: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("brush.presets.rename", json!({"name": name, "newName": new_name}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub(super) fn delete_brush_preset_pro_impl(&self, name: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard
            .session
            .execute("brush.presets.delete", json!({"name": name}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(())
    }

    pub(super) fn move_brush_preset_pro_impl(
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

    pub(super) fn brush_preset_group_action_pro_impl(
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

    pub(super) fn get_brush_settings_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("brush.get", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub(super) fn reset_brush_settings_pro_impl(&self) -> Result<String, EngineError> {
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

    pub(super) fn paint_gradient_pro_impl(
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
        map.insert("from".into(), json!([x0 as f64, y0 as f64]));
        map.insert("to".into(), json!([x1 as f64, y1 as f64]));
        map.insert("style".into(), json!(clean_style));
        map.insert("reverse".into(), json!(reverse));
        map.insert("dither".into(), json!(dither));
        map.insert("opacity".into(), json!(opacity_pct.clamp(1.0, 100.0) as f64));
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
    pub(super) fn define_brush_from_selection_pro_impl(&self, name: String) -> Result<String, EngineError> {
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
