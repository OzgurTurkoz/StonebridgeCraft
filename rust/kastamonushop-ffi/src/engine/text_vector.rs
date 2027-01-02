use std::sync::Arc;
use photocraft_doc::{Layer, LayerContent, LayerId};
use photocraft_engine::Session;
use photocraft_geom::Rect;
use serde_json::{Value, json};
use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError, LayerBounds, LayerThumbnail, TextLayerStyle, TextProExtras};
pub(super) use super::helpers::build_shape_params;
use super::helpers::{active_vector_target_is_shape_layer, apply_text_paragraph_and_runs_locked, center_align_point_text_layer_if_needed, collapse_history_since, normalize_text_align, offset_path_knots, exact_layer_bounds_locked, history_past_len, render_layer_thumbnail_from_region, rollback_history_to, safe_clamp_f32, safe_clamp_f64, safe_div_f32, safe_f32, safe_f64, serialize_text_char_runs_json};
use super::proxy::{ensure_proxy_preview_locked, execute_filter_cmd_with_target};

#[uniffi::export]
impl KastamonuEngine {
    /// Creates a real PhotoCraft text layer using Android system fonts (`/system/fonts`).
    /// Converts desired pixel height `size_px` into exact document points via `doc.resolution_dpi`.
    /// Registers an in-memory TrueType/OpenType font (e.g. bundled APK studio fonts)
    /// into PhotoCraft's global text engine and returns the discovered font family names.

    /// Returns all available font family names (bundled studio fonts + Android system fonts).

    /// If the currently active layer is a PhotoCraft Text layer, returns its full typography properties
    /// so the Typography Studio opens in `type.edit` mode automatically.

    /// Creates a new PhotoCraft text layer (`type.create`) or edits an existing text layer in-place
    /// (`type.edit` + `type.setStyle`) + optional curved text warp (`type.warpText`).
    #[allow(clippy::too_many_arguments)]

    /// Live 60 FPS proxy preview for Typography Studio (especially curved Text Warp `type.warpText`).
    /// Renders the exact PhotoCraft text + warp directly on the 512px proxy document so the user sees
    /// real-time bending, distortion, font, and alignment while dragging sliders.
    #[allow(clippy::too_many_arguments)]
    /// v2.2.0 Parça 1: Applies Text Pro non-destructive extras (Stroke, Drop Shadow, Outer Glow,
    /// Gradient Overlay, Opacity, Blend Mode, Rotation & optional Background Pill Box) to the active text layer.


    /// v2.9.58 — Converts the active text layer between Point Text and Paragraph Text
    /// (`type.convertToParagraphText` / `type.convertToPointText`).






    /// Creates an anti-aliased glyph-shaped selection mask (`type.createSelection`) without leaving a text layer behind.
    #[allow(clippy::too_many_arguments)]

    /// Rasterizes the currently active Text layer into a normal editable pixel layer (`type.rasterize`).


    /// Tiled upstream Unsharp Mask sharpen (`filter.sharpen.unsharpMask`) with transparency, lock & selection parity.
    pub fn apply_sharpen_fast(&self, amount: f32) -> Result<DocumentInfo, EngineError> {
        let amt = safe_clamp_f32(amount, 0.0, 250.0, 0.0);
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.clear_proxy_preview();
        guard.dismiss_compare();
        let all_layers = guard.effect_target_all_layers;
        if amt >= 1.0 {
            execute_filter_cmd_with_target(
                &mut guard.session,
                all_layers,
                "filter.sharpen.unsharpMask",
                json!({ "amount": amt as f64, "radius": 1.5, "threshold": 0 }),
                Some("Keskinleştirme"),
            )?;
        }
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// 60 FPS Live Proxy Preview for Vector Shapes (`shape.create`).
    #[allow(clippy::too_many_arguments)]

    /// Commits a native Vector Shape layer (`shape.create`) — movable, scalable, rotatable & compatible with Layer FX.
    #[allow(clippy::too_many_arguments)]

    pub fn artboard_new_pro(
        &self,
        name: String,
        width: u32,
        height: u32,
        bg_mode: String,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let w = width.clamp(64, 4096) as f64;
        let h = height.clamp(64, 4096) as f64;
        let bg = match bg_mode.as_str() {
            "black" => "black",
            "transparent" => "transparent",
            _ => "white",
        };
        let has_artboard = guard
            .session
            .active()
            .map(|ds| ds.doc().layers.iter().any(|l| l.artboard().is_some()))
            .unwrap_or(false);
        let mut ab_params = json!({
            "name": if name.trim().is_empty() { "Tasarım Yüzeyi".to_string() } else { name.trim().to_string() },
            "rect": [0.0, 0.0, w, h],
            "background": bg
        });
        if !has_artboard {
            ab_params["takeBackground"] = json!(true);
        }
        guard
            .session
            .execute("layer.new.artboard", ab_params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn artboard_add_beside_pro(
        &self,
        side: String,
        duplicate: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let s = match side.as_str() {
            "left" | "top" | "bottom" => side,
            _ => "right".to_string(),
        };
        guard
            .session
            .execute("layer.artboard.addBeside", json!({ "side": s, "duplicate": duplicate }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn artboard_from_layers_pro(&self, name: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute(
                "layer.new.artboardFromLayers",
                json!({ "name": if name.trim().is_empty() { "Artboard".to_string() } else { name.trim().to_string() } }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn slice_list_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("slice.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn slice_action_pro(
        &self,
        action: String,
        rows: u32,
        cols: u32,
    ) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let before_past = history_past_len(&guard.session);
        let res = match action.as_str() {
            "fromLayer" => guard.session.execute("layer.newLayerBasedSlice", json!({})),
            "fromGuides" => guard.session.execute("slice.fromGuides", json!({})),
            "divide" => {
                let r = rows.clamp(1, 12);
                let c = cols.clamp(1, 12);
                let has_slices = guard.session.execute("slice.list", json!({})).ok().and_then(|v| v.get("slices").and_then(Value::as_array).map(|a| !a.is_empty())).unwrap_or(false);
                if !has_slices { if let Err(e) = guard.session.execute("layer.newLayerBasedSlice", json!({})) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); } }
                guard.session.execute(
                    "slice.divide",
                    json!({ "number": 1, "horizontal": r, "vertical": c })
                )
            }
            "clear" => guard.session.execute("view.clearSlices", json!({})),
            _ => guard.session.execute("slice.list", json!({})),
        };
        let val = match res {
            Ok(v) => v,
            Err(e) => {
                rollback_history_to(&mut guard.session, before_past);
                return Err(EngineError::CommandFailed { detail: e.to_string() });
            }
        };
        if matches!(action.as_str(), "fromLayer" | "fromGuides" | "divide" | "clear") {
            collapse_history_since(&mut guard.session, before_past, Some("Dilimleme"));
        }
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn type_opentype_toggle_pro(
        &self,
        feature: String,
        enabled: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let cmd = match feature.as_str() {
            "standardLigatures" => "type.openType.standardLigatures",
            "discretionaryLigatures" => "type.openType.discretionaryLigatures",
            "swash" => "type.openType.swash",
            "stylisticAlternates" => "type.openType.stylisticAlternates",
            "contextualAlternates" => "type.openType.contextualAlternates",
            "titlingAlternates" => "type.openType.titlingAlternates",
            "fractions" => "type.openType.fractions",
            "oldstyle" => "type.openType.oldstyle",
            "ordinals" => "type.openType.ordinals",
            "ornaments" => "type.openType.ornaments",
            "set1" => "type.openType.stylisticSets.set1",
            "set2" => "type.openType.stylisticSets.set2",
            "set3" => "type.openType.stylisticSets.set3",
            "set4" => "type.openType.stylisticSets.set4",
            "set5" => "type.openType.stylisticSets.set5",
            "set6" => "type.openType.stylisticSets.set6",
            "set7" => "type.openType.stylisticSets.set7",
            "set8" => "type.openType.stylisticSets.set8",
            "set9" => "type.openType.stylisticSets.set9",
            "set10" => "type.openType.stylisticSets.set10",
            "set11" => "type.openType.stylisticSets.set11",
            "set12" => "type.openType.stylisticSets.set12",
            "set13" => "type.openType.stylisticSets.set13",
            "set14" => "type.openType.stylisticSets.set14",
            "set15" => "type.openType.stylisticSets.set15",
            "set16" => "type.openType.stylisticSets.set16",
            "set17" => "type.openType.stylisticSets.set17",
            "set18" => "type.openType.stylisticSets.set18",
            "set19" => "type.openType.stylisticSets.set19",
            "set20" => "type.openType.stylisticSets.set20",
            _ => return Err(EngineError::InvalidParams { detail: format!("Bilinmeyen OpenType özelliği: {feature}") }),
        };
        guard
            .session
            .execute(cmd, json!({ "on": enabled }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("OpenType Özelliği"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_text_numerals_pro(&self, style: String) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let cmd = match style.as_str() {
            "default" => "type.openType.numerals.default",
            "lining" => "type.openType.numerals.lining",
            "oldstyle" => "type.openType.numerals.oldstyle",
            "proportional" => "type.openType.numerals.proportional",
            "tabular" => "type.openType.numerals.tabular",
            "proportionalLining" => "type.openType.numerals.proportionalLining",
            "tabularLining" => "type.openType.numerals.tabularLining",
            "proportionalOldstyle" => "type.openType.numerals.proportionalOldstyle",
            "tabularOldstyle" => "type.openType.numerals.tabularOldstyle",
            _ => return Err(EngineError::InvalidParams { detail: format!("Bilinmeyen rakam stili: {style}") }),
        };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Rakam Biçimi"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_text_styles_json(&self, paragraph: bool) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let cmd = if paragraph { "type.paragraphStyle.list" } else { "type.characterStyle.list" };
        let res = guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(res.to_string())
    }

    pub fn create_text_style_pro(&self, paragraph: bool, name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let before_past = history_past_len(&guard.session);
        let cmd = if paragraph { "type.paragraphStyle.new" } else { "type.characterStyle.new" };
        let trimmed = name.trim();
        let params = if trimmed.is_empty() {
            json!({ "fromSelection": true })
        } else {
            json!({ "name": trimmed, "fromSelection": true })
        };
        let res = guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Metin Stili Kaydet"));
        Ok(res.to_string())
    }

    pub fn apply_text_style_pro(&self, paragraph: bool, style_id: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let cmd = if paragraph { "type.paragraphStyle.apply" } else { "type.characterStyle.apply" };
        guard
            .session
            .execute(cmd, json!({ "id": style_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Metin Stili Uygula"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_text_style_pro(&self, paragraph: bool, style_id: u32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let before_past = history_past_len(&guard.session);
        let cmd = if paragraph { "type.paragraphStyle.delete" } else { "type.characterStyle.delete" };
        let res = guard
            .session
            .execute(cmd, json!({ "id": style_id }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Metin Stili Sil"));
        Ok(res.to_string())
    }

    pub fn save_or_load_default_type_styles_pro(&self, save: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let cmd = if save { "type.saveDefaultTypeStyles" } else { "type.loadDefaultTypeStyles" };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(
            &mut guard.session,
            before_past,
            Some(if save { "Varsayılan Stil Kaydet" } else { "Varsayılan Stil Yükle" }),
        );
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn hit_test_text_pro(&self, doc_x: f32, doc_y: f32) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = json!({
            "x": if doc_x.is_finite() { doc_x as f64 } else { 0.0 },
            "y": if doc_y.is_finite() { doc_y as f64 } else { 0.0 }
        });
        if let Some(aid) = guard.session.active().and_then(|ds| {
            let id = ds.active_layer()?;
            if matches!(ds.doc().layer(id).map(|l| &l.content), Some(LayerContent::Text(_))) {
                Some(id.0)
            } else {
                None
            }
        }) {
            params["layer"] = json!(aid);
        }
        let res = guard
            .session
            .execute("type.hitTest", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(res.to_string())
    }

    pub fn replace_all_missing_fonts_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        guard
            .session
            .execute("type.replaceAllMissingFonts", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Eksik Fontları Düzelt"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn update_all_text_layers_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        guard
            .session
            .execute("type.updateAllTextLayers", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Metin Katmanlarını Güncelle"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn type_orientation_pro(&self, vertical: bool) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        let cmd = if vertical { "type.orientation.vertical" } else { "type.orientation.horizontal" };
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn type_path_or_convert_pro(&self, action: String) -> Result<DocumentInfo, EngineError> {
        if action == "fillPath" {
            return self.fill_text_in_path_pro();
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let cmd = match action.as_str() {
            "attachToPath" => "type.attachToPath",
            "detachFromPath" => "type.detachFromPath",
            "convertToShape" => "type.convertToShape",
            "createWorkPath" => "type.createWorkPath",
            _ => return Err(EngineError::InvalidParams { detail: format!("Bilinmeyen metin eylemi: {action}") }),
        };
        let mut params = json!({});
        if action == "attachToPath" {
            let shape_id_opt = guard.session.active().and_then(|ds| {
                let doc = ds.doc();
                if doc.work_path.is_some() {
                    return None;
                }
                doc.layers
                    .iter()
                    .rev()
                    .find(|l| matches!(l.content, LayerContent::Shape(_)))
                    .map(|l| l.id.0)
            });
            if let Some(sid) = shape_id_opt {
                params["shape"] = json!(sid);
            }
        }
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_text_path_placement_pro(
        &self,
        start_px: f32,
        end_px: Option<f32>,
        flip: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let aid = guard
            .session
            .active()
            .and_then(|ds| ds.active_layer())
            .ok_or_else(|| EngineError::InvalidParams { detail: "Aktif metin katmanı bulunamadı".into() })?;
        let start_val = if start_px.is_finite() { start_px.max(0.0) as f64 } else { 0.0 };
        let end_val = match end_px {
            Some(e) if e.is_finite() => json!(e.max(start_px.max(0.0)) as f64),
            _ => Value::Null,
        };
        guard
            .session
            .execute(
                "type.setPathPlacement",
                json!({
                    "layer": aid.0,
                    "start": start_val,
                    "end": end_val,
                    "flip": flip
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Yol Metni Yerleşimi"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn fill_text_in_path_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let (has_work_path, shape_id_opt) = guard
            .session
            .active()
            .map(|ds| {
                let doc = ds.doc();
                let wp = doc.work_path.is_some();
                let sid = if wp {
                    None
                } else {
                    doc.layers
                        .iter()
                        .rev()
                        .find(|l| matches!(l.content, LayerContent::Shape(_)))
                        .map(|l| l.id.0)
                };
                (wp, sid)
            })
            .ok_or(EngineError::NoActiveDocument)?;
        let mut params = json!({});
        if !has_work_path {
            match shape_id_opt {
                Some(sid) => {
                    params["shape"] = json!(sid);
                }
                None => {
                    return Err(EngineError::InvalidParams {
                        detail: "Önce bir Vektör Şekil veya Kalem Yolu oluşturun".into(),
                    });
                }
            }
        }
        guard
            .session
            .execute("type.fillPath", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        collapse_history_since(&mut guard.session, before_past, Some("Şeklin İçine Metin Doldur"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn attach_text_to_circle_path_pro(
        &self,
        radius_norm: f32,
        start_px: f32,
        flip: bool,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let (aid, doc_w, doc_h) = {
            let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
            let id = ds
                .active_layer()
                .ok_or_else(|| EngineError::InvalidParams { detail: "Aktif metin katmanı bulunamadı".into() })?;
            if !matches!(ds.doc().layer(id).map(|l| &l.content), Some(LayerContent::Text(_))) {
                return Err(EngineError::InvalidParams {
                    detail: "Aktif katman bir metin katmanı değil".into(),
                });
            }
            let d = ds.doc();
            (id, d.size.width.max(1) as f32, d.size.height.max(1) as f32)
        };
        let r = (doc_w.min(doc_h) * safe_clamp_f32(radius_norm, 0.10, 0.48, 0.35)).max(24.0);
        let cx = doc_w * 0.5;
        let cy = doc_h * 0.5;
        let circle_params = build_shape_params(
            "ellipse",
            cx - r,
            cy - r,
            cx + r,
            cy + r,
            "",
            "#FFFFFF",
            1.0,
            0.0,
            4,
        );
        if let Err(e) = guard.session.execute("shape.create", circle_params) {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        let circle_id = guard
            .session
            .active()
            .and_then(|ds| ds.active_layer())
            .ok_or_else(|| EngineError::CommandFailed { detail: "Daire yolu oluşturulamadı".into() })?;
        if let Some(ds) = guard.session.active_mut() {
            let _ = ds.set_active_layer(Some(aid));
        }
        let start_val = if start_px.is_finite() { start_px.max(0.0) as f64 } else { 0.0 };
        let attach_res = guard.session.execute(
            "type.attachToPath",
            json!({
                "layer": aid.0,
                "shape": circle_id.0,
                "start": start_val,
                "flip": flip
            }),
        );
        if let Err(e) = guard.session.execute("layer.delete", json!({ "layer": circle_id.0 })) { rollback_history_to(&mut guard.session, before_past); return Err(EngineError::CommandFailed { detail: e.to_string() }); }
        if let Some(ds) = guard.session.active_mut() {
            let _ = ds.set_active_layer(Some(aid));
        }
        if let Err(e) = attach_res {
            rollback_history_to(&mut guard.session, before_past);
            return Err(EngineError::CommandFailed { detail: e.to_string() });
        }
        collapse_history_since(&mut guard.session, before_past, Some("Daireye Sar"));
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }









    /// Executes a Pen/Bezier vector path action: "select", "stroke", or "fill".




    pub fn delete_vector_mask_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.vectorMask.delete", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn rasterize_vector_mask_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.rasterize.vectorMask", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn list_shape_presets_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("shape.presets.list", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_proxy_shape_preset(
        &self,
        preset_name: String,
        group_name: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        keep_aspect: bool,
        rotation_deg: f32,
    ) -> Result<(), EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Ok(());
        }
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
        let sx0 = safe_f32(x0, 0.0);
        let sy0 = safe_f32(y0, 0.0);
        let sx1 = safe_f32(x1, 0.0);
        let sy1 = safe_f32(y1, 0.0);
        let lx = sx0.min(sx1) * sc;
        let ty = sy0.min(sy1) * sc;
        let rw = ((sx1 - sx0).abs() * sc).max(2.0);
        let rh = ((sy1 - sy0).abs() * sc).max(2.0);
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("keepAspect".into(), json!(keep_aspect));
        params.insert("rect".into(), json!([lx as f64, ty as f64, rw as f64, rh as f64]));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        if !fill_hex.trim().is_empty() {
            params.insert("fill".into(), json!(fill_hex.trim()));
        } else {
            params.insert("fill".into(), Value::Null);
        }
        let sw = safe_f32(stroke_width, 0.0);
        if sw > 0.05 && !stroke_hex.trim().is_empty() {
            params.insert(
                "stroke".into(),
                json!({ "color": stroke_hex.trim(), "width": safe_clamp_f32(sw * sc, 0.5, 200.0, 1.0) as f64 }),
            );
        }
        ps.execute("shape.presets.place", Value::Object(params))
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

    #[allow(clippy::too_many_arguments)]
    pub fn place_shape_preset_pro(
        &self,
        preset_name: String,
        group_name: String,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill_hex: String,
        stroke_hex: String,
        stroke_width: f32,
        keep_aspect: bool,
        rotation_deg: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let nm = preset_name.trim();
        if nm.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Şekil şablonu adı boş".into() });
        }
        let mut guard = self.core.lock();
        guard.live_stroke = None;
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let before_past = history_past_len(&guard.session);
        let mut params = serde_json::Map::new();
        params.insert("preset".into(), json!(nm));
        params.insert("keepAspect".into(), json!(keep_aspect));
        let sx0 = safe_f32(x0, 0.0);
        let sy0 = safe_f32(y0, 0.0);
        let sx1 = safe_f32(x1, 0.0);
        let sy1 = safe_f32(y1, 0.0);
        let rw = (sx1 - sx0).abs();
        let rh = (sy1 - sy0).abs();
        if rw > 1.0 && rh > 1.0 {
            let lx = sx0.min(sx1);
            let ty = sy0.min(sy1);
            params.insert("rect".into(), json!([lx as f64, ty as f64, rw as f64, rh as f64]));
        }
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        if !fill_hex.trim().is_empty() {
            params.insert("fill".into(), json!(fill_hex.trim()));
        } else {
            params.insert("fill".into(), Value::Null);
        }
        let sw = safe_f32(stroke_width, 0.0);
        if sw > 0.05 && !stroke_hex.trim().is_empty() {
            params.insert(
                "stroke".into(),
                json!({ "color": stroke_hex.trim(), "width": safe_clamp_f32(sw, 0.5, 200.0, 1.0) as f64 }),
            );
        }
        guard
            .session
            .execute("shape.presets.place", Value::Object(params))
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

    pub fn save_shape_preset_pro(&self, name: String, group_name: String) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let mut params = serde_json::Map::new();
        params.insert("name".into(), json!(if name.trim().is_empty() { "Özel Şekil" } else { name.trim() }));
        if !group_name.trim().is_empty() {
            params.insert("group".into(), json!(group_name.trim()));
        }
        let val = guard
            .session
            .execute("shape.presets.new", Value::Object(params))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn reset_shape_presets_pro(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("shape.presets.reset", json!({ "append": false }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn list_favorite_fonts_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("type.font.library", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn toggle_favorite_font_pro(&self, family: String) -> Result<String, EngineError> {
        let fam = family.trim();
        if fam.is_empty() {
            return Err(EngineError::InvalidParams { detail: "Yazı tipi adı boş olamaz".into() });
        }
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("type.font.favorite", json!({ "family": fam }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn set_warp_grid_size_pro(&self, size: u32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("edit.transform.warpGrid", json!({ "size": size.clamp(1, 16) }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn split_warp_grid_pro(&self, mode: String) -> Result<DocumentInfo, EngineError> {
        let cmd = match mode.trim() {
            "horizontal" => "edit.transform.splitWarpHorizontally",
            "vertical" => "edit.transform.splitWarpVertically",
            "crosswise" => "edit.transform.splitWarpCrosswise",
            "remove" => "edit.transform.removeWarpSplit",
            other => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Geçersiz warp bölme modu: {other}"),
                })
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(cmd, json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn vector_mask_action_pro(&self, action: String) -> Result<DocumentInfo, EngineError> {
        let (cmd, params) = match action.as_str() {
            "revealAll" => ("layer.vectorMask.revealAll", json!({})),
            "hideAll" => ("layer.vectorMask.hideAll", json!({})),
            "currentPath" => ("layer.vectorMask.currentPath", json!({"name": "work"})),
            "fromPath" => ("layer.vectorMask.fromPath", json!({"name": "work"})),
            "toggleEnabled" => ("layer.vectorMask.enabled", json!({})),
            "toggleLinked" => ("layer.vectorMask.linked", json!({})),
            "invert" => ("layer.vectorMask.edit", json!({"invert": true})),
            _ => {
                return Err(EngineError::InvalidParams {
                    detail: format!("Bilinmeyen vektör maske aksiyonu: {action}"),
                });
            }
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(cmd, params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn edit_vector_mask_props_pro(
        &self,
        density_pct: f32,
        feather_px: f32,
    ) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(
                "layer.vectorMask.edit",
                json!({
                    "density": safe_clamp_f32(density_pct, 0.0, 100.0, 100.0) as f64,
                    "feather": safe_clamp_f32(feather_px, 0.0, 1000.0, 0.0) as f64
                }),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn get_vector_mask_info_json(&self) -> Result<String, EngineError> {
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.vectorMask.info", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        serde_json::to_string(&val)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })
    }

    pub fn selection_to_work_path_pro(&self, tolerance_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(
                "select.toWorkPath",
                json!({"tolerance": safe_clamp_f32(tolerance_px, 0.5, 10.0, 2.0) as f64}),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn selection_to_shape_layer_pro(&self, tolerance_px: f32) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute(
                "select.convertToShape",
                json!({"tolerance": safe_clamp_f32(tolerance_px, 0.5, 10.0, 2.0) as f64}),
            )
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    /// Lists saved vector path names on the active document for Custom Path Symmetry.
    pub fn list_saved_paths_pro(&self) -> Result<Vec<String>, EngineError> {
        let guard = self.core.lock();
        let ds = guard.session.active().ok_or(EngineError::NoActiveDocument)?;
        Ok(ds.doc().paths.iter().map(|p| p.name.clone()).collect())
    }
}

impl KastamonuEngine {
    pub(super) fn build_vector_mask_path_json(shape: &str, cx: f64, cy: f64, rx: f64, ry: f64) -> Value {
        let knots: Vec<Value> = match shape {
            "ellipse" => {
                let kx = rx * 0.5522847498;
                let ky = ry * 0.5522847498;
                vec![
                    json!({"anchor": [cx, cy - ry], "in": [cx - kx, cy - ry], "out": [cx + kx, cy - ry], "smooth": true}),
                    json!({"anchor": [cx + rx, cy], "in": [cx + rx, cy - ky], "out": [cx + rx, cy + ky], "smooth": true}),
                    json!({"anchor": [cx, cy + ry], "in": [cx + kx, cy + ry], "out": [cx - kx, cy + ry], "smooth": true}),
                    json!({"anchor": [cx - rx, cy], "in": [cx - rx, cy + ky], "out": [cx - rx, cy - ky], "smooth": true}),
                ]
            }
            "roundedRect" => {
                let r = rx.min(ry) * 0.28;
                let k = r * 0.5522847498;
                let (l, t, ri, b) = (cx - rx, cy - ry, cx + rx, cy + ry);
                vec![
                    json!({"anchor": [l + r, t], "in": [l + r - k, t], "out": [l + r, t], "smooth": false}),
                    json!({"anchor": [ri - r, t], "in": [ri - r, t], "out": [ri - r + k, t], "smooth": false}),
                    json!({"anchor": [ri, t + r], "in": [ri, t + r - k], "out": [ri, t + r], "smooth": false}),
                    json!({"anchor": [ri, b - r], "in": [ri, b - r], "out": [ri, b - r + k], "smooth": false}),
                    json!({"anchor": [ri - r, b], "in": [ri - r + k, b], "out": [ri - r, b], "smooth": false}),
                    json!({"anchor": [l + r, b], "in": [l + r, b], "out": [l + r - k, b], "smooth": false}),
                    json!({"anchor": [l, b - r], "in": [l, b - r + k], "out": [l, b - r], "smooth": false}),
                    json!({"anchor": [l, t + r], "in": [l, t + r], "out": [l, t + r - k], "smooth": false}),
                ]
            }
            "triangle" => vec![
                json!([cx, cy - ry]),
                json!([cx + rx, cy + ry]),
                json!([cx - rx, cy + ry]),
            ],
            "diamond" => vec![
                json!([cx, cy - ry]),
                json!([cx + rx, cy]),
                json!([cx, cy + ry]),
                json!([cx - rx, cy]),
            ],
            "hexagon" => (0..6)
                .map(|i| {
                    let a = (i as f64) * std::f64::consts::PI / 3.0 - std::f64::consts::FRAC_PI_2;
                    json!([cx + rx * a.cos(), cy + ry * a.sin()])
                })
                .collect(),
            "star" => (0..10)
                .map(|i| {
                    let a = (i as f64) * std::f64::consts::PI / 5.0 - std::f64::consts::FRAC_PI_2;
                    let s = if i % 2 == 0 { 1.0 } else { 0.44 };
                    json!([cx + rx * s * a.cos(), cy + ry * s * a.sin()])
                })
                .collect(),
            _ => vec![
                json!([cx - rx, cy - ry]),
                json!([cx + rx, cy - ry]),
                json!([cx + rx, cy + ry]),
                json!([cx - rx, cy + ry]),
            ],
        };
        json!({
            "subpaths": [{
                "closed": true,
                "op": "combine",
                "knots": knots
            }],
            "fillRule": "nonzero"
        })
    }
}
