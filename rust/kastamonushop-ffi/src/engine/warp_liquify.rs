use std::sync::Arc;
use std::sync::atomic::Ordering;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent};
use photocraft_engine::Session;
use photocraft_geom::{Rect, Size};
use photocraft_raster::Surface;
use photocraft_algo::liquify::{LiquifyField, LiquifyStroke, LiquifyTool, ProxyImage as LiquifyProxyImage, apply_liquify, auto_cell};
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{ActiveLiquifySession, CachedPuppetKey, CachedPuppetState, CafSamplingStrokeInput, CasProxyBaseCache, DocumentInfo, EngineError, LiquifyHistoryState, PuppetPinPoint, StrokeSample};
use super::helpers::{auto_unlock_background_if_active, buffer_to_rgba8_surface, collapse_history_since, collect_visible_content_layers, ensure_paint_target_unlocked_locked, exact_layer_bounds_locked, find_primary_photo_raster_layer, flatten_to_surface, history_past_len, is_layer_effectively_editable, resolve_editable_pixel_layer_with_adj_fallback, rollback_history_to, safe_clamp_f32, safe_clamp_f64, safe_f32, set_only_layer_visible_recursive};
use super::proxy::{ensure_proxy_preview_locked, execute_filter_cmd_with_target, execute_single_layer_filter_with_fallback, prepare_proxy_session_for_target, proxy_standard_cap, write_proxy_target_surface};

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

fn extract_unique_mesh_segments(
    verts: &[[f64; 2]],
    tris: &[[usize; 3]],
    inv_scale_x: f64,
    inv_scale_y: f64,
) -> Vec<f32> {
    let mut seen = std::collections::HashSet::with_capacity(tris.len() * 2);
    let mut out = Vec::with_capacity(tris.len() * 8);
    for &[a, b, c] in tris {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let key = if u < v { (u, v) } else { (v, u) };
            if seen.insert(key) {
                if let (Some(p0), Some(p1)) = (verts.get(u), verts.get(v)) {
                    let x0 = (p0[0] * inv_scale_x) as f32;
                    let y0 = (p0[1] * inv_scale_y) as f32;
                    let x1 = (p1[0] * inv_scale_x) as f32;
                    let y1 = (p1[1] * inv_scale_y) as f32;
                    if x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite() {
                        out.push(x0);
                        out.push(y0);
                        out.push(x1);
                        out.push(y1);
                    }
                }
            }
        }
    }
    out
}

pub(super) fn run_puppet_warp_all_layers_on_session(
    session: &mut Session,
    warp: &photocraft_algo::puppet::PuppetWarp,
    iterations: usize,
    interp: photocraft_algo::transform::Interp,
    history_label: Option<&str>,
) -> Result<(), EngineError> {
    run_puppet_warp_all_layers_with_mesh(session, warp, iterations, interp, history_label, None, 1.0)
}

fn run_puppet_warp_all_layers_with_mesh(
    session: &mut Session,
    warp: &photocraft_algo::puppet::PuppetWarp,
    iterations: usize,
    interp: photocraft_algo::transform::Interp,
    history_label: Option<&str>,
    out_mesh_segments: Option<&mut Vec<f32>>,
    inv_scale: f64,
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
    let (solver, deformed, order) = if max_side <= 1280 {
        let flat = flatten_to_surface(&doc_clone);
        photocraft_algo::puppet::deform(&flat, union_bounds, warp, iterations)
    } else {
        let scale = 1280.0 / (max_side as f64);
        let sw = ((doc_w as f64) * scale).round().clamp(16.0, 1280.0) as u32;
        let sh = ((doc_h as f64) * scale).round().clamp(16.0, 1280.0) as u32;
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
    if let Some(out_segs) = out_mesh_segments {
        *out_segs = extract_unique_mesh_segments(&deformed, &solver.mesh.tris, inv_scale, inv_scale);
    }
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

fn build_puppet_warp_checked(
    pins: &[PuppetPinPoint],
    mode: &str,
    density: &str,
    expansion: f32,
    scale_x: f64,
    scale_y: f64,
) -> Result<photocraft_algo::puppet::PuppetWarp, EngineError> {
    let mut out_pins = Vec::with_capacity(pins.len());
    for p in pins {
        if !p.src_x.is_finite()
            || !p.src_y.is_finite()
            || !p.dst_x.is_finite()
            || !p.dst_y.is_finite()
            || p.rotate_deg.is_some_and(|r| !r.is_finite())
        {
            return Err(EngineError::CommandFailed {
                detail: "Kukla bükme pin koordinatları geçersiz (NaN/Inf)".into(),
            });
        }
        let rot = p
            .rotate_deg
            .map(|r| safe_clamp_f64(r as f64, -3600.0, 3600.0, 0.0))
            .filter(|r| r.abs() > 0.05);
        out_pins.push(photocraft_algo::puppet::PuppetPin {
            src: [(p.src_x as f64) * scale_x, (p.src_y as f64) * scale_y],
            dst: [(p.dst_x as f64) * scale_x, (p.dst_y as f64) * scale_y],
            rotate: rot,
            depth: p.depth,
        });
    }
    Ok(photocraft_algo::puppet::PuppetWarp {
        pins: out_pins,
        mode: photocraft_algo::puppet::PuppetMode::parse(mode)
            .unwrap_or(photocraft_algo::puppet::PuppetMode::Normal),
        density: photocraft_algo::puppet::PuppetDensity::parse(density)
            .unwrap_or(photocraft_algo::puppet::PuppetDensity::Normal),
        expansion: safe_clamp_f64((expansion as f64) * scale_x.min(scale_y), -20.0, 60.0, 0.0),
    })
}

#[uniffi::export]
impl KastamonuEngine {
    /// 60 FPS live proxy preview for PhotoCraft Puppet Warp (`edit.puppetWarp`).
    /// Scales pin coordinates into the 512px proxy space and warps target layer(s) smoothly.
    pub fn update_proxy_puppet_warp_with_mesh(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
        include_mesh: bool,
    ) -> Result<Vec<f32>, EngineError> {
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        let active_id = if all_layers {
            guard.session.active().and_then(|ds| ds.active_layer())
        } else {
            guard.session.active().and_then(|ds| {
                let raw = ds.active_layer();
                if raw
                    .and_then(|id| ds.doc().layer(id))
                    .is_some_and(|l| matches!(l.content, LayerContent::Adjustment(_)))
                {
                    resolve_editable_pixel_layer_with_adj_fallback(ds.doc(), raw).ok()
                } else {
                    raw
                }
            })
        };
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let (scale_x, scale_y, inv_scale_x, inv_scale_y, base_generation, proxy_size) = {
            let Some(proxy) = guard.proxy_preview.as_ref() else {
                return Ok(Vec::new());
            };
            let psz = proxy.base_doc.size;
            let real_w = proxy.real_size.0.max(1) as f64;
            let real_h = proxy.real_size.1.max(1) as f64;
            let sx = (psz.width.max(1) as f64) / real_w;
            let sy = (psz.height.max(1) as f64) / real_h;
            let inv_sx = if sx > 1e-5 { 1.0 / sx } else { 1.0 };
            let inv_sy = if sy > 1e-5 { 1.0 / sy } else { 1.0 };
            (sx, sy, inv_sx, inv_sy, proxy.base_generation, (psz.width.max(1), psz.height.max(1)))
        };
        // [DUVAR-4C] Validate NaN/Inf BEFORE any cache lookup so bad input never poisons cache
        let warp = build_puppet_warp_checked(&pins, &mode, &density, expansion, scale_x, scale_y)?;
        let any_changed = pins.iter().any(|p| {
            (p.dst_x - p.src_x).hypot(p.dst_y - p.src_y) > 0.5
                || p.rotate_deg.is_some_and(|r| r.abs() > 0.1)
        });

        let pin_src: Vec<[f64; 2]> = warp.pins.iter().map(|p| p.src).collect();
        let pin_dst: Vec<[f64; 2]> = warp.pins.iter().map(|p| p.dst).collect();
        let rotations: Vec<Option<f64>> = warp.pins.iter().map(|p| p.rotate).collect();
        let fixed_rot: Vec<bool> = rotations.iter().map(|r| r.is_some()).collect();
        let depths: Vec<i32> = warp.pins.iter().map(|p| p.depth).collect();
        let density_tag: u8 = match warp.density {
            photocraft_algo::puppet::PuppetDensity::Fewer => 0,
            photocraft_algo::puppet::PuppetDensity::Normal => 1,
            photocraft_algo::puppet::PuppetDensity::More => 2,
        };
        let cache_key = CachedPuppetKey {
            base_generation,
            active_id: active_id.map(|id| id.0).unwrap_or(0),
            all_layers,
            proxy_size,
            density_tag,
            expansion_bits: warp.expansion.to_bits(),
            pin_src_bits: pin_src.iter().map(|p| (p[0].to_bits(), p[1].to_bits())).collect(),
            fixed_rot: fixed_rot.clone(),
        };

        let cache_hit = guard
            .cached_puppet
            .as_ref()
            .is_some_and(|c| c.key == cache_key);

        if !cache_hit {
            let mut ps = {
                let Some(proxy) = guard.proxy_preview.as_ref() else {
                    return Ok(Vec::new());
                };
                prepare_proxy_session_for_target(proxy, active_id, all_layers, false)
            };
            let target_tid = ps.active().and_then(|ds| ds.active_layer());
            let extracted: Option<(Surface, Rect, Option<Surface>)> = ps.active().and_then(|ds| {
                let doc = ds.doc();
                if all_layers {
                    let flat = flatten_to_surface(doc);
                    let ub = flat.content_bounds();
                    if ub.is_empty() { None } else { Some((flat, ub, None)) }
                } else {
                    let tid = target_tid?;
                    let layer = doc.layer(tid)?;
                    // [DUVAR-4A] Support Smart Object / Text / Shape layers via render_layer_in
                    let surf = match &layer.content {
                        LayerContent::Raster(s) => s.clone(),
                        _ => {
                            let buf = photocraft_compose::render_layer_in(doc, layer, doc.bounds());
                            buffer_to_rgba8_surface(&buf)
                        }
                    };
                    let cb = surf.content_bounds();
                    if cb.is_empty() {
                        None
                    } else {
                        let mask_surf = layer
                            .mask
                            .as_ref()
                            .filter(|m| m.linked)
                            .map(|m| m.surface.clone());
                        Some((surf, cb, mask_surf))
                    }
                }
            });
            if let Some((base_surf, bounds, mask_surf)) = extracted {
                let proxy_target_layer_id = if all_layers {
                    // [DUVAR-4B] Replace all proxy layers once with a single composite (no ghost underneath)
                    let mut created_comp_id = None;
                    ps.edit("Kukla Bükme Önizleme", |doc, active| {
                        let comp = Layer::new("Kukla Önizleme", LayerContent::Raster(base_surf.clone()));
                        let comp_id = comp.id;
                        doc.layers.clear();
                        doc.layers.push(comp);
                        *active = Some(comp_id);
                        created_comp_id = Some(comp_id);
                        Ok(())
                    })
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                    let _ = ps.execute("edit.purge.histories", json!({}));
                    created_comp_id
                } else {
                    target_tid
                };
                let mesh = photocraft_algo::puppet::build_mesh(
                    &base_surf,
                    bounds,
                    warp.density,
                    warp.expansion,
                );
                let solver = photocraft_algo::puppet::PuppetSolver::new(mesh, &pin_src, &fixed_rot);
                guard.cached_puppet = Some(CachedPuppetState {
                    key: cache_key,
                    solver,
                    base_surf,
                    bounds,
                    mask_surf,
                    last_deformed: None,
                    proxy_target_layer_id,
                });
            } else {
                guard.cached_puppet = None;
            }
            if let Some(proxy) = guard.proxy_preview.as_mut() {
                proxy.session = ps;
            }
        }

        let mut segments: Vec<f32> = Vec::new();
        {
            let core = &mut *guard;
            if let (Some(cached), Some(proxy)) = (core.cached_puppet.as_mut(), core.proxy_preview.as_mut()) {
                let target_present = cached.proxy_target_layer_id.is_some_and(|tid| {
                    proxy
                        .session
                        .active()
                        .and_then(|ds| ds.doc().layer(tid))
                        .is_some()
                });
                if !target_present {
                    let mut rebuilt = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
                    let rebuilt_tid = if all_layers {
                        let mut created_comp_id = None;
                        rebuilt
                            .edit("Kukla Bükme Önizleme", |doc, active| {
                                let comp = Layer::new("Kukla Önizleme", LayerContent::Raster(cached.base_surf.clone()));
                                let comp_id = comp.id;
                                doc.layers.clear();
                                doc.layers.push(comp);
                                *active = Some(comp_id);
                                created_comp_id = Some(comp_id);
                                Ok(())
                            })
                            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                        let _ = rebuilt.execute("edit.purge.histories", json!({}));
                        created_comp_id
                    } else {
                        rebuilt.active().and_then(|ds| ds.active_layer())
                    };
                    proxy.session = rebuilt;
                    cached.proxy_target_layer_id = rebuilt_tid;
                }

                if !pins.is_empty() && any_changed {
                    let warm_init = cached.last_deformed.as_deref().filter(|v| {
                        v.len() == cached.solver.mesh.verts.len()
                            && v.iter().all(|p| p[0].is_finite() && p[1].is_finite())
                    });
                    let iters = if warm_init.is_some() { 5 } else { 8 };
                    let (deformed, _) = cached.solver.solve(
                        &pin_dst,
                        &rotations,
                        warp.mode,
                        iters,
                        warm_init,
                    );
                    let order = cached.solver.draw_order(&depths, &pin_src);
                    if include_mesh {
                        segments = extract_unique_mesh_segments(
                            &deformed,
                            &cached.solver.mesh.tris,
                            inv_scale_x,
                            inv_scale_y,
                        );
                    }
                    let warped = photocraft_algo::puppet::render(
                        &cached.base_surf,
                        cached.bounds,
                        &cached.solver.mesh,
                        &deformed,
                        &order,
                        photocraft_algo::transform::Interp::Bilinear,
                    );
                    let warped_mask = cached.mask_surf.as_ref().map(|ms| {
                        photocraft_algo::puppet::render_mask(
                            ms,
                            &cached.solver.mesh,
                            &deformed,
                            &order,
                            photocraft_algo::transform::Interp::Bilinear,
                        )
                    });
                    if deformed.iter().all(|p| p[0].is_finite() && p[1].is_finite()) {
                        cached.last_deformed = Some(deformed);
                    } else {
                        cached.last_deformed = None;
                    }

                    if let Some(tid) = cached.proxy_target_layer_id {
                        proxy
                            .session
                            .edit("Kukla Bükme Önizleme", |doc, _| {
                                if let Some(layer) = doc.layer_mut(tid) {
                                    layer.content = LayerContent::Raster(warped.clone());
                                    if let (Some(mask), Some(wm)) = (layer.mask.as_mut(), warped_mask.as_ref()) {
                                        if mask.linked {
                                            mask.surface = wm.clone();
                                        }
                                    }
                                }
                                Ok(())
                            })
                            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                        let _ = proxy.session.execute("edit.purge.histories", json!({}));
                    }
                } else {
                    if let Some(tid) = cached.proxy_target_layer_id {
                        proxy
                            .session
                            .edit("Kukla Bükme Önizleme", |doc, _| {
                                if let Some(layer) = doc.layer_mut(tid) {
                                    layer.content = LayerContent::Raster(cached.base_surf.clone());
                                    if let (Some(mask), Some(ms)) = (layer.mask.as_mut(), cached.mask_surf.as_ref()) {
                                        if mask.linked {
                                            mask.surface = ms.clone();
                                        }
                                    }
                                }
                                Ok(())
                            })
                            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                        let _ = proxy.session.execute("edit.purge.histories", json!({}));
                    }
                    cached.last_deformed = None;
                    if include_mesh {
                        segments = extract_unique_mesh_segments(
                            &cached.solver.mesh.verts,
                            &cached.solver.mesh.tris,
                            inv_scale_x,
                            inv_scale_y,
                        );
                    }
                }
            }
        }

        guard.mark_proxy_frame_dirty();
        Ok(segments)
    }

    pub fn get_puppet_mesh_segments(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<Vec<f32>, EngineError> {
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        let active_id = if all_layers {
            guard.session.active().and_then(|d| d.active_layer())
        } else {
            guard.session.active().and_then(|d| {
                let raw = d.active_layer();
                if raw
                    .and_then(|id| d.doc().layer(id))
                    .is_some_and(|l| matches!(l.content, LayerContent::Adjustment(_)))
                {
                    resolve_editable_pixel_layer_with_adj_fallback(d.doc(), raw).ok()
                } else {
                    raw
                }
            })
        };
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_ref() else {
            return Ok(Vec::new());
        };
        let psz = proxy.base_doc.size;
        let real_w = proxy.real_size.0.max(1) as f64;
        let real_h = proxy.real_size.1.max(1) as f64;
        let scale_x = (psz.width.max(1) as f64) / real_w;
        let scale_y = (psz.height.max(1) as f64) / real_h;
        let inv_scale_x = if scale_x > 1e-5 { 1.0 / scale_x } else { 1.0 };
        let inv_scale_y = if scale_y > 1e-5 { 1.0 / scale_y } else { 1.0 };
        let warp = build_puppet_warp_checked(&pins, &mode, &density, expansion, scale_x, scale_y)?;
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
            let cb = s.content_bounds();
            if cb.is_empty() {
                return Ok(Vec::new());
            }
            (s, cb)
        };
        let (verts, tris) = if warp.pins.is_empty() || warp.is_identity() {
            let mesh = photocraft_algo::puppet::build_mesh(surf, bounds, warp.density, warp.expansion);
            (mesh.verts, mesh.tris)
        } else {
            let (solver, deformed, _) = photocraft_algo::puppet::deform(surf, bounds, &warp, 6);
            (deformed, solver.mesh.tris)
        };
        Ok(extract_unique_mesh_segments(&verts, &tris, inv_scale_x, inv_scale_y))
    }

    pub fn apply_puppet_warp(
        &self,
        pins: Vec<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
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
                expansion: safe_clamp_f64(expansion as f64, -20.0, 60.0, 0.0),
            };
            run_puppet_warp_all_layers_on_session(
                &mut guard.session,
                &warp,
                8,
                photocraft_algo::transform::Interp::Bicubic,
                Some("Kukla Bükme"),
            )?;
        } else {
            let before_past = history_past_len(&guard.session);
            let prev_active = guard.session.active().and_then(|ds| ds.active_layer());
            let resolved_adj_target = {
                let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                let raw = ds.active_layer();
                if raw
                    .and_then(|id| ds.doc().layer(id))
                    .is_some_and(|l| matches!(l.content, LayerContent::Adjustment(_)))
                {
                    Some(resolve_editable_pixel_layer_with_adj_fallback(ds.doc(), raw)?)
                } else {
                    None
                }
            };
            if let Some(tid) = resolved_adj_target {
                guard.session.set_active_layer(Some(tid));
            }
            let needs_rasterize = guard.session.active().is_some_and(|ds| {
                let Some(aid) = ds.active_layer() else {
                    return false;
                };
                if is_layer_effectively_editable(&ds.doc().layers, aid) != Some(true) {
                    return false;
                }
                ds.doc().layer(aid).is_some_and(|l| {
                    matches!(
                        l.content,
                        LayerContent::Smart(_) | LayerContent::Text(_) | LayerContent::Shape(_)
                    )
                })
            });
            if needs_rasterize {
                if let Err(e) = guard.session.execute("layer.rasterize.layer", json!({})) {
                    if resolved_adj_target.is_some() {
                        guard.session.set_active_layer(prev_active);
                    }
                    rollback_history_to(&mut guard.session, before_past);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
            }
            if let Err(e) = execute_filter_cmd_with_target(
                &mut guard.session,
                false,
                "edit.puppetWarp",
                json!({
                    "pins": pin_json,
                    "mode": mode_str,
                    "density": dens_str,
                    "expansion": safe_clamp_f64(expansion as f64, -20.0, 60.0, 0.0),
                }),
                None,
            ) {
                if resolved_adj_target.is_some() {
                    guard.session.set_active_layer(prev_active);
                }
                rollback_history_to(&mut guard.session, before_past);
                return Err(e);
            }
            if resolved_adj_target.is_some() {
                guard.session.set_active_layer(prev_active);
            }
            collapse_history_since(&mut guard.session, before_past, Some("Kukla Bükme"));
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Starts a 60 FPS incremental dirty-rect Liquify session using PhotoCraft's native
    /// `LiquifyField` + `ProxyImage` (640px proxy, <1ms per finger move).
    pub fn begin_liquify_session(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();

        let all_layers = guard.effect_target_all_layers;
        let liq_max = proxy_standard_cap(guard.proxy_max_dim) as f64;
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
                let scale = (side / liq_max).max(1.0);
                let pw = ((f64::from(bounds.width()) / scale).round() as usize)
                    .clamp(1, liq_max as usize);
                let ph = ((f64::from(bounds.height()) / scale).round() as usize)
                    .clamp(1, liq_max as usize);
                let small_surf = if pw as u32 == real_size.0 && ph as u32 == real_size.1 {
                    flatten_to_surface(doc)
                } else {
                    let mut tmp_s = Session::new();
                    let _doc_id = tmp_s.open_document((**doc).clone(), None);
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
                lp.scale = (f64::from(bounds.width()) / pw as f64)
                    .max(f64::from(bounds.height()) / ph as f64);
                (first_id, bounds, real_size, lp, (**doc).clone())
            } else {
                let tid = match ds.active_layer() {
                    Some(aid) => {
                        let l = doc.layer(aid).ok_or_else(|| EngineError::CommandFailed {
                            detail: "Seçili katman bulunamadı".into(),
                        })?;
                        if matches!(l.content, LayerContent::Adjustment(_)) {
                            resolve_editable_pixel_layer_with_adj_fallback(doc, Some(aid))?
                        } else {
                            if is_layer_effectively_editable(&doc.layers, aid) != Some(true) {
                                return Err(EngineError::CommandFailed {
                                    detail: "Seçili katman gizli veya kilitli — Sıvılaştırma uygulanamaz".into(),
                                });
                            }
                            if matches!(l.content, LayerContent::Group(_)) {
                                return Err(EngineError::CommandFailed {
                                    detail: "Seçili katman sıvılaştırılamaz".into(),
                                });
                            }
                            aid
                        }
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
                let side = bounds.width().max(bounds.height()).max(1) as f64;
                let lp = if side <= liq_max {
                    LiquifyProxyImage::new(&target_surf, bounds, side.round().max(1.0) as usize)
                } else {
                    let scale = (side / liq_max).max(1.0);
                    let pw = ((f64::from(bounds.width()) / scale).round() as usize)
                        .clamp(1, liq_max as usize);
                    let ph = ((f64::from(bounds.height()) / scale).round() as usize)
                        .clamp(1, liq_max as usize);
                    let mut tmp_doc = Document::new(
                        "LiquifySrc",
                        Size::new(real_size.0, real_size.1),
                        ColorMode::Rgb,
                        SampleType::U8,
                    );
                    tmp_doc.layers.clear();
                    tmp_doc
                        .layers
                        .push(Layer::new("LiquifySrc", LayerContent::Raster(target_surf)));
                    let mut tmp_s = Session::new();
                    let _doc_id = tmp_s.open_document(tmp_doc, None);
                    tmp_s
                        .execute(
                            "image.imageSize",
                            json!({ "width": pw as u32, "height": ph as u32, "resample": "bilinear" }),
                        )
                        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                    let scaled_surf = tmp_s
                        .active()
                        .and_then(|d| d.doc().layers.first())
                        .and_then(|l| match &l.content {
                            LayerContent::Raster(s) => Some(s.clone()),
                            _ => None,
                        })
                        .ok_or(EngineError::NoActiveDocument)?;
                    let mut lp = LiquifyProxyImage::new(
                        &scaled_surf,
                        Rect::new(0, 0, pw as i32, ph as i32),
                        pw.max(ph),
                    );
                    lp.bounds = bounds;
                    lp.scale = (f64::from(bounds.width()) / pw as f64)
                        .max(f64::from(bounds.height()) / ph as f64);
                    lp
                };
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
                ps_liq.execute(
                    "image.imageSize",
                    json!({ "width": pw as u32, "height": ph as u32, "resample": "bilinear" }),
                ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
            preview_doc: Arc::new(preview_doc),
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

    pub fn liquify_stroke_begin(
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
        let mut st = LiquifyStroke::new(parse_liquify_tool(&tool), safe_clamp_f32(size, 12.0, 600.0, 12.0) as f64);
        st.pressure = safe_clamp_f32(pressure, 5.0, 100.0, 5.0) as f64;
        st.density = safe_clamp_f32(density, 10.0, 100.0, 10.0) as f64;
        st.rate = safe_clamp_f32(pressure, 5.0, 100.0, 5.0) as f64;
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

    pub fn liquify_stroke_move(&self, x: f32, y: f32) -> Result<(), EngineError> {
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

    pub fn liquify_stroke_end(&self) {
        let mut guard = self.core.lock();
        if let Some(liq) = guard.live_liquify.as_mut() {
            liq.last_point = None;
        }
    }

    pub fn liquify_stroke_begin_pro(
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
        let mut st = LiquifyStroke::new(parse_liquify_tool(&tool), safe_clamp_f32(size, 12.0, 600.0, 12.0) as f64);
        st.pressure = safe_clamp_f32(pressure, 5.0, 100.0, 5.0) as f64;
        st.density = safe_clamp_f32(density, 10.0, 100.0, 10.0) as f64;
        st.rate = safe_clamp_f32(rate, 5.0, 100.0, 5.0) as f64;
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

    pub fn set_liquify_pin_edges(&self, pin: bool) {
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

    pub fn liquify_mask_action(&self, action: String) -> Result<LiquifyHistoryState, EngineError> {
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

    pub fn liquify_reconstruct_all(&self, amount_pct: f32) -> Result<LiquifyHistoryState, EngineError> {
        let mut guard = self.core.lock();
        let _max_liq_cap = (guard.session.prefs().performance.history_states as usize).clamp(20, 100);
        let Some(liq) = guard.live_liquify.as_mut() else {
            return Ok(LiquifyHistoryState { can_undo: false, can_redo: false });
        };
        if liq.undo_stack.len() >= _max_liq_cap { liq.undo_stack.remove(0); }
        liq.undo_stack.push(liq.field.clone());
        liq.redo_stack.clear();
        let mut st = LiquifyStroke::new(LiquifyTool::ReconstructAll, 1.0);
        st.amount = Some(safe_clamp_f32(amount_pct, 0.0, 100.0, 100.0) as f64);
        let _ = liq.field.apply_stroke(&st);
        let full = [0, 0, liq.proxy.w, liq.proxy.h];
        liq.proxy.render(&liq.field, full, &mut liq.proxy_rgba);
        liq.sync_proxy_rect_to_preview_doc(full);
        let state = LiquifyHistoryState { can_undo: !liq.undo_stack.is_empty(), can_redo: false };
        guard.mark_full_dirty();
        Ok(state)
    }

    pub fn liquify_lasso_mask(&self, points: Vec<StrokeSample>, freeze: bool) -> Result<LiquifyHistoryState, EngineError> {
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

    pub fn reset_liquify_session(&self) -> Result<(), EngineError> {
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
    pub fn commit_liquify_session(&self) -> Result<DocumentInfo, EngineError> {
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

    pub fn liquify_undo(&self) -> Result<LiquifyHistoryState, EngineError> {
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

    pub fn liquify_redo(&self) -> Result<LiquifyHistoryState, EngineError> {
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

    pub fn get_liquify_history_state(&self) -> LiquifyHistoryState {
        let guard = self.core.lock();
        guard.live_liquify.as_ref().map(|l| LiquifyHistoryState {
            can_undo: !l.undo_stack.is_empty(),
            can_redo: !l.redo_stack.is_empty(),
        }).unwrap_or(LiquifyHistoryState { can_undo: false, can_redo: false })
    }

    pub fn cancel_liquify_session(&self) {
        let mut guard = self.core.lock();
        if guard.live_liquify.take().is_some() {
            guard.mark_full_dirty();
        }
    }

    /// Content-Aware Object Removal (`edit.deleteAndFillSelection`): seamlessly removes the
    /// selected object and fills the region from surrounding photo context.
    pub fn content_aware_remove(&self) -> Result<DocumentInfo, EngineError> {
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
            guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        let res = guard.session.execute("edit.deleteAndFillSelection", json!({}));
        let mut relock_err = None;
        if was_locked {
            if let Err(e) = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            ) {
                relock_err = Some(e);
            }
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Some(e) = relock_err {
            rollback_history_to(&mut guard.session, before_past_unlock);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.session.execute("select.deselect", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_content_aware_fill(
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
            ps.execute("edit.contentAwareFill", params).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_content_aware_fill(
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
        guard.clear_proxy_preview();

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
            guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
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
        let mut relock_err = None;
        if was_locked && output == "current" {
            if let Err(e) = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            ) {
                relock_err = Some(e);
            }
        }
        if output == "current" && prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Some(e) = relock_err {
            rollback_history_to(&mut guard.session, before_past_unlock);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_content_aware_move(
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
        guard.clear_proxy_preview();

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
            guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        let res = guard.session.execute(
            "paint.contentAwareMove",
            json!({
                "offset": [safe_f32(dx, 0.0).round() as i32, safe_f32(dy, 0.0).round() as i32],
                "mode": if mode == "extend" { "extend" } else { "move" },
                "structure": structure.clamp(1, 7),
                "color": color.clamp(0, 10),
                "scaleX": safe_clamp_f32(scale_x, 25.0, 300.0, 100.0) as f64,
                "scaleY": safe_clamp_f32(scale_y, 25.0, 300.0, 100.0) as f64,
                "rotate": safe_clamp_f32(rotate_deg, -180.0, 180.0, 0.0) as f64,
                "sampleAllLayers": sample_all_layers
            }),
        );
        let mut relock_err = None;
        if was_locked {
            if let Err(e) = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            ) {
                relock_err = Some(e);
            }
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Some(e) = relock_err {
            rollback_history_to(&mut guard.session, before_past_unlock);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_selection_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_content_aware_scale(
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
            guard.session.active().and_then(|ds| {
                let prev = ds.active_layer();
                let active_content = prev.filter(|id| {
                    ds.doc().layer(*id).is_some_and(|l| {
                        matches!(
                            l.content,
                            LayerContent::Raster(_)
                                | LayerContent::Smart(_)
                                | LayerContent::Shape(_)
                                | LayerContent::Text(_)
                        )
                    })
                });
                active_content.or_else(|| find_primary_photo_raster_layer(ds.doc(), prev).map(|(id, _)| id))
            })
        };
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, primary_target.or(active_id), all_layers, !all_layers);
        let params = json!({
            "scaleX": safe_clamp_f32(scale_x, 40.0, 200.0, 100.0) as f64,
            "scaleY": safe_clamp_f32(scale_y, 40.0, 200.0, 100.0) as f64,
            "amount": safe_clamp_f32(amount, 0.0, 100.0, 0.0) as f64,
            "protectSkinTones": protect_skin_tones
        });
        if all_layers {
            let targets = ps.active().map(|ds| collect_visible_content_layers(ds.doc())).unwrap_or_default();
            for lid in targets {
                execute_single_layer_filter_with_fallback(&mut ps, lid, "edit.contentAwareScale", params.clone())?;
            }
        } else if primary_target.is_some() {
            auto_unlock_background_if_active(&mut ps);
            ps.execute("edit.contentAwareScale", params).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_content_aware_scale(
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
        guard.clear_proxy_preview();

        let params = json!({
            "scaleX": safe_clamp_f32(scale_x, 40.0, 200.0, 100.0) as f64,
            "scaleY": safe_clamp_f32(scale_y, 40.0, 200.0, 100.0) as f64,
            "amount": safe_clamp_f32(amount, 0.0, 100.0, 0.0) as f64,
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
            guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        let res = guard.session.execute("edit.contentAwareScale", params);
        let mut relock_err = None;
        if was_locked {
            if let Err(e) = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            ) {
                relock_err = Some(e);
            }
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Some(e) = relock_err {
            rollback_history_to(&mut guard.session, before_past_unlock);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// v2.0.1: Live coalesced proxy preview for İçerik Duyarlı Taşıma (Content-Aware Move/Extend) before Uygula.
    pub fn update_proxy_content_aware_move(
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
        let sx = safe_clamp_f32(scale_x, 25.0, 250.0, 100.0) as f64;
        let sy = safe_clamp_f32(scale_y, 25.0, 250.0, 100.0) as f64;
        let rot = safe_clamp_f32(rotate_deg, -180.0, 180.0, 0.0) as f64;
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
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_content_aware_fill_pro(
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
            ps.execute("edit.contentAwareFill", params).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_content_aware_fill_pro(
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
        guard.clear_proxy_preview();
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
        let mut relock_err = None;
        if was_locked {
            if let Err(e) = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) {
                relock_err = Some(e);
            }
        }
        if out_str == "current" && prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Some(e) = relock_err {
            rollback_history_to(&mut guard.session, before_past_unlock);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_content_aware_scale_pro(
        &self,
        scale_x: f32,
        scale_y: f32,
        amount: f32,
        protect_skin_tones: bool,
        protect_strokes: Vec<CafSamplingStrokeInput>,
    ) -> Result<(), EngineError> {
        let my_gen = self.cas_preview_gen.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        let sx = safe_clamp_f32(scale_x, 40.0, 200.0, 100.0);
        let sy = safe_clamp_f32(scale_y, 40.0, 200.0, 100.0);
        let amt = (safe_clamp_f32(amount, 0.0, 100.0, 0.0) / 100.0).clamp(0.0, 1.0);

        let (session_uid, target_layer, all_layers, sc, region, work_w, work_h, work_rgba, skin_mask_opt) = {
            let mut guard = self.core.lock();
            let active_id = guard.session.active().and_then(|ds| ds.active_layer());
            let all_layers = guard.effect_target_all_layers;
            let primary_target = if all_layers {
                None
            } else {
                guard.session.active().and_then(|ds| {
                    find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                        .map(|(id, _)| id)
                        .or_else(|| resolve_editable_pixel_layer_with_adj_fallback(ds.doc(), ds.active_layer()).ok())
                })
            };
            let target_layer = if all_layers {
                None
            } else {
                primary_target.or(active_id)
            };
            guard.dismiss_compare();
            ensure_proxy_preview_locked(&mut guard)?;
            let Some(proxy) = guard.proxy_preview.as_mut() else {
                return Ok(());
            };
            let sc = proxy.scale;
            let session_uid = proxy.session_uid;

            let cache_hit = proxy
                .cas_base_cache
                .as_ref()
                .is_some_and(|c| c.target_layer == target_layer && c.all_layers == all_layers);
            if !cache_hit {
                let base_surf = if all_layers {
                    flatten_to_surface(&proxy.base_doc)
                } else if let Some(tid) = target_layer {
                    if let Some(layer) = proxy.base_doc.layer(tid) {
                        match &layer.content {
                            LayerContent::Raster(s) => s.clone(),
                            _ => {
                                if let Some(s) = layer.surface() {
                                    s.clone()
                                } else {
                                    let buf = photocraft_compose::render_layer_in(
                                        &proxy.base_doc,
                                        layer,
                                        proxy.base_doc.bounds(),
                                    );
                                    buffer_to_rgba8_surface(&buf)
                                }
                            }
                        }
                    } else {
                        flatten_to_surface(&proxy.base_doc)
                    }
                } else {
                    flatten_to_surface(&proxy.base_doc)
                };

                let cb = base_surf.content_bounds();
                let region = if cb.is_empty() {
                    proxy.base_doc.bounds()
                } else {
                    cb
                };
                let rw = region.width().max(1) as usize;
                let rh = region.height().max(1) as usize;
                let mut rgba_px = vec![[0.0f32; 4]; rw * rh];
                base_surf.read_rgba_into(region, &mut rgba_px);
                let mut flat = Vec::with_capacity(rw * rh * 4);
                for p in &rgba_px {
                    flat.extend_from_slice(p);
                }
                const CAS_WORK_MAX: usize = 360;
                let (work_w, work_h, work_rgba) = if rw.max(rh) > CAS_WORK_MAX {
                    let ratio = CAS_WORK_MAX as f32 / rw.max(rh) as f32;
                    let ww = ((rw as f32 * ratio).round() as usize).clamp(1, CAS_WORK_MAX);
                    let wh = ((rh as f32 * ratio).round() as usize).clamp(1, CAS_WORK_MAX);
                    let resized = photocraft_algo::seam::resize_bilinear(rw, rh, 4, &flat, ww, wh);
                    (ww, wh, resized)
                } else {
                    (rw, rh, flat)
                };
                let skin_mask_cache = photocraft_algo::seam::skin_mask(work_w, work_h, 4, &work_rgba);
                proxy.cas_base_cache = Some(CasProxyBaseCache {
                    target_layer,
                    all_layers,
                    region,
                    work_w,
                    work_h,
                    work_rgba,
                    skin_mask_cache,
                    base_surf,
                });
            }

            if (sx - 100.0).abs() < 0.05 && (sy - 100.0).abs() < 0.05 {
                if let Some(base_surf) = proxy.cas_base_cache.as_ref().map(|c| c.base_surf.clone()) {
                    write_proxy_target_surface(proxy, target_layer, all_layers, base_surf, "CAS Preview");
                    proxy.selection_only = false;
                    guard.mark_proxy_frame_dirty();
                }
                return Ok(());
            }

            let Some(cache) = proxy.cas_base_cache.as_ref() else {
                return Ok(());
            };
            (
                session_uid,
                target_layer,
                all_layers,
                sc,
                cache.region,
                cache.work_w,
                cache.work_h,
                cache.work_rgba.clone(),
                if protect_skin_tones {
                    Some(cache.skin_mask_cache.clone())
                } else {
                    None
                },
            )
        };

        let rw = region.width().max(1) as usize;
        let rh = region.height().max(1) as usize;
        let has_strokes = !protect_strokes.is_empty() && protect_strokes.iter().any(|s| !s.points.is_empty());
        let protect_opt = if skin_mask_opt.is_some() || has_strokes {
            let mut mask = skin_mask_opt.unwrap_or_else(|| vec![0.0f32; work_w * work_h]);
            if has_strokes {
                let sx_to_work = work_w as f32 / rw as f32;
                let sy_to_work = work_h as f32 / rh as f32;
                let scale_avg = 0.5 * (sx_to_work + sy_to_work);
                for st in &protect_strokes {
                    let rad = ((st.size * sc * scale_avg * 0.5).clamp(1.0, 120.0)).ceil() as i32;
                    let r2 = (rad * rad) as f32;
                    let val = if st.add { 1.0f32 } else { 0.0f32 };
                    for pt in &st.points {
                        if !pt.x.is_finite() || !pt.y.is_finite() {
                            continue;
                        }
                        let cx = ((pt.x * sc - region.x0 as f32) * sx_to_work).round() as i32;
                        let cy = ((pt.y * sc - region.y0 as f32) * sy_to_work).round() as i32;
                        let x0 = (cx - rad).clamp(0, work_w as i32 - 1);
                        let y0 = (cy - rad).clamp(0, work_h as i32 - 1);
                        let x1 = (cx + rad + 1).clamp(x0 + 1, work_w as i32);
                        let y1 = (cy + rad + 1).clamp(y0 + 1, work_h as i32);
                        for py in y0..y1 {
                            let dy = py - cy;
                            let row_off = py as usize * work_w;
                            for px in x0..x1 {
                                let dx = px - cx;
                                if (dx * dx + dy * dy) as f32 <= r2 {
                                    mask[row_off + px as usize] = val;
                                }
                            }
                        }
                    }
                }
            }
            Some(mask)
        } else {
            None
        };

        let new_w = ((work_w as f32 * sx / 100.0).round() as usize).clamp(1, (work_w * 2).max(1));
        let new_h = ((work_h as f32 * sy / 100.0).round() as usize).clamp(1, (work_h * 2).max(1));

        let gen_ref = Arc::clone(&self.cas_preview_gen);
        let cancel_fn = move || gen_ref.load(Ordering::Relaxed) != my_gen;
        let ctl = photocraft_raster::Interrupt::cancel_only(&cancel_fn);

        let carved = match photocraft_algo::seam::carve_with(
            work_w,
            work_h,
            4,
            &work_rgba,
            protect_opt.as_deref(),
            new_w,
            new_h,
            &ctl,
        ) {
            Ok(v) => v,
            Err(_) => return Ok(()),
        };

        if self.cas_preview_gen.load(Ordering::Relaxed) != my_gen {
            return Ok(());
        }

        let blended = if amt < 0.999 {
            let lin = photocraft_algo::seam::resize_bilinear(work_w, work_h, 4, &work_rgba, new_w, new_h);
            let inv = 1.0 - amt;
            carved
                .iter()
                .zip(lin.iter())
                .map(|(&c, &l)| c * amt + l * inv)
                .collect::<Vec<f32>>()
        } else {
            carved
        };

        let dst_w = ((rw as f32 * sx / 100.0).round() as usize).max(1);
        let dst_h = ((rh as f32 * sy / 100.0).round() as usize).max(1);
        let upscaled = if new_w == dst_w && new_h == dst_h {
            blended
        } else {
            photocraft_algo::seam::resize_bilinear(new_w, new_h, 4, &blended, dst_w, dst_h)
        };

        let mut u8_buf = Vec::with_capacity(dst_w * dst_h * 4);
        for &v in &upscaled {
            u8_buf.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
        let out_rect = Rect::new(
            region.x0,
            region.y0,
            region.x0 + dst_w as i32,
            region.y0 + dst_h as i32,
        );
        let out_surf = Surface::from_interleaved(fmt, out_rect, &u8_buf);

        let mut guard = self.core.lock();
        if self.cas_preview_gen.load(Ordering::Relaxed) != my_gen {
            return Ok(());
        }
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            if proxy.session_uid == session_uid {
                write_proxy_target_surface(proxy, target_layer, all_layers, out_surf, "CAS Preview");
                proxy.selection_only = false;
                guard.mark_proxy_frame_dirty();
            }
        }
        Ok(())
    }

    pub fn apply_content_aware_scale_pro(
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
        guard.clear_proxy_preview();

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
                "scaleX": safe_clamp_f32(scale_x, 40.0, 200.0, 100.0) as f64,
                "scaleY": safe_clamp_f32(scale_y, 40.0, 200.0, 100.0) as f64,
                "amount": safe_clamp_f32(amount, 0.0, 100.0, 0.0) as f64,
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
                .or_else(|| {
                    resolve_editable_pixel_layer_with_adj_fallback(ds.doc(), prev)
                        .ok()
                        .map(|tid| {
                            let lck = ds.doc().layer(tid).is_some_and(|l| l.locks.pixels);
                            (tid, lck)
                        })
                })
                .ok_or_else(|| EngineError::CommandFailed { detail: "Ölçeklenecek katman bulunamadı".into() })?;
            (prev, id, locked)
        };
        let before_past_unlock = history_past_len(&guard.session);
        let _ = was_locked;
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past_unlock)?;
        let has_protect = paint_cas_protect_channel(&mut guard.session, &protect_strokes, 1.0);
        let mut params = json!({
            "scaleX": safe_clamp_f32(scale_x, 40.0, 200.0, 100.0) as f64,
            "scaleY": safe_clamp_f32(scale_y, 40.0, 200.0, 100.0) as f64,
            "amount": safe_clamp_f32(amount, 0.0, 100.0, 0.0) as f64,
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
        let mut relock_err = None;
        if was_locked {
            if let Err(e) = guard.session.execute("layer.setProps", json!({ "layer": target_id.0, "locks": { "pixels": true } })) {
                relock_err = Some(e);
            }
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            if was_locked { rollback_history_to(&mut guard.session, before_past_unlock); }
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Some(e) = relock_err {
            rollback_history_to(&mut guard.session, before_past_unlock);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if was_locked {
            collapse_history_since(&mut guard.session, before_past_unlock, None);
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_perspective_warp_pro(
        &self,
        src_flat: Vec<f32>,
        dst_flat: Vec<f32>,
        straighten: String,
    ) -> Result<(), EngineError> {
        let _src_doc = parse_quad_flat(&src_flat, 1.0)
            .filter(validate_quad_corners)
            .ok_or_else(|| EngineError::InvalidParams {
                detail: "degenerate_perspective_quad".into(),
            })?;
        let _dst_doc = parse_quad_flat(&dst_flat, 1.0)
            .filter(validate_quad_corners)
            .ok_or_else(|| EngineError::InvalidParams {
                detail: "degenerate_perspective_quad".into(),
            })?;
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        let primary_target = if all_layers {
            None
        } else {
            guard.session.active().and_then(|ds| {
                find_primary_photo_raster_layer(ds.doc(), ds.active_layer())
                    .map(|(id, _)| id)
                    .or_else(|| resolve_editable_pixel_layer_with_adj_fallback(ds.doc(), ds.active_layer()).ok())
            })
        };
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let scale = f64::from(proxy.scale.clamp(0.05, 1.0));
        let src = parse_quad_flat(&src_flat, scale).ok_or_else(|| EngineError::InvalidParams {
            detail: "degenerate_perspective_quad".into(),
        })?;
        let dst = parse_quad_flat(&dst_flat, scale).ok_or_else(|| EngineError::InvalidParams {
            detail: "degenerate_perspective_quad".into(),
        })?;
        let mut params = json!({
            "planes": [{ "src": src, "dst": dst }],
            "interpolation": "bilinear"
        });
        match straighten.trim() {
            "horizontal" | "vertical" | "auto" => {
                params["straighten"] = json!(straighten.trim());
            }
            _ => {}
        }
        let mut ps = prepare_proxy_session_for_target(
            proxy,
            primary_target.or(active_id),
            all_layers,
            !all_layers,
        );
        if all_layers {
            let targets = ps
                .active()
                .map(|ds| collect_visible_content_layers(ds.doc()))
                .unwrap_or_default();
            for lid in targets {
                execute_single_layer_filter_with_fallback(
                    &mut ps,
                    lid,
                    "edit.perspectiveWarp",
                    params.clone(),
                )?;
            }
        } else if let Some(target_id) = primary_target.or(active_id) {
            execute_single_layer_filter_with_fallback(
                &mut ps,
                target_id,
                "edit.perspectiveWarp",
                params,
            )?;
        } else {
            auto_unlock_background_if_active(&mut ps);
            ps.execute("edit.perspectiveWarp", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_perspective_warp_pro(
        &self,
        src_flat: Vec<f32>,
        dst_flat: Vec<f32>,
        straighten: String,
    ) -> Result<DocumentInfo, EngineError> {
        let src = parse_quad_flat(&src_flat, 1.0)
            .filter(validate_quad_corners)
            .ok_or_else(|| EngineError::InvalidParams {
                detail: "degenerate_perspective_quad".into(),
            })?;
        let dst = parse_quad_flat(&dst_flat, 1.0)
            .filter(validate_quad_corners)
            .ok_or_else(|| EngineError::InvalidParams {
                detail: "degenerate_perspective_quad".into(),
            })?;
        let mut params = json!({
            "planes": [{ "src": src, "dst": dst }],
            "interpolation": "bicubic"
        });
        match straighten.trim() {
            "horizontal" | "vertical" | "auto" => {
                params["straighten"] = json!(straighten.trim());
            }
            _ => {}
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        let all_layers = guard.effect_target_all_layers;
        let before_past = history_past_len(&guard.session);
        if all_layers {
            let (prev_active, targets) = {
                let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                (ds.active_layer(), collect_visible_content_layers(ds.doc()))
            };
            if targets.is_empty() {
                return Err(EngineError::CommandFailed {
                    detail: "Perspektif bükme uygulanacak görünür katman bulunamadı".into(),
                });
            }
            let mut loop_err: Option<EngineError> = None;
            for lid in targets {
                if let Err(e) = execute_single_layer_filter_with_fallback(
                    &mut guard.session,
                    lid,
                    "edit.perspectiveWarp",
                    params.clone(),
                ) {
                    loop_err = Some(e);
                    break;
                }
            }
            if let Some(e) = loop_err {
                rollback_history_to(&mut guard.session, before_past);
                guard.session.set_active_layer(prev_active);
                return Err(e);
            }
            guard.session.set_active_layer(prev_active);
            collapse_history_since(&mut guard.session, before_past, Some("Perspektif Bükme"));
            guard.mark_full_dirty();
            return self.info_from_locked(&guard);
        }
        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let active_content = prev.and_then(|id| {
                ds.doc().layer(id).and_then(|l| {
                    if matches!(
                        l.content,
                        LayerContent::Raster(_)
                            | LayerContent::Smart(_)
                            | LayerContent::Shape(_)
                            | LayerContent::Text(_)
                    ) {
                        Some((id, l.locks.pixels))
                    } else {
                        None
                    }
                })
            });
            let (id, locked) = active_content
                .or_else(|| find_primary_photo_raster_layer(ds.doc(), prev))
                .or_else(|| {
                    resolve_editable_pixel_layer_with_adj_fallback(ds.doc(), prev)
                        .ok()
                        .map(|tid| {
                            let lck = ds.doc().layer(tid).is_some_and(|l| l.locks.pixels);
                            (tid, lck)
                        })
                })
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Perspektif bükme uygulanacak katman bulunamadı".into(),
                })?;
            (prev, id, locked)
        };
        ensure_paint_target_unlocked_locked(&mut guard.session, target_id, before_past)?;
        let res = execute_single_layer_filter_with_fallback(
            &mut guard.session,
            target_id,
            "edit.perspectiveWarp",
            params,
        );
        let mut relock_err = None;
        if was_locked {
            if let Err(e) = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": true } }),
            ) {
                relock_err = Some(e);
            }
        }
        if prev_active.is_some() {
            guard.session.set_active_layer(prev_active);
        }
        if let Err(e) = res {
            rollback_history_to(&mut guard.session, before_past);
            return Err(e);
        }
        if let Some(e) = relock_err {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if history_past_len(&guard.session) > before_past + 1 {
            collapse_history_since(&mut guard.session, before_past, Some("Perspektif Bükme"));
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }
}

fn parse_quad_flat(flat: &[f32], scale: f64) -> Option<[[f64; 2]; 4]> {
    if flat.len() != 8 || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let mut out = [[0.0f64; 2]; 4];
    for i in 0..4 {
        let x = f64::from(flat[i * 2]) * scale;
        let y = f64::from(flat[i * 2 + 1]) * scale;
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        out[i] = [x, y];
    }
    Some(out)
}

fn validate_quad_corners(corners: &[[f64; 2]; 4]) -> bool {
    for p in corners {
        if !p[0].is_finite() || !p[1].is_finite() {
            return false;
        }
    }
    let mut sign = 0.0f64;
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        let c = corners[(i + 2) % 4];
        let abx = b[0] - a[0];
        let aby = b[1] - a[1];
        let bcx = c[0] - b[0];
        let bcy = c[1] - b[1];
        let cross = abx * bcy - aby * bcx;
        if !cross.is_finite() || cross.abs() < 32.0 {
            return false;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}
