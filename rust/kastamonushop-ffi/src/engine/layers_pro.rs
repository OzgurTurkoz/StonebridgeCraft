use photocraft_doc::{Document, LayerContent, LayerId};
use photocraft_engine::Session;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError, SmartFilterItem};
use super::helpers::{collapse_history_since, history_past_len, rollback_history_to, safe_clamp_f32, safe_f32};
use super::proxy::{
    apply_adjustment_clipping_if_single, ensure_proxy_preview_locked,
    prepare_commit_target_for_adjustment, prepare_proxy_session_for_target,
};

fn should_clip_gradient_to_active_layer(
    doc: &Document,
    active_id: Option<LayerId>,
    all_layers: bool,
) -> bool {
    if all_layers {
        return false;
    }
    let Some(aid) = active_id else {
        return false;
    };
    if doc.layers.len() <= 1 {
        return false;
    }
    let Some(layer) = doc.layer(aid) else {
        return false;
    };
    match &layer.content {
        LayerContent::Raster(surf) => {
            let cb = surf.content_bounds();
            if cb.is_empty() {
                return false;
            }
            let w = (cb.x1 - cb.x0).max(1);
            let h = (cb.y1 - cb.y0).max(1);
            let step_x = (w / 64).max(1);
            let step_y = (h / 64).max(1);
            let mut y = cb.y0;
            while y < cb.y1 {
                let mut x = cb.x0;
                while x < cb.x1 {
                    if surf.rgba(x, y)[3] > 0.01 {
                        return true;
                    }
                    x += step_x;
                }
                y += step_y;
            }
            false
        }
        LayerContent::Smart(_) | LayerContent::Shape(_) | LayerContent::Text(_) => true,
        _ => false,
    }
}

#[uniffi::export]
impl KastamonuEngine {
    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_transform_pro(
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
        interpolation: String,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_locked(&mut guard)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        if let Some(ds) = ps.active() {
            let rect = Self::active_layer_rect_f64(ds.doc(), ds.active_layer());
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
                "edit.transform",
                json!({ "rect": rect, "quad": quad, "interpolation": interpolation }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_transform_pro(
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
        interpolation: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard.transform_hidden_layer = None;
        let is_identity_affine = dx.abs() < 1e-3
            && dy.abs() < 1e-3
            && (scale_x_pct - 100.0).abs() < 1e-3
            && (scale_y_pct - 100.0).abs() < 1e-3
            && skew_x_deg.abs() < 1e-3
            && skew_y_deg.abs() < 1e-3
            && persp_x.abs() < 1e-4
            && persp_y.abs() < 1e-4;
        let native_preset_cmd = if is_identity_affine && flip_h && !flip_v && rotate_deg.abs() < 1e-3 {
            Some("edit.transform.flipHorizontal")
        } else if is_identity_affine && flip_v && !flip_h && rotate_deg.abs() < 1e-3 {
            Some("edit.transform.flipVertical")
        } else if is_identity_affine && !flip_h && !flip_v && (rotate_deg - 90.0).abs() < 1e-3 {
            Some("edit.transform.rotate90Cw")
        } else if is_identity_affine && !flip_h && !flip_v && ((rotate_deg + 90.0).abs() < 1e-3 || (rotate_deg - 270.0).abs() < 1e-3) {
            Some("edit.transform.rotate90Ccw")
        } else if is_identity_affine && !flip_h && !flip_v && (rotate_deg.abs() - 180.0).abs() < 1e-3 {
            Some("edit.transform.rotate180")
        } else {
            None
        };
        if let Some(preset_cmd) = native_preset_cmd {
            guard
                .session
                .execute(preset_cmd, json!({}))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        } else {
            let rect = {
                let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
                Self::active_layer_rect_f64(ds.doc(), ds.active_layer())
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
                "edit.transform",
                json!({ "rect": rect, "quad": quad, "interpolation": interpolation }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_gradient_pro(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        stops_hex: Vec<String>,
        reverse: bool,
        dither: bool,
        opacity: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        let (active_id, clip_to_active) = guard
            .session
            .active()
            .map(|d| {
                let aid = d.active_layer();
                (aid, should_clip_gradient_to_active_layer(d.doc(), aid, all_layers))
            })
            .unwrap_or((None, false));
        ensure_proxy_preview_locked(&mut guard)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05);
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, true);
        let stops_json = Self::build_gradient_stops_json(&stops_hex);
        ps.execute(
            "gradient.fill.create",
            json!({
                "from": [(safe_f32(from_x, 0.0) * scale) as f64, (safe_f32(from_y, 0.0) * scale) as f64],
                "to": [(safe_f32(to_x, 0.0) * scale) as f64, (safe_f32(to_y, 0.0) * scale) as f64],
                "style": style,
                "stops": stops_json,
                "reverse": reverse,
                "dither": dither,
                "opacity": safe_clamp_f32(if opacity <= 1.0 { opacity * 100.0 } else { opacity }, 1.0, 100.0, 100.0) as f64
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if clip_to_active {
            apply_adjustment_clipping_if_single(&mut ps, false);
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_gradient_pro(
        &self,
        from_x: f32,
        from_y: f32,
        to_x: f32,
        to_y: f32,
        style: String,
        stops_hex: Vec<String>,
        reverse: bool,
        dither: bool,
        opacity: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let all_layers = guard.effect_target_all_layers;
        let clip_to_active = guard
            .session
            .active()
            .map(|d| should_clip_gradient_to_active_layer(d.doc(), d.active_layer(), all_layers))
            .unwrap_or(false);
        let before_past = history_past_len(&guard.session);
        prepare_commit_target_for_adjustment(&mut guard.session, all_layers);
        let stops_json = Self::build_gradient_stops_json(&stops_hex);
        guard.session.execute(
            "gradient.fill.create",
            json!({
                "from": [safe_f32(from_x, 0.0) as f64, safe_f32(from_y, 0.0) as f64],
                "to": [safe_f32(to_x, 0.0) as f64, safe_f32(to_y, 0.0) as f64],
                "style": style,
                "stops": stops_json,
                "reverse": reverse,
                "dither": dither,
                "opacity": safe_clamp_f32(if opacity <= 1.0 { opacity * 100.0 } else { opacity }, 1.0, 100.0, 100.0) as f64
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if clip_to_active {
            apply_adjustment_clipping_if_single(&mut guard.session, false);
            collapse_history_since(&mut guard.session, before_past, Some("Degrade Dolgusu"));
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_adjustment_layer_pro(&self, kind: String, params_json: String) -> Result<(), EngineError> {
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let all_layers = guard.effect_target_all_layers;
        ensure_proxy_preview_locked(&mut guard)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, true);
        if ps.execute(&cmd, params).is_ok() {
            apply_adjustment_clipping_if_single(&mut ps, all_layers);
        }
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn create_adjustment_layer_pro(&self, kind: String, params_json: String) -> Result<DocumentInfo, EngineError> {
        let cmd = format!("layer.newAdjustmentLayer.{kind}");
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        let all_layers = guard.effect_target_all_layers;
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        prepare_commit_target_for_adjustment(&mut guard.session, all_layers);
        guard
            .session
            .execute(&cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        apply_adjustment_clipping_if_single(&mut guard.session, all_layers);
        collapse_history_since(&mut guard.session, before_past, None);
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_frame_layer_pro(&self, x: i32, y: i32, width: i32, height: i32, shape: String) -> Result<(), EngineError> {
        let sh = if shape == "ellipse" { "ellipse" } else { "rectangle" };
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let all_layers = guard.effect_target_all_layers;
        ensure_proxy_preview_locked(&mut guard)?;
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let scale = proxy.scale.max(0.05) as f64;
        let mut ps = prepare_proxy_session_for_target(proxy, active_id, all_layers, false);
        ps.execute(
            "layer.new.frame",
            json!({
                "x": ((x as f64) * scale).round() as i32,
                "y": ((y as f64) * scale).round() as i32,
                "width": (((width as f64) * scale).round() as i32).max(4),
                "height": (((height as f64) * scale).round() as i32).max(4),
                "shape": sh
            }),
        ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn create_frame_layer_pro(&self, x: i32, y: i32, width: i32, height: i32, shape: String, name: String) -> Result<DocumentInfo, EngineError> {
        let sh = if shape == "ellipse" { "ellipse" } else { "rectangle" };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let mut p = json!({
            "x": x,
            "y": y,
            "width": width.max(4),
            "height": height.max(4),
            "shape": sh
        });
        if !name.trim().is_empty() {
            p["name"] = json!(name.trim());
        }
        guard
            .session
            .execute("layer.new.frame", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn convert_active_layer_to_frame(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let p = if name.trim().is_empty() { json!({}) } else { json!({ "name": name.trim() }) };
        guard
            .session
            .execute("layer.frame.convert", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn distribute_layers_pro(&self, mode: String, layer_ids: Vec<u64>) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.as_str() {
            "topEdges" => "layer.distribute.topEdges",
            "verticalCenters" => "layer.distribute.verticalCenters",
            "bottomEdges" => "layer.distribute.bottomEdges",
            "leftEdges" => "layer.distribute.leftEdges",
            "horizontalCenters" => "layer.distribute.horizontalCenters",
            "rightEdges" => "layer.distribute.rightEdges",
            "horizontally" => "layer.distribute.horizontally",
            "vertically" => "layer.distribute.vertically",
            _ => "layer.distribute.horizontalCenters",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let targets: Vec<LayerId> = if layer_ids.len() >= 3 {
            layer_ids.into_iter().map(LayerId).collect()
        } else {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            ds.doc()
                .layers
                .iter()
                .filter(|l| l.visible && !l.locks.all && !l.locks.position && !l.name.eq_ignore_ascii_case("Background"))
                .map(|l| l.id)
                .collect()
        };
        if targets.len() < 3 {
            return Err(EngineError::CommandFailed {
                detail: "Katman dağıtma için en az 3 kilitsiz görünür katman gerekir".into(),
            });
        }
        let before_past = history_past_len(&guard.session);
        if let Err(e) = guard
            .session
            .execute("layer.select", json!({ "layer": targets[0].0, "mode": "replace" }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        for tid in &targets[1..] {
            if let Err(e) = guard
                .session
                .execute("layer.select", json!({ "layer": tid.0, "mode": "add" }))
            {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        if let Err(e) = guard.session.execute(cmd, json!({})) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Dağıt"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn align_layers_multi_pro(
        &self,
        edge: String,
        layer_ids: Vec<u64>,
    ) -> Result<DocumentInfo, EngineError> {
        let cmd = match edge.as_str() {
            "topEdges" => "layer.align.topEdges",
            "verticalCenters" => "layer.align.verticalCenters",
            "bottomEdges" => "layer.align.bottomEdges",
            "leftEdges" => "layer.align.leftEdges",
            "horizontalCenters" => "layer.align.horizontalCenters",
            "rightEdges" => "layer.align.rightEdges",
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen hizalama yönü: {edge}"),
                })
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let to = if layer_ids.len() >= 2 { "layers" } else { "canvas" };
        if !layer_ids.is_empty() {
            if let Err(e) = guard
                .session
                .execute("layer.select", json!({ "layer": layer_ids[0], "mode": "replace" }))
            {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            for &lid in &layer_ids[1..] {
                if let Err(e) = guard
                    .session
                    .execute("layer.select", json!({ "layer": lid, "mode": "add" }))
                {
                    rollback_history_to(&mut guard.session, before_past);
                    return Err(EngineError::CommandFailed { detail: e.to_string() });
                }
            }
        }
        if let Err(e) = guard.session.execute(cmd, json!({ "to": to })) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Hizala"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn group_layers_multi_pro(
        &self,
        layer_ids: Vec<u64>,
        name: String,
    ) -> Result<DocumentInfo, EngineError> {
        if layer_ids.len() < 2 {
            return Err(EngineError::InvalidParams {
                detail: "Gruplamak için en az 2 katman seçmelisiniz".into(),
            });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        if let Err(e) = guard
            .session
            .execute("layer.select", json!({ "layer": layer_ids[0], "mode": "replace" }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        for &lid in &layer_ids[1..] {
            if let Err(e) = guard
                .session
                .execute("layer.select", json!({ "layer": lid, "mode": "add" }))
            {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        let group_name = if name.trim().is_empty() { "Grup" } else { name.trim() };
        if let Err(e) = guard
            .session
            .execute("layer.new.groupFromLayers", json!({ "name": group_name }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Grupla"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn get_layer_effects_json(&self, layer_id: u64) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let (resolved_id, cloned_effects) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let target_id = if layer_id != 0 {
                LayerId(layer_id)
            } else {
                ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                    detail: "Aktif katman seçili değil".into(),
                })?
            };
            let layer = ds
                .doc()
                .layer(target_id)
                .ok_or_else(|| EngineError::CommandFailed {
                    detail: "Katman bulunamadı".into(),
                })?;
            (target_id.0, layer.effects.clone())
        };
        let count = cloned_effects.items.len();
        if count == 0 {
            return Err(EngineError::CommandFailed {
                detail: "Bu katmanda kopyalanacak fx stili yok. Çözüm: Önce Katman Stilleri (fx) panelinden bir efekt uygulayın.".into(),
            });
        }
        guard.copied_effects = Some(cloned_effects);
        Ok(json!({ "copied": true, "count": count, "sourceLayer": resolved_id }).to_string())
    }

    pub fn apply_layer_effects_json_pro(
        &self,
        layer_id: u64,
        _effects_json: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let copied = guard.copied_effects.clone().filter(|e| !e.items.is_empty()).ok_or_else(|| {
            EngineError::CommandFailed {
                detail: "Önce bir katmandan stil kopyalayın. Çözüm: Kaynak katmanda 'Stili Kopyala'ya dokunun.".into(),
            }
        })?;
        let target_id = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            if layer_id != 0 {
                LayerId(layer_id)
            } else {
                ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
                    detail: "Stil yapıştırılacak katman seçili değil".into(),
                })?
            }
        };
        guard
            .session
            .edit("Katman Stilini Yapıştır", |doc, _| {
                if doc.effective_locks(target_id).all {
                    return Err(photocraft_engine::EngineError::Other(
                        "Katman tamamen kilitli — stil yapıştırmak için önce Katmanlar panelinden kilidi açın".into(),
                    ));
                }
                let l = doc
                    .layer_mut(target_id)
                    .ok_or_else(|| photocraft_engine::EngineError::Other("Katman bulunamadı".into()))?;
                let mut next = copied.clone();
                next.enabled = true;
                l.effects = next;
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn new_swatch_group_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let gname = if name.trim().is_empty() { "Özel Kartela" } else { name.trim() };
        let val = guard
            .session
            .execute("swatches.newGroup", json!({ "name": gname }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_gradient_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("gradient.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn actions_duplicate(&self, action_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("actions.duplicate", json!({ "action": action_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_style_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("style.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_style_preset_pro(
        &self,
        preset_name: String,
        group_name: String,
        additive: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Stil şablonu adı boş".into() });
        }
        let mut guard = self.core.lock();
        if let Some(ds) = guard.session.active() {
            if let Some(aid) = ds.active_layer() {
                if ds.doc().effective_locks(aid).all {
                    return Err(EngineError::CommandFailed {
                        detail: "Sebep: Aktif katman kilitli. Çözüm: Katmanlar panelinden kilidi kaldırın.".into(),
                    });
                }
            }
        }
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("add".into(), json!(additive));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        guard
            .session
            .execute("style.presets.apply", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn reset_style_presets_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("style.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_style_contours_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.layerStyle.contours.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn new_style_contour_pro(&self, name: String, preset_curve: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let curve = match preset_curve.trim() {
            "cone" => json!({"name": "Cone", "points": [[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]], "corners": [false, true, false]}),
            "ring" => json!({"name": "Ring", "points": [[0.0, 0.0], [0.25, 0.85], [0.5, 0.15], [0.75, 0.9], [1.0, 0.0]], "corners": [false, false, false, false, false]}),
            "gaussian" => json!({"name": "Gaussian", "points": [[0.0, 0.0], [0.3, 0.25], [0.7, 0.85], [1.0, 1.0]], "corners": [false, false, false, false]}),
            _ => json!({"name": "Linear", "points": [[0.0, 0.0], [1.0, 1.0]], "corners": [false, false]}),
        };
        let mut params = serde_json::Map::new();
        params.insert("contour".into(), curve);
        if !name.trim().is_empty() {
            params.insert("name".into(), json!(name.trim()));
        }
        let val = guard
            .session
            .execute("layer.layerStyle.contours.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn delete_style_contour_pro(&self, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.layerStyle.contours.delete", json!({ "name": name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn apply_gradient_fill_layer_pro(
        &self,
        stops_hex: Vec<String>,
        style: String,
        angle_deg: f32,
        scale_pct: f32,
        reverse: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if stops_hex.len() < 2 {
            return Err(EngineError::InvalidParams { detail: "Degrade katmanı için en az 2 renk durağı gerekli".into() });
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let n = (stops_hex.len() - 1).max(1) as f64;
        let stops: Vec<Value> = stops_hex
            .iter()
            .enumerate()
            .map(|(i, hx)| json!([(i as f64) / n, hx.trim()]))
            .collect();
        guard
            .session
            .execute(
                "gradient.presets.apply",
                json!({
                    "stops": stops,
                    "style": if style.trim().is_empty() { "linear" } else { style.trim() },
                    "angle": safe_clamp_f32(angle_deg, -180.0, 180.0, 0.0) as f64,
                    "scale": safe_clamp_f32(scale_pct, 10.0, 1000.0, 100.0) as f64,
                    "reverse": reverse
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn reset_gradient_presets_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("gradient.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_pattern_pro(&self, pattern_id: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("pattern.rename", json!({ "pattern": pattern_id.trim(), "name": new_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn rename_swatch_group_pro(&self, group_name: String, new_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("swatches.renameGroup", json!({ "group": group_name.trim(), "name": new_name.trim() }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn get_active_smart_filters(&self) -> Result<Vec<SmartFilterItem>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let Some(aid) = ds.active_layer() else {
            return Ok(Vec::new());
        };
        let Some(layer) = ds.doc().layer(aid) else {
            return Ok(Vec::new());
        };
        match &layer.content {
            LayerContent::Smart(sm) => Ok(sm
                .smart_filters
                .iter()
                .enumerate()
                .map(|(i, sf)| SmartFilterItem {
                    index: i as u32,
                    command: sf.command.clone(),
                    opacity: sf.opacity,
                    visible: sf.visible,
                    blend_mode: format!("{:?}", sf.blend),
                    params_json: serde_json::to_string(&sf.params).unwrap_or_else(|_| "{}".into()),
                })
                .collect()),
            _ => Ok(Vec::new()),
        }
    }

    pub fn replace_smart_object_contents_bytes(&self, bytes: Vec<u8>, ext: String) -> Result<DocumentInfo, EngineError> {
        let clean_ext = match ext.to_lowercase().as_str() {
            "jpg" | "jpeg" => "jpg",
            "webp" => "webp",
            "psd" => "psd",
            _ => "png",
        };
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp_path = std::env::temp_dir().join(format!("sbc_so_replace_{ts}.{clean_ext}"));
        std::fs::write(&tmp_path, &bytes)
            .map_err(|e| EngineError::CommandFailed { detail: format!("Geçici dosya yazılamadı: {e}") })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let res = guard
            .session
            .execute(
                "layer.smartObjects.replaceContents",
                json!({ "path": tmp_path.to_string_lossy().to_string() }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() });
        let _ = std::fs::remove_file(&tmp_path);
        res?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_smart_filter_visible(&self, index: u32, visible: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.smartFilter.setVisible", json!({ "index": index, "visible": visible }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_smart_filter(&self, index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.smartFilter.delete", json!({ "index": index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn move_smart_filter(&self, from_index: u32, to_index: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.smartFilter.move", json!({ "index": from_index, "to": to_index }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn clear_smart_filters(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.smartFilter.clearSmartFilters", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn merge_visible_layers_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.mergeVisible", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_hidden_layers_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.delete.hiddenLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_smart_filter_blending_pro(
        &self,
        index: u32,
        blend_mode: String,
        opacity_pct: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let trimmed = blend_mode.trim();
        let safe_blend = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("PassThrough") {
            "Normal"
        } else {
            trimmed
        };
        let op = if opacity_pct.is_finite() {
            opacity_pct.clamp(0.0, 100.0)
        } else {
            100.0
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(
                "layer.smartFilter.blendingOptions",
                json!({ "index": index, "blend": safe_blend, "opacity": op }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_smart_filter_params_pro(
        &self,
        index: u32,
        params_json: String,
        replace: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(params_json.trim()).map_err(|e| {
            EngineError::InvalidParams {
                detail: format!("Geçersiz JSON parametreleri: {e}"),
            }
        })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(
                "layer.smartFilter.setParams",
                json!({ "index": index, "params": params, "replace": replace }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_smart_filter_pro(
        &self,
        index: u32,
        blend_mode: String,
        opacity_pct: f32,
        params_json: String,
        replace: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(params_json.trim()).map_err(|e| {
            EngineError::InvalidParams {
                detail: format!("Geçersiz JSON parametreleri: {e}"),
            }
        })?;
        let trimmed = blend_mode.trim();
        let safe_blend = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("PassThrough") {
            "Normal"
        } else {
            trimmed
        };
        let op = if opacity_pct.is_finite() {
            opacity_pct.clamp(0.0, 100.0)
        } else {
            100.0
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        if let Err(e) = guard.session.execute(
            "layer.smartFilter.blendingOptions",
            json!({ "index": index, "blend": safe_blend, "opacity": op }),
        ) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        if let Err(e) = guard.session.execute(
            "layer.smartFilter.setParams",
            json!({ "index": index, "params": params, "replace": replace }),
        ) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Akıllı Filtre Düzenle"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_smart_object_stack_mode_pro(
        &self,
        mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let m = match mode.trim() {
            "none"
            | "median"
            | "mean"
            | "maximum"
            | "minimum"
            | "range"
            | "standardDeviation"
            | "variance"
            | "summation"
            | "entropy"
            | "kurtosis"
            | "skewness" => mode.trim(),
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Geçersiz akıllı nesne yığın modu: {other}"),
                });
            }
        };
        let cmd = format!("layer.smartObjects.stackMode.{m}");
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(&cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn auto_align_layers_pro(
        &self,
        layer_ids: Vec<u64>,
        projection: String,
    ) -> Result<DocumentInfo, EngineError> {
        let proj = match projection.trim() {
            "auto" | "perspective" | "cylindrical" | "spherical" | "collage" | "reposition" => {
                projection.trim()
            }
            _ => "auto",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = Self::select_raster_layers_for_align_blend(&mut guard.session, &layer_ids)?;
        if let Err(e) = guard
            .session
            .execute("edit.autoAlignLayers", json!({ "projection": proj }))
        {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Otomatik Hizala"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn auto_blend_layers_pro(
        &self,
        layer_ids: Vec<u64>,
        method: String,
        seamless_tones: bool,
        halo_control: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let m = match method.trim() {
            "panorama" | "stack" => method.trim(),
            _ => "stack",
        };
        let halo = if halo_control.is_finite() {
            f64::from(halo_control.clamp(0.0, 1.0))
        } else {
            0.0
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = Self::select_raster_layers_for_align_blend(&mut guard.session, &layer_ids)?;
        if let Err(e) = guard.session.execute(
            "edit.autoBlendLayers",
            json!({ "method": m, "seamlessTones": seamless_tones, "haloControl": halo }),
        ) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Katmanları Otomatik Harmanla"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn toggle_layer_mask_linked_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.layerMask.linked", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn move_layer_mask_to_pro(
        &self,
        target_layer_id: u64,
        copy_mask: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let src_id = guard
            .session
            .active()
            .and_then(|ds| ds.active_layer())
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Aktif katman seçili değil".into(),
            })?
            .0;
        guard
            .session
            .execute(
                "layer.layerMask.moveTo",
                json!({
                    "layer": src_id,
                    "to": target_layer_id,
                    "copy": copy_mask
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn get_gradient_fill_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("gradient.fill.get", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub fn set_gradient_fill_pro(&self, params_json: String) -> Result<DocumentInfo, EngineError> {
        let params: Value = serde_json::from_str(&params_json)
            .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("gradient.fill.set", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn edit_gradient_fill_stop_pro(
        &self,
        action: String,
        kind: String,
        index: Option<u32>,
        location: Option<f32>,
        color_hex: Option<String>,
        opacity_pct: Option<f32>,
    ) -> Result<DocumentInfo, EngineError> {
        let clean_kind = if kind.trim().is_empty() { "color".to_string() } else { kind };
        let mut map = serde_json::Map::new();
        map.insert("action".into(), json!(action));
        map.insert("kind".into(), json!(clean_kind));
        if let Some(i) = index {
            map.insert("index".into(), json!(i));
        }
        if let Some(loc) = location {
            map.insert("location".into(), json!(loc.clamp(0.0, 1.0) as f64));
        }
        if let Some(c) = color_hex.filter(|s| !s.trim().is_empty()) {
            map.insert("color".into(), json!(c));
        }
        if let Some(op) = opacity_pct {
            map.insert("opacity".into(), json!(op.clamp(0.0, 100.0) as f64));
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("gradient.fill.stop", Value::Object(map))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Toggles Layers panel isolation (`select.isolateLayers`) for the currently selected layer(s)
    /// and returns the list of isolated layer IDs (empty when isolation is turned off).
    pub fn toggle_isolate_active_layer_pro(&self) -> Result<Vec<u64>, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("select.isolateLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        let ids: Vec<u64> = val
            .get("layers")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default();
        Ok(ids)
    }

    pub fn save_style_preset_pro(&self, name: String, group_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("name".into(), json!(if name.trim().is_empty() { "Özel Stil" } else { name.trim() }));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        let val = guard
            .session
            .execute("style.presets.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }
}

impl KastamonuEngine {
    pub(super) fn build_gradient_stops_json(stops_hex: &[String]) -> Value {
        let list: Vec<String> = if stops_hex.len() >= 2 {
            stops_hex.to_vec()
        } else if stops_hex.len() == 1 {
            vec![stops_hex[0].clone(), "#000000".to_string()]
        } else {
            vec!["#FF6B00".to_string(), "#6C5CE7".to_string()]
        };
        let n = (list.len() - 1).max(1) as f64;
        Value::Array(
            list.iter()
                .enumerate()
                .map(|(i, hex)| json!([(i as f64) / n, hex]))
                .collect(),
        )
    }

    pub(super) fn active_layer_rect_f64(doc: &Document, active_id: Option<LayerId>) -> [f64; 4] {
        let b = active_id
            .and_then(|id| doc.layer(id))
            .and_then(|l| match &l.content {
                LayerContent::Raster(s) => {
                    let cb = s.content_bounds();
                    if cb.is_empty() { None } else { Some(cb) }
                }
                _ => None,
            })
            .unwrap_or_else(|| doc.bounds());
        [b.x0 as f64, b.y0 as f64, b.x1 as f64, b.y1 as f64]
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_transform_pro_quad(
        rect: [f64; 4],
        dx: f64,
        dy: f64,
        scale_x_pct: f64,
        scale_y_pct: f64,
        rotate_deg: f64,
        skew_x_deg: f64,
        skew_y_deg: f64,
        persp_x: f64,
        persp_y: f64,
        flip_h: bool,
        flip_v: bool,
        reference: &str,
    ) -> [[f64; 2]; 4] {
        let [x0, y0, x1, y1] = rect;
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let (px, py) = match reference {
            "topLeft" => (x0, y0),
            "top" => (cx, y0),
            "topRight" => (x1, y0),
            "left" => (x0, cy),
            "right" => (x1, cy),
            "bottomLeft" => (x0, y1),
            "bottom" => (cx, y1),
            "bottomRight" => (x1, y1),
            _ => (cx, cy),
        };
        let sx = (scale_x_pct / 100.0).clamp(0.05, 5.0) * if flip_h { -1.0 } else { 1.0 };
        let sy = (scale_y_pct / 100.0).clamp(0.05, 5.0) * if flip_v { -1.0 } else { 1.0 };
        let tx = skew_x_deg.clamp(-60.0, 60.0).to_radians().tan();
        let ty = skew_y_deg.clamp(-60.0, 60.0).to_radians().tan();
        let (sin_r, cos_r) = rotate_deg.to_radians().sin_cos();
        let p_x = (persp_x / 100.0).clamp(-0.45, 0.45);
        let p_y = (persp_y / 100.0).clamp(-0.45, 0.45);
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let mut out = [[0.0f64; 2]; 4];
        for (i, [cx0, cy0]) in corners.iter().enumerate() {
            let mut lx = cx0 - px;
            let mut ly = cy0 - py;
            if i == 0 || i == 1 { lx *= 1.0 - p_x; } else { lx *= 1.0 + p_x; }
            if i == 0 || i == 3 { ly *= 1.0 - p_y; } else { ly *= 1.0 + p_y; }
            lx *= sx;
            ly *= sy;
            let skx = lx + ly * tx;
            let sky = ly + lx * ty;
            let rx = skx * cos_r - sky * sin_r;
            let ry = skx * sin_r + sky * cos_r;
            out[i] = [px + rx + dx, py + ry + dy];
        }
        out
    }

    fn select_raster_layers_for_align_blend(
        session: &mut Session,
        layer_ids: &[u64],
    ) -> Result<usize, EngineError> {
        let targets: Vec<LayerId> = {
            let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
            let doc = ds.doc();
            let mut explicit: Vec<LayerId> = Vec::new();
            for &raw_id in layer_ids {
                let lid = LayerId(raw_id);
                if !explicit.contains(&lid)
                    && doc
                        .layer(lid)
                        .is_some_and(|l| matches!(l.content, LayerContent::Raster(_)))
                {
                    explicit.push(lid);
                }
            }
            if explicit.len() >= 2 {
                explicit
            } else {
                doc.layers
                    .iter()
                    .filter(|l| l.visible && matches!(l.content, LayerContent::Raster(_)))
                    .map(|l| l.id)
                    .collect()
            }
        };
        if targets.len() < 2 {
            return Err(EngineError::InvalidParams {
                detail: "auto_align_needs_two_pixel_layers".into(),
            });
        }
        let before_past = history_past_len(session);
        if let Err(e) =
            session.execute("layer.select", json!({ "layer": targets[0].0, "mode": "replace" }))
        {
            rollback_history_to(session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        for tid in &targets[1..] {
            if let Err(e) =
                session.execute("layer.select", json!({ "layer": tid.0, "mode": "add" }))
            {
                rollback_history_to(session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        }
        Ok(before_past)
    }

}
