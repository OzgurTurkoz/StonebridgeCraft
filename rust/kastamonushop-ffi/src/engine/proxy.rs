use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_PROXY_SESSION_UID: AtomicU64 = AtomicU64::new(1);
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use photocraft_algo::liquify::ProxyImage as LiquifyProxyImage;
use serde_json::{Value, json};
use super::{EngineCore, KastamonuEngine};
use super::types::{DocumentInfo, EngineError, LayerThumbnail, LiveAdjustmentSession, LiveFilterSession, ProxyPreviewSession};
use super::helpers::{auto_unlock_background_if_active, collapse_history_since, collect_visible_content_layers, exact_layer_bounds_locked, find_primary_photo_raster_layer, flatten_to_surface, history_past_len, normalize_sampler_size, render_layer_thumbnail_from_region, resolve_editable_pixel_layer_with_adj_fallback, rollback_history_to, safe_clamp_f32, safe_f32};

/// Ensures a 512px alpha- & layer-preserving ProxyPreviewSession exists on `guard`.
/// If `undo()`, `redo()`, or another action cleared `proxy_preview`, this rebuilds it
/// seamlessly on the fly so active slider panels NEVER freeze or stop responding.
pub(super) fn sync_layer_props_to_active_previews_locked(guard: &mut EngineCore, layer_id: LayerId) {
    let (visible, opacity, fill_opacity, blend, locks, active_id) = {
        let Some(ds) = guard.session.active() else {
            return;
        };
        let Some(l) = ds.doc().layer(layer_id) else {
            return;
        };
        (
            l.visible,
            l.opacity,
            l.fill_opacity,
            l.blend,
            l.locks.clone(),
            ds.active_layer(),
        )
    };

    if let Some(proxy) = guard.proxy_preview.as_mut() {
        if let Some(bl) = Arc::make_mut(&mut proxy.base_doc).layer_mut(layer_id) {
            bl.visible = visible;
            bl.opacity = opacity;
            bl.fill_opacity = fill_opacity;
            bl.blend = blend;
            bl.locks = locks.clone();
        }
        proxy.tilt_base_rgba = None;
        proxy.clarity_blur_cache = None;
        proxy.mesh_warp_base_cache = None;

        let updated_in_place = proxy
            .session
            .active_mut()
            .and_then(|ds| {
                let doc = Arc::make_mut(ds.doc_mut());
                doc.layer_mut(layer_id).map(|pl| {
                    pl.visible = visible;
                    pl.opacity = opacity;
                    pl.fill_opacity = fill_opacity;
                    pl.blend = blend;
                    pl.locks = locks.clone();
                })
            })
            .is_some();

        if !updated_in_place {
            let cur_active = proxy
                .session
                .active()
                .and_then(|ds| ds.active_layer())
                .or(active_id);
            let mut ps = Session::new();
            ps.add_document((*proxy.base_doc).clone(), None);
            ps.set_active(0);
            if let Some(aid) = cur_active {
                ps.set_active_layer(Some(aid));
            }
            proxy.session = ps;
        }
        guard.cached_puppet = None;
        guard.cached_wide_angle = None;
        guard.fs_blur_cache = None;
        guard.proxy_adj_cache = None;
        guard.cached_refine_edge = None;
    }

    if guard.live_liquify.is_some() {
        let is_all = guard
            .live_liquify
            .as_ref()
            .map(|l| l.all_layers)
            .unwrap_or(false);
        if !is_all {
            if let Some(liq) = guard.live_liquify.as_mut() {
                if let Some(ll) = Arc::make_mut(&mut liq.preview_doc).layer_mut(layer_id) {
                    ll.visible = visible;
                    ll.opacity = opacity;
                    ll.fill_opacity = fill_opacity;
                    ll.blend = blend;
                    ll.locks = locks;
                }
            }
        } else {
            let rebuild_info = guard.live_liquify.as_ref().map(|liq| {
                (
                    liq.proxy.w,
                    liq.proxy.h,
                    liq.real_size,
                    liq.bounds,
                    liq.proxy.scale,
                )
            });
            if let Some((pw, ph, real_size, bounds, scale)) = rebuild_info {
                let small_surf_opt = guard.session.active().and_then(|ds| {
                    let doc = ds.doc();
                    if pw as u32 == real_size.0 && ph as u32 == real_size.1 {
                        Some(flatten_to_surface(doc))
                    } else {
                        let mut tmp_s = Session::new();
                        let _ = tmp_s.open_document((**doc).clone(), None);
                        if tmp_s
                            .execute(
                                "image.imageSize",
                                json!({ "width": pw as u32, "height": ph as u32, "resample": "bilinear" }),
                            )
                            .is_err()
                        {
                            return None;
                        }
                        let resized_dims = tmp_s
                            .active()
                            .map(|d| (d.doc().size.width, d.doc().size.height));
                        if resized_dims != Some((pw as u32, ph as u32)) {
                            return None;
                        }
                        tmp_s.active().map(|d| flatten_to_surface(d.doc()))
                    }
                });
                if let Some(small_surf) = small_surf_opt {
                    if let Some(liq) = guard.live_liquify.as_mut() {
                        let mut lp = LiquifyProxyImage::new(
                            &small_surf,
                            Rect::new(0, 0, pw as i32, ph as i32),
                            pw.max(ph),
                        );
                        lp.bounds = bounds;
                        lp.scale = scale;
                        liq.proxy = lp;
                        liq.proxy.render(&liq.field, [0, 0, pw, ph], &mut liq.proxy_rgba);
                        liq.sync_proxy_rect_to_preview_doc([0, 0, pw, ph]);
                    }
                }
            }
        }
    }
}

pub(super) struct CachedProxyBase {
    pub render_generation: u64,
    pub selection_generation: u64,
    pub active_layer: Option<LayerId>,
    pub target_max: u32,
    pub real_size: (u32, u32),
    pub scale: f32,
    pub base_doc: Arc<Document>,
}

pub(super) fn build_downscaled_proxy_session(
    real_doc: &Document,
    active_id: Option<LayerId>,
    effective_max: u32,
) -> Result<(Session, Arc<Document>, f32, u32), EngineError> {
    let real_w = real_doc.size.width.max(1);
    let real_h = real_doc.size.height.max(1);
    let k = real_w.max(real_h).div_ceil(effective_max.max(1)).max(1);

    let (mut ps, scale, target_max) = if k >= 2 && photocraft_compose::proxy::proxy_faithful(real_doc) {
        let proxy_doc = photocraft_compose::proxy::proxy_document(real_doc, k);
        let proxy_w = proxy_doc.size.width.max(1);
        let proxy_h = proxy_doc.size.height.max(1);
        let scale = proxy_w as f32 / real_w as f32;
        let target_max = proxy_w.max(proxy_h);
        let mut ps = Session::new();
        ps.add_document(proxy_doc, None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        (ps, scale, target_max)
    } else {
        let target_max = effective_max.min(real_w.max(real_h));
        let scale = (effective_max as f32 / real_w.max(real_h) as f32).min(1.0);
        let pw = ((real_w as f32 * scale).round() as u32).clamp(1, effective_max);
        let ph = ((real_h as f32 * scale).round() as u32).clamp(1, effective_max);

        let mut ps = Session::new();
        ps.add_document(real_doc.clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        // NOTE: NEVER call layer.flattenImage here — flattening destroys transparent backgrounds by filling solid white!
        if pw < real_w || ph < real_h {
            ps.execute(
                "image.imageSize",
                json!({ "width": pw, "height": ph, "resample": "bilinear" }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            // PhotoCraft's image.imageSize intentionally clears doc.selection (Photoshop behavior #13856).
            // Resample the original selection into the downscaled proxy so Refine Edge, Transform Selection,
            // and Modify Selection live previews work on high-resolution phone photos!
            if let Some(orig_sel) = real_doc.selection.as_ref() {
                let ob = orig_sel.content_bounds();
                if !ob.is_empty() {
                    let mut buf = vec![0.0f32; (pw as usize) * (ph as usize)];
                    let sx_step = real_w as f32 / pw as f32;
                    let sy_step = real_h as f32 / ph as f32;
                    for py in 0..ph {
                        let sy = ((py as f32 + 0.5) * sy_step).floor().clamp(0.0, (real_h - 1) as f32) as i32;
                        let row = (py as usize) * (pw as usize);
                        for px in 0..pw {
                            let sx = ((px as f32 + 0.5) * sx_step).floor().clamp(0.0, (real_w - 1) as f32) as i32;
                            buf[row + px as usize] = orig_sel.sample_channel(sx, sy, 0);
                        }
                    }
                    let mut scaled_sel = Surface::new(PixelFormat::GRAY8);
                    scaled_sel.write_region(Rect::new(0, 0, pw as i32, ph as i32), &buf);
                    if let Some(mut resized_doc) = ps.active().map(|ds| ds.doc().as_ref().clone()) {
                        resized_doc.selection = Some(scaled_sel);
                        let mut ps2 = Session::new();
                        ps2.add_document(resized_doc, None);
                        ps2.set_active(0);
                        if active_id.is_some() {
                            ps2.set_active_layer(active_id);
                        }
                        ps = ps2;
                    }
                }
            }
        }
        (ps, scale, target_max)
    };
    // Unlock pixel locks on proxy clone once so ALL 17+ live proxy filters work on locked Background layers
    if let Some(locked_ids) = ps.active().map(|ds| {
        ds.doc()
            .layers
            .iter()
            .filter(|l| l.locks.pixels)
            .map(|l| l.id.0)
            .collect::<Vec<_>>()
    }) {
        for lid in locked_ids {
            if let Err(e) = ps.execute("layer.setProps", json!({ "layer": lid, "locks": { "pixels": false } })) {
                eprintln!("[build_downscaled_proxy_session] unlock layer {lid} warning: {e}");
            }
        }
    }
    let base_doc = ps
        .active()
        .map(|ds| Arc::clone(ds.doc()))
        .ok_or(EngineError::NoActiveDocument)?;
    Ok((ps, base_doc, scale, target_max))
}

pub(super) fn commit_prewarm_cache_if_fresh_locked(
    guard: &mut EngineCore,
    candidate: CachedProxyBase,
) -> bool {
    if guard.render_generation == candidate.render_generation
        && guard.selection_generation == candidate.selection_generation
        && guard.proxy_preview.is_none()
    {
        guard.cached_proxy_base = Some(candidate);
        true
    } else {
        false
    }
}

pub(super) fn proxy_standard_cap(proxy_max_dim: u32) -> u32 {
    proxy_max_dim.clamp(320, 4096)
}

pub(super) fn proxy_heavy_cap(proxy_max_dim: u32) -> u32 {
    let user_cap = proxy_standard_cap(proxy_max_dim);
    if user_cap >= 3072 {
        2048
    } else if user_cap >= 1792 {
        1280
    } else {
        ((user_cap.saturating_mul(3)) / 4).clamp(384, 960)
    }
}

pub(super) fn ensure_proxy_preview_locked(guard: &mut EngineCore) -> Result<(), EngineError> {
    let cap = proxy_standard_cap(guard.proxy_max_dim);
    ensure_proxy_preview_sized_locked(guard, cap)
}

pub(super) fn ensure_proxy_preview_heavy_locked(guard: &mut EngineCore) -> Result<(), EngineError> {
    let cap = proxy_heavy_cap(guard.proxy_max_dim);
    ensure_proxy_preview_sized_locked(guard, cap)
}

pub(super) fn ensure_proxy_preview_sized_locked(guard: &mut EngineCore, max_proxy: u32) -> Result<(), EngineError> {
    let user_cap = proxy_standard_cap(guard.proxy_max_dim);
    let effective_max = max_proxy.clamp(320, user_cap);
    let (real_doc, active_id) = {
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        (Arc::clone(ds.doc()), ds.active_layer())
    };
    let real_w = real_doc.size.width.max(1);
    let real_h = real_doc.size.height.max(1);
    let k = real_w.max(real_h).div_ceil(effective_max.max(1)).max(1);
    let target_max = if k >= 2 && photocraft_compose::proxy::proxy_faithful(&real_doc) {
        real_w.div_ceil(k).max(real_h.div_ceil(k))
    } else {
        effective_max.min(real_w.max(real_h))
    };
    if let Some(ref p) = guard.proxy_preview {
        let cur_max = p.base_doc.size.width.max(p.base_doc.size.height);
        if cur_max == target_max || (cur_max <= target_max && cur_max + 2 >= target_max) {
            return Ok(());
        }
        guard.clear_proxy_preview();
    }
    if let Some(ref cache) = guard.cached_proxy_base {
        if cache.render_generation == guard.render_generation
            && cache.selection_generation == guard.selection_generation
            && cache.active_layer == active_id
            && cache.real_size == (real_w, real_h)
            && (cache.target_max == target_max
                || (cache.target_max <= target_max && cache.target_max + 2 >= target_max))
        {
            let base_doc = Arc::clone(&cache.base_doc);
            let scale = cache.scale;
            let mut ps = Session::new();
            ps.add_document((*base_doc).clone(), None);
            ps.set_active(0);
            if active_id.is_some() {
                ps.set_active_layer(active_id);
            }
            guard.cached_puppet = None;
            guard.cached_wide_angle = None;
            guard.fs_blur_cache = None;
            guard.proxy_adj_cache = None;
            guard.cached_refine_edge = None;
            guard.proxy_preview = Some(ProxyPreviewSession {
                session_uid: NEXT_PROXY_SESSION_UID.fetch_add(1, Ordering::Relaxed),
                base_generation: guard.render_generation,
                base_doc,
                session: ps,
                scale,
                real_size: (real_w, real_h),
                selection_only: false,
                tilt_base_rgba: None,
                clarity_blur_cache: None,
                mesh_warp_base_cache: None,
                camera_raw_base_px: None,
                cas_base_cache: None,
            });
            return Ok(());
        }
    }
    let (ps, base_doc, scale, built_target_max) =
        build_downscaled_proxy_session(&real_doc, active_id, effective_max)?;
    guard.cached_proxy_base = Some(CachedProxyBase {
        render_generation: guard.render_generation,
        selection_generation: guard.selection_generation,
        active_layer: active_id,
        target_max: built_target_max,
        real_size: (real_w, real_h),
        scale,
        base_doc: Arc::clone(&base_doc),
    });
    guard.cached_puppet = None;
    guard.cached_wide_angle = None;
    guard.fs_blur_cache = None;
    guard.proxy_adj_cache = None;
    guard.cached_refine_edge = None;
    guard.proxy_preview = Some(ProxyPreviewSession {
        session_uid: NEXT_PROXY_SESSION_UID.fetch_add(1, Ordering::Relaxed),
        base_generation: guard.render_generation,
        base_doc,
        session: ps,
        scale,
        real_size: (real_w, real_h),
        selection_only: false,
        tilt_base_rgba: None,
        clarity_blur_cache: None,
        mesh_warp_base_cache: None,
        camera_raw_base_px: None,
        cas_base_cache: None,
    });
    Ok(())
}

pub(super) fn prepare_proxy_session_for_target(
    proxy: &ProxyPreviewSession,
    active_id: Option<LayerId>,
    all_layers: bool,
    for_adjustment_layer: bool,
) -> Session {
    let mut ps = Session::new();
    ps.add_document((*proxy.base_doc).clone(), None);
    ps.set_active(0);
    if all_layers {
        if let Some(top_id) = ps.active().and_then(|ds| ds.doc().layers.last().map(|l| l.id)) {
            ps.set_active_layer(Some(top_id));
        }
    } else {
        if let Some(aid) = active_id {
            let target_aid = if !for_adjustment_layer {
                ps.active()
                    .and_then(|ds| {
                        let doc = ds.doc();
                        if doc.layer(aid).is_some_and(|l| matches!(l.content, LayerContent::Adjustment(_))) {
                            resolve_editable_pixel_layer_with_adj_fallback(doc, Some(aid)).ok()
                        } else {
                            Some(aid)
                        }
                    })
                    .unwrap_or(aid)
            } else {
                aid
            };
            ps.set_active_layer(Some(target_aid));
        }
        if !for_adjustment_layer {
            let needs_rasterize = ps
                .active()
                .and_then(|ds| {
                    let lid = ds.active_layer()?;
                    ds.doc().layer(lid).map(|l| {
                        matches!(
                            l.content,
                            LayerContent::Smart(_) | LayerContent::Text(_) | LayerContent::Shape(_)
                        )
                    })
                })
                .unwrap_or(false);
            if needs_rasterize {
                let _ = ps.execute("layer.rasterize.layer", json!({}));
            }
        }
    }
    ps
}

pub(super) fn apply_adjustment_clipping_if_single(session: &mut Session, all_layers: bool) {
    if !all_layers {
        let has_layer_below = session
            .active()
            .and_then(|ds| {
                let lid = ds.active_layer()?;
                ds.doc()
                    .layers
                    .iter()
                    .position(|l| l.id == lid)
                    .map(|idx| idx > 0)
            })
            .unwrap_or(false);
        if has_layer_below {
            let _ = session.execute("layer.createClippingMask", json!({}));
        }
    }
}

pub(super) fn prepare_commit_target_for_adjustment(session: &mut Session, all_layers: bool) {
    if all_layers {
        if let Some(top_id) = session.active().and_then(|ds| ds.doc().layers.last().map(|l| l.id)) {
            session.set_active_layer(Some(top_id));
        }
    }
}

pub(super) fn prepare_commit_targets_for_filter(
    session: &mut Session,
    all_layers: bool,
    require_raster: bool,
) -> Result<Vec<LayerId>, EngineError> {
    let targets = if all_layers {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let list = collect_visible_content_layers(ds.doc());
        if list.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "İşlem uygulanacak görünür katman bulunamadı".into(),
            });
        }
        list
    } else {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        vec![resolve_editable_pixel_layer_with_adj_fallback(ds.doc(), ds.active_layer())?]
    };
    if require_raster {
        for &lid in &targets {
            session.set_active_layer(Some(lid));
            auto_unlock_background_if_active(session);
            let needs_rasterize = session
                .active()
                .and_then(|ds| {
                    ds.doc().layer(lid).map(|l| {
                        matches!(
                            l.content,
                            LayerContent::Smart(_) | LayerContent::Text(_) | LayerContent::Shape(_)
                        )
                    })
                })
                .unwrap_or(false);
            if needs_rasterize {
                session
                    .execute("layer.rasterize.layer", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        }
    }
    Ok(targets)
}

pub(super) fn extract_proxy_target_rgba(
    proxy: &ProxyPreviewSession,
    active_id: Option<LayerId>,
    all_layers: bool,
) -> (usize, usize, Vec<[f32; 4]>) {
    let w = proxy.base_doc.size.width.max(1) as usize;
    let h = proxy.base_doc.size.height.max(1) as usize;
    let ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
    if !all_layers {
        if let Some(ds) = ps.active() {
            if let Some(tid) = ds.active_layer() {
                if let Some(layer) = ds.doc().layer(tid) {
                    if let LayerContent::Raster(ref surf) = layer.content {
                        let mut px = vec![[0.0f32; 4]; w * h];
                        for y in 0..h {
                            let row = y * w;
                            for x in 0..w {
                                px[row + x] = surf.rgba(x as i32, y as i32);
                            }
                        }
                        return (w, h, px);
                    }
                }
            }
        }
    }
    let flat = ps
        .active()
        .map(|ds| photocraft_compose::flatten(ds.doc()))
        .unwrap_or_else(|| photocraft_compose::flatten(&proxy.base_doc));
    let mut base_px = flat.px.clone();
    base_px.resize(w * h, [0.0f32; 4]);
    (w, h, base_px)
}

pub(super) fn write_proxy_target_surface(
    proxy: &mut ProxyPreviewSession,
    active_id: Option<LayerId>,
    all_layers: bool,
    surf: Surface,
    label: &str,
) {
    let can_update_in_place = if let Some(ds) = proxy.session.active() {
        if all_layers {
            ds.doc().layers.len() == 1
                && ds.doc().layers[0].name == label
                && matches!(ds.doc().layers[0].content, LayerContent::Raster(_))
        } else if let Some(aid) = active_id {
            ds.active_layer() == Some(aid)
                && ds.doc().layers.len() == proxy.base_doc.layers.len()
                && ds.doc().layer(aid).is_some()
        } else {
            false
        }
    } else {
        false
    };

    if can_update_in_place {
        if let Some(ds) = proxy.session.active_mut() {
            let doc = Arc::make_mut(ds.doc_mut());
            if all_layers {
                if let Some(first) = doc.layers.first_mut() {
                    first.content = LayerContent::Raster(surf);
                }
            } else if let Some(aid) = active_id {
                if let Some(layer) = doc.layer_mut(aid) {
                    layer.content = LayerContent::Raster(surf);
                }
            }
            return;
        }
    }

    let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
    if let Some(ds) = ps.active_mut() {
        let tid = ds.active_layer();
        let doc = Arc::make_mut(ds.doc_mut());
        if all_layers {
            doc.layers.clear();
            doc.layers.push(Layer::new(label, LayerContent::Raster(surf)));
        } else if let Some(id) = tid {
            if let Some(layer) = doc.layer_mut(id) {
                layer.content = LayerContent::Raster(surf);
            }
        }
    }
    proxy.session = ps;
}

pub(super) fn warp_surface_fast_triangles(
    src: &Surface,
    src_rect: Rect,
    map: impl Fn(f64, f64) -> (f64, f64),
    grid_steps: usize,
    interp: photocraft_algo::transform::Interp,
) -> Surface {
    if src_rect.is_empty() || grid_steps == 0 {
        return src.clone();
    }
    let n = grid_steps.clamp(4, 48);
    let stride = n + 1;
    let x0 = src_rect.x0 as f64;
    let y0 = src_rect.y0 as f64;
    let w = (src_rect.x1 - src_rect.x0) as f64;
    let h = (src_rect.y1 - src_rect.y0) as f64;
    let mut verts = Vec::with_capacity(stride * stride);
    for r in 0..=n {
        let v = r as f64 / n as f64;
        let sy = y0 + h * v;
        for c in 0..=n {
            let u = c as f64 / n as f64;
            let sx = x0 + w * u;
            let (dx, dy) = map(sx, sy);
            let dx = if dx.is_finite() { dx } else { sx };
            let dy = if dy.is_finite() { dy } else { sy };
            verts.push(([dx, dy], [sx, sy]));
        }
    }
    let mut tris = Vec::with_capacity(n * n * 2);
    for r in 0..n {
        for c in 0..n {
            let i00 = r * stride + c;
            let i10 = i00 + 1;
            let i01 = i00 + stride;
            let i11 = i01 + 1;
            tris.push([i00, i10, i11]);
            tris.push([i00, i11, i01]);
        }
    }
    photocraft_algo::warp::warp_triangles(src, src_rect, &verts, &tris, interp)
}

pub(super) fn execute_single_layer_filter_with_fallback(
    session: &mut Session,
    lid: LayerId,
    cmd: &str,
    params: Value,
) -> Result<(), EngineError> {
    session.set_active_layer(Some(lid));
    auto_unlock_background_if_active(session);
    let first_err = match session.execute(cmd, params.clone()) {
        Ok(_) => return Ok(()),
        Err(e) => e,
    };
    let (is_text_or_shape, is_smart) = session
        .active()
        .and_then(|ds| {
            ds.doc().layer(lid).map(|l| (
                matches!(l.content, LayerContent::Text(_) | LayerContent::Shape(_)),
                matches!(l.content, LayerContent::Smart(_)),
            ))
        })
        .unwrap_or((false, false));

    if !is_text_or_shape && !is_smart {
        return Err(EngineError::CommandFailed { detail: first_err.to_string() });
    }

    if is_text_or_shape {
        let step_past = history_past_len(session);
        if session
            .execute("layer.smartObjects.convertToSmartObject", json!({}))
            .is_ok()
        {
            if session.execute(cmd, params.clone()).is_ok() {
                return Ok(());
            }
            rollback_history_to(session, step_past);
            session.set_active_layer(Some(lid));
        }
    }

    let step_past = history_past_len(session);
    if let Err(e_rast) = session.execute("layer.rasterize.layer", json!({})) {
        rollback_history_to(session, step_past);
        return Err(EngineError::CommandFailed { detail: e_rast.to_string() });
    }
    match session.execute(cmd, params) {
        Ok(_) => Ok(()),
        Err(e2) => {
            rollback_history_to(session, step_past);
            Err(EngineError::CommandFailed { detail: e2.to_string() })
        }
    }
}

pub(super) fn execute_filter_cmd_with_target(
    session: &mut Session,
    all_layers: bool,
    cmd: &str,
    params: Value,
    history_label: Option<&str>,
) -> Result<(), EngineError> {
    execute_filter_cmd_with_target_and_fade(session, all_layers, cmd, params, None, history_label)
}

pub(super) fn execute_filter_cmd_with_target_and_fade(
    session: &mut Session,
    all_layers: bool,
    cmd: &str,
    params: Value,
    fade_opacity_pct: Option<f32>,
    history_label: Option<&str>,
) -> Result<(), EngineError> {
    let before_past = history_past_len(session);
    if all_layers {
        let prev_active = session.active().and_then(|ds| ds.active_layer());
        let targets = {
            let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
            collect_visible_content_layers(ds.doc())
        };
        if targets.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "İşlem uygulanacak görünür katman bulunamadı".into(),
            });
        }
        for lid in targets {
            if let Err(e) = execute_single_layer_filter_with_fallback(session, lid, cmd, params.clone()) {
                rollback_history_to(session, before_past);
                session.set_active_layer(prev_active);
                return Err(e);
            }
            if let Some(op) = fade_opacity_pct {
                if let Err(e) = session.execute("edit.fade", json!({ "opacity": f64::from(op), "mode": "normal" })) {
                    rollback_history_to(session, before_past);
                    session.set_active_layer(prev_active);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
            }
        }
        session.set_active_layer(prev_active);
        collapse_history_since(session, before_past, history_label);
        return Ok(());
    }
    let aid = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        resolve_editable_pixel_layer_with_adj_fallback(ds.doc(), ds.active_layer())?
    };
    match execute_single_layer_filter_with_fallback(session, aid, cmd, params) {
        Ok(()) => {
            if let Some(op) = fade_opacity_pct {
                if let Err(e) = session.execute("edit.fade", json!({ "opacity": f64::from(op), "mode": "normal" })) {
                    rollback_history_to(session, before_past);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
            }
            collapse_history_since(session, before_past, history_label);
            Ok(())
        }
        Err(e) => {
            rollback_history_to(session, before_past);
            Err(e)
        }
    }
}

#[uniffi::export]
impl KastamonuEngine {
    /// Starts a 60 FPS exact-parity alpha- & layer-preserving Proxy Preview (~512px) so EVERY PhotoCraft
    /// adjustment and filter preserves transparency, layers, and selection masks identically to `Uygula`.
    /// v4.0.8: Lock-split proxy prewarm — snapshots `Arc<Document>` under a sub-0.02ms lock,
    /// runs `build_downscaled_proxy_session` completely unlocked so UI hit-tests/strokes never stall,
    /// then commits to `cached_proxy_base` only if the document revision has not advanced.
    pub fn prewarm_proxy_cache(&self) {
        let (real_doc, active_id, snap_gen, snap_sel_gen, effective_max, real_size) = {
            let guard = self.core.lock();
            if guard.proxy_preview.is_some() {
                return;
            }
            let Some(ds) = guard.session.active() else {
                return;
            };
            let real_doc = Arc::clone(ds.doc());
            let active_id = ds.active_layer();
            let real_w = real_doc.size.width.max(1);
            let real_h = real_doc.size.height.max(1);
            let effective_max = proxy_standard_cap(guard.proxy_max_dim);
            let target_max = effective_max.min(real_w.max(real_h));
            if let Some(ref cache) = guard.cached_proxy_base {
                if cache.render_generation == guard.render_generation
                    && cache.selection_generation == guard.selection_generation
                    && cache.active_layer == active_id
                    && cache.real_size == (real_w, real_h)
                    && (cache.target_max == target_max
                        || (cache.target_max <= target_max && cache.target_max + 2 >= target_max))
                {
                    return;
                }
            }
            (
                real_doc,
                active_id,
                guard.render_generation,
                guard.selection_generation,
                effective_max,
                (real_w, real_h),
            )
        };

        let (_, base_doc, scale, target_max) =
            match build_downscaled_proxy_session(&real_doc, active_id, effective_max) {
                Ok(built) => built,
                Err(e) => {
                    eprintln!("[prewarm_proxy_cache] skipped: {e}");
                    return;
                }
            };

        let mut guard = self.core.lock();
        let _committed = commit_prewarm_cache_if_fresh_locked(
            &mut guard,
            CachedProxyBase {
                render_generation: snap_gen,
                selection_generation: snap_sel_gen,
                active_layer: active_id,
                target_max,
                real_size,
                scale,
                base_doc,
            },
        );
    }

    pub fn begin_proxy_preview(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    /// Resets the live proxy preview back to its clean untouched `base_doc` (used by Reset / Sıfırla).
    pub fn reset_proxy_preview(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        ensure_proxy_preview_locked(&mut guard)?;
        if let Some(proxy) = guard.proxy_preview.as_mut() {
            let mut ps = Session::new();
            ps.add_document((*proxy.base_doc).clone(), None);
            ps.set_active(0);
            if active_id.is_some() {
                ps.set_active_layer(active_id);
            }
            proxy.session = ps;
        }
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    /// Starts a 60 FPS multi-layer Proxy Preview (~512px WITHOUT flattening) so Layer Styles (`fx`)
    /// and future per-layer tools preview 100% live and identically to `Uygula` in 2-4ms.
    pub fn begin_layer_proxy_preview(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.live_dab = None;
        guard.live_clone = None;
        guard.dismiss_compare();
        let (real_doc, active_id) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (Arc::clone(ds.doc()), ds.active_layer())
        };
        let real_w = real_doc.size.width.max(1);
        let real_h = real_doc.size.height.max(1);
        let max_proxy = 1024u32;
        let scale = (max_proxy as f32 / real_w.max(real_h) as f32).min(1.0);
        let pw = ((real_w as f32 * scale).round() as u32).clamp(1, max_proxy);
        let ph = ((real_h as f32 * scale).round() as u32).clamp(1, max_proxy);

        let mut ps = Session::new();
        ps.add_document((*real_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        if pw < real_w || ph < real_h {
            ps.execute(
                "image.imageSize",
                json!({ "width": pw, "height": ph, "resample": "bilinear" }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        // Unlock pixel locks on proxy clone once so ALL 17+ live proxy filters work on locked Background layers
        if let Some(locked_ids) = ps.active().map(|ds| {
            ds.doc().layers.iter().filter(|l| l.locks.pixels).map(|l| l.id.0).collect::<Vec<_>>()
        }) {
            for lid in locked_ids {
                let _ = ps.execute("layer.setProps", json!({ "layer": lid, "locks": { "pixels": false } }));
            }
        }
        let base_doc = ps
            .active()
            .map(|ds| Arc::clone(ds.doc()))
            .ok_or(EngineError::NoActiveDocument)?;
        guard.cached_puppet = None;
        guard.cached_wide_angle = None;
        guard.fs_blur_cache = None;
        guard.proxy_adj_cache = None;
        guard.cached_refine_edge = None;
        guard.proxy_preview = Some(ProxyPreviewSession {
            session_uid: NEXT_PROXY_SESSION_UID.fetch_add(1, Ordering::Relaxed),
            base_generation: guard.render_generation,
            base_doc,
            session: ps,
            scale,
            real_size: (real_w, real_h),
            selection_only: false,
            tilt_base_rgba: None,
            clarity_blur_cache: None,
            mesh_warp_base_cache: None,
            camera_raw_base_px: None,
            cas_base_cache: None,
        });
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    /// 60 FPS Proxy Preview for PhotoCraft's native Camera Raw develop pipeline
    /// (Exposure, Shadows, Highlights, Vibrance, Temperature, Tint, Clarity, Dehaze).
    /// Attempts Vulkan GPU `CameraRawDevelop` first (releasing `self.core` lock before GPU access)
    /// and automatically falls back to CPU `filter.cameraRaw` when unsupported, headless, or masked.
    pub fn update_proxy_camera_light(
        &self,
        exposure: f32,
        shadows: f32,
        highlights: f32,
        vibrance: f32,
        temperature: f32,
        tint: f32,
        clarity: f32,
        dehaze: f32,
    ) -> Result<(), EngineError> {
        let params = json!({
            "exposure": safe_clamp_f32(exposure, -5.0, 5.0, 0.0) as f64,
            "shadows": safe_clamp_f32(shadows, -100.0, 100.0, 0.0) as f64,
            "highlights": safe_clamp_f32(highlights, -100.0, 100.0, 0.0) as f64,
            "vibrance": safe_clamp_f32(vibrance, -100.0, 100.0, 0.0) as f64,
            "temperature": safe_clamp_f32(temperature, -100.0, 100.0, 0.0) as f64,
            "tint": safe_clamp_f32(tint, -100.0, 100.0, 0.0) as f64,
            "clarity": safe_clamp_f32(clarity, -100.0, 100.0, 0.0) as f64,
            "dehaze": safe_clamp_f32(dehaze, -100.0, 100.0, 0.0) as f64
        });
        run_proxy_camera_raw_gpu_or_cpu(self, params, true)
    }

    /// Commits PhotoCraft's native Camera Raw develop pipeline once on the active photo layer.
    pub fn apply_camera_light(
        &self,
        exposure: f32,
        shadows: f32,
        highlights: f32,
        vibrance: f32,
        temperature: f32,
        tint: f32,
        clarity: f32,
        dehaze: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = json!({
            "exposure": safe_clamp_f32(exposure, -5.0, 5.0, 0.0) as f64,
            "shadows": safe_clamp_f32(shadows, -100.0, 100.0, 0.0) as f64,
            "highlights": safe_clamp_f32(highlights, -100.0, 100.0, 0.0) as f64,
            "vibrance": safe_clamp_f32(vibrance, -100.0, 100.0, 0.0) as f64,
            "temperature": safe_clamp_f32(temperature, -100.0, 100.0, 0.0) as f64,
            "tint": safe_clamp_f32(tint, -100.0, 100.0, 0.0) as f64,
            "clarity": safe_clamp_f32(clarity, -100.0, 100.0, 0.0) as f64,
            "dehaze": safe_clamp_f32(dehaze, -100.0, 100.0, 0.0) as f64
        });
        execute_filter_cmd_with_target(&mut guard.session, all_layers, "filter.cameraRaw", params, Some("Kamera Işık"))?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn end_proxy_preview(&self) {
        let mut guard = self.core.lock();
        guard.live_text_bounds_doc = None;
        guard.live_text_preview_thumb = None;
        guard.live_text_proxy_layer_id = None;
        guard.live_text_bg_proxy_layer_id = None;
        guard.live_text_hidden_in_proxy = false;
        if guard.clear_proxy_preview() {
            guard.mark_proxy_frame_dirty();
        }
    }

    /// Returns bounds for all visible non-group layers for direct manipulation & Smart Guides.
    /// Sets the live proxy preview max dimension (Yüksek 1280, Orta 768, Düşük 512, Patates 320).
    /// Renders a tiny (e.g. 88px) live thumbnail of the active document with a PhotoCraft filter command applied.
    pub fn render_filter_pro_thumbnail(
        &self,
        cmd_id: String,
        params_json: String,
        max_dim: u32,
    ) -> Result<LayerThumbnail, EngineError> {
        let cap = max_dim.clamp(48, 128);
        let cached_or_real = {
            let guard = self.core.lock();
            if let Some((rgen, ccap, ref tiny)) = guard.cached_filter_thumb_base {
                if rgen == guard.render_generation && ccap == cap {
                    Ok(Arc::clone(tiny))
                } else {
                    let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                    Err((guard.render_generation, Arc::clone(ds.doc())))
                }
            } else {
                let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                Err((guard.render_generation, Arc::clone(ds.doc())))
            }
        };

        let tiny_doc = match cached_or_real {
            Ok(doc) => doc,
            Err((rgen, real_doc)) => {
                let thumb = photocraft_compose::thumbnail_buffer(&real_doc, cap);
                let tw = thumb.rect.width().max(1) as u32;
                let th = thumb.rect.height().max(1) as u32;
                let surf = super::helpers::buffer_to_rgba8_surface(&thumb);
                let mut doc = Document::new(
                    "ThumbBase".to_string(),
                    photocraft_geom::Size::new(tw, th),
                    ColorMode::Rgb,
                    SampleType::U8,
                );
                doc.layers.push(Layer::new("Thumb", LayerContent::Raster(surf)));
                let arc_doc = Arc::new(doc);
                let mut guard = self.core.lock();
                if guard.render_generation == rgen {
                    guard.cached_filter_thumb_base = Some((rgen, cap, Arc::clone(&arc_doc)));
                }
                arc_doc
            }
        };

        let out_doc: Arc<Document> = if !cmd_id.is_empty() && cmd_id != "original" {
            let params: serde_json::Value =
                serde_json::from_str(&params_json).unwrap_or_else(|_| json!({}));
            let mut ps = Session::new();
            ps.add_document((*tiny_doc).clone(), None);
            ps.set_active(0);
            if let Some(lid) = tiny_doc.layers.first().map(|l| l.id) {
                ps.set_active_layer(Some(lid));
            }
            ps.execute(&cmd_id, params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            ps.active()
                .map(|ds| Arc::clone(ds.doc()))
                .ok_or(EngineError::NoActiveDocument)?
        } else {
            tiny_doc
        };

        let cw = out_doc.size.width.max(1);
        let ch = out_doc.size.height.max(1);
        let flat = photocraft_compose::flatten(&out_doc);
        let mut rgba = Vec::with_capacity((cw as usize) * (ch as usize) * 4);
        for p in &flat.px {
            rgba.push((if p[0].is_finite() { p[0].clamp(0.0, 1.0) } else { 0.0 } * 255.0).round() as u8);
            rgba.push((if p[1].is_finite() { p[1].clamp(0.0, 1.0) } else { 0.0 } * 255.0).round() as u8);
            rgba.push((if p[2].is_finite() { p[2].clamp(0.0, 1.0) } else { 0.0 } * 255.0).round() as u8);
            rgba.push((if p[3].is_finite() { p[3].clamp(0.0, 1.0) } else { 0.0 } * 255.0).round() as u8);
        }
        rgba.resize((cw as usize) * (ch as usize) * 4, 0);
        Ok(LayerThumbnail {
            width: cw,
            height: ch,
            rgba,
        })
    }

    pub fn begin_live_adjustment(&self, kind: String, params_json: String) -> Result<u64, EngineError> {
        let params: Value = if params_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&params_json)
                .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?
        };
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let mut guard = self.core.lock();
        guard.live_stroke = None;

        if let Some(old_adj) = guard.live_adjustment.take() {
            if old_adj.has_updated {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            let _ = guard.session.execute("edit.undo", json!({}));
        }

        let out = guard
            .session
            .execute(&cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let layer_id = out
            .get("layer")
            .and_then(Value::as_u64)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Adjustment layer id missing".into() })?;

        if kind != "blackWhite" && kind != "invert" {
            guard.live_adjustment = Some(LiveAdjustmentSession {
                layer_id,
                has_updated: false,
            });
        }
        guard.mark_full_dirty();
        Ok(layer_id)
    }

    pub fn update_live_adjustment(&self, layer_id: u64, params_json: String) -> Result<(), EngineError> {
        let mut params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        if let Some(obj) = params.as_object_mut() {
            obj.insert("layer".to_string(), json!(layer_id));
        }
        let mut guard = self.core.lock();
        if let Some(mut adj) = guard.live_adjustment.take() {
            if adj.layer_id == layer_id && adj.has_updated {
                let _ = guard.session.execute("edit.undo", json!({}));
                adj.has_updated = false;
            }
            let res = guard.session.execute("layer.setAdjustment", params);
            if res.is_ok() && adj.layer_id == layer_id {
                adj.has_updated = true;
            }
            guard.live_adjustment = Some(adj);
            res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        } else {
            guard
                .session
                .execute("layer.setAdjustment", params)
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn commit_live_adjustment(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_adjustment = None;
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn cancel_live_adjustment(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        if let Some(adj) = guard.live_adjustment.take() {
            if adj.has_updated {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            let _ = guard.session.execute("edit.undo", json!({}));
            guard.mark_full_dirty();
        }
        Ok(())
    }

    pub fn begin_live_filter(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;

        if let Some(old_lf) = guard.live_filter.take() {
            if old_lf.has_applied_preview {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            if old_lf.was_locked {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
            if old_lf.prev_active.is_some() {
                guard.session.set_active_layer(old_lf.prev_active);
            }
        }

        let (prev_active, target_id, was_locked) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let prev = ds.active_layer();
            let (id, locked) = find_primary_photo_raster_layer(ds.doc(), prev).ok_or_else(|| {
                EngineError::CommandFailed {
                    detail: "Filtre uygulanacak piksel katmanı bulunamadı".into(),
                }
            })?;
            (prev, id, locked)
        };

        guard.session.set_active_layer(Some(target_id));
        if was_locked {
            guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }

        guard.live_filter = Some(LiveFilterSession {
            target_id,
            prev_active,
            was_locked,
            has_applied_preview: false,
        });
        Ok(())
    }

    pub fn update_live_filter(&self, command_id: String, params_json: String) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let Some(mut lf) = guard.live_filter.take() else {
            return Ok(());
        };

        if lf.has_applied_preview {
            let _ = guard.session.execute("edit.undo", json!({}));
            lf.has_applied_preview = false;
        }

        let mut err_out: Option<EngineError> = None;
        if !command_id.trim().is_empty() {
            match serde_json::from_str::<Value>(&params_json) {
                Ok(params) => {
                    guard.session.set_active_layer(Some(lf.target_id));
                    match guard.session.execute(&command_id, params) {
                        Ok(_) => lf.has_applied_preview = true,
                        Err(e) => err_out = Some(EngineError::CommandFailed { detail: e.to_string() }),
                    }
                }
                Err(e) => err_out = Some(EngineError::InvalidParams { detail: e.to_string() }),
            }
        }

        guard.live_filter = Some(lf);
        guard.mark_full_dirty();

        if let Some(err) = err_out {
            Err(err)
        } else {
            Ok(())
        }
    }

    pub fn commit_live_filter(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let Some(lf) = guard.live_filter.take() else {
            return Ok(());
        };
        if lf.was_locked {
            if lf.has_applied_preview {
                guard.session.execute(
                    "layer.setProps",
                    json!({ "layer": lf.target_id.0, "locks": { "pixels": true } }),
                ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            } else {
                let _ = guard.session.execute("edit.undo", json!({}));
            }
        }
        if lf.prev_active.is_some() {
            guard.session.set_active_layer(lf.prev_active);
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn cancel_live_filter(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let Some(lf) = guard.live_filter.take() else {
            return Ok(());
        };
        if lf.has_applied_preview {
            let _ = guard.session.execute("edit.undo", json!({}));
        }
        if lf.was_locked {
            let _ = guard.session.execute("edit.undo", json!({}));
        }
        if lf.prev_active.is_some() {
            guard.session.set_active_layer(lf.prev_active);
        }
        guard.mark_full_dirty();
        Ok(())
    }

    pub fn get_layer_thumbnail(&self, layer_id: u64, max_dim: u32) -> Result<Option<LayerThumbnail>, EngineError> {
        let doc = {
            let guard = self.core.lock();
            guard.active_document().ok_or(EngineError::NoActiveDocument)?
        };
        let Some(layer) = doc.layers.iter().find(|l| l.id.0 == layer_id) else {
            return Ok(None);
        };
        if !matches!(
            &layer.content,
            LayerContent::Raster(_) | LayerContent::Text(_) | LayerContent::Shape(_) | LayerContent::Smart(_)
        ) {
            return Ok(None);
        }
        let doc_w = doc.size.width.max(1);
        let doc_h = doc.size.height.max(1);
        let cap = max_dim.clamp(16, 512);
        let scale = (cap as f32 / doc_w.max(doc_h) as f32).min(1.0);
        let tw = ((doc_w as f32 * scale).round() as u32).clamp(1, cap);
        let th = ((doc_h as f32 * scale).round() as u32).clamp(1, cap);
        let content_bounds = exact_layer_bounds_locked(&doc, layer);
        if content_bounds.is_none_or(|r| r.is_empty()) {
            return Ok(Some(LayerThumbnail {
                width: tw,
                height: th,
                rgba: vec![0u8; (tw as usize) * (th as usize) * 4],
            }));
        }
        let rgba = render_layer_thumbnail_from_region(&doc, layer, doc.bounds(), tw, th, true);
        Ok(Some(LayerThumbnail { width: tw, height: th, rgba }))
    }

    /// Instant Before/After compare mode: hides all layers except the original Background (zero undo steps).
    pub fn set_compare_original(&self, enabled: bool) {
        let mut guard = self.core.lock();
        guard.compare_original = enabled;
        guard.mark_selection_dirty();
    }

    /// Live 60 FPS proxy preview for full Camera RAW Pro JSON parameters (Basic, Detail, 3-Way Color Grading, Calibration, Vignette/Grain).
    pub fn update_proxy_camera_raw_json(&self, params_json: String) -> Result<(), EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        execute_filter_cmd_with_target(&mut ps, all_layers, "filter.cameraRaw", params, None)?;
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    /// Commits full Camera RAW Pro JSON parameters to the active layer in 1 clean Undo step.
    pub fn apply_camera_raw_json(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        execute_filter_cmd_with_target(&mut guard.session, all_layers, "filter.cameraRaw", params, Some("Camera Raw"))?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_effect_target_all_layers(&self, all_layers: bool) -> Result<bool, EngineError> {
        let mut guard = self.core.lock();
        guard.effect_target_all_layers = all_layers;
        if guard.proxy_preview.is_some() {
            guard.clear_proxy_preview();
            guard.mark_full_dirty();
        }
        Ok(all_layers)
    }

    pub fn color_samplers_list_json(&self, sample_size: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let sz = normalize_sampler_size(sample_size);
        let val = guard
            .session
            .execute("view.colorSamplers.list", json!({ "size": sz }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn color_samplers_add_json(&self, x: f32, y: f32, sample_size: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let sz = normalize_sampler_size(sample_size);
        let val = guard
            .session
            .execute("view.colorSamplers.add", json!({ "x": safe_f32(x, 0.0) as f64, "y": safe_f32(y, 0.0) as f64, "size": sz }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn color_samplers_move_json(
        &self,
        index: u32,
        x: f32,
        y: f32,
        sample_size: u32,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let sz = normalize_sampler_size(sample_size);
        let val = guard
            .session
            .execute(
                "view.colorSamplers.move",
                json!({ "index": index, "x": safe_f32(x, 0.0) as f64, "y": safe_f32(y, 0.0) as f64, "size": sz }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn color_samplers_delete_json(&self, index: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("view.colorSamplers.delete", json!({ "index": index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn color_samplers_clear_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("view.colorSamplers.clear", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    /// Enables or disables non-destructive Color Blindness Soft Proofing (`protanopia`, `deuteranopia`, `off`)
    /// in both the PhotoCraft engine session and the 120 FPS Vulkan GPU blit shader.
    pub fn set_color_blindness_proof_pro(&self, mode: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let norm = mode.trim().to_ascii_lowercase();
        let (canonical, gpu_code) = match norm.as_str() {
            "protanopia" => {
                guard
                    .session
                    .execute("view.proofSetup.colorBlindnessProtanopia", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                ("protanopia", 1u32)
            }
            "deuteranopia" => {
                guard
                    .session
                    .execute("view.proofSetup.colorBlindnessDeuteranopia", json!({}))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                ("deuteranopia", 2u32)
            }
            _ => {
                guard
                    .session
                    .execute("view.proofColors", json!({ "on": false }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                ("off", 0u32)
            }
        };
        #[cfg(target_os = "android")]
        crate::surface_jni::set_color_blindness_mode(gpu_code);
        #[cfg(not(target_os = "android"))]
        let _ = gpu_code;
        Ok(canonical.to_string())
    }

    /// Returns the active color blindness proof mode (`off`, `protanopia`, or `deuteranopia`).
    pub fn get_color_blindness_proof_pro(&self) -> String {
        let guard = self.core.lock();
        let Some(ds) = guard.session.active() else {
            return "off".to_string();
        };
        let pv = guard.session.color.proof(ds.doc().id);
        if !pv.enabled {
            return "off".to_string();
        }
        match pv.setup.kind.id() {
            "colorBlindnessProtanopia" => "protanopia".to_string(),
            "colorBlindnessDeuteranopia" => "deuteranopia".to_string(),
            _ => "off".to_string(),
        }
    }
}

impl KastamonuEngine {
    pub(super) fn info_from_locked(&self, guard: &EngineCore) -> Result<DocumentInfo, EngineError> {
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        Ok(DocumentInfo {
            name: doc.name.clone(),
            width: doc.size.width,
            height: doc.size.height,
            layer_count: doc.layers.len() as u32,
            active_layer_id: ds.active_layer().map(|id| id.0),
            can_undo: guard.session.is_enabled("edit.undo"),
            can_redo: guard.session.is_enabled("edit.redo"),
            dirty: ds.is_dirty(),
        })
    }
}


/// Shared GPU-first (`CameraRawDevelop`) + CPU-fallback (`filter.cameraRaw`) proxy runner.
/// Strictly drops `engine.core` lock BEFORE acquiring `runtime().renderer` lock (AB-BA deadlock guard).
pub(super) fn run_proxy_camera_raw_gpu_or_cpu(
    engine: &KastamonuEngine,
    params: Value,
    mark_proxy_frame_only: bool,
) -> Result<(), EngineError> {
    let gpu_job = {
        let mut guard = engine.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        // DUVAR-1C: when an active selection exists or a single non-raster layer (Text/Shape/Smart/Adjustment/Group)
        // is targeted, fall back to CPU filter.cameraRaw so masking and non-raster WYSIWYG parity stay exact.
        let has_selection = proxy
            .base_doc
            .selection
            .as_ref()
            .is_some_and(|s| !s.content_bounds().is_empty());
        let target_is_raster = if all_layers {
            true
        } else {
            active_id
                .and_then(|aid| proxy.base_doc.layer(aid))
                .is_some_and(|layer| matches!(layer.content, LayerContent::Raster(_)))
        };
        let cr_opt = if has_selection || !target_is_raster {
            None
        } else {
            serde_json::from_value::<photocraft_algo::camera_raw::CameraRaw>(params.clone()).ok()
        };
        if let Some(cr) = cr_opt {
            let mut hasher = DefaultHasher::new();
            proxy.session_uid.hash(&mut hasher);
            proxy.base_doc.id.hash(&mut hasher);
            proxy.scale.to_bits().hash(&mut hasher);
            active_id.map(|id| id.0).hash(&mut hasher);
            all_layers.hash(&mut hasher);
            let source_key = hasher.finish();

            let (w, h, base_px) = match proxy.camera_raw_base_px.as_ref() {
                Some((k, cw, ch, px)) if *k == source_key => (*cw, *ch, Arc::clone(px)),
                _ => {
                    let (rw, rh, raw_px) = extract_proxy_target_rgba(proxy, active_id, all_layers);
                    let arc_px = Arc::new(raw_px);
                    proxy.camera_raw_base_px = Some((source_key, rw, rh, Arc::clone(&arc_px)));
                    (rw, rh, arc_px)
                }
            };
            let inputs = photocraft_algo::camera_raw::DevelopInputs {
                seed: params.get("seed").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                pixel_scale: proxy.scale.max(0.01),
                encoding_gamma: 0.0,
            };
            photocraft_algo::camera_raw::per_pixel(&cr, &inputs, w, h, false, None)
                .map(|stages| (active_id, all_layers, source_key, w, h, base_px, stages))
        } else {
            None
        }
        // `guard` drops here BEFORE calling into `renderer.lock()` (DUVAR-1A)
    };

    if let Some((active_id, all_layers, source_key, w, h, base_px, stages)) = gpu_job {
        if let Some(developed_px) = crate::renderer::try_gpu_camera_raw_develop(
            &base_px,
            Some(source_key),
            [w as u32, h as u32],
            &stages,
        ) {
            let mut guard = engine.core.lock();
            if let Some(proxy) = guard.proxy_preview.as_mut() {
                let still_matches = proxy
                    .camera_raw_base_px
                    .as_ref()
                    .is_some_and(|(k, pw, ph, _)| *k == source_key && *pw == w && *ph == h);
                if still_matches && developed_px.len() == w.saturating_mul(h) {
                    let mut bytes = Vec::with_capacity(developed_px.len() * 4);
                    for p in &developed_px {
                        bytes.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
                        bytes.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
                        bytes.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
                        bytes.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
                    }
                    let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                    let surf = Surface::from_interleaved(
                        fmt,
                        Rect::new(0, 0, w as i32, h as i32),
                        &bytes,
                    );
                    write_proxy_target_surface(
                        proxy,
                        active_id,
                        all_layers,
                        surf,
                        "Camera Raw GPU Preview",
                    );
                    if mark_proxy_frame_only {
                        guard.mark_proxy_frame_dirty();
                    } else {
                        guard.mark_full_dirty();
                    }
                }
            }
            return Ok(());
        }
    }

    // Automatic CPU fallback (headless CI, unsupported GPU, Detail/Calibration active, or active selection)
    let mut guard = engine.core.lock();
    let active_id = guard.session.active().and_then(|ds| ds.active_layer());
    let all_layers = guard.effect_target_all_layers;
    let Some(proxy) = guard.proxy_preview.as_mut() else {
        return Ok(());
    };
    let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
    execute_filter_cmd_with_target(&mut ps, all_layers, "filter.cameraRaw", params, None)?;
    proxy.session = ps;
    if mark_proxy_frame_only {
        guard.mark_proxy_frame_dirty();
    } else {
        guard.mark_full_dirty();
    }
    Ok(())
}
