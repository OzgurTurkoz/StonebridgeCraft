//! Faz 10 (v3.5.0) — PhotoCraft %100 Vektör, Canlı Şekil, Yol/Segment, SVG/AI ve Tipografi Pro FFI modülü.
//! Saf DAG: başka domain modüllerini import etmez; yalnızca `super::KastamonuEngine` ve `super::types` kullanır.

use serde_json::{Map, Value, json};

use super::KastamonuEngine;
use super::types::{DocumentInfo, EngineError};

fn path_name_or_work(raw: &str) -> &str {
    let t = raw.trim();
    if t.is_empty() { "work" } else { t }
}

fn validate_path_op(raw: &str) -> Result<&'static str, EngineError> {
    match raw.trim() {
        "combine" => Ok("combine"),
        "subtract" => Ok("subtract"),
        "intersect" => Ok("intersect"),
        "exclude" => Ok("exclude"),
        other => Err(EngineError::CommandFailed {
            detail: format!("Geçersiz yol işlemi: '{other}'"),
        }),
    }
}

#[uniffi::export]
impl KastamonuEngine {
    // =========================================================================
    // GRUP A: Canlı Şekil Düzenleme & Yardımcılar
    // =========================================================================

    pub fn get_shape_info_pro(&self, layer_id: Option<u64>) -> Result<String, EngineError> {
        let params = match layer_id {
            Some(id) => json!({ "layer": id }),
            None => json!({}),
        };
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("shape.info", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn edit_shape_pro(
        &self,
        layer_id: Option<u64>,
        params_json: String,
    ) -> Result<DocumentInfo, EngineError> {
        let parsed: Value = serde_json::from_str(params_json.trim()).map_err(|e| {
            EngineError::CommandFailed {
                detail: format!("Geçersiz şekil JSON parametresi: {e}"),
            }
        })?;
        let mut map = match parsed {
            Value::Object(m) => m,
            _ => {
                return Err(EngineError::CommandFailed {
                    detail: "Şekil parametreleri JSON nesnesi olmalıdır".into(),
                });
            }
        };
        if let Some(id) = layer_id {
            map.insert("layer".into(), json!(id));
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("shape.edit", Value::Object(map))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn rasterize_shape_layer_pro(
        &self,
        layer_id: Option<u64>,
    ) -> Result<DocumentInfo, EngineError> {
        let (cmd, params) = match layer_id {
            Some(id) => ("shape.rasterize", json!({ "layer": id })),
            None => ("layer.rasterize.shape", json!({})),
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

    pub fn new_guides_from_shape_pro(
        &self,
        layer_id: Option<u64>,
    ) -> Result<DocumentInfo, EngineError> {
        let params = match layer_id {
            Some(id) => json!({ "layer": id }),
            None => json!({}),
        };
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("view.newGuidesFromShape", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // =========================================================================
    // GRUP B: Gelişmiş Yol (Path) & Segment Düzenleme
    // =========================================================================

    pub fn get_path_info_pro(&self, path_name: String) -> Result<String, EngineError> {
        let params = json!({ "name": path_name_or_work(&path_name) });
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("path.info", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn set_path_json_pro(
        &self,
        path_name: String,
        path_json: String,
        op: Option<String>,
    ) -> Result<DocumentInfo, EngineError> {
        let parsed: Value = serde_json::from_str(path_json.trim()).map_err(|e| {
            EngineError::CommandFailed {
                detail: format!("Geçersiz yol JSON verisi: {e}"),
            }
        })?;
        let mut map = Map::new();
        map.insert("name".into(), json!(path_name_or_work(&path_name)));
        map.insert("path".into(), parsed);
        if let Some(op_raw) = op {
            if !op_raw.trim().is_empty() {
                let valid_op = validate_path_op(&op_raw)?;
                map.insert("op".into(), json!(valid_op));
            }
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.set", Value::Object(map))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn bend_path_segment_pro(
        &self,
        path_name: String,
        subpath: u32,
        knot: u32,
        t: f64,
        dx: f64,
        dy: f64,
    ) -> Result<DocumentInfo, EngineError> {
        if !t.is_finite() || !dx.is_finite() || !dy.is_finite() {
            return Err(EngineError::CommandFailed {
                detail: "Segment bükme parametreleri sonlu sayı olmalıdır".into(),
            });
        }
        let safe_t = t.clamp(0.05, 0.95);
        let safe_dx = dx.clamp(-100_000.0, 100_000.0);
        let safe_dy = dy.clamp(-100_000.0, 100_000.0);
        let params = json!({
            "name": path_name_or_work(&path_name),
            "subpath": subpath,
            "knot": knot,
            "t": safe_t,
            "move": [safe_dx, safe_dy],
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.bendSegment", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_path_segment_pro(
        &self,
        path_name: String,
        subpath: u32,
        knot: u32,
    ) -> Result<DocumentInfo, EngineError> {
        let params = json!({
            "name": path_name_or_work(&path_name),
            "subpath": subpath,
            "knot": knot,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.deleteSegment", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn set_path_operation_pro(
        &self,
        path_name: String,
        subpaths: Vec<u32>,
        op: String,
    ) -> Result<DocumentInfo, EngineError> {
        if subpaths.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "En az bir alt yol seçilmelidir".into(),
            });
        }
        let valid_op = validate_path_op(&op)?;
        let params = json!({
            "name": path_name_or_work(&path_name),
            "subpaths": subpaths,
            "op": valid_op,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.setOperation", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn merge_path_shape_components_pro(
        &self,
        path_name: String,
        tolerance: f64,
    ) -> Result<DocumentInfo, EngineError> {
        if !tolerance.is_finite() {
            return Err(EngineError::CommandFailed {
                detail: "Bileşen birleştirme toleransı sonlu sayı olmalıdır".into(),
            });
        }
        let safe_tol = tolerance.clamp(0.05, 10.0);
        let params = json!({
            "name": path_name_or_work(&path_name),
            "tolerance": safe_tol,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.mergeShapeComponents", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn path_to_shape_pro(
        &self,
        path_name: String,
        fill_hex: String,
        stroke_hex: Option<String>,
        stroke_width: f64,
        layer_name: Option<String>,
    ) -> Result<DocumentInfo, EngineError> {
        let fill = fill_hex.trim();
        let safe_fill = if fill.is_empty() { "#38BDF8" } else { fill };
        let mut map = Map::new();
        map.insert("name".into(), json!(path_name_or_work(&path_name)));
        map.insert("fill".into(), json!(safe_fill));
        if let Some(sh) = stroke_hex {
            let trimmed = sh.trim();
            if !trimmed.is_empty() && stroke_width.is_finite() && stroke_width > 0.0 {
                map.insert(
                    "stroke".into(),
                    json!({
                        "color": trimmed,
                        "width": stroke_width.clamp(0.1, 500.0),
                    }),
                );
            }
        }
        if let Some(ln) = layer_name {
            let trimmed = ln.trim();
            if !trimmed.is_empty() {
                map.insert("layerName".into(), json!(trimmed));
            }
        }
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.toShape", Value::Object(map))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn fill_path_pro(
        &self,
        path_name: String,
        color_hex: String,
        opacity: f64,
        blend_mode: String,
        feather: f64,
        anti_alias: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if !opacity.is_finite() || !feather.is_finite() {
            return Err(EngineError::CommandFailed {
                detail: "Yol dolgu opaklık ve yumuşatma değerleri sonlu olmalıdır".into(),
            });
        }
        let safe_color = if color_hex.trim().is_empty() {
            "#FFFFFF"
        } else {
            color_hex.trim()
        };
        let safe_mode = if blend_mode.trim().is_empty() {
            "Normal"
        } else {
            blend_mode.trim()
        };
        let params = json!({
            "name": path_name_or_work(&path_name),
            "color": safe_color,
            "opacity": opacity.clamp(0.0, 100.0),
            "mode": safe_mode,
            "feather": feather.clamp(0.0, 250.0),
            "antiAlias": anti_alias,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.fill", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stroke_path_pro(
        &self,
        path_name: String,
        tool: String,
        size: f64,
        hardness: f64,
        opacity: f64,
        color_hex: String,
        simulate_pressure: bool,
    ) -> Result<DocumentInfo, EngineError> {
        if !size.is_finite() || !hardness.is_finite() || !opacity.is_finite() {
            return Err(EngineError::CommandFailed {
                detail: "Yol kontur boyut, sertlik ve opaklık değerleri sonlu olmalıdır".into(),
            });
        }
        let safe_tool = if tool.trim().is_empty() {
            "brush"
        } else {
            tool.trim()
        };
        let safe_color = if color_hex.trim().is_empty() {
            "#FFFFFF"
        } else {
            color_hex.trim()
        };
        let params = json!({
            "name": path_name_or_work(&path_name),
            "tool": safe_tool,
            "size": size.clamp(0.5, 5000.0),
            "hardness": hardness.clamp(0.0, 1.0),
            "opacity": opacity.clamp(0.0, 100.0),
            "color": safe_color,
            "simulatePressure": simulate_pressure,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.stroke", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn rename_path_pro(
        &self,
        path_name: String,
        new_name: String,
    ) -> Result<DocumentInfo, EngineError> {
        let to = new_name.trim();
        if to.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Yeni yol adı boş olamaz".into(),
            });
        }
        let params = json!({
            "name": path_name_or_work(&path_name),
            "to": to,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("path.rename", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn delete_path_pro(&self, path_name: String) -> Result<DocumentInfo, EngineError> {
        let params = json!({ "name": path_name_or_work(&path_name) });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.delete", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn transform_path_pro(
        &self,
        path_name: String,
        translate_x: f64,
        translate_y: f64,
        scale_x: f64,
        scale_y: f64,
        angle_deg: f64,
    ) -> Result<DocumentInfo, EngineError> {
        if !translate_x.is_finite()
            || !translate_y.is_finite()
            || !scale_x.is_finite()
            || !scale_y.is_finite()
            || !angle_deg.is_finite()
        {
            return Err(EngineError::CommandFailed {
                detail: "Yol dönüştürme parametreleri sonlu sayı olmalıdır".into(),
            });
        }
        if !(0.01..=100.0).contains(&scale_x.abs()) || !(0.01..=100.0).contains(&scale_y.abs()) {
            return Err(EngineError::CommandFailed {
                detail: "Ölçek değerleri 0.01 ile 100.0 aralığında olmalıdır".into(),
            });
        }
        let params = json!({
            "name": path_name_or_work(&path_name),
            "translateX": translate_x.clamp(-100_000.0, 100_000.0),
            "translateY": translate_y.clamp(-100_000.0, 100_000.0),
            "scaleX": scale_x,
            "scaleY": scale_y,
            "angle": angle_deg,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("path.transform", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    // =========================================================================
    // GRUP C: Kırpma Yolu & Şekil Stili Kopyala / Yapıştır
    // =========================================================================

    pub fn set_clipping_path_pro(
        &self,
        saved_path_name: String,
        flatness: f64,
    ) -> Result<DocumentInfo, EngineError> {
        let name = saved_path_name.trim();
        if name.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Kırpma yolu adı boş olamaz".into(),
            });
        }
        if !flatness.is_finite() {
            return Err(EngineError::CommandFailed {
                detail: "Düzlük (flatness) değeri sonlu sayı olmalıdır".into(),
            });
        }
        let params = json!({
            "name": name,
            "flatness": flatness.clamp(0.0, 100.0),
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("path.clippingPath.set", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn clear_clipping_path_pro(&self) -> Result<DocumentInfo, EngineError> {
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard
            .session
            .execute("path.clippingPath.clear", json!({}))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn path_style_clipboard_pro(
        &self,
        action: String,
        layer_id: Option<u64>,
    ) -> Result<DocumentInfo, EngineError> {
        let (cmd, params) = match action.trim() {
            "copyFill" => ("path.style.copyFill", json!({})),
            "copyStroke" => ("path.style.copyStroke", json!({})),
            "pasteFill" => (
                "path.style.pasteFill",
                match layer_id {
                    Some(id) => json!({ "layer": id }),
                    None => json!({}),
                },
            ),
            "pasteStroke" => (
                "path.style.pasteStroke",
                match layer_id {
                    Some(id) => json!({ "layer": id }),
                    None => json!({}),
                },
            ),
            other => {
                return Err(EngineError::CommandFailed {
                    detail: format!("Geçersiz stil pano eylemi: '{other}'"),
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

    // =========================================================================
    // GRUP D: SVG & Illustrator Vektör Dışa Aktarma / Güncelleme
    // =========================================================================

    pub fn export_smart_object_svg_pro(
        &self,
        layer_id: Option<u64>,
    ) -> Result<String, EngineError> {
        let params = match layer_id {
            Some(id) => json!({ "layer": id }),
            None => json!({}),
        };
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("layer.smartObjects.exportSvg", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    pub fn update_smart_object_svg_pro(
        &self,
        document_id: u64,
        layer_id: u64,
        svg_content: String,
        fingerprint: String,
        contents_id: u64,
    ) -> Result<DocumentInfo, EngineError> {
        if svg_content.trim().is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "SVG içeriği boş olamaz".into(),
            });
        }
        if svg_content.len() > 16 * 1024 * 1024 {
            return Err(EngineError::CommandFailed {
                detail: "SVG içeriği 16 MB sınırını aşıyor".into(),
            });
        }
        let fp = fingerprint.trim();
        if fp.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Akıllı Nesne parmak izi (fingerprint) boş olamaz".into(),
            });
        }
        let params = json!({
            "document": document_id,
            "layer": layer_id,
            "svg": svg_content,
            "fingerprint": fp,
            "contentsId": contents_id,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.smartObjects.updateSvg", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_smart_object_vector_source_pro(
        &self,
        document_id: u64,
        layer_id: u64,
        source_base64: String,
        extension: String,
        preview_svg: String,
        fingerprint: String,
        contents_id: u64,
    ) -> Result<DocumentInfo, EngineError> {
        let ext = extension.trim().to_ascii_lowercase();
        if !matches!(ext.as_str(), "ai" | "pdf" | "eps") {
            return Err(EngineError::CommandFailed {
                detail: format!("Desteklenmeyen vektör uzantısı: '{ext}' (yalnızca ai, pdf, eps)"),
            });
        }
        if source_base64.len() > 24 * 1024 * 1024 {
            return Err(EngineError::CommandFailed {
                detail: "Vektör kaynak verisi 24 MB Base64 sınırını aşıyor".into(),
            });
        }
        if preview_svg.len() > 16 * 1024 * 1024 {
            return Err(EngineError::CommandFailed {
                detail: "Önizleme SVG verisi 16 MB sınırını aşıyor".into(),
            });
        }
        if source_base64.trim().is_empty()
            || preview_svg.trim().is_empty()
            || fingerprint.trim().is_empty()
        {
            return Err(EngineError::CommandFailed {
                detail: "Vektör kaynak verisi, önizleme SVG ve parmak izi boş olamaz".into(),
            });
        }
        let params = json!({
            "document": document_id,
            "layer": layer_id,
            "sourceBase64": source_base64.trim(),
            "extension": ext,
            "previewSvg": preview_svg,
            "fingerprint": fingerprint.trim(),
            "contentsId": contents_id,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        guard
            .session
            .execute("layer.smartObjects.updateVectorSource", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        self.info_from_locked(&guard)
    }

    pub fn export_paths_to_illustrator_pro(
        &self,
        paths_scope: String,
    ) -> Result<String, EngineError> {
        let scope = if paths_scope.trim().is_empty() {
            "all"
        } else {
            paths_scope.trim()
        };
        let params = json!({ "paths": scope });
        let mut guard = self.core.lock();
        let val = guard
            .session
            .execute("file.export.pathsToIllustrator", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        Ok(val.to_string())
    }

    // =========================================================================
    // GRUP E: Metin Bul/Değiştir & Eksik Tipografi Stilleri
    // =========================================================================

    #[allow(clippy::too_many_arguments)]
    pub fn find_and_replace_text_pro(
        &self,
        find: String,
        replace: String,
        action: String,
        case_sensitive: bool,
        whole_word: bool,
        forward: bool,
        all_layers: bool,
    ) -> Result<String, EngineError> {
        if find.is_empty() {
            return Err(EngineError::CommandFailed {
                detail: "Aranacak metin boş olamaz".into(),
            });
        }
        let act = action.trim();
        if !matches!(act, "findNext" | "change" | "changeFind" | "changeAll") {
            return Err(EngineError::CommandFailed {
                detail: format!("Geçersiz bul/değiştir eylemi: '{act}'"),
            });
        }
        let params = json!({
            "find": find,
            "replace": replace,
            "action": act,
            "caseSensitive": case_sensitive,
            "wholeWord": whole_word,
            "forward": forward,
            "allLayers": all_layers,
        });
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let val = guard
            .session
            .execute("edit.findAndReplaceText", params)
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn manage_text_style_pro(
        &self,
        is_paragraph: bool,
        action: String,
        style_id: Option<u32>,
        name: Option<String>,
        attrs_json: Option<String>,
        replace_attrs: bool,
    ) -> Result<String, EngineError> {
        let act = action.trim();
        if !matches!(act, "duplicate" | "rename" | "redefine" | "set") {
            return Err(EngineError::CommandFailed {
                detail: format!("Geçersiz metin stili eylemi: '{act}'"),
            });
        }
        let prefix = if is_paragraph {
            "type.paragraphStyle."
        } else {
            "type.characterStyle."
        };
        let mut map = Map::new();
        if let Some(id) = style_id {
            map.insert("id".into(), json!(id));
        }
        match act {
            "rename" => {
                let nm = name.as_deref().map(str::trim).unwrap_or("");
                if nm.is_empty() {
                    return Err(EngineError::CommandFailed {
                        detail: "Yeni stil adı boş olamaz".into(),
                    });
                }
                map.insert("name".into(), json!(nm));
            }
            "set" => {
                let raw_attrs = attrs_json.as_deref().map(str::trim).unwrap_or("");
                let parsed: Value = serde_json::from_str(raw_attrs).map_err(|e| {
                    EngineError::CommandFailed {
                        detail: format!("Geçersiz stil öznitelik JSON verisi: {e}"),
                    }
                })?;
                if !parsed.is_object() {
                    return Err(EngineError::CommandFailed {
                        detail: "Stil öznitelikleri JSON nesnesi olmalıdır".into(),
                    });
                }
                map.insert("attrs".into(), parsed);
                map.insert("replace".into(), json!(replace_attrs));
                if let Some(nm) = name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    map.insert("name".into(), json!(nm));
                }
            }
            _ => {}
        }
        let cmd = format!("{prefix}{act}");
        let mut guard = self.core.lock();
        guard.dismiss_compare();
        guard.clear_proxy_preview();
        let val = guard
            .session
            .execute(&cmd, Value::Object(map))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
        guard.mark_full_dirty();
        Ok(val.to_string())
    }

    pub fn toggle_opentype_stylistic_set_pro(
        &self,
        set_index: u32,
    ) -> Result<DocumentInfo, EngineError> {
        if !(1..=20).contains(&set_index) {
            return Err(EngineError::CommandFailed {
                detail: format!("OpenType stilistik set 1 ile 20 arasında olmalıdır (verilen: {set_index})"),
            });
        }
        let cmd = format!("type.openType.stylisticSets.set{set_index}");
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
}
