use super::{test_engine, test_exec};
use std::sync::Arc;
use parking_lot::Mutex;
use photocraft_color::PixelFormat;
use photocraft_doc::{LayerContent, LayerId};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::super::{EngineCore, KastamonuEngine};
use super::super::types::TextProExtras;
use super::super::helpers::{exact_layer_bounds_locked, history_past_len};
use super::super::text_vector::build_shape_params;

#[test]
fn test_v095_vector_shape_proxy_and_create_all_kinds() {
    let eng = test_engine();
    eng.new_document("shapes".into(), 200, 200).expect("new_document");
    let before = eng.get_layers().expect("layers").len();
    eng.begin_proxy_preview().expect("begin proxy");
    eng.update_proxy_shape("roundedRect".into(), 20.0, 20.0, 160.0, 140.0, "#4F9CFF".into(), "#FFFFFF".into(), 4.0, 16.0, 5, 0.0)
        .expect("proxy roundedRect");
    eng.end_proxy_preview();

    let _ = eng.create_shape_layer("rect".into(), 20.0, 20.0, 120.0, 100.0, "#FF4D4F".into(), "#FFFFFF".into(), 3.0, 0.0, 5, 0.0).expect("rect");
    let _ = eng.create_shape_layer("ellipse".into(), 40.0, 40.0, 160.0, 160.0, "#52C41A".into(), "".into(), 0.0, 0.0, 5, 0.0).expect("ellipse");
    let _ = eng.create_shape_layer("polygon".into(), 30.0, 30.0, 150.0, 150.0, "#FAAD14".into(), "#000000".into(), 2.0, 0.0, 6, 0.0).expect("polygon");
    let info = eng.create_shape_layer("line".into(), 10.0, 10.0, 180.0, 180.0, "".into(), "#FFFFFF".into(), 6.0, 0.0, 5, 0.0).expect("line");
    assert_eq!(info.layer_count as usize, before + 4);
}

#[test]
fn test_text_studio_create_with_full_typography_and_vertical() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 256, 256).unwrap();
    let info = eng
        .add_or_edit_text_layer(
            None,
            "Merhaba\nDünya".into(),
            128.0, 128.0, 48.0,
            "#FF4D4F".into(), "center".into(), "".into(),
            true, true, true, true, "all".into(), 120.0, 90.0,
            80.0, 1.5, true,
            "arc".into(), 45.0, 10.0, -5.0,
        )
        .unwrap();
    assert!(info.can_undo);
    let style = eng.get_active_text_layer_style().expect("active layer must be a text layer");
    assert!(style.text.contains("Merhaba"));
    assert!(style.vertical, "vertical orientation must round-trip");
    assert!(style.bold);
    assert!(style.italic);
    assert!(style.underline);
    assert!(style.strikethrough);
    assert_eq!(style.caps, "all");
    assert!((style.h_scale - 120.0).abs() < 1.0);
    assert!((style.v_scale - 90.0).abs() < 1.0);
    assert_eq!(style.warp_style, "arc");
    assert!((style.warp_bend - 45.0).abs() < 1.0);
}

#[test]
fn test_text_studio_edit_existing_layer_in_place() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 256, 256).unwrap();
    eng.add_or_edit_text_layer(
        None, "İlk Yazı".into(), 100.0, 100.0, 40.0,
        "#FFFFFF".into(), "left".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0,
        0.0, 1.2, false, "none".into(), 50.0, 0.0, 0.0,
    ).unwrap();
    let initial_layers = eng.get_layers().unwrap().len();
    let st1 = eng.get_active_text_layer_style().unwrap();

    eng.add_or_edit_text_layer(
        Some(st1.layer_id), "Güncel Başlık".into(), 140.0, 160.0, 10.0,
        "#FFEC3D".into(), "center".into(), "".into(),
        true, false, true, false, "small".into(), 110.0, 105.0,
        120.0, 1.4, false, "flag".into(), -35.0, 0.0, 0.0,
    ).unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), initial_layers, "type.edit must update existing layer without duplicating");
    let st2 = eng.get_active_text_layer_style().unwrap();
    assert_eq!(st2.layer_id, st1.layer_id);
    assert_eq!(st2.text, "Güncel Başlık");
    assert!(st2.bold && st2.underline);
    assert_eq!(st2.warp_style, "flag");
    assert!((st2.size_px - 10.0).abs() < 1.0, "small 10px text size must round-trip");
}

#[test]
fn test_list_available_fonts_and_empty_register() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    assert!(eng.register_font_bytes(Vec::new()).is_empty());
    let _fonts = eng.list_available_fonts();
}

#[test]
fn test_text_create_selection_mask_and_rasterize() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 256, 256).unwrap();
    let sel_info = eng.create_text_selection_mask(
        "MASK".into(), 128.0, 128.0, 64.0, "center".into(), "".into(),
        true, false, "all".into(), 100.0, 100.0, 0.0, 1.2, false,
        "arc".into(), 40.0, 0.0, 0.0,
    ).unwrap();
    assert!(sel_info.can_undo && eng.core.lock().session.active().unwrap().doc().selection.is_some(), "type.createSelection must create an active selection mask");

    // Now create a text layer and rasterize it
    eng.add_or_edit_text_layer(
        None, "RASTER".into(), 128.0, 128.0, 48.0,
        "#FFFFFF".into(), "center".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0,
        0.0, 1.2, false, "none".into(), 50.0, 0.0, 0.0,
    ).unwrap();
    assert!(eng.get_active_text_layer_style().is_some());
    eng.rasterize_active_text_layer().unwrap();
    assert!(eng.get_active_text_layer_style().is_none(), "rasterized text layer must become a raster layer");
}

#[test]
fn test_text_warp_all_supported_styles() {
    for style in ["arc", "arch", "flag", "wave", "bulge", "fish", "rise", "twist"] {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 128, 128).unwrap();
        eng.add_or_edit_text_layer(
            None, "WARP".into(), 64.0, 64.0, 32.0,
            "#FFFFFF".into(), "center".into(), "".into(),
            false, false, false, false, "normal".into(), 100.0, 100.0,
            0.0, 1.2, false, style.into(), 40.0, 0.0, 0.0,
        ).unwrap_or_else(|e| panic!("warp style {style} failed: {e:?}"));
        let st = eng.get_active_text_layer_style().unwrap();
        assert_eq!(st.warp_style, style);
    }
}

#[test]
fn test_text_tiny_6px_size_allowed() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 256, 256).unwrap();
    eng.add_or_edit_text_layer(
        None, "minik imza".into(), 128.0, 128.0, 6.0,
        "#FFFFFF".into(), "center".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0,
        0.0, 1.2, false, "none".into(), 50.0, 0.0, 0.0,
    ).unwrap();
    let st = eng.get_active_text_layer_style().unwrap();
    assert!((st.size_px - 6.0).abs() < 0.5, "6px tiny text must be preserved, got {}", st.size_px);
}

#[test]
fn test_update_proxy_text_warp_renders_live() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 256, 256).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_text_preview(
        None, "Stonebridge".into(), 128.0, 128.0, 48.0,
        "#FFFFFF".into(), "center".into(), "".into(),
        true, false, false, false, "normal".into(), 100.0, 100.0,
        0.0, 1.2, false, "arc".into(), 65.0, 15.0, -10.0,
    ).unwrap();
    let g = eng.core.lock();
    let proxy = g.proxy_preview.as_ref().expect("proxy must be active");
    let pdoc = proxy.session.active().unwrap().doc();
    assert!(pdoc.layers.len() > proxy.base_doc.layers.len(), "live proxy must contain the warped preview text layer");
}

#[test]
fn test_warped_text_selection_mask_leaves_no_extra_layer() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 256, 256).unwrap();
    let base_layers = eng.get_layers().unwrap().len();
    eng.create_text_selection_mask(
        "WARPMASK".into(), 128.0, 128.0, 56.0, "center".into(), "".into(),
        true, false, "all".into(), 100.0, 100.0, 0.0, 1.2, false,
        "flag".into(), 50.0, 0.0, 0.0,
    ).unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), base_layers, "removeLayer:true must leave no stray text layer behind");
    assert!(eng.core.lock().session.active().unwrap().doc().selection.is_some());
}

#[test]
fn test_v222_proxy_text_pro_preview_live() {
    let eng = test_engine();
    let rgba = vec![50u8, 60, 70, 255].repeat(160 * 120);
    eng.open_rgba_bytes("textlive.png".into(), 160, 120, rgba).unwrap();
    eng.begin_proxy_preview().unwrap();
    let extras = TextProExtras {
        rotation_deg: 25.0, opacity: 0.9, blend_mode: "Screen".into(),
        stroke_width: 6.0, stroke_color: "#000000".into(),
        shadow_enabled: true, shadow_distance: 8.0, shadow_blur: 10.0, shadow_angle: 120.0, shadow_color: "#000000".into(),
        glow_size: 16.0, glow_color: "#38BDF8".into(),
        gradient_enabled: true, gradient_end_color: "#F59E0B".into(), gradient_angle: 90.0,
        bg_enabled: true, bg_color: "#111318".into(), bg_opacity: 0.8, bg_radius: 12.0, bg_padding: 12.0,
        baseline_shift: 0.0, box_width_norm: 0.0,
        runs_json: String::new(), first_line_indent: 0.0, start_indent: 0.0, end_indent: 0.0,
        space_before: 0.0, space_after: 0.0, direction: "auto".into(), hyphenate: false,
        weight: 0, faux_bold: false, faux_italic: false, baseline_mode: "normal".into(),
        kerning_mode: "metrics".into(), anti_alias: "smooth".into(), variations_json: String::new(),
    };
    eng.update_proxy_text_pro_preview(
        None, "LIVE".into(), 80.0, 60.0, 32.0, "#FFFFFF".into(), "center".into(),
        "Montserrat".into(), true, false, false, false, "all".into(),
        100.0, 100.0, 20.0, 1.2, false, "arc".into(), 30.0, 0.0, 0.0, extras
    ).unwrap();
    let guard = eng.core.lock();
    let pdoc = guard.proxy_preview.as_ref().expect("proxy active").session.active().expect("doc").doc();
    assert_eq!(pdoc.layers.len(), 3, "Live proxy must contain Background + Pill Box + Text layers");
    let text_layer = pdoc.layers.iter().find(|l| matches!(l.content, LayerContent::Text(_)))
        .expect("Live proxy must contain an actual Text layer");
    assert_eq!(text_layer.effects.items.len(), 4, "Live text layer must carry all 4 FX (gradient, stroke, glow, shadow)");
}

#[test]
fn test_v220_text_pro_fx_rotation_opacity() {
    let eng = test_engine();
    let rgba = vec![40u8, 45, 55, 255].repeat(160 * 120);
    eng.open_rgba_bytes("textpro.png".into(), 160, 120, rgba).unwrap();
    eng.add_or_edit_text_layer(
        None, "PRO".into(), 80.0, 60.0, 36.0, "#FFFFFF".into(), "center".into(),
        "Montserrat".into(), true, false, false, false, "normal".into(),
        100.0, 100.0, 0.0, 1.2, false, "none".into(), 0.0, 0.0, 0.0
    ).unwrap();
    let extras = TextProExtras {
        rotation_deg: 12.0,
        opacity: 0.85,
        blend_mode: "Normal".into(),
        stroke_width: 4.0,
        stroke_color: "#000000".into(),
        shadow_enabled: true,
        shadow_distance: 6.0,
        shadow_blur: 8.0,
        shadow_angle: 120.0,
        shadow_color: "#000000".into(),
        glow_size: 10.0,
        glow_color: "#F59E0B".into(),
        gradient_enabled: true,
        gradient_end_color: "#F59E0B".into(),
        gradient_angle: 90.0,
        bg_enabled: true,
        bg_color: "#111318".into(),
        bg_opacity: 0.75,
        bg_radius: 12.0,
        bg_padding: 14.0,
        baseline_shift: 0.0,
        box_width_norm: 0.0,
        runs_json: String::new(),
        first_line_indent: 0.0,
        start_indent: 0.0,
        end_indent: 0.0,
        space_before: 0.0,
        space_after: 0.0,
        direction: "auto".into(),
        hyphenate: false,
        weight: 0,
        faux_bold: false,
        faux_italic: false,
        baseline_mode: "normal".into(),
        kerning_mode: "metrics".into(),
        anti_alias: "smooth".into(),
        variations_json: String::new(),
    };
    let info = eng.apply_text_pro_extras("#FFFFFF".into(), extras).unwrap();
    assert!(info.can_undo, "Text Pro extras must be undoable");
    let guard = eng.core.lock();
    let doc = guard.session.active().expect("doc").doc();
    assert_eq!(doc.layers.len(), 3, "Committed doc must contain Background + Pill Box + Text layers");
    let text_layer = doc.layers.iter().find(|l| matches!(l.content, LayerContent::Text(_)))
        .expect("Committed doc must contain Text layer");
    assert_eq!(text_layer.effects.items.len(), 4, "Committed text layer must carry all 4 FX");
}

#[test]
fn test_v270_parca6_shape_boolean_unite_and_subtract() {
    let eng = test_engine();
    eng.new_document("BoolTest".into(), 96, 96).unwrap();
    eng.create_shape_layer("rect".into(), 10.0, 20.0, 56.0, 66.0, "#FF0000".into(), "#000000".into(), 0.0, 0.0, 4, 0.0).unwrap();
    eng.create_shape_layer("ellipse".into(), 36.0, 20.0, 82.0, 66.0, "#00FF00".into(), "#000000".into(), 0.0, 0.0, 4, 0.0).unwrap();
    let before_layers = eng.get_layers().unwrap().len();
    let info = eng.combine_shape_layers_pro("subtract".into(), vec![]).unwrap();
    let after_layers = eng.get_layers().unwrap().len();
    assert!(after_layers < before_layers, "Boolean subtract must merge 2 shape layers into 1 (before={before_layers}, after={after_layers})");
    assert!(info.width == 96);
}

#[test]
fn test_v270_parca6_nondestructive_adjustment_layer_and_vector_mask() {
    let eng = test_engine();
    eng.new_document("AdjMask".into(), 64, 64).unwrap();
    eng.apply_gradient_pro(0.0, 0.0, 64.0, 64.0, "linear".into(), vec!["#EF4444".into(), "#3B82F6".into()], false, false, 100.0).unwrap();
    let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let cnt0 = eng.get_layers().unwrap().len();
    eng.update_proxy_adjustment_layer_pro("invert".into(), "{}".into()).unwrap();
    eng.create_adjustment_layer_pro("invert".into(), "{}".into()).unwrap();
    let cnt1 = eng.get_layers().unwrap().len();
    assert_eq!(cnt1, cnt0 + 1, "Non-destructive adjustment layer must add a new layer");
    let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.1).count();
    assert!(diff > 500, "Adjustment layer invert must mutate flattened pixels (diff={diff})");

    // Vector mask (star) live proxy + apply + rasterize + delete
    eng.update_proxy_vector_mask_shape_pro("star".into(), 0.5, 0.5, 0.6, 0.6, false).unwrap();
    eng.apply_vector_mask_shape_pro("star".into(), 0.5, 0.5, 0.6, 0.6, false).unwrap();
    eng.delete_vector_mask_pro().unwrap();
}

#[test]
fn test_p8_apply_bezier_path_pro_select_and_fill() {
    let eng = test_engine();
    eng.new_document("p8_pen".into(), 160, 160).expect("new_document");
    let pts = "[[20,20],[140,20],[140,140],[20,140]]".to_string();
    let info = eng
        .apply_bezier_path_pro(pts, true, "fill".into(), 6.0, "#10B981".into())
        .expect("bezier fill");
    assert_eq!(info.width, 160);
}

#[test]
fn test_v2916_artboard_and_slices() {
    let eng = test_engine();
    eng.new_document("ab_doc.png".into(), 200, 200).unwrap();
    let info = eng.artboard_new_pro("Sayfa 1".into(), 200, 200, "white".into()).unwrap();
    assert!(info.can_undo);
    let _ = eng.artboard_add_beside_pro("right".into(), false).unwrap();
    let sl = eng.slice_action_pro("fromLayer".into(), 2, 2).unwrap();
    assert!(!sl.is_empty());
    let div = eng.slice_action_pro("divide".into(), 2, 2).unwrap();
    assert!(!div.is_empty());
    let list = eng.slice_list_json().unwrap();
    assert!(list.contains("slices"));
}

#[test]
fn test_v2916_opentype_and_text_convert() {
    let eng = test_engine();
    eng.new_document("type_doc.png".into(), 200, 200).unwrap();
    let _ = test_exec(&eng, "type.create", &json!({
        "text": "LOGO", "x": 40.0, "y": 100.0, "size": 36.0
    }).to_string());
    let info = eng.type_opentype_toggle_pro("standardLigatures".into(), true).unwrap();
    assert!(info.can_undo);
    let _ = eng.type_orientation_pro(true).unwrap();
    let _ = eng.type_orientation_pro(false).unwrap();
    let _ = eng.type_path_or_convert_pro("createWorkPath".into()).unwrap();
    let path_json = eng.vector_active_path_json().unwrap();
    assert!(path_json.contains("subpaths"));
}

#[test]
fn test_v2916_vector_nodes_offset_path_and_svg_export() {
    let eng = test_engine();
    eng.new_document("vec_doc.png".into(), 200, 200).unwrap();
    eng.create_shape_layer("rect".into(), 40.0, 40.0, 140.0, 120.0, "#2563EB".into(), "#111827".into(), 2.0, 0.0, 4, 0.0).unwrap();
    let pj = eng.vector_active_path_json().unwrap();
    assert!(pj.contains("knots"));
    let _ = eng.vector_move_anchor_pro(0, 0, 5.0, 5.0).unwrap();
    let _ = eng.vector_convert_point_pro(0, 1).unwrap();
    let _ = eng.vector_move_handle_pro(0, 1, "out".into(), 145.0, 55.0, false).unwrap();
    let _ = eng.vector_add_anchor_pro(0, 0, 0.5).unwrap();
    let _ = eng.vector_path_selection_pro("replace".into()).unwrap();
    let info = eng.apply_offset_path_pro(12.0).unwrap();
    assert!(info.can_undo);
    let svg_bytes = eng.export_document_svg_bytes().unwrap();
    let svg_str = String::from_utf8(svg_bytes).unwrap();
    assert!(svg_str.contains("<svg") && svg_str.contains("<path"));
}

#[test]
fn test_v2931_parca5_shapes_styles_contours_smart_warp_and_libraries() {
    let eng = test_engine();
    eng.new_document("parca5.png".into(), 200, 200).unwrap();

    // 1) Custom Shape Library: list -> place -> save -> reset
    let sh_list = eng.list_shape_presets_json().unwrap();
    let sh_val: serde_json::Value = serde_json::from_str(&sh_list).unwrap();
    let first_shape = sh_val["groups"][0]["shapes"][0]["name"].as_str().unwrap().to_string();
    let layers_before = eng.get_layers().unwrap().len();
    let _ = eng.update_proxy_shape_preset(first_shape.clone(), String::new(), 30.0, 30.0, 150.0, 150.0, "#2563EB".into(), "#FFFFFF".into(), 2.0, true, 0.0).unwrap();
    let _ = eng.place_shape_preset_pro(first_shape, String::new(), 30.0, 30.0, 150.0, 150.0, "#2563EB".into(), "#FFFFFF".into(), 2.0, true, 0.0).unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), layers_before + 1);
    let saved_sh = eng.save_shape_preset_pro("BenimSeklim".into(), String::new()).unwrap();
    assert!(saved_sh.contains("BenimSeklim"));
    let _ = eng.reset_shape_presets_pro().unwrap();

    // 2) Persistent Style Library & Contours: list -> apply -> save -> contours new/list/delete
    let st_list = eng.list_style_presets_json().unwrap();
    let st_val: serde_json::Value = serde_json::from_str(&st_list).unwrap();
    let first_style = st_val["groups"][0]["presets"][0]["name"].as_str().unwrap().to_string();
    let _ = eng.apply_style_preset_pro(first_style, String::new(), false).unwrap();
    let saved_st = eng.save_style_preset_pro("BenimStilim".into(), String::new()).unwrap();
    assert!(saved_st.contains("BenimStilim"));
    let c_new = eng.new_style_contour_pro("HalkaKontur".into(), "ring".into()).unwrap();
    assert!(c_new.contains("HalkaKontur"));
    let c_list = eng.list_style_contours_json().unwrap();
    assert!(c_list.contains("HalkaKontur"));
    let _ = eng.delete_style_contour_pro("HalkaKontur".into()).unwrap();

    // 3) Smart Object Non-Destructive Warp + Warp Grid + Split Warp
    eng.smart_object_action("convert".into()).unwrap();
    let _ = eng.apply_smart_warp_pro("arc".into(), 35.0, 0.0, 0.0, false, "bicubic".into()).unwrap();
    let _ = eng.set_warp_grid_size_pro(3).unwrap();
    let _ = eng.split_warp_grid_pro("crosswise".into()).unwrap();
    let _ = eng.split_warp_grid_pro("remove".into()).unwrap();

    // 4) Gradient preset save + Non-Destructive Gradient Fill Layer + Pattern rename + Swatch delete/renameGroup/reset
    let _ = eng.save_gradient_preset_pro("P5Degrade".into(), vec!["#FF0000".into(), "#0000FF".into()]).unwrap();
    let l_before_grad = eng.get_layers().unwrap().len();
    let _ = eng.apply_gradient_fill_layer_pro(vec!["#FF0000".into(), "#0000FF".into()], "linear".into(), 45.0, 100.0, false).unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), l_before_grad + 1);
    let _ = eng.define_pattern_pro("P5EskiDesen".into()).unwrap();
    let _ = eng.rename_pattern_pro("P5EskiDesen".into(), "P5YeniDesen".into()).unwrap();
    let _ = eng.new_swatch_group_pro("P5Grup".into()).unwrap();
    let _ = eng.add_swatch_pro("P5Renk".into(), "#10B981".into(), "P5Grup".into()).unwrap();
    let _ = eng.delete_swatch_pro("P5Renk".into(), "P5Grup".into()).unwrap();
    let _ = eng.rename_swatch_group_pro("P5Grup".into(), "P5GrupYeni".into()).unwrap();
    let _ = eng.reset_swatches_pro().unwrap();

    // 5) History limit RAM budget scaling verification
    eng.set_history_limit(150);
    {
        let guard = eng.core.lock();
        assert_eq!(guard.session.prefs().performance.history_states, 150);
        assert_eq!(guard.session.prefs().performance.memory_usage_mb, 1024);
    }
    eng.set_history_limit(40);
    {
        let guard = eng.core.lock();
        assert_eq!(guard.session.prefs().performance.history_states, 40);
        assert_eq!(guard.session.prefs().performance.memory_usage_mb, 256);
    }
}

#[test]
fn test_v2921_direct_manipulation_text_bounds_preview_and_lock() {
    let eng = test_engine();
    eng.new_document("dm_text_test.png".into(), 400, 300).unwrap();
    // Add a real text layer at (100, 120)
    {
        let mut guard = eng.core.lock();
        guard
            .session
            .execute(
                "type.create",
                json!({ "text": "STONEBRIDGECRAFT", "x": 80, "y": 140, "size": 36.0, "color": "#ff0000" }),
            )
            .unwrap();
    }
    let all_bounds = eng.get_all_layer_bounds();
    let text_entry = all_bounds.iter().find(|e| e.layer_kind == "text").expect("text layer bounds");
    // Must not blindly return doc.bounds() (0..400, 0..300)
    assert!(text_entry.x1 - text_entry.x0 < 380 || text_entry.y1 - text_entry.y0 < 250, "text bounds should be tight: {text_entry:?}");

    let active_b = eng.get_active_layer_bounds().unwrap();
    assert_eq!((active_b.x0, active_b.y0, active_b.x1, active_b.y1), (text_entry.x0, text_entry.y0, text_entry.x1, text_entry.y1));

    // Text layer preview & thumbnail must succeed with non-empty RGBA
    let prev = eng.get_layer_bounds_preview(text_entry.layer_id, 256).unwrap().expect("text preview");
    assert!(prev.width > 0 && prev.height > 0);
    assert!(prev.rgba.chunks_exact(4).any(|px| px[3] > 10), "text preview should contain visible pixels");

    let thumb = eng.get_layer_thumbnail(text_entry.layer_id, 64).unwrap().expect("text thumb");
    assert!(thumb.width > 0 && thumb.height > 0);

    // Locking the layer must make transform_active_layer_xy fail instead of bypassing
    eng.set_layer_locked(text_entry.layer_id, true).unwrap();
    let err = eng.transform_active_layer_xy(20.0, 10.0, 100.0, 100.0, 0.0);
    assert!(err.is_err(), "locked layer must refuse transform_active_layer_xy");
}

#[test]
fn test_v2957_text_rich_runs_and_paragraph_engine() {
    let eng = test_engine();
    eng.new_document("text_runs_para".into(), 260, 180).expect("new_doc");

    // 1. Create text layer "Stonebridge Pro Metin"
    eng.add_or_edit_text_layer(
        None,
        "Stonebridge Pro Metin".into(),
        130.0,
        90.0,
        24.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        false,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("create text layer");
    let plain_png = eng.export_document_bytes("png".into()).expect("plain png");

    // 2. Apply real per-range character styling via upstream type.edit runs and verify pixel diff
    let active_tid = {
        let g = eng.core.lock();
        g.session.active().expect("active doc").active_layer().expect("active text layer").0
    };
    test_exec(
        &eng,
        "type.edit",
        &json!({
            "layer": active_tid,
            "runs": [{
                "start": 0,
                "end": 11,
                "color": "#EF4444",
                "size": 36.0,
                "weight": 700,
                "fauxBold": true
            }]
        })
        .to_string(),
    )
    .expect("range style via type.edit runs");
    let styled_png = eng.export_document_bytes("png".into()).expect("styled png");
    assert_ne!(
        plain_png, styled_png,
        "per-range character styling must produce visible pixel difference"
    );

    // 3. Apply real paragraph box + justify + firstLineIndent + spaceAfter + rtl + hyphenate
    let extras = TextProExtras {
        rotation_deg: 0.0,
        opacity: 1.0,
        blend_mode: "Normal".into(),
        stroke_width: 0.0,
        stroke_color: "#000000".into(),
        shadow_enabled: false,
        shadow_distance: 0.0,
        shadow_blur: 0.0,
        shadow_angle: 135.0,
        shadow_color: "#000000".into(),
        glow_size: 0.0,
        glow_color: "#FFFFFF".into(),
        gradient_enabled: false,
        gradient_end_color: "#FFFFFF".into(),
        gradient_angle: 90.0,
        bg_enabled: false,
        bg_color: "#000000".into(),
        bg_opacity: 0.8,
        bg_radius: 12.0,
        bg_padding: 12.0,
        baseline_shift: 0.0,
        box_width_norm: 0.7,
        runs_json: json!([{"start": 12, "end": 15, "color": "#FACC15", "sizeScale": 1.4, "bold": true}]).to_string(),
        first_line_indent: 12.0,
        start_indent: 4.0,
        end_indent: 4.0,
        space_before: 4.0,
        space_after: 8.0,
        direction: "rtl".into(),
        hyphenate: true,
        weight: 0,
        faux_bold: false,
        faux_italic: false,
        baseline_mode: "normal".into(),
        kerning_mode: "metrics".into(),
        anti_alias: "smooth".into(),
        variations_json: String::new(),
    };
    let before_past = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    eng.apply_text_pro_extras("#FFFFFF".into(), extras.clone())
        .expect("apply paragraph + rich runs extras");
    let after_past = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert_eq!(
        after_past,
        before_past + 1,
        "apply_text_pro_extras must collapse into exactly +1 Undo step"
    );

    // 3b. Setting box_width_norm < 0.05 must automatically revert TextShape::Box back to Point text
    let mut extras_point = extras;
    extras_point.box_width_norm = 0.0;
    eng.apply_text_pro_extras("#FFFFFF".into(), extras_point)
        .expect("revert paragraph box to point text");
    {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let lid = ds.active_layer().expect("active layer");
        let is_point = matches!(
            ds.doc().layer(lid).map(|l| &l.content),
            Some(LayerContent::Text(t)) if matches!(t.shape, photocraft_doc::text::TextShape::Point)
        );
        assert!(is_point, "box_width_norm < 0.05 must revert TextShape::Box to Point text");
    }

    // 4. Convert Point -> Paragraph -> Point cleanly
    eng.convert_text_shape_pro(true).expect("convert back to paragraph text");
    eng.convert_text_shape_pro(false).expect("convert to point text");
}

#[test]
fn test_v2959_text_pro_typography_and_antialias() {
    let eng = test_engine();
    eng.new_document("text_pro_typo".into(), 260, 180).expect("new_doc");

    // 1. Create text layer with smallCaps, horizontalScale=130, verticalScale=85
    eng.add_or_edit_text_layer(
        None,
        "Stonebridge AV".into(),
        130.0,
        90.0,
        28.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        false,
        false,
        false,
        false,
        "small".into(),
        130.0,
        85.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("create smallCaps scaled text");

    // 2. Apply weight=800, fauxBold, fauxItalic, superscript, optical kerning, antiAlias=none, variations={"wght":700}
    let extras_super = TextProExtras {
        rotation_deg: 0.0,
        opacity: 1.0,
        blend_mode: "Normal".into(),
        stroke_width: 0.0,
        stroke_color: "#000000".into(),
        shadow_enabled: false,
        shadow_distance: 0.0,
        shadow_blur: 0.0,
        shadow_angle: 135.0,
        shadow_color: "#000000".into(),
        glow_size: 0.0,
        glow_color: "#FFFFFF".into(),
        gradient_enabled: false,
        gradient_end_color: "#FFFFFF".into(),
        gradient_angle: 90.0,
        bg_enabled: false,
        bg_color: "#000000".into(),
        bg_opacity: 0.8,
        bg_radius: 12.0,
        bg_padding: 12.0,
        baseline_shift: 0.0,
        box_width_norm: 0.0,
        runs_json: String::new(),
        first_line_indent: 0.0,
        start_indent: 0.0,
        end_indent: 0.0,
        space_before: 0.0,
        space_after: 0.0,
        direction: "auto".into(),
        hyphenate: false,
        weight: 800,
        faux_bold: true,
        faux_italic: true,
        baseline_mode: "superscript".into(),
        kerning_mode: "optical".into(),
        anti_alias: "none".into(),
        variations_json: json!({"wght": 700}).to_string(),
    };
    let p0 = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    eng.apply_text_pro_extras("#FFFFFF".into(), extras_super.clone())
        .expect("apply pro typography + antiAlias.none");
    let p1 = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert_eq!(p1, p0 + 1, "pro typography + antiAlias must collapse into +1 Undo step");

    // 3. Apply subscript + antiAlias.sharp in +1 Undo step
    let mut extras_sub = extras_super.clone();
    extras_sub.baseline_mode = "subscript".into();
    extras_sub.anti_alias = "sharp".into();
    eng.apply_text_pro_extras("#FFFFFF".into(), extras_sub)
        .expect("apply subscript + antiAlias.sharp");
    let p2 = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert_eq!(p2, p1 + 1, "subscript + sharp antiAlias must collapse into +1 Undo step");

    // 4. Apply kernPair between 'A' (index 12) and 'V' (index 13) in +1 Undo step
    eng.apply_text_kern_pair_pro(13, -40.0)
        .expect("apply kernPair between A and V");
    let p3 = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert_eq!(p3, p2 + 1, "kernPair must produce +1 Undo step");
}

#[test]
fn test_v2961_text_path_placement_and_fill_path() {
    let eng = test_engine();
    eng.new_document("text_path_fill".into(), 280, 220).expect("new_doc");

    // Create an ellipse shape layer first
    {
        let mut g = eng.core.lock();
        let shape_params = build_shape_params(
            "ellipse", 30.0, 30.0, 250.0, 190.0, "", "#334155", 2.0, 0.0, 4
        );
        g.session.execute("shape.create", shape_params).expect("create ellipse shape");
    }

    // Create a text layer on top
    eng.add_or_edit_text_layer(
        None,
        "Stonebridge Craft Yol Metni".into(),
        140.0,
        110.0,
        22.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        false,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("create text layer");

    // 1. Attach text to ellipse shape
    eng.type_path_or_convert_pro("attachToPath".into())
        .expect("attachToPath");

    // 2. Shift & flip along path (+1 Undo step)
    let p0 = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    eng.set_text_path_placement_pro(40.0, Some(220.0), true)
        .expect("set_text_path_placement_pro");
    let p1 = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert_eq!(p1, p0 + 1, "set_text_path_placement_pro must produce +1 Undo step");

    // 3. Detach from path
    eng.type_path_or_convert_pro("detachFromPath".into())
        .expect("detachFromPath");
    let before_fill_png = eng.export_document_bytes("png".into()).expect("png before fill");

    // 4. Fill inside shape with text (+1 Undo step & visible pixel change)
    let p2 = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    eng.fill_text_in_path_pro().expect("fill_text_in_path_pro");
    let p3 = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert_eq!(p3, p2 + 1, "fill_text_in_path_pro must produce +1 Undo step");
    let after_fill_png = eng.export_document_bytes("png".into()).expect("png after fill");
    assert_ne!(before_fill_png, after_fill_png, "fill_text_in_path_pro must visibly change rendered pixels");

    // 4b. One-tap circle wrap (+1 Undo step & no leftover helper shape)
    let layers_before_circle = {
        let g = eng.core.lock();
        g.session.active().expect("doc").doc().layers.len()
    };
    eng.attach_text_to_circle_path_pro(0.32, 15.0, false)
        .expect("attach_text_to_circle_path_pro");
    let (p4, layers_after_circle) = {
        let g = eng.core.lock();
        (history_past_len(&g.session), g.session.active().expect("doc").doc().layers.len())
    };
    assert_eq!(p4, p3 + 1, "attach_text_to_circle_path_pro must collapse into +1 Undo step");
    assert_eq!(layers_after_circle, layers_before_circle, "temporary circle helper layer must be removed");

    // 5. faux_bold true -> false must actually turn faux_bold back off
    let mut extras = TextProExtras {
        rotation_deg: 0.0,
        opacity: 1.0,
        blend_mode: "Normal".into(),
        stroke_width: 0.0,
        stroke_color: "#000000".into(),
        shadow_enabled: false,
        shadow_distance: 0.0,
        shadow_blur: 0.0,
        shadow_angle: 135.0,
        shadow_color: "#000000".into(),
        glow_size: 0.0,
        glow_color: "#FFFFFF".into(),
        gradient_enabled: false,
        gradient_end_color: "#FFFFFF".into(),
        gradient_angle: 90.0,
        bg_enabled: false,
        bg_color: "#000000".into(),
        bg_opacity: 0.8,
        bg_radius: 12.0,
        bg_padding: 12.0,
        baseline_shift: 0.0,
        box_width_norm: 0.0,
        runs_json: String::new(),
        first_line_indent: 0.0,
        start_indent: 0.0,
        end_indent: 0.0,
        space_before: 0.0,
        space_after: 0.0,
        direction: "auto".into(),
        hyphenate: false,
        weight: 0,
        faux_bold: true,
        faux_italic: true,
        baseline_mode: "normal".into(),
        kerning_mode: "metrics".into(),
        anti_alias: "smooth".into(),
        variations_json: String::new(),
    };
    eng.apply_text_pro_extras("#FFFFFF".into(), extras.clone())
        .expect("enable faux_bold & faux_italic");
    extras.faux_bold = false;
    extras.faux_italic = false;
    eng.apply_text_pro_extras("#FFFFFF".into(), extras)
        .expect("disable faux_bold & faux_italic");
    {
        let g = eng.core.lock();
        let ds = g.session.active().expect("doc");
        let aid = ds.active_layer().expect("active layer");
        if let Some(LayerContent::Text(t)) = ds.doc().layer(aid).map(|l| &l.content) {
            let runs = t.char_runs();
            let first = runs.first().expect("char run");
            assert!(!first.style.faux_bold, "faux_bold=false must disable previously enabled faux_bold");
            assert!(!first.style.faux_italic, "faux_italic=false must disable previously enabled faux_italic");
        } else {
            panic!("active layer must be Text");
        }
    }
}

#[test]
fn test_v2962_text_opentype_styles_and_utilities() {
    let eng = test_engine();
    eng.new_document("text_ot_styles".into(), 260, 180).expect("new_doc");
    eng.add_or_edit_text_layer(
        None,
        "Stonebridge 1st 2026".into(),
        130.0,
        90.0,
        24.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        false,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("create text layer");

    // 1. OpenType features (ordinals, ornaments, stylistic set 1, tabularLining numerals)
    eng.type_opentype_toggle_pro("ordinals".into(), true).expect("ordinals");
    eng.type_opentype_toggle_pro("ornaments".into(), true).expect("ornaments");
    eng.type_opentype_toggle_pro("set1".into(), true).expect("set1");
    eng.set_text_numerals_pro("tabularLining".into()).expect("tabularLining");

    // 2. Character & Paragraph styles: create -> list -> apply -> delete
    for is_para in [false, true] {
        let label = if is_para { "Baslik Paragraf" } else { "Vurgu Karakter" };
        let created_json = eng.create_text_style_pro(is_para, label.into()).expect("create style");
        let created_val: Value = serde_json::from_str(&created_json).expect("parse created style");
        let sid = created_val.get("id").and_then(Value::as_u64).expect("style id") as u32;
        let list_json = eng.list_text_styles_json(is_para).expect("list styles");
        assert!(list_json.contains(label), "listed styles must contain created style");
        eng.apply_text_style_pro(is_para, sid).expect("apply style");
        eng.delete_text_style_pro(is_para, sid).expect("delete style");
    }

    // 3. Default type styles save -> load
    eng.save_or_load_default_type_styles_pro(true).expect("saveDefaultTypeStyles");
    eng.save_or_load_default_type_styles_pro(false).expect("loadDefaultTypeStyles");

    // 4. Utilities: pasteLoremIpsum, hitTest, replaceAllMissingFonts, updateAllTextLayers
    eng.paste_lorem_ipsum_pro().expect("pasteLoremIpsum");
    let hit_json = eng.hit_test_text_pro(130.0, 90.0).expect("hitTest");
    let hit_val: Value = serde_json::from_str(&hit_json).expect("parse hitTest");
    assert!(hit_val.get("index").is_some(), "hitTest must return character index");
    eng.replace_all_missing_fonts_pro().expect("replaceAllMissingFonts");
    eng.update_all_text_layers_pro().expect("updateAllTextLayers");
}

#[test]
fn test_v2979_select_mask_part2_vector_mask_workpath_and_linked() {
    let eng = test_engine();
    eng.new_document("select_mask_p2".into(), 200, 200).expect("new_doc");
    eng.add_layer("Obj1".into()).expect("add layer 1");
    eng.fill_selection_pixels("#FF5533".into()).expect("fill layer 1");

    // 1. select_rect -> selection_to_work_path_pro -> vector_mask_action_pro("currentPath") -> edit props -> info -> toggles
    eng.select_rect(30, 30, 100, 80, false, "replace".into()).expect("select_rect");
    eng.selection_to_work_path_pro(2.0).expect("toWorkPath");
    eng.vector_mask_action_pro("currentPath".into()).expect("vectorMask currentPath");
    eng.edit_vector_mask_props_pro(75.0, 4.0).expect("edit vector mask props");
    let vm_json = eng.get_vector_mask_info_json().expect("vector mask info");
    let vm_val: Value = serde_json::from_str(&vm_json).expect("parse vm json");
    let density = vm_val.get("density").and_then(Value::as_f64).unwrap_or(-1.0);
    let feather = vm_val.get("feather").and_then(Value::as_f64).unwrap_or(-1.0);
    assert!((density - 75.0).abs() < 1.0, "expected density ~75, got {density} ({vm_json})");
    assert!((feather - 4.0).abs() < 0.5, "expected feather ~4, got {feather} ({vm_json})");
    eng.vector_mask_action_pro("toggleEnabled".into()).expect("toggleEnabled");
    eng.vector_mask_action_pro("toggleLinked".into()).expect("toggleLinked");

    // 2. select_rect -> selection_to_shape_layer_pro -> new Shape layer created
    let before_layers = eng.get_layers().expect("layers before shape").len();
    eng.select_rect(40, 40, 80, 60, false, "replace".into()).expect("select_rect 2");
    eng.selection_to_shape_layer_pro(2.0).expect("convertToShape");
    let after_layers = eng.get_layers().expect("layers after shape");
    assert!(after_layers.len() > before_layers, "selection_to_shape_layer_pro must create a new Shape layer");

    // 3. add_layer_mask -> toggle_layer_mask_linked_pro -> move_layer_mask_to_pro(target_id, true)
    eng.add_layer("Target".into()).expect("add target layer");
    let target_id = eng.get_layers().expect("layers").into_iter().find(|l| l.is_active).expect("target").id;
    eng.add_layer("MaskedSrc".into()).expect("add src layer");
    eng.fill_selection_pixels("#33AAFF".into()).expect("fill src");
    eng.add_layer_mask("revealAll".into()).expect("add mask");
    eng.toggle_layer_mask_linked_pro().expect("toggle layer mask linked");
    eng.move_layer_mask_to_pro(target_id, true).expect("copy layer mask to target");
    let target_after = eng.get_layers().expect("layers").into_iter().find(|l| l.id == target_id).expect("target");
    assert!(target_after.has_mask, "target layer must have copied mask");

    // 4. v4.0.6: layer_via_cut_pro preserves active selection until explicit select_deselect
    eng.add_layer("CutSrc".into()).expect("add cut src");
    eng.fill_selection_pixels("#88CC22".into()).expect("fill cut src");
    eng.select_rect(20, 20, 60, 60, false, "replace".into()).expect("select for cut");
    eng.layer_via_cut_pro().expect("layer_via_cut_pro");
    assert!(eng.get_selection_bounds().is_some(), "selection_bounds must persist after layer_via_cut_pro until explicit deselect");
    eng.select_deselect().expect("explicit deselect");
    assert!(eng.get_selection_bounds().is_none(), "selection_bounds must be None after explicit select_deselect");
}

#[test]
fn test_v2996_text_bg_follows_text_without_duplicates() {
    let eng = test_engine();
    eng.new_document("TextBgFollow.png".into(), 512, 512).unwrap();
    let mut extras = TextProExtras::default();
    extras.bg_enabled = true;
    extras.bg_color = "#111111".into();
    extras.bg_opacity = 0.85;
    extras.bg_padding = 14.0;
    extras.bg_radius = 10.0;

    // 1. Create text at (140, 140) with background box
    eng.add_or_edit_text_layer(
        None,
        "Kastamonu".into(),
        140.0,
        140.0,
        40.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        true,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .unwrap();
    eng.apply_text_pro_extras("#FFFFFF".into(), extras.clone()).unwrap();

    let text_layer_id = eng
        .get_layers()
        .unwrap()
        .into_iter()
        .find(|l| l.is_active)
        .expect("active text layer must exist")
        .id;
    let expected_bg_name = format!("Metin Arka Planı #{text_layer_id}");

    // 2. Edit the SAME text layer at a new position (360, 360) and re-apply extras
    eng.add_or_edit_text_layer(
        Some(text_layer_id),
        "Kastamonu".into(),
        360.0,
        360.0,
        40.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        true,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .unwrap();
    eng.apply_text_pro_extras("#FFFFFF".into(), extras).unwrap();

    let g = eng.core.lock();
    let ds = g.session.active().expect("active doc");
    let bg_layers: Vec<_> = ds
        .doc()
        .walk()
        .into_iter()
        .filter_map(|(_, _, l)| if l.name == expected_bg_name { Some(l) } else { None })
        .collect();
    assert_eq!(bg_layers.len(), 1, "must have exactly 1 background box (no duplicates)");

    let text_layer = ds.doc().layer(LayerId(text_layer_id)).expect("text layer");
    let tb = exact_layer_bounds_locked(ds.doc(), text_layer).expect("text bounds");
    let bg_b = exact_layer_bounds_locked(ds.doc(), bg_layers[0]).expect("bg bounds");
    let bg_cx = (bg_b.x0 + bg_b.x1) as f32 * 0.5;
    let bg_cy = (bg_b.y0 + bg_b.y1) as f32 * 0.5;
    let text_cx = (tb.x0 + tb.x1) as f32 * 0.5;
    let text_cy = (tb.y0 + tb.y1) as f32 * 0.5;
    assert!((bg_cx - text_cx).abs() <= 6.0, "bg_cx={bg_cx} must wrap moved text_cx={text_cx}");
    assert!((bg_cy - text_cy).abs() <= 6.0, "bg_cy={bg_cy} must wrap moved text_cy={text_cy}");
    assert!(bg_cx > 280.0 && bg_cy > 280.0, "bg must have moved to new position (~360, 360), got ({bg_cx}, {bg_cy})");
}

#[test]
fn test_v2997_proxy_hides_old_text_bg_while_editing() {
    let eng = test_engine();
    eng.new_document("ProxyHideOldBg.png".into(), 512, 512).unwrap();
    let mut extras = TextProExtras::default();
    extras.bg_enabled = true;
    extras.bg_color = "#111111".into();
    extras.bg_opacity = 0.85;
    extras.bg_padding = 14.0;
    extras.bg_radius = 10.0;

    // 1. Commit text + background box at (150, 150)
    eng.add_or_edit_text_layer(
        None,
        "Stonebridge".into(),
        150.0,
        150.0,
        40.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        true,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .unwrap();
    eng.apply_text_pro_extras("#FFFFFF".into(), extras.clone()).unwrap();

    let text_layer_id = eng
        .get_layers()
        .unwrap()
        .into_iter()
        .find(|l| l.is_active)
        .expect("active text layer must exist")
        .id;
    let old_bg_name = format!("Metin Arka Planı #{text_layer_id}");

    // 2. Start proxy preview and move same edit_layer_id to new position (350, 350)
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_text_pro_preview(
        Some(text_layer_id),
        "Stonebridge".into(),
        350.0,
        350.0,
        40.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        true,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
        extras,
    )
    .unwrap();

    let g = eng.core.lock();
    let proxy = g.proxy_preview.as_ref().expect("proxy must be active");
    let pdoc = proxy.session.active().expect("proxy doc").doc();
    let old_bg_layers: Vec<_> = pdoc
        .walk()
        .into_iter()
        .filter_map(|(_, _, l)| if l.name == old_bg_name { Some(l) } else { None })
        .collect();
    assert!(!old_bg_layers.is_empty(), "old bg layer must exist in proxy base doc");
    assert!(
        old_bg_layers.iter().all(|l| !l.visible),
        "old bg layer '{old_bg_name}' must be hidden (visible == false) while editing in proxy"
    );
}

#[test]
fn test_v2998_inspect_text_preserves_effects_bg_and_rotation() {
    let eng = test_engine();
    eng.new_document("InspectTextPro.png".into(), 600, 600).unwrap();
    eng.add_or_edit_text_layer(
        None,
        "Stonebridge".into(),
        300.0,
        300.0,
        48.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        true,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .unwrap();

    let mut extras = TextProExtras::default();
    extras.stroke_width = 4.0;
    extras.stroke_color = "#FF0000".into();
    extras.shadow_enabled = true;
    extras.shadow_distance = 12.0;
    extras.shadow_blur = 10.0;
    extras.shadow_angle = 135.0;
    extras.shadow_color = "#112233".into();
    extras.glow_size = 8.0;
    extras.glow_color = "#00FFAA".into();
    extras.gradient_enabled = true;
    extras.gradient_angle = 45.0;
    extras.gradient_end_color = "#F59E0B".into();
    extras.bg_enabled = true;
    extras.bg_color = "#223344".into();
    extras.bg_opacity = 0.85;
    extras.bg_radius = 20.0;
    extras.bg_padding = 24.0;
    extras.rotation_deg = 15.0;
    extras.opacity = 0.9;
    extras.blend_mode = "Multiply".into();

    eng.apply_text_pro_extras("#FFFFFF".into(), extras).unwrap();

    let style = eng
        .get_active_text_layer_style()
        .expect("active text layer style must be returned");
    let ex = &style.extras;
    assert!((ex.stroke_width - 4.0).abs() < 0.5, "stroke_width={}", ex.stroke_width);
    assert_eq!(ex.stroke_color.to_uppercase(), "#FF0000");
    assert!(ex.shadow_enabled, "shadow_enabled must be true");
    assert!((ex.shadow_distance - 12.0).abs() < 0.5, "shadow_distance={}", ex.shadow_distance);
    assert!((ex.shadow_blur - 10.0).abs() < 0.5, "shadow_blur={}", ex.shadow_blur);
    assert!((ex.shadow_angle - 135.0).abs() < 0.5, "shadow_angle={}", ex.shadow_angle);
    assert_eq!(ex.shadow_color.to_uppercase(), "#112233");
    assert!((ex.glow_size - 8.0).abs() < 0.5, "glow_size={}", ex.glow_size);
    assert_eq!(ex.glow_color.to_uppercase(), "#00FFAA");
    assert!(ex.gradient_enabled, "gradient_enabled must be true");
    assert!((ex.gradient_angle - 45.0).abs() < 0.5, "gradient_angle={}", ex.gradient_angle);
    assert_eq!(ex.gradient_end_color.to_uppercase(), "#F59E0B");
    assert!(ex.bg_enabled, "bg_enabled must be true");
    assert_eq!(ex.bg_color.to_uppercase(), "#223344");
    assert!((ex.bg_opacity - 0.85).abs() < 0.02, "bg_opacity={}", ex.bg_opacity);
    assert!((ex.bg_radius - 20.0).abs() < 2.0, "bg_radius={}", ex.bg_radius);
    assert!((ex.bg_padding - 24.0).abs() < 4.0, "bg_padding={}", ex.bg_padding);
    assert!((ex.rotation_deg - 15.0).abs() < 0.5, "rotation_deg={}", ex.rotation_deg);
    assert!((ex.opacity - 0.9).abs() < 0.02, "opacity={}", ex.opacity);
    assert_eq!(ex.blend_mode, "Multiply");

    // Re-apply same extras: rotation must stay ~15.0, NEVER double to ~30.0
    eng.apply_text_pro_extras("#FFFFFF".into(), style.extras.clone()).unwrap();
    let style2 = eng
        .get_active_text_layer_style()
        .expect("active text layer style must still be returned after re-apply");
    assert!(
        (style2.extras.rotation_deg - 15.0).abs() < 0.5,
        "re-applying extras must not double-rotate: got {}",
        style2.extras.rotation_deg
    );
}

#[test]
fn test_v300_sharpen_uses_upstream_and_respects_selection() {
    let eng = test_engine();
    eng.new_document("SharpenSel.png".into(), 64, 64).unwrap();
    {
        let mut g = eng.core.lock();
        // Soft horizontal step edge across all rows (left 0.3, right 0.7) at x=16 and x=48
        g.session
            .edit("Paint Edges", |doc, _| {
                let Some(LayerContent::Raster(surf)) = doc.layers.last_mut().map(|l| &mut l.content) else {
                    return Ok(());
                };
                let mut buf = vec![0u8; 64 * 64 * 4];
                for y in 0..64 {
                    for x in 0..64 {
                        let v: u8 = if (x >= 16 && x < 24) || (x >= 48 && x < 56) { 180 } else { 80 };
                        let i = (y * 64 + x) * 4;
                        buf[i] = v;
                        buf[i + 1] = v;
                        buf[i + 2] = v;
                        buf[i + 3] = 255;
                    }
                }
                *surf = Surface::from_interleaved(PixelFormat::RGBA8, Rect::new(0, 0, 64, 64), &buf);
                Ok(())
            })
            .unwrap();
        // Select only left half [0..32, 0..64]
        g.session
            .execute("select.rect", json!({ "x": 0, "y": 0, "width": 32, "height": 64 }))
            .unwrap();
    }

    eng.apply_sharpen_fast(120.0).unwrap();

    let g = eng.core.lock();
    let doc = g.session.active().unwrap().doc();
    let surf = doc.layers.last().unwrap().surface().unwrap();
    // Inside selection at bright side of step edge (x=16, y=32): sharpened above original 180/255 (~0.706)
    let inside_edge = surf.sample_channel(16, 32, 0);
    assert!(
        inside_edge > (180.0 / 255.0) + 0.03,
        "inside selection edge must be sharpened: got {inside_edge}"
    );
    // Outside selection at identical step edge (x=48, y=32): must remain exactly 180/255
    let outside_edge = surf.sample_channel(48, 32, 0);
    assert!(
        (outside_edge - (180.0 / 255.0)).abs() < 0.01,
        "outside selection must remain untouched: got {outside_edge}"
    );
}

#[test]
fn test_v301_sharpen_below_one_does_not_fail() {
    let eng = test_engine();
    eng.new_document("SharpenSubOne.png".into(), 64, 64).unwrap();
    let res = eng.apply_sharpen_fast(0.75);
    assert!(res.is_ok(), "apply_sharpen_fast(0.75) must succeed without BadParams error: {res:?}");
    let ver = crate::engine_version_info();
    assert!(
        ver.contains(env!("CARGO_PKG_VERSION")),
        "engine_version_info must contain CARGO_PKG_VERSION, got: {ver}"
    );
}

#[test]
fn test_v302_rotated_text_bg_does_not_grow_on_reapply() {
    let eng = test_engine();
    eng.new_document("v302_rot_bg".into(), 512, 512).unwrap();
    eng.add_or_edit_text_layer(
        None, "Kastamonu".into(), 256.0, 256.0, 36.0, "#FFFFFF".into(), "center".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0, 0.0, 1.2, false, "none".into(), 0.0, 0.0, 0.0
    ).unwrap();

    let mut extras = TextProExtras::default();
    extras.bg_enabled = true;
    extras.bg_color = "#111111".into();
    extras.bg_opacity = 0.85;
    extras.bg_padding = 14.0;
    extras.bg_radius = 10.0;
    extras.rotation_deg = 15.0;

    eng.apply_text_pro_extras("#FFFFFF".into(), extras.clone()).unwrap();
    let bg_width_1 = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        let bg = doc.layers.iter().find(|l| l.name.starts_with("Metin Arka Planı #")).unwrap();
        let b = exact_layer_bounds_locked(doc, bg).unwrap();
        (b.x1 - b.x0) as f32
    };

    eng.apply_text_pro_extras("#FFFFFF".into(), extras).unwrap();
    let bg_width_2 = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        let bg = doc.layers.iter().find(|l| l.name.starts_with("Metin Arka Planı #")).unwrap();
        let b = exact_layer_bounds_locked(doc, bg).unwrap();
        (b.x1 - b.x0) as f32
    };
    assert!(
        (bg_width_2 - bg_width_1).abs() <= 2.0,
        "rotated text bg box must not grow on reapply: w1={bg_width_1}, w2={bg_width_2}"
    );
}

#[test]
fn test_v305_cast_shadow_and_light_wrap_text_layer_proxy_commit_parity() {
    let eng = test_engine();
    eng.new_document("v305_text_cs_lw".into(), 128, 128).unwrap();
    eng.add_or_edit_text_layer(
        None, "Test".into(), 64.0, 64.0, 24.0, "#FFFFFF".into(), "center".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0, 0.0, 1.2, false, "none".into(), 0.0, 0.0, 0.0
    ).unwrap();
    let text_id = {
        let g = eng.core.lock();
        g.session.active().unwrap().active_layer().unwrap()
    };

    // 1) Text layer: proxy must NOT silently auto-rasterize Text layer, and layer counts must match commit 1:1
    eng.update_proxy_cast_shadow_pro(20.0, 60.0, 2.0, 0.7, 0.0).unwrap();
    let proxy_shadow_count = {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        assert!(matches!(pdoc.layer(text_id).unwrap().content, LayerContent::Text(_)), "cast_shadow proxy must not silently rasterize Text layer");
        pdoc.layers.iter().filter(|l| l.name == "Zemin Gölgesi").count()
    };
    let commit_cs_res = eng.apply_cast_shadow_pro(20.0, 60.0, 2.0, 0.7, 0.0);
    let commit_shadow_count = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        assert!(matches!(doc.layer(text_id).unwrap().content, LayerContent::Text(_)), "cast_shadow commit must keep Text layer intact");
        doc.layers.iter().filter(|l| l.name == "Zemin Gölgesi").count()
    };
    assert_eq!(proxy_shadow_count, commit_shadow_count, "cast_shadow proxy and commit must have 1:1 parity on Text layer (commit={commit_cs_res:?})");

    {
        let mut g = eng.core.lock();
        g.session.set_active_layer(Some(text_id));
    }
    eng.update_proxy_light_wrap_pro(4.0, 0.8).unwrap();
    let proxy_lw_count = {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        assert!(matches!(pdoc.layer(text_id).unwrap().content, LayerContent::Text(_)), "light_wrap proxy must not silently rasterize Text layer");
        pdoc.layers.iter().filter(|l| l.name == "Işık Sarma").count()
    };
    let commit_lw_res = eng.apply_light_wrap_pro(4.0, 0.8);
    let commit_lw_count = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        assert!(matches!(doc.layer(text_id).unwrap().content, LayerContent::Text(_)), "light_wrap commit must keep Text layer intact");
        doc.layers.iter().filter(|l| l.name == "Işık Sarma").count()
    };
    assert_eq!(proxy_lw_count, commit_lw_count, "light_wrap proxy and commit must have 1:1 parity on Text layer (commit={commit_lw_res:?})");

    // 2) Adjustment layer (no surface): both proxy and commit must produce 0 new layers / Err
    test_exec(
        &eng,
        "layer.newAdjustmentLayer.brightnessContrast", r#"{"brightness":10,"contrast":0}"#,
    ).unwrap();
    let before_cs = {
        let g = eng.core.lock();
        g.session.active().unwrap().doc().layers.iter().filter(|l| l.name == "Zemin Gölgesi").count()
    };
    eng.update_proxy_cast_shadow_pro(20.0, 60.0, 2.0, 0.7, 0.0).unwrap();
    {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        assert_eq!(pdoc.layers.iter().filter(|l| l.name == "Zemin Gölgesi").count(), before_cs, "cast_shadow proxy must not add layer for Adjustment layer");
    }
    assert!(eng.apply_cast_shadow_pro(20.0, 60.0, 2.0, 0.7, 0.0).is_err(), "apply_cast_shadow_pro on Adjustment layer must return Err");

    let before_lw = {
        let g = eng.core.lock();
        g.session.active().unwrap().doc().layers.iter().filter(|l| l.name == "Işık Sarma").count()
    };
    eng.update_proxy_light_wrap_pro(4.0, 0.8).unwrap();
    {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        assert_eq!(pdoc.layers.iter().filter(|l| l.name == "Işık Sarma").count(), before_lw, "light_wrap proxy must not add layer for Adjustment layer");
    }
    assert!(eng.apply_light_wrap_pro(4.0, 0.8).is_err(), "apply_light_wrap_pro on Adjustment layer must return Err");
}

#[test]
fn test_v307_mesh_warp_and_free_distort_text_layer_single_mode_proxy_commit_parity() {
    let eng = test_engine();
    eng.new_document("v307_warp_text_parity".into(), 128, 128).unwrap();
    eng.set_effect_target_all_layers(false).unwrap();

    // 1) Mesh Warp on Text layer in single-layer mode
    eng.add_or_edit_text_layer(
        None, "WarpMe".into(), 64.0, 64.0, 26.0, "#FFFFFF".into(), "center".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0, 0.0, 1.2, false, "none".into(), 0.0, 0.0, 0.0
    ).unwrap();
    let mut pts = Vec::new();
    let mut flat_pts = Vec::with_capacity(32);
    for r in 0..4 {
        for c in 0..4 {
            let x = 20.0 + (c as f64) * 80.0 / 3.0;
            let y = 20.0 + (r as f64) * 80.0 / 3.0 + if r == 1 && c == 1 { 6.0 } else { 0.0 };
            pts.push(json!([x, y]));
            flat_pts.push(x as f32);
            flat_pts.push(y as f32);
        }
    }
    let warp_json = json!({
        "style": "custom",
        "rect": [20.0, 20.0, 100.0, 100.0],
        "mesh": { "us": [0.0, 1.0], "vs": [0.0, 1.0], "points": pts },
        "interpolation": "bicubic"
    }).to_string();
    eng.update_proxy_mesh_warp_fast(vec![20.0, 20.0, 100.0, 100.0], 4, 4, flat_pts, "bilinear".into()).unwrap();
    let info_mw = eng.apply_mesh_warp_pro(warp_json).unwrap();
    assert!(info_mw.can_undo, "apply_mesh_warp_pro on Text layer in single mode must succeed");

    // 2) Free Distort on fresh Text layer in single-layer mode
    eng.add_or_edit_text_layer(
        None, "DistortMe".into(), 64.0, 64.0, 26.0, "#F59E0B".into(), "center".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0, 0.0, 1.2, false, "none".into(), 0.0, 0.0, 0.0
    ).unwrap();
    let quad_json = json!({
        "rect": [20.0, 20.0, 100.0, 100.0],
        "quad": [[24.0, 18.0], [98.0, 24.0], [104.0, 96.0], [16.0, 102.0]],
        "interpolation": "bicubic"
    }).to_string();
    eng.update_proxy_free_distort_pro(quad_json.clone()).unwrap();
    let info_fd = eng.apply_free_distort_pro(quad_json).unwrap();
    assert!(info_fd.can_undo, "apply_free_distort_pro on Text layer in single mode must succeed");
}

#[test]
fn test_v308_create_shape_layer_with_rotation_is_single_undo_and_stays_vector() {
    let eng = test_engine();
    eng.new_document("v308_shape_rot".into(), 128, 128).expect("new doc");
    let before_layers = eng.get_layers().expect("layers before").len();

    let eng_unrot = test_engine();
    eng_unrot.new_document("v308_shape_unrot".into(), 128, 128).expect("new doc");
    eng_unrot
        .create_shape_layer(
            "rect".into(),
            24.0,
            40.0,
            104.0,
            88.0,
            "#4F9CFF".into(),
            "#FFFFFF".into(),
            3.0,
            0.0,
            4,
            0.0,
        )
        .expect("create unrotated shape");
    let unrot_png = eng_unrot.export_document_bytes("png".into()).expect("unrot png");

    let info = eng
        .create_shape_layer(
            "rect".into(),
            24.0,
            40.0,
            104.0,
            88.0,
            "#4F9CFF".into(),
            "#FFFFFF".into(),
            3.0,
            0.0,
            4,
            35.0,
        )
        .expect("create rotated shape");
    assert!(info.can_undo);
    assert_eq!(eng.get_layers().expect("layers after").len(), before_layers + 1);

    // Must stay pure vector LayerContent::Shape (not rasterized!)
    {
        let guard = eng.core.lock();
        let ds = guard.session.active().expect("active doc");
        let active_id = ds.active_layer().expect("active layer");
        let layer = ds.doc().layer(active_id).expect("find shape layer");
        assert!(
            matches!(layer.content, LayerContent::Shape(_)),
            "Rotated vector shape must stay LayerContent::Shape, not rasterized"
        );
    }

    // Rotation must visibly change rendered pixels
    let rot_png = eng.export_document_bytes("png".into()).expect("rot png");
    assert_ne!(unrot_png, rot_png, "35-deg rotated shape must differ visually from 0-deg shape");

    // Single undo must revert both shape creation and rotation atomically
    eng.undo().expect("single undo");
    assert_eq!(
        eng.get_layers().expect("layers undo").len(),
        before_layers,
        "Single undo must completely remove the rotated shape layer"
    );
}

#[test]
fn test_v308_update_proxy_shape_with_rotation_modifies_proxy() {
    let eng = test_engine();
    eng.new_document("v308_proxy_rot".into(), 128, 128).expect("new doc");
    eng.begin_proxy_preview().expect("begin proxy");

    eng.update_proxy_shape(
        "rect".into(),
        24.0,
        40.0,
        104.0,
        88.0,
        "#4F9CFF".into(),
        "#FFFFFF".into(),
        2.0,
        0.0,
        4,
        0.0,
    )
    .expect("proxy rot 0");
    let px_0 = {
        let guard = eng.core.lock();
        let doc = guard.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        photocraft_compose::flatten(doc).px.clone()
    };

    eng.update_proxy_shape(
        "rect".into(),
        24.0,
        40.0,
        104.0,
        88.0,
        "#4F9CFF".into(),
        "#FFFFFF".into(),
        2.0,
        0.0,
        4,
        45.0,
    )
    .expect("proxy rot 45");
    let px_45 = {
        let guard = eng.core.lock();
        let doc = guard.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        photocraft_compose::flatten(doc).px.clone()
    };

    let diff = px_0
        .iter()
        .zip(px_45.iter())
        .filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[3] - b[3]).abs() > 0.02)
        .count();
    assert!(diff > 50, "45-deg proxy shape must differ significantly from 0-deg proxy (diff={diff})");
}

#[test]
fn test_v310_new_document_and_photo_open_start_unlocked() {
    let eng = test_engine();
    eng.new_document("unlocked_new".into(), 64, 64).unwrap();
    let layers_new = eng.get_layers().unwrap();
    assert_eq!(layers_new.len(), 1);
    assert!(!layers_new[0].locked, "new_document layer 0 must start unlocked");
    assert!(!layers_new[0].lock_position, "new_document layer 0 lock_position must be false");
    assert!(!layers_new[0].lock_pixels, "new_document layer 0 lock_pixels must be false");

    let rgba = vec![100u8, 150, 200, 255].repeat(32 * 32);
    eng.open_rgba_bytes("unlocked_photo.png".into(), 32, 32, rgba).unwrap();
    let layers_photo = eng.get_layers().unwrap();
    assert_eq!(layers_photo.len(), 1);
    assert!(!layers_photo[0].locked, "open_rgba_bytes layer 0 must start unlocked");
    assert!(!layers_photo[0].lock_position, "open_rgba_bytes layer 0 lock_position must be false");
    assert!(!layers_photo[0].lock_pixels, "open_rgba_bytes layer 0 lock_pixels must be false");
}

#[test]
fn test_v352_paragraph_box_min_width_clamp_and_undo() {
    let eng = test_engine();
    eng.new_document("v352_pbox.png".into(), 512, 512).unwrap();
    let before_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
            .px
            .clone()
    };

    let mut extras = TextProExtras::default();
    extras.box_width_norm = 0.05;

    eng.add_or_edit_text_layer(
        None,
        "StonebridgeCraft Paragraf".into(),
        256.0,
        200.0,
        96.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        true,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .unwrap();
    eng.apply_text_pro_extras("#FFFFFF".into(), extras).unwrap();

    let active_id = eng
        .get_layers()
        .unwrap()
        .into_iter()
        .find(|l| l.is_active)
        .expect("active text layer")
        .id;
    let box_w = {
        let g = eng.core.lock();
        let doc = g.active_document().unwrap();
        let layer = doc.layer(LayerId(active_id)).unwrap();
        match &layer.content {
            LayerContent::Text(t) => match t.shape {
                photocraft_doc::text::TextShape::Box { width, .. } => width,
                _ => panic!("expected TextShape::Box for box_width_norm = 0.05"),
            },
            _ => panic!("expected active text layer"),
        }
    };
    assert!(
        box_w >= 96.0 * 2.5 - 1e-3,
        "paragraph box width ({box_w}) must be >= base_size_pt * 2.5 (240.0)"
    );

    let after_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
            .px
            .clone()
    };
    assert_ne!(after_px, before_px, "paragraph box text must render visible pixels");

    // NaN box_width_norm must safely fall back to 0.0 (Point text) without panic or invalid JSON
    let mut nan_extras = TextProExtras::default();
    nan_extras.box_width_norm = f32::NAN;
    eng.apply_text_pro_extras("#FFFFFF".into(), nan_extras)
        .expect("NaN box_width_norm must fall back cleanly");
    {
        let g = eng.core.lock();
        let doc = g.active_document().unwrap();
        let layer = doc.layer(LayerId(active_id)).unwrap();
        assert!(
            matches!(&layer.content, LayerContent::Text(t) if matches!(t.shape, photocraft_doc::text::TextShape::Point)),
            "NaN box_width_norm must revert TextShape::Box to Point text"
        );
    }
    eng.undo().expect("undo nan fallback");

    eng.undo().expect("undo apply_text_pro_extras");
    eng.undo().expect("undo add_or_edit_text_layer");
    let undone_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
            .px
            .clone()
    };
    assert_eq!(undone_px, before_px, "undo must restore original document pixels");
}

#[test]
fn test_v420_text_char_range_extended_styles() {
    let eng = test_engine();
    eng.new_document("v420_text_runs.png".into(), 320, 160).expect("new_doc");
    eng.add_or_edit_text_layer(
        None,
        "StonebridgeCraft".into(),
        160.0,
        80.0,
        24.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        false,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("create text layer");

    let mut extras = TextProExtras::default();
    extras.runs_json = json!([
        {
            "start": 0,
            "end": 5,
            "color": "#FACC15",
            "sizeScale": 1.8,
            "tracking": 60.0,
            "baselineShift": 4.0,
            "caps": "allCaps",
            "horizontalScale": 120.0
        },
        {
            "start": 5,
            "end": 11,
            "baseline": "superscript",
            "kerning": -30.0
        }
    ])
    .to_string();

    eng.apply_text_pro_extras("#FFFFFF".into(), extras)
        .expect("apply extended char range runs");

    let g = eng.core.lock();
    let ds = g.session.active().expect("active doc");
    let lid = ds.active_layer().expect("active text layer");
    let LayerContent::Text(tl) = &ds.doc().layer(lid).expect("layer").content else {
        panic!("expected text layer");
    };
    let has_first = tl.runs.iter().any(|r| {
        (r.style.tracking - 60.0).abs() < 0.5
            && (r.style.baseline_shift_pt - 4.0).abs() < 0.5
            && (r.style.horizontal_scale - 1.2).abs() < 0.05
            && format!("{:?}", r.style.caps).to_lowercase().contains("allcaps")
    });
    let has_second = tl.runs.iter().any(|r| {
        format!("{:?}", r.style.baseline).to_lowercase().contains("superscript")
            && (r.style.kern - (-30.0)).abs() < 0.5
    });
    assert!(has_first, "first run must apply tracking=60, baselineShift=4, horizontalScale=1.2 (120%), caps=allCaps; runs={:?}", tl.runs);
    assert!(has_second, "second run must apply baseline=superscript and kern=-30; runs={:?}", tl.runs);
}

#[test]
fn test_v4316_inspect_text_layer_preserves_char_runs_and_warp_arc_lower() {
    let eng = test_engine();
    eng.new_document("v4316_runs_warp".into(), 600, 400).expect("new_doc");
    eng.add_or_edit_text_layer(
        None,
        "StonebridgeCraft".into(),
        300.0,
        200.0,
        48.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        false,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "arcLower".into(),
        45.0,
        0.0,
        0.0,
    )
    .expect("create text");

    let mut extras = TextProExtras::default();
    extras.weight = 0;
    extras.bg_enabled = true;
    extras.bg_color = "#111318".into();
    extras.runs_json = json!([
        { "start": 0, "end": 5, "color": "#FF3B30" },
        { "start": 5, "end": 11, "color": "#38BDF8" }
    ])
    .to_string();
    eng.apply_text_pro_extras("#FFFFFF".into(), extras)
        .expect("apply extras");

    let inspected = eng.get_active_text_layer_style().expect("must inspect text style");
    assert_eq!(inspected.warp_style, "arcLower", "arcLower warp must be preserved");
    assert!(inspected.extras.bg_enabled, "bg_enabled must be preserved");
    assert!(
        inspected.extras.runs_json.contains("#FF3B30") && inspected.extras.runs_json.contains("#38BDF8"),
        "char run colors must round-trip in runs_json, got: {}",
        inspected.extras.runs_json
    );
}

#[test]
fn test_v4316_inspect_text_layer_resolves_from_background_shape_layer() {
    let eng = test_engine();
    eng.new_document("v4316_bg_resolve".into(), 600, 400).expect("new_doc");
    eng.add_or_edit_text_layer(
        None,
        "ArkaPlanTest".into(),
        300.0,
        200.0,
        42.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        false,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("create text");

    let mut extras = TextProExtras::default();
    extras.weight = 0;
    extras.bg_enabled = true;
    extras.bg_color = "#18181B".into();
    extras.bg_radius = 20.0;
    extras.bg_padding = 24.0;
    eng.apply_text_pro_extras("#FFFFFF".into(), extras)
        .expect("apply bg extras");

    let layers = eng.get_layers().expect("layers");
    let bg_layer = layers
        .iter()
        .find(|l| l.name.starts_with("Metin Arka Planı #"))
        .expect("background shape layer must exist");
    eng.select_layer(bg_layer.id).expect("select bg layer");

    let inspected = eng
        .get_active_text_layer_style()
        .expect("must resolve text layer even when background shape is active");
    assert_eq!(inspected.text, "ArkaPlanTest");
    assert!(inspected.extras.bg_enabled, "bg_enabled must be true");
    assert_eq!(inspected.extras.bg_color.to_uppercase(), "#18181B");
}

#[test]
fn test_v4316_edit_text_bold_keeps_position_and_runs() {
    let eng = test_engine();
    eng.new_document("v4316_bold_pos_runs".into(), 600, 400).expect("new_doc");
    eng.add_or_edit_text_layer(
        None,
        "Merhaba".into(),
        300.0,
        200.0,
        48.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        false,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("create text");

    let runs_json = json!([
        { "start": 0, "end": 3, "color": "#F59E0B" },
        { "start": 3, "end": 7, "color": "#2563EB" }
    ])
    .to_string();
    let mut extras = TextProExtras::default();
    extras.weight = 0;
    extras.runs_json = runs_json.clone();
    eng.apply_text_pro_extras("#FFFFFF".into(), extras)
        .expect("apply initial runs");

    let before = eng.get_active_text_layer_style().expect("before style");
    let before_x = before.norm_x * 600.0;
    let before_y = before.norm_y * 400.0;

    eng.add_or_edit_text_layer(
        Some(before.layer_id),
        "Merhaba".into(),
        before_x,
        before_y,
        48.0,
        "#FFFFFF".into(),
        "center".into(),
        "".into(),
        true,
        false,
        false,
        false,
        "normal".into(),
        100.0,
        100.0,
        0.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("edit text with bold=true");

    let mut extras2 = TextProExtras::default();
    extras2.weight = 0;
    extras2.faux_bold = true;
    extras2.runs_json = runs_json;
    eng.apply_text_pro_extras("#FFFFFF".into(), extras2)
        .expect("reapply runs after bold edit");

    let after = eng.get_active_text_layer_style().expect("after style");
    assert!(after.bold, "bold must remain true");
    assert!(
        (after.norm_x - before.norm_x).abs() < 0.01 && (after.norm_y - before.norm_y).abs() < 0.01,
        "position must not jump on bold edit: before=({}, {}), after=({}, {})",
        before.norm_x,
        before.norm_y,
        after.norm_x,
        after.norm_y
    );
    assert!(
        after.extras.runs_json.contains("#F59E0B") && after.extras.runs_json.contains("#2563EB"),
        "char run colors must be preserved after bold edit, got: {}",
        after.extras.runs_json
    );
}
