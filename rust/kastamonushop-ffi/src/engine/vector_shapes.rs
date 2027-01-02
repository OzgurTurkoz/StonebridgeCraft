use std::sync::Arc;
use photocraft_doc::{Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError, LayerBounds, LayerThumbnail, TextLayerStyle, TextProExtras};
use super::helpers::{collapse_history_since, exact_layer_bounds_locked, history_past_len, render_layer_thumbnail_from_region, rollback_history_to, safe_clamp_f32, safe_clamp_f64, safe_div_f32, safe_f32, safe_f64, serialize_text_char_runs_json};
use super::proxy::{ensure_proxy_preview_locked, execute_filter_cmd_with_target};


use super::text_vector::{active_vector_target_is_shape_layer, build_shape_params, offset_path_knots};

#[uniffi::export]
impl KastamonuEngine {
    pub fn update_proxy_shape(
        &self,
        kind: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        corner_radius: f32,
        sides: u32,
        rotation_deg: f32,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        let active_id = guard.session.active().and_then(|ds| ds.active_layer());
        guard.dismiss_compare();
        ensure_proxy_preview_locked(&mut guard)?;
        let Some(proxy) = guard.proxy_preview.as_mut() else {
            return Ok(());
        };
        let mut ps = Session::new();
        ps.add_document((*proxy.base_doc).clone(), None);
        ps.set_active(0);
        if active_id.is_some() {
            ps.set_active_layer(active_id);
        }
        let sc = proxy.scale;
        let params = build_shape_params(
            &kind,
            x0 * sc,
            y0 * sc,
            x1 * sc,
            y1 * sc,
            &fill_hex,
            &stroke_hex,
            stroke_width * sc,
            corner_radius * sc,
            sides,
        );
        ps.execute("shape.create", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if rotation_deg.is_finite() && rotation_deg.abs() > 0.05 {
            ps.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": safe_clamp_f32(rotation_deg, -360.0, 360.0, 0.0) as f64,
                    "interpolation": "bilinear"
                }),
            ).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        proxy.session = ps;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn create_shape_layer(
        &self,
        kind: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        corner_radius: f32,
        sides: u32,
        rotation_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let before_past = history_past_len(&guard.session);
        let params = build_shape_params(
            &kind,
            x0,
            y0,
            x1,
            y1,
            &fill_hex,
            &stroke_hex,
            stroke_width,
            corner_radius,
            sides,
        );
        guard
            .session
            .execute("shape.create", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if rotation_deg.is_finite() && rotation_deg.abs() > 0.05 {
            if let Err(e) = guard.session.execute(
                "edit.transform",
                json!({
                    "dx": 0.0,
                    "dy": 0.0,
                    "scaleX": 100.0,
                    "scaleY": 100.0,
                    "rotate": rotation_deg as f64,
                    "interpolation": "bicubic"
                }),
            ) {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
            collapse_history_since(&mut guard.session, before_past, Some("Vektör Şekil"));
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_active_path_json(&self) -> Result<String, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let active_id = ds.active_layer();

        // Prefer active Shape layer path, then work_path, then first saved path
        let mut source = "none";
        let mut found_path: Option<&photocraft_doc::Path> = None;
        if let Some(aid) = active_id {
            if let Some(layer) = doc.layers.iter().find(|l| l.id == aid) {
                if let LayerContent::Shape(ref shape) = layer.content {
                    source = "layer";
                    found_path = Some(&shape.path);
                }
            }
        }
        if found_path.is_none() {
            if let Some(ref wp) = doc.work_path {
                source = "work";
                found_path = Some(wp);
            } else if let Some(first) = doc.paths.first() {
                source = "saved";
                found_path = Some(&first.path);
            }
        }

        let mut subpaths_json = Vec::new();
        if let Some(p) = found_path {
            for sp in &p.subpaths {
                let knots: Vec<Value> = sp
                    .knots
                    .iter()
                    .map(|k| {
                        json!({
                            "ax": k.anchor.x, "ay": k.anchor.y,
                            "ix": k.in_ctrl.x, "iy": k.in_ctrl.y,
                            "ox": k.out_ctrl.x, "oy": k.out_ctrl.y,
                            "smooth": k.smooth
                        })
                    })
                    .collect();
                subpaths_json.push(json!({ "closed": sp.closed, "knots": knots }));
            }
        }
        Ok(json!({ "source": source, "subpaths": subpaths_json }).to_string())
    }

    pub fn vector_move_anchor_pro(
        &self,
        subpath: u32,
        knot: u32,
        dx: f64,
        dy: f64,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "anchors": [[subpath, knot]], "move": [safe_f64(dx, 0.0), safe_f64(dy, 0.0)] });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.moveAnchors", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_move_handle_pro(
        &self,
        subpath: u32,
        knot: u32,
        handle: String,
        to_x: f64,
        to_y: f64,
        independent: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let h = if handle == "in" { "in" } else { "out" };
        let mut p = json!({
            "subpath": subpath,
            "knot": knot,
            "handle": h,
            "to": [safe_f64(to_x, 0.0), safe_f64(to_y, 0.0)],
            "independent": independent
        });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.moveHandle", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_convert_point_pro(&self, subpath: u32, knot: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "subpath": subpath, "knot": knot, "curvature": true });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.convertPoint", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_add_anchor_pro(&self, subpath: u32, knot: u32, t: f64) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "subpath": subpath, "knot": knot, "t": safe_clamp_f64(t, 0.05, 0.95, 0.5) });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.addAnchor", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_delete_anchor_pro(&self, subpath: u32, knot: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let mut p = json!({ "subpath": subpath, "knot": knot });
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute("path.deleteAnchor", p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_path_selection_pro(&self, op: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = match op.as_str() {
            "add" => "path.addToSelection",
            "subtract" => "path.subtractFromSelection",
            "intersect" => "path.intersectWithSelection",
            _ => "path.toSelection",
        };
        let mut p = json!({});
        if active_vector_target_is_shape_layer(&guard.session) {
            p["name"] = json!("layer");
        }
        guard
            .session
            .execute(cmd, p)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_offset_path_pro(&self, offset_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let active_id = ds.active_layer();

        let src_path = active_id
            .and_then(|aid| doc.layers.iter().find(|l| l.id == aid))
            .and_then(|l| match &l.content {
                LayerContent::Shape(shape) => Some((true, shape.path.clone())),
                _ => None,
            })
            .or_else(|| doc.work_path.as_ref().map(|p| (false, p.clone())))
            .or_else(|| doc.paths.first().map(|np| (false, np.path.clone())))
            .ok_or_else(|| EngineError::CommandFailed {
                detail: "Ofset Yol için aktif bir vektör şekil veya çalışma yolu bulunamadı".into(),
            })?;

        let new_path = offset_path_knots(&src_path.1, f64::from(safe_clamp_f32(offset_px, -200.0, 200.0, 0.0)));
        guard
            .session
            .edit("Ofset Yol", |doc, active| {
                if src_path.0 {
                    if let Some(aid) = *active {
                        if let Some(layer) = doc.layers.iter().find(|l| l.id == aid).cloned() {
                            if let LayerContent::Shape(mut shape) = layer.content {
                                shape.path = new_path.clone();
                                shape.cache = None;
                                let mut created = Layer::new(
                                    format!("{} (Ofset {:+.0}px)", layer.name, offset_px),
                                    LayerContent::Shape(shape),
                                );
                                created.opacity = layer.opacity;
                                created.blend = layer.blend;
                                let new_id = created.id;
                                doc.layers.push(created);
                                *active = Some(new_id);
                            }
                        }
                    }
                } else {
                    doc.work_path = Some(new_path.clone());
                }
                Ok(())
            })
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn apply_bezier_path_pro(
        &self,
        points_json: String,
        closed: bool,
        action: String,
        stroke_width: f32,
        color_hex: String,
    ) -> Result<DocumentInfo, EngineError> {
        let raw: Vec<[f64; 2]> = serde_json::from_str(&points_json)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        if raw.len() < 2 {
            return Err(EngineError::CommandFailed { detail: "En az 2 yol noktası gerekli".into() });
        }
        // Smooth Chaikin subdivision (2 passes) for silky vector curves
        let mut pts = raw;
        if pts.len() >= 3 {
            for _ in 0..2 {
                let mut next = Vec::with_capacity(pts.len() * 2);
                let n = pts.len();
                if !closed {
                    next.push(pts[0]);
                }
                let segs = if closed { n } else { n - 1 };
                for i in 0..segs {
                    let a = pts[i];
                    let b = pts[(i + 1) % n];
                    next.push([0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]]);
                    next.push([0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1]]);
                }
                if !closed {
                    next.push(pts[n - 1]);
                }
                pts = next;
            }
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        match action.as_str() {
            "select" => {
                let poly: Vec<Value> = pts.iter().map(|p| json!([p[0], p[1]])).collect();
                guard
                    .session
                    .execute("select.lasso", json!({ "points": poly, "mode": "replace", "feather": 0.0 }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
            "fill" => {
                let poly: Vec<Value> = pts.iter().map(|p| json!([p[0], p[1]])).collect();
                guard
                    .session
                    .execute("select.lasso", json!({ "points": poly, "mode": "replace", "feather": 0.0 }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                guard
                    .session
                    .execute("edit.fill", json!({ "color": color_hex, "opacity": 1.0 }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
                let _ = guard.session.execute("select.deselect", json!({}));
                guard.mark_selection_dirty();
            }
            _ => {
                // "stroke": paint along path using PhotoCraft brush tool
                let mut stroke_pts: Vec<Value> = pts.iter().map(|p| json!([p[0], p[1], 1.0])).collect();
                if closed && pts.len() >= 3 {
                    stroke_pts.push(json!([pts[0][0], pts[0][1], 1.0]));
                }
                guard
                    .session
                    .execute(
                        "paint.stroke",
                        json!({
                            "points": stroke_pts,
                            "size": safe_clamp_f32(stroke_width, 1.0, 200.0, 1.0),
                            "hardness": 0.9,
                            "opacity": 1.0,
                            "flow": 1.0,
                            "color": color_hex
                        }),
                    )
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn combine_shape_layers_pro(&self, op: String, layer_ids: Vec<u64>) -> Result<DocumentInfo, EngineError> {
        let cmd = match op.as_str() {
            "unite" => "layer.combineShapes.unite",
            "subtract" | "subtractFrontShape" => "layer.combineShapes.subtractFrontShape",
            "intersect" | "intersectShapeAreas" => "layer.combineShapes.intersectShapeAreas",
            "exclude" | "excludeOverlappingShapes" => "layer.combineShapes.excludeOverlappingShapes",
            "merge" | "mergeShapeComponents" => "layer.combineShapes.mergeShapeComponents",
            _ => "layer.combineShapes.unite",
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        // Collect target shape layer IDs: either caller-specified or top 2 visible shape layers
        let targets: Vec<LayerId> = if layer_ids.len() >= 2 {
            layer_ids.into_iter().map(LayerId).collect()
        } else {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let mut shapes: Vec<LayerId> = ds
                .doc()
                .layers
                .iter()
                .filter(|l| l.visible && matches!(l.content, LayerContent::Shape(_)))
                .map(|l| l.id)
                .collect();
            if shapes.len() >= 2 {
                let n = shapes.len();
                shapes.split_off(n - 2)
            } else {
                Vec::new()
            }
        };
        if targets.len() >= 2 {
            guard
                .session
                .execute("layer.select", json!({ "layer": targets[0].0 }))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            for tid in &targets[1..] {
                guard
                    .session
                    .execute("layer.select", json!({ "layer": tid.0, "mode": "add" }))
                    .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
            }
        }
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_proxy_vector_mask_shape_pro(
        &self,
        shape: String,
        cx_norm: f32,
        cy_norm: f32,
        w_norm: f32,
        h_norm: f32,
        invert: bool,
    ) -> Result<(), EngineError> {
        let mut guard = self.core.lock();
        ensure_proxy_preview_locked(&mut guard)?;
        let active_id = guard.session.active().and_then(|d| d.active_layer());
        let proxy = guard.proxy_preview.as_mut().ok_or(EngineError::NoActiveDocument)?;
        let pw = proxy.base_doc.size.width.max(1) as f64;
        let ph = proxy.base_doc.size.height.max(1) as f64;
        let path_json = Self::build_vector_mask_path_json(
            &shape,
            pw * (safe_clamp_f32(cx_norm, 0.05, 0.95, 0.5) as f64),
            ph * (safe_clamp_f32(cy_norm, 0.05, 0.95, 0.5) as f64),
            pw * (safe_clamp_f32(w_norm, 0.05, 1.0, 0.5) as f64) * 0.5,
            ph * (safe_clamp_f32(h_norm, 0.05, 1.0, 0.5) as f64) * 0.5,
        );
        let mut ps = Session::new();
        let _ = ps.open_document(proxy.base_doc.as_ref().clone(), None);
        if let Some(aid) = active_id {
            ps.set_active_layer(Some(aid));
        }
        if ps.active().and_then(|ds| ds.active_layer().and_then(|id| ds.doc().layer(id))).map(|l| l.vector_mask.is_some()).unwrap_or(false) {
            ps.execute("layer.vectorMask.delete", json!({}))
                .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        }
        ps.execute("layer.vectorMask.add", json!({ "path": path_json, "hide": invert }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        proxy.session = ps;
        proxy.selection_only = false;
        guard.mark_proxy_frame_dirty();
        Ok(())
    }

    pub fn apply_vector_mask_shape_pro(
        &self,
        shape: String,
        cx_norm: f32,
        cy_norm: f32,
        w_norm: f32,
        h_norm: f32,
        invert: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let (dw, dh) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            (ds.doc().size.width.max(1) as f64, ds.doc().size.height.max(1) as f64)
        };
        let path_json = Self::build_vector_mask_path_json(
            &shape,
            dw * (safe_clamp_f32(cx_norm, 0.05, 0.95, 0.5) as f64),
            dh * (safe_clamp_f32(cy_norm, 0.05, 0.95, 0.5) as f64),
            dw * (safe_clamp_f32(w_norm, 0.05, 1.0, 0.5) as f64) * 0.5,
            dh * (safe_clamp_f32(h_norm, 0.05, 1.0, 0.5) as f64) * 0.5,
        );
        if guard.session.execute("layer.vectorMask.info", json!({})).ok().and_then(|v| v.get("density").and_then(Value::as_f64)).is_some() { guard.session.execute("layer.vectorMask.delete", json!({})).map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?; }
        guard
            .session
            .execute("layer.vectorMask.add", json!({ "path": path_json, "hide": invert }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

}
