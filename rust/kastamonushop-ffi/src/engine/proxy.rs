use std::sync::Arc;
use photocraft_color::PixelFormat;
use photocraft_doc::{Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use photocraft_algo::liquify::ProxyImage as LiquifyProxyImage;
use serde_json::{Value, json};
use super::{EngineCore, KastamonuEngine};
use super::types::{DocumentInfo, EngineError, HistogramData, HistoryPanelData, LayerThumbnail, LiveAdjustmentSession, LiveFilterSession, ProxyPreviewSession, SampledColorInfo};
use super::helpers::{auto_unlock_background_if_active, collapse_history_since, collect_visible_content_layers, exact_layer_bounds_locked, find_primary_photo_raster_layer, flatten_to_surface, history_past_len, normalize_sampler_size, render_layer_thumbnail_from_region, resolve_explicit_target_layer, rollback_history_to};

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
        proxy.tilt_blur_cache = None;
        proxy.clarity_blur_cache = None;
        proxy.fs_blur_cache = None;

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
    }

    if guard.live_liquify.is_some() {
        let is_all = guard
            .live_liquify
            .as_ref()
            .map(|l| l.all_layers)
            .unwrap_or(false);
        if !is_all {
            if let Some(liq) = guard.live_liquify.as_mut() {
                if let Some(ll) = liq.preview_doc.layer_mut(layer_id) {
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

pub(super) fn ensure_proxy_preview_locked(guard: &mut EngineCore) -> Result<(), EngineError> {
    ensure_proxy_preview_sized_locked(guard, 1024)
}

pub(super) fn ensure_proxy_preview_sized_locked(guard: &mut EngineCore, max_proxy: u32) -> Result<(), EngineError> {
    let user_cap = guard.proxy_max_dim.clamp(256, 1536);
    let effective_max = if max_proxy == 512 {
        user_cap
    } else {
        max_proxy.min(user_cap)
    };
    let (real_doc, active_id) = {
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        (Arc::clone(ds.doc()), ds.active_layer())
    };
    let real_w = real_doc.size.width.max(1);
    let real_h = real_doc.size.height.max(1);
    let target_max = effective_max.min(real_w.max(real_h));
    if let Some(ref p) = guard.proxy_preview {
        let cur_max = p.base_doc.size.width.max(p.base_doc.size.height);
        if cur_max == target_max || (cur_max <= target_max && cur_max + 2 >= target_max) {
            return Ok(());
        }
        guard.proxy_preview = None;
    }
    let scale = (effective_max as f32 / real_w.max(real_h) as f32).min(1.0);
    let pw = ((real_w as f32 * scale).round() as u32).clamp(1, effective_max);
    let ph = ((real_h as f32 * scale).round() as u32).clamp(1, effective_max);

    let mut ps = Session::new();
    ps.add_document((*real_doc).clone(), None);
    ps.set_active(0);
    if active_id.is_some() {
        ps.set_active_layer(active_id);
    }
    // NOTE: NEVER call layer.flattenImage here — flattening destroys transparent backgrounds by filling solid white!
    if pw < real_w || ph < real_h {
        let _ = ps.execute(
            "image.imageSize",
            json!({ "width": pw, "height": ph, "resample": "bilinear" }),
        );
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
    guard.proxy_preview = Some(ProxyPreviewSession {
        base_doc,
        session: ps,
        scale,
        real_size: (real_w, real_h),
        selection_only: false,
        tilt_base_rgba: None,
        tilt_blur_cache: None,
        clarity_blur_cache: None,
        fs_blur_cache: None,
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
            ps.set_active_layer(Some(aid));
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
        vec![resolve_explicit_target_layer(ds.doc(), ds.active_layer())?]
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
        }
        session.set_active_layer(prev_active);
        collapse_history_since(session, before_past, history_label);
        return Ok(());
    }
    let aid = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        resolve_explicit_target_layer(ds.doc(), ds.active_layer())?
    };
    match execute_single_layer_filter_with_fallback(session, aid, cmd, params) {
        Ok(()) => {
            collapse_history_since(session, before_past, history_label);
            Ok(())
        }
        Err(e) => {
            rollback_history_to(session, before_past);
            Err(e)
        }
    }
}

impl KastamonuEngine {
    pub(super) fn sample_color_hex_impl(&self, x: f32, y: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let out = guard
            .session
            .execute(
                "document.sampleColor",
                json!({ "x": x as f64, "y": y as f64, "size": 3 }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let arr = out
            .as_array()
            .filter(|a| a.len() >= 3)
            .ok_or_else(|| EngineError::CommandFailed { detail: "Geçersiz renk örneği".into() })?;
        let r = (arr[0].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (arr[1].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (arr[2].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
        Ok(format!("#{r:02X}{g:02X}{b:02X}"))
    }

    /// Starts a 60 FPS exact-parity alpha- & layer-preserving Proxy Preview (~512px) so EVERY PhotoCraft
    /// adjustment and filter preserves transparency, layers, and selection masks identically to `Uygula`.
    pub(super) fn begin_proxy_preview_impl(&self) -> Result<(), EngineError> {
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
        // NOTE: NEVER call layer.flattenImage here — flattening destroys transparent backgrounds by filling solid white!
        if pw < real_w || ph < real_h {
            let _ = ps.execute(
                "image.imageSize",
                json!({ "width": pw, "height": ph, "resample": "bilinear" }),
            );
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
        guard.proxy_preview = Some(ProxyPreviewSession {
            base_doc,
            session: ps,
            scale,
            real_size: (real_w, real_h),
        selection_only: false,
            tilt_base_rgba: None,
            tilt_blur_cache: None,
            clarity_blur_cache: None,
            fs_blur_cache: None,
        });
        guard.mark_full_dirty();
        Ok(())
    }

    /// Resets the live proxy preview back to its clean untouched `base_doc` (used by Reset / Sıfırla).
    pub(super) fn reset_proxy_preview_impl(&self) -> Result<(), EngineError> {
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
        guard.mark_full_dirty();
        Ok(())
    }

    /// Starts a 60 FPS multi-layer Proxy Preview (~512px WITHOUT flattening) so Layer Styles (`fx`)
    /// and future per-layer tools preview 100% live and identically to `Uygula` in 2-4ms.
    pub(super) fn begin_layer_proxy_preview_impl(&self) -> Result<(), EngineError> {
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
            let _ = ps.execute(
                "image.imageSize",
                json!({ "width": pw, "height": ph, "resample": "bilinear" }),
            );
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
        guard.proxy_preview = Some(ProxyPreviewSession {
            base_doc,
            session: ps,
            scale,
            real_size: (real_w, real_h),
        selection_only: false,
            tilt_base_rgba: None,
            tilt_blur_cache: None,
            clarity_blur_cache: None,
            fs_blur_cache: None,
        });
        guard.mark_full_dirty();
        Ok(())
    }

    /// v2.3.0 Parça 2: Fast 64-bin RGB + Luma histogram & clipping readout.
    /// Performance Rule #8/#9: Uses the <=1024px proxy when active, or stride-samples the document
    /// without ever allocating a full 50MP flatten buffer.
    pub(super) fn get_active_histogram_impl(&self) -> Result<HistogramData, EngineError> {
        let mut guard = self.core.lock();
        let mut r_bins = [0u32; 64];
        let mut g_bins = [0u32; 64];
        let mut b_bins = [0u32; 64];
        let mut l_bins = [0u32; 64];
        let mut total = 0u32;
        let mut shadow_clip = 0u32;
        let mut high_clip = 0u32;

        // Prefer active proxy (already <=1024px), otherwise ensure lightweight proxy or flatten small doc
        let doc = if let Some(ref p) = guard.proxy_preview {
            p.session.active().map(|ds| Arc::clone(ds.doc()))
        } else {
            let need_proxy = guard.session.active().is_some_and(|ds| {
                let sz = ds.doc().size;
                sz.width.max(sz.height) > 1024
            });
            if need_proxy {
                let _ = ensure_proxy_preview_locked(&mut guard);
                guard.proxy_preview.as_ref().and_then(|p| p.session.active().map(|ds| Arc::clone(ds.doc())))
            } else {
                guard.session.active().map(|ds| Arc::clone(ds.doc()))
            }
        }.ok_or(EngineError::NoActiveDocument)?;

        let flat = photocraft_compose::flatten(doc.as_ref());
        let w = flat.rect.width().max(0) as usize;
        let h = flat.rect.height().max(0) as usize;
        let step = (((w * h) as f32 / 40_000.0).sqrt().ceil() as usize).max(1);
        let mut y = 0usize;
        while y < h {
            let row = y * w;
            let mut x = 0usize;
            while x < w {
                let px = flat.px[row + x];
                if px[3] > 0.05 {
                    let r = (px[0].clamp(0.0, 1.0) * 255.0).round() as u32;
                    let g = (px[1].clamp(0.0, 1.0) * 255.0).round() as u32;
                    let b = (px[2].clamp(0.0, 1.0) * 255.0).round() as u32;
                    let l = ((0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0) * 255.0).round() as u32;
                    r_bins[(r >> 2).min(63) as usize] += 1;
                    g_bins[(g >> 2).min(63) as usize] += 1;
                    b_bins[(b >> 2).min(63) as usize] += 1;
                    l_bins[(l >> 2).min(63) as usize] += 1;
                    if l <= 2 { shadow_clip += 1; }
                    if l >= 253 { high_clip += 1; }
                    total += 1;
                }
                x += step;
            }
            y += step;
        }

        let norm = |bins: &[u32; 64]| -> Vec<f32> {
            let peak = bins.iter().copied().max().unwrap_or(1).max(1) as f32;
            bins.iter().map(|&c| (c as f32 / peak).clamp(0.0, 1.0)).collect()
        };
        let denom = total.max(1) as f32;
        Ok(HistogramData {
            luma: norm(&l_bins),
            red: norm(&r_bins),
            green: norm(&g_bins),
            blue: norm(&b_bins),
            shadow_clip_pct: (shadow_clip as f32 * 100.0 / denom).clamp(0.0, 100.0),
            highlight_clip_pct: (high_clip as f32 * 100.0 / denom).clamp(0.0, 100.0),
        })
    }

    /// v2.3.0 Parça 2: Ultra-fast (<0.05ms) 5x5 pixel neighborhood sampler at normalized (0..1) coordinates.
    /// Powers BOTH HSL Targeted Adjustment Tool (TAT) and Curves Black/Gray/White Eyedropper.
    pub(super) fn sample_color_at_norm_impl(&self, nx: f32, ny: f32) -> Result<SampledColorInfo, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let dw = doc.size.width.max(1) as i32;
        let dh = doc.size.height.max(1) as i32;
        let cx = ((nx.clamp(0.0, 1.0) * (dw - 1) as f32).round() as i32).clamp(0, dw - 1);
        let cy = ((ny.clamp(0.0, 1.0) * (dh - 1) as f32).round() as i32).clamp(0, dh - 1);
        let x0 = (cx - 2).clamp(0, dw - 1);
        let y0 = (cy - 2).clamp(0, dh - 1);
        let x1 = (cx + 3).clamp(x0 + 1, dw);
        let y1 = (cy + 3).clamp(y0 + 1, dh);

        let mut sr = 0.0f32;
        let mut sg = 0.0f32;
        let mut sb = 0.0f32;
        let mut cnt = 0.0f32;

        if let Some((lid, _)) = find_primary_photo_raster_layer(doc, ds.active_layer()) {
            if let Some(layer) = doc.layer(lid) {
                if let LayerContent::Raster(surf) = &layer.content {
                    let ch = (surf.channels() as usize).max(3);
                    let data = surf.read_region(Rect { x0, y0, x1, y1 });
                    let px_count = data.len() / ch;
                    for i in 0..px_count {
                        let base = i * ch;
                        let a = if ch >= 4 { data[base + 3] } else { 1.0 };
                        if a > 0.05 {
                            sr += data[base].clamp(0.0, 1.0);
                            sg += data[base + 1].clamp(0.0, 1.0);
                            sb += data[base + 2].clamp(0.0, 1.0);
                            cnt += 1.0;
                        }
                    }
                }
            }
        }
        let (rf, gf, bf) = if cnt > 0.0 { (sr / cnt, sg / cnt, sb / cnt) } else { (0.5, 0.5, 0.5) };
        let r = (rf * 255.0).round().clamp(0.0, 255.0) as u8;
        let g = (gf * 255.0).round().clamp(0.0, 255.0) as u8;
        let b = (bf * 255.0).round().clamp(0.0, 255.0) as u8;
        let luma = ((0.2126 * rf + 0.7152 * gf + 0.0722 * bf) * 255.0).round().clamp(0.0, 255.0) as u8;

        // Map RGB -> Hue (0..360) -> 8 HSL bands: 0=Red,1=Orange,2=Yellow,3=Green,4=Cyan,5=Blue,6=Purple,7=Magenta
        let max_c = rf.max(gf).max(bf);
        let min_c = rf.min(gf).min(bf);
        let delta = max_c - min_c;
        let hue = if delta < 1e-4 {
            0.0
        } else if (max_c - rf).abs() < 1e-6 {
            60.0 * (((gf - bf) / delta).rem_euclid(6.0))
        } else if (max_c - gf).abs() < 1e-6 {
            60.0 * (((bf - rf) / delta) + 2.0)
        } else {
            60.0 * (((rf - gf) / delta) + 4.0)
        };
        let hsl_band: u32 = if hue < 20.0 || hue >= 340.0 {
            0 // Red
        } else if hue < 45.0 {
            1 // Orange
        } else if hue < 75.0 {
            2 // Yellow
        } else if hue < 155.0 {
            3 // Green
        } else if hue < 200.0 {
            4 // Cyan
        } else if hue < 255.0 {
            5 // Blue
        } else if hue < 295.0 {
            6 // Purple
        } else {
            7 // Magenta
        };
        Ok(SampledColorInfo { r, g, b, luma, hsl_band })
    }

    /// 60 FPS Proxy Preview for PhotoCraft's native Camera Raw develop pipeline
    /// (Exposure, Shadows, Highlights, Vibrance, Temperature, Tint, Clarity, Dehaze).
    pub(super) fn update_proxy_camera_light_impl(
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
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let params = json!({
            "exposure": exposure.clamp(-5.0, 5.0) as f64,
            "shadows": shadows.clamp(-100.0, 100.0) as f64,
            "highlights": highlights.clamp(-100.0, 100.0) as f64,
            "vibrance": vibrance.clamp(-100.0, 100.0) as f64,
            "temperature": temperature.clamp(-100.0, 100.0) as f64,
            "tint": tint.clamp(-100.0, 100.0) as f64,
            "clarity": clarity.clamp(-100.0, 100.0) as f64,
            "dehaze": dehaze.clamp(-100.0, 100.0) as f64
        });
        let _ = execute_filter_cmd_with_target(&mut ps, all_layers, "filter.cameraRaw", params, None);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits PhotoCraft's native Camera Raw develop pipeline once on the active photo layer.
    pub(super) fn apply_camera_light_impl(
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
        guard.proxy_preview = None;
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        let params = json!({
            "exposure": exposure.clamp(-5.0, 5.0) as f64,
            "shadows": shadows.clamp(-100.0, 100.0) as f64,
            "highlights": highlights.clamp(-100.0, 100.0) as f64,
            "vibrance": vibrance.clamp(-100.0, 100.0) as f64,
            "temperature": temperature.clamp(-100.0, 100.0) as f64,
            "tint": tint.clamp(-100.0, 100.0) as f64,
            "clarity": clarity.clamp(-100.0, 100.0) as f64,
            "dehaze": dehaze.clamp(-100.0, 100.0) as f64
        });
        execute_filter_cmd_with_target(&mut guard.session, all_layers, "filter.cameraRaw", params, Some("Kamera Işık"))?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn end_proxy_preview_impl(&self) {
        let mut guard = self.core.lock();
        guard.live_text_bounds_doc = None;
        guard.live_text_preview_thumb = None;
        guard.live_text_proxy_layer_id = None;
        guard.live_text_bg_proxy_layer_id = None;
        guard.live_text_hidden_in_proxy = false;
        if guard.proxy_preview.take().is_some() {
            guard.mark_full_dirty();
        }
    }

    /// Returns bounds for all visible non-group layers for direct manipulation & Smart Guides.
    /// Sets the live proxy preview max dimension (Yüksek 1280, Orta 768, Düşük 512, Patates 320).
    /// Renders a tiny (e.g. 88px) live thumbnail of the active document with a PhotoCraft filter command applied.
    pub(super) fn render_filter_pro_thumbnail_impl(
        &self,
        cmd_id: String,
        params_json: String,
        max_dim: u32,
    ) -> Result<LayerThumbnail, EngineError> {
        let real_doc = {
            let guard = self.core.lock();
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            Arc::clone(ds.doc())
        };
        let cap = max_dim.clamp(48, 128);
        let rw = real_doc.size.width.max(1);
        let rh = real_doc.size.height.max(1);
        let scale = (cap as f32 / rw.max(rh) as f32).min(1.0);
        let tw = ((rw as f32 * scale).round() as u32).clamp(1, cap);
        let th = ((rh as f32 * scale).round() as u32).clamp(1, cap);

        let mut ps = Session::new();
        ps.add_document((*real_doc).clone(), None);
        ps.set_active(0);
        let _ = ps.execute(
            "image.imageSize",
            json!({ "width": tw, "height": th, "resample": "bilinear" }),
        );
        let _ = ps.execute("layer.flattenImage", json!({}));
        let params: serde_json::Value =
            serde_json::from_str(&params_json).unwrap_or_else(|_| json!({}));
        if !cmd_id.is_empty() && cmd_id != "original" {
            let _ = ps.execute(&cmd_id, params);
        }
        let ds = ps.active().ok_or(EngineError::NoActiveDocument)?;
        let _ = ps.execute("layer.flattenImage", json!({}));
        let ds = ps.active().ok_or(EngineError::NoActiveDocument)?;
        let out_doc = ds.doc();
        let cw = out_doc.size.width.max(1);
        let ch = out_doc.size.height.max(1);
        let mut rgba = vec![0u8; (cw as usize) * (ch as usize) * 4];
        if let Some(layer) = out_doc.layers.iter().rev().find(|l| l.visible) {
            if let LayerContent::Raster(surf) = &layer.content {
                for y in 0..ch {
                    for x in 0..cw {
                        let p = surf.rgba(x as i32, y as i32);
                        let idx = ((y as usize) * (cw as usize) + (x as usize)) * 4;
                        rgba[idx] = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                        rgba[idx + 1] = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                        rgba[idx + 2] = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                        rgba[idx + 3] = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
            }
        }
        Ok(LayerThumbnail {
            width: cw,
            height: ch,
            rgba,
        })
    }

    pub(super) fn begin_live_adjustment_impl(&self, kind: String, params_json: String) -> Result<u64, EngineError> {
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

    pub(super) fn update_live_adjustment_impl(&self, layer_id: u64, params_json: String) -> Result<(), EngineError> {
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

    pub(super) fn commit_live_adjustment_impl(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        guard.live_adjustment = None;
        guard.mark_full_dirty();
        Ok(())
    }

    pub(super) fn cancel_live_adjustment_impl(&self) -> Result<(), EngineError> {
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

    pub(super) fn begin_live_filter_impl(&self) -> Result<(), EngineError> {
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
            let _ = guard.session.execute(
                "layer.setProps",
                json!({ "layer": target_id.0, "locks": { "pixels": false } }),
            );
        }

        guard.live_filter = Some(LiveFilterSession {
            target_id,
            prev_active,
            was_locked,
            has_applied_preview: false,
        });
        Ok(())
    }

    pub(super) fn update_live_filter_impl(&self, command_id: String, params_json: String) -> Result<(), EngineError> {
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

    pub(super) fn commit_live_filter_impl(&self) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let Some(lf) = guard.live_filter.take() else {
            return Ok(());
        };
        if lf.was_locked {
            if lf.has_applied_preview {
                let _ = guard.session.execute(
                    "layer.setProps",
                    json!({ "layer": lf.target_id.0, "locks": { "pixels": true } }),
                );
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

    pub(super) fn cancel_live_filter_impl(&self) -> Result<(), EngineError> {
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

    pub(super) fn get_layer_thumbnail_impl(&self, layer_id: u64, max_dim: u32) -> Result<Option<LayerThumbnail>, EngineError> {
        let guard = self.core.lock();
        let doc = guard.active_document().ok_or(EngineError::NoActiveDocument)?;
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
    pub(super) fn set_compare_original_impl(&self, enabled: bool) {
        let mut guard = self.core.lock();
        guard.compare_original = enabled;
        guard.mark_selection_dirty();
    }

    /// Live 60 FPS proxy preview for full Camera RAW Pro JSON parameters (Basic, Detail, 3-Way Color Grading, Calibration, Vignette/Grain).
    pub(super) fn update_proxy_camera_raw_json_impl(&self, params_json: String) -> Result<(), EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        ensure_proxy_preview_sized_locked(&mut guard, 512)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        let _ = execute_filter_cmd_with_target(&mut ps, all_layers, "filter.cameraRaw", params, None);
        proxy.session = ps;
        guard.mark_full_dirty();
        Ok(())
    }

    /// Commits full Camera RAW Pro JSON parameters to the active layer in 1 clean Undo step.
    pub(super) fn apply_camera_raw_json_impl(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.live_stroke = None;
        guard.proxy_preview = None;
        execute_filter_cmd_with_target(&mut guard.session, all_layers, "filter.cameraRaw", params, Some("Camera Raw"))?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub(super) fn set_effect_target_all_layers_impl(&self, all_layers: bool) -> Result<bool, EngineError> {
        let mut guard = self.core.lock();
        guard.effect_target_all_layers = all_layers;
        if guard.proxy_preview.is_some() {
            guard.proxy_preview = None;
            guard.mark_full_dirty();
        }
        Ok(all_layers)
    }

    pub(super) fn get_history_panel_data_impl(&self) -> Result<HistoryPanelData, EngineError> {
        let guard = self.core.lock();
        Self::build_history_panel_data(&guard)
    }

    pub(super) fn color_samplers_list_json_impl(&self, sample_size: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let sz = normalize_sampler_size(sample_size);
        let val = guard
            .session
            .execute("view.colorSamplers.list", json!({ "size": sz }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn color_samplers_add_json_impl(&self, x: f32, y: f32, sample_size: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let sz = normalize_sampler_size(sample_size);
        let val = guard
            .session
            .execute("view.colorSamplers.add", json!({ "x": x as f64, "y": y as f64, "size": sz }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn color_samplers_move_json_impl(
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
                json!({ "index": index, "x": x as f64, "y": y as f64, "size": sz }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn color_samplers_delete_json_impl(&self, index: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("view.colorSamplers.delete", json!({ "index": index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub(super) fn color_samplers_clear_json_impl(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("view.colorSamplers.clear", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    /// Enables or disables non-destructive Color Blindness Soft Proofing (`protanopia`, `deuteranopia`, `off`)
    /// in both the PhotoCraft engine session and the 120 FPS Vulkan GPU blit shader.
    pub(super) fn set_color_blindness_proof_pro_impl(&self, mode: String) -> Result<String, EngineError> {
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
    pub(super) fn get_color_blindness_proof_pro_impl(&self) -> String {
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
