use super::{test_engine, test_exec};
use std::sync::Arc;
use parking_lot::Mutex;
use photocraft_color::PixelFormat;
use photocraft_doc::{Layer, LayerContent, LayerId};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::super::{EngineCore, KastamonuEngine};
use super::super::types::StrokeSample;
use super::super::helpers::history_past_len;

#[test]
fn test_v08_perspective_crop_rectifies_quad() {
    let eng = test_engine();
    eng.new_document("persp".into(), 320, 240).expect("new_document");
    let info = eng
        .perspective_crop(40.0, 30.0, 280.0, 45.0, 295.0, 210.0, 25.0, 200.0)
        .expect("perspective_crop");
    assert!(info.width > 50 && info.height > 50, "rectified dimensions valid");
    let undone = eng.undo().expect("undo perspective crop");
    assert_eq!((undone.width, undone.height), (320, 240));
}

#[test]
fn test_v083_smart_object_wand_and_hidden_transform_layer() {
    let eng = test_engine();
    let w = 160u32;
    let h = 160u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let in_obj = (45..115).contains(&x) && (45..115).contains(&y);
            rgba[i] = if in_obj { 210 } else { 30 };
            rgba[i + 1] = if in_obj { 50 } else { 140 };
            rgba[i + 2] = if in_obj { 60 } else { 210 };
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("obj.png".into(), w, h, rgba).expect("open");
    let sel = eng.select_object_at_point(80, 80, "replace".into()).expect("smart object wand");
    assert!(sel.is_some(), "smart object wand should select the center object");

    let layers = eng.get_layers().expect("layers");
    let bg_id = layers.iter().find(|l| l.is_background).unwrap().id;
    eng.set_transform_hidden_layer(Some(bg_id));
    eng.set_transform_hidden_layer(None);
}

#[test]
fn test_v090_layer_arrange_duplicate_merge_via_copy_and_feather() {
    let eng = test_engine();
    eng.new_document("v09".into(), 160, 160).expect("new_document");
    let _ = eng.select_rect(20, 20, 60, 60, false, "replace".into()).expect("select");
    let _ = eng.feather_selection(4.0).expect("feather");
    let info = eng.layer_via_copy().expect("layer_via_copy");
    assert!(info.layer_count >= 2, "new layer created from selection");

    let layers_dup = eng.duplicate_active_layer().expect("duplicate");
    assert!(layers_dup.len() >= 3);
    let _ = eng.move_layer_down().expect("move down");
    let _ = eng.move_layer_up().expect("move up");
    let layers_merged = eng.merge_layer_down().expect("merge down");
    assert_eq!(layers_merged.len(), layers_dup.len() - 1);
}

#[test]
fn test_v092_before_after_snapshot_survives_blur_and_auto_dismisses() {
    let eng = test_engine();
    let w = 64u32;
    let h = 64u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let inside = (20..44).contains(&x) && (20..44).contains(&y);
            rgba[i] = if inside { 230 } else { 0 };
            rgba[i + 1] = if inside { 30 } else { 0 };
            rgba[i + 2] = if inside { 30 } else { 0 };
            rgba[i + 3] = if inside { 255 } else { 0 }; // Transparent background!
        }
    }
    eng.open_rgba_bytes("transparent.png".into(), w, h, rgba).expect("open");
    eng.apply_blur_fast(12.0).expect("blur");

    // Enable Before/After — snapshot must still hold the untouched sharp original!
    eng.set_compare_original(true);
    {
        let guard = eng.core.lock();
        assert!(guard.compare_original);
        let (orig_doc, _) = guard.active_document_and_display_size().expect("orig doc");
        let LayerContent::Raster(surf) = &orig_doc.layers[0].content else { panic!("raster") };
        let px = surf.read_region(Rect::new(2, 2, 3, 3));
        assert!(px[3] < 0.01, "original snapshot must preserve transparent background");
        let center = surf.read_region(Rect::new(32, 32, 33, 33));
        assert!(center[0] > 0.85 && center[3] > 0.95, "original snapshot must preserve sharp red center");
    }

    // Starting a new edit must automatically dismiss Before/After
    eng.begin_proxy_preview().expect("proxy");
    {
        let guard = eng.core.lock();
        assert!(!guard.compare_original, "compare_original must auto-dismiss on new tool/preview");
    }
    eng.end_proxy_preview();
}

#[test]
fn test_v100_manual_selection_increments_selection_generation_and_undo() {
    let eng = test_engine();
    eng.new_document("v100_sel".into(), 128, 128).expect("new_document");
    let gen_before = eng.core.lock().selection_generation;
    let pts = vec![
        StrokeSample { x: 30.0, y: 30.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 70.0, y: 70.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let added = eng.paint_selection_stroke(pts, 20.0, false).expect("paint add");
    assert!(added.is_some(), "manual add selection must produce bounds");
    let gen_after = eng.core.lock().selection_generation;
    assert!(gen_after > gen_before, "paint_selection_stroke must bump selection_generation for GPU texture upload");
    let info = eng.get_document_info().expect("info");
    assert!(info.can_undo, "manual selection stroke must be undoable");
    let _ = eng.undo().expect("undo manual selection");
    assert!(eng.get_selection_bounds().is_none(), "undo must cleanly remove manual selection");
}

#[test]
fn test_v120_filter_gallery_all_9_filters_apply_and_undo() {
    let eng = test_engine();
    let w = 96u32;
    let h = 96u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = ((x * 2) % 255) as u8;
            rgba[i + 1] = ((y * 2) % 255) as u8;
            rgba[i + 2] = 140;
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("gal.png".into(), w, h, rgba).expect("open");

    let kinds = [
        "oilPaint", "watercolor", "charcoal", "glowingEdges", "emboss",
        "mosaic", "crystallize", "pointillize", "colorHalftone",
    ];
    eng.begin_proxy_preview().expect("begin proxy");
    for k in kinds {
        eng.update_proxy_gallery_filter(k.into(), 50.0, 50.0).expect(k);
    }
    eng.end_proxy_preview();

    for k in kinds {
        let info = eng.apply_gallery_filter(k.into(), 45.0, 50.0).expect(k);
        assert_eq!((info.width, info.height), (w, h));
        let _ = eng.undo().expect("undo gallery filter");
    }
}

#[test]
fn test_proxy_preview_recovers_after_undo_and_compare_toggle() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 128, 128).unwrap();
    test_exec(&eng, "layer.newAdjustmentLayer.brightnessContrast", r#"{"brightness":20,"contrast":0}"#).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_adjustment("brightnessContrast".into(), r#"{"brightness":40,"contrast":10}"#.into()).unwrap();

    eng.set_compare_original(true);
    {
        let g = eng.core.lock();
        assert!(g.compare_original);
        assert!(g.proxy_preview.is_some(), "proxy_preview must survive Önce toggle");
    }
    eng.set_compare_original(false);

    eng.undo().unwrap();
    eng.update_proxy_adjustment("brightnessContrast".into(), r#"{"brightness":-30,"contrast":15}"#.into()).unwrap();
    let g = eng.core.lock();
    assert!(g.proxy_preview.is_some(), "proxy_preview must auto-recover after undo()");
    assert!(!g.compare_original);
}

#[test]
fn test_resize_image_lanczos_and_nearest_updates_dimensions() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 128, 96).unwrap();
    let info1 = eng.resize_image(256, 192, "lanczos".into()).unwrap();
    assert_eq!((info1.width, info1.height), (256, 192));
    let info2 = eng.resize_image(64, 48, "nearest".into()).unwrap();
    assert_eq!((info2.width, info2.height), (64, 48));
    let undone = eng.undo().unwrap();
    assert_eq!((undone.width, undone.height), (256, 192));
}

#[test]
fn test_v143_place_image_bytes_is_single_atomic_undo_step() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    let rgba = vec![180u8, 120, 90, 255].repeat(64 * 64);
    let info0 = eng.open_rgba_bytes("cat.png".into(), 64, 64, rgba).unwrap();
    assert!(!info0.can_undo, "Freshly opened photo should start with 0 undo steps");
    assert_eq!(eng.get_layers().unwrap().len(), 1, "Single Background layer only");

    let png = eng.export_document_bytes("png".into()).unwrap();
    let info1 = eng.place_image_bytes("overlay.png".into(), png).unwrap();
    assert!(info1.can_undo);
    assert_eq!(eng.get_layers().unwrap().len(), 2);

    let info2 = eng.undo().unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), 1);
    assert!(info2.can_redo);

    let _ = eng.redo().unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), 2);
}

#[test]
fn test_v143_visibility_and_lock_never_wipe_redo_or_hide_background_on_undo() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    let rgba = vec![200u8, 80, 60, 255].repeat(48 * 48);
    let _ = eng.open_rgba_bytes("photo.png".into(), 48, 48, rgba).unwrap();
    let png = eng.export_document_bytes("png".into()).unwrap();
    let _ = eng.place_image_bytes("sky.png".into(), png).unwrap();
    let _ = eng.move_layer_down().unwrap();

    let after_undo = eng.undo().unwrap();
    assert!(after_undo.can_redo);
    let layers = eng.get_layers().unwrap();
    let bg = layers.iter().find(|l| l.is_background).expect("Background exists");
    eng.set_layer_locked(bg.id, true).unwrap();
    eng.set_layer_visibility(bg.id, false).unwrap();
    eng.set_layer_visibility(bg.id, true).unwrap();

    let info_check = eng.get_document_info().unwrap();
    assert!(info_check.can_redo, "Lock/visibility toggles must NEVER wipe the Redo stack!");
    let _ = eng.redo().unwrap();
    let layers_after = eng.get_layers().unwrap();
    assert!(layers_after.iter().find(|l| l.is_background).unwrap().visible);
}

#[test]
fn test_v150_clipping_mask_create_release_and_undo() {
    let eng = test_engine();
    eng.new_document("clip".into(), 64, 64).unwrap();
    let _ = eng.add_layer("Top".into()).unwrap();
    assert!(!eng.get_layers().unwrap()[0].clipped);
    let _ = eng.toggle_clipping_mask().unwrap();
    assert!(eng.get_layers().unwrap()[0].clipped, "active layer should be clipped");
    let _ = eng.toggle_clipping_mask().unwrap();
    assert!(!eng.get_layers().unwrap()[0].clipped, "second toggle should release clip");
    let _ = eng.undo().unwrap();
    assert!(eng.get_layers().unwrap()[0].clipped, "undo restores clipping mask");
}

#[test]
fn test_v160_camera_raw_pro_grading_calibration_detail_and_xmp_import() {
    let eng = test_engine();
    let rgba = vec![140u8, 120, 100, 255].repeat(48 * 48);
    eng.open_rgba_bytes("raw.png".into(), 48, 48, rgba).unwrap();

    let xmp = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
            <rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
                crs:Exposure2012="+0.75" crs:Contrast2012="+20" crs:Highlights2012="-30"
                crs:Shadows2012="+35" crs:Whites2012="+15" crs:Blacks2012="-10"
                crs:Texture="+25" crs:Clarity2012="+18" crs:Dehaze="+12"
                crs:Vibrance="+22" crs:Saturation="+10" crs:LuminanceSmoothing="20"/>
        </rdf:RDF></x:xmpmeta>"#;
    let parsed = eng.parse_xmp_preset_bytes(xmp.to_vec()).unwrap();
    assert!((parsed.exposure - 0.75).abs() < 0.01);
    assert!((parsed.whites - 15.0).abs() < 0.1);
    assert!((parsed.texture - 25.0).abs() < 0.1);

    let params = json!({
        "exposure": 0.5, "whites": 20.0, "blacks": -15.0, "texture": 30.0,
        "noiseLuminance": 25.0, "noiseColor": 20.0, "sharpenAmount": 35.0,
        "gradeShadows": {"hue": 220.0, "sat": 25.0, "lum": -5.0},
        "gradeMidtones": {"hue": 40.0, "sat": 15.0, "lum": 0.0},
        "gradeHighlights": {"hue": 45.0, "sat": 20.0, "lum": 5.0},
        "calibrationHue": [10.0, -5.0, 15.0],
        "calibrationSat": [15.0, 10.0, -10.0]
    }).to_string();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_camera_raw_json(params.clone()).unwrap();
    let info = eng.apply_camera_raw_json(params).unwrap();
    assert!(info.can_undo);
}

#[test]
fn test_v160_cube_3d_lut_import_proxy_and_apply() {
    let eng = test_engine();
    let rgba = vec![128u8, 128, 128, 255].repeat(32 * 32);
    eng.open_rgba_bytes("lut.png".into(), 32, 32, rgba).unwrap();
    let cube = r#"TITLE "WarmTest"
LUT_3D_SIZE 2
0.0 0.0 0.0
1.0 0.0 0.0
0.0 1.0 0.0
1.0 1.0 0.0
0.0 0.0 1.0
1.0 0.0 1.0
0.0 1.0 1.0
1.0 0.9 0.8
"#.to_string();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_color_lookup("warm.cube".into(), cube.clone(), 0.85).unwrap();
    let info = eng.apply_color_lookup("warm.cube".into(), cube, 0.85).unwrap();
    assert!(info.can_undo);
    assert_eq!(eng.get_layers().unwrap().len(), 2);
}

#[test]
fn test_v173_copy_and_paste_layer_style() {
    let eng = test_engine();
    eng.new_document("fxcp.png".into(), 64, 64).unwrap();
    eng.add_layer("Kaynak".into()).unwrap();
    let stack = serde_json::json!([
        {"kind": "stroke", "params": {"color": "#FF0000", "size": 4.0, "opacity": 100.0, "position": "outside"}},
        {"kind": "outerGlow", "params": {"color": "#FFFF00", "size": 8.0, "opacity": 90.0}}
    ]).to_string();
    eng.apply_layer_style_stack(stack).unwrap();
    let copied = eng.copy_active_layer_style().unwrap();
    assert_eq!(copied, 2);
    eng.add_layer("Hedef".into()).unwrap();
    let info = eng.paste_layer_style_to_active().unwrap();
    assert!(info.can_undo);
    let layers = eng.get_layers().unwrap();
    let target = layers.iter().find(|l| l.is_active).unwrap();
    assert_eq!(target.fx_badges.len(), 2);
}

#[test]
fn test_v182_lasso_and_magnetic_lasso() {
    let eng = test_engine();
    let mut rgba = vec![40u8, 40, 40, 255].repeat(64 * 64);
    for y in 16..48 {
        for x in 16..48 {
            let idx = (y * 64 + x) * 4;
            rgba[idx] = 230; rgba[idx + 1] = 220; rgba[idx + 2] = 60;
        }
    }
    eng.open_rgba_bytes("lasso.png".into(), 64, 64, rgba).unwrap();
    let pts = vec![
        StrokeSample { x: 16.0, y: 16.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 48.0, y: 16.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 16.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    eng.select_lasso(pts.clone(), "replace".into(), 0.0).unwrap();
    assert!(eng.get_selection_bounds().is_some());
    eng.select_magnetic_lasso(pts, 10.0, 10.0, "replace".into(), 0.0).unwrap();
    assert!(eng.get_selection_bounds().is_some());
}

#[test]
fn test_v182_select_sky_and_focus_area() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let idx = (y * 64 + x) * 4;
            if y < 32 {
                rgba[idx] = 110; rgba[idx + 1] = 180; rgba[idx + 2] = 245; rgba[idx + 3] = 255;
            } else {
                rgba[idx] = 50; rgba[idx + 1] = 110; rgba[idx + 2] = 40; rgba[idx + 3] = 255;
            }
        }
    }
    eng.open_rgba_bytes("sky.png".into(), 64, 64, rgba).unwrap();
    eng.select_sky(50.0, 50.0, "replace".into(), true).unwrap();
    eng.select_focus_area(50.0, 0.0, "replace".into(), true).unwrap();
}

#[test]
fn test_v182_color_range_presets_and_sampled() {
    let eng = test_engine();
    let mut rgba = vec![30u8, 30, 30, 255].repeat(64 * 64);
    for y in 16..48 {
        for x in 16..48 {
            let idx = (y * 64 + x) * 4;
            rgba[idx] = 240; rgba[idx + 1] = 30; rgba[idx + 2] = 30;
        }
    }
    eng.open_rgba_bytes("cr.png".into(), 64, 64, rgba).unwrap();
    eng.select_color_range("reds".into(), "#FF0000".into(), 40.0, false, "replace".into(), true).unwrap();
    assert!(eng.get_selection_bounds().is_some());
    eng.select_color_range("sampledColors".into(), "#F01E1E".into(), 60.0, false, "replace".into(), true).unwrap();
    assert!(eng.get_selection_bounds().is_some());
}

#[test]
fn test_v201_proxy_image_resize_live() {
    let eng = test_engine();
    let rgba = vec![120u8, 140, 160, 255].repeat(120 * 80);
    eng.open_rgba_bytes("resize.png".into(), 120, 80, rgba).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_image_resize(60, 60, "lanczos".into()).unwrap();
    let guard = eng.core.lock();
    let pdoc = guard.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
    assert_eq!(pdoc.size.width, pdoc.size.height, "Square resize proxy must update aspect ratio live");
}

#[test]
fn test_v201_proxy_modify_selection_live() {
    let eng = test_engine();
    let rgba = vec![120u8, 140, 160, 255].repeat(80 * 80);
    eng.open_rgba_bytes("selmod.png".into(), 80, 80, rgba).unwrap();
    eng.select_rect(20, 20, 40, 40, false, "replace".into()).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_modify_selection("expand".into(), 8.0).unwrap();
    let guard = eng.core.lock();
    let pdoc = guard.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
    assert!(pdoc.selection.is_some(), "Proxy modify selection must preserve live selection");
}

#[test]
fn test_v230_histogram_and_auto_levels_and_color_sampler() {
    let eng = test_engine();
    // Low-contrast red-tinted gradient (R: 120..200, G: 60..110, B: 60..110)
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            let r = 120u8.saturating_add(x);
            let g = 60u8.saturating_add(y / 2);
            let b = 60u8.saturating_add(y / 2);
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    eng.open_rgba_bytes("hist.png".into(), 64, 64, rgba).unwrap();
    let hist = eng.get_active_histogram().unwrap();
    assert_eq!(hist.luma.len(), 64);
    assert!(hist.luma.iter().copied().fold(0.0f32, f32::max) > 0.99);
    assert!(hist.red.iter().copied().fold(0.0f32, f32::max) > 0.99);

    let sample = eng.sample_color_at_norm(0.5, 0.5).unwrap();
    assert_eq!(sample.hsl_band, 0, "Red-dominant pixel must map to HSL Red band (0)");
    assert!(sample.r > sample.g + 30);

    let auto_lv = eng.compute_auto_levels().unwrap();
    assert!(auto_lv.red_black >= 100.0 && auto_lv.red_white <= 210.0, "Auto levels must detect narrow red range: {:?}", auto_lv);
}

#[test]
fn test_v250_parca4_selection_refine_edge_and_transform_selection() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            if x >= 18 && x < 46 && y >= 18 && y < 46 {
                rgba.extend_from_slice(&[240, 220, 60, 255]);
            } else {
                rgba.extend_from_slice(&[20, 40, 90, 255]);
            }
        }
    }
    eng.open_rgba_bytes("p4_sel.png".into(), 64, 64, rgba).unwrap();
    let b0 = eng.select_rect(16, 16, 24, 24, false, "replace".into()).unwrap().expect("initial selection bounds");

    // Transform Selection (scale + rotate)
    let _info_ts = eng.apply_transform_selection(4.0, 2.0, 130.0, 110.0, 15.0, 0.0, 0.0, 0.0, 0.0, false, false, "center".into()).unwrap();
    let b1 = eng.get_selection_bounds().expect("transformed selection bounds");
    assert!(b1.x1 - b1.x0 > b0.x1 - b0.x0, "transformed selection must widen");

    // Refine Edge Pro
    for vm_mode in ["overlay", "transparent", "gray", "outline"] {
        eng.update_proxy_refine_edge(3.0, true, 12.0, 1.5, 10.0, 15.0, false, 50.0, "selection".into(), vm_mode.into()).unwrap();
    }
    let _info_re = eng.apply_refine_edge_pro(3.0, true, 12.0, 1.5, 10.0, 15.0, false, 50.0, "selection".into()).unwrap();
    assert!(eng.get_selection_bounds().is_some(), "refine edge must preserve selection");

    // Select All
    let _info_all = eng.select_all_canvas().unwrap();
    let ba = eng.get_selection_bounds().expect("select all bounds");
    assert_eq!(ba.x0, 0);
    assert_eq!(ba.x1, 64);
}

#[test]
fn test_v253_highres_proxy_preserves_selection_for_refine_edge() {
    let eng = test_engine();
    // 1024x1024 forces ensure_proxy_preview_sized_locked(512) to run image.imageSize!
    eng.new_document("HighResRefine".into(), 1024, 1024).unwrap();
    eng.select_rect(256, 256, 512, 512, false, "replace".into()).unwrap();

    // Overlay mode must produce a non-empty quick_mask on the 512px proxy
    eng.update_proxy_refine_edge(8.0, true, 12.0, 6.0, 10.0, 0.0, false, 50.0, "selection".into(), "overlay".into()).unwrap();
    {
        let g = eng.core.lock();
        let sel_doc = g.active_selection_document().expect("active selection doc");
        let qm = sel_doc.quick_mask.as_ref().expect("overlay mode must populate quick_mask on 512px proxy");
        assert!(qm.surface.sample_channel(256, 256, 0) > 0.5, "center of refined selection must be selected");
        assert!(qm.surface.sample_channel(10, 10, 0) < 0.1, "corner outside selection must be unselected");
    }

    // Gray matte mode must render white inside selection and black outside
    eng.update_proxy_refine_edge(8.0, true, 12.0, 6.0, 10.0, 0.0, false, 50.0, "selection".into(), "gray".into()).unwrap();
    {
        let g = eng.core.lock();
        let (gray_doc, _) = g.active_document_and_display_size().expect("gray matte doc");
        let flat = photocraft_compose::flatten(gray_doc.as_ref());
        let w = flat.rect.width() as usize;
        let center_px = flat.px[256 * w + 256];
        let corner_px = flat.px[10 * w + 10];
        assert!(center_px[0] > 0.5, "gray matte center must be white, got {}", center_px[0]);
        assert!(corner_px[0] < 0.1, "gray matte corner must be black, got {}", corner_px[0]);
    }
}

#[test]
fn test_v260_parca5_crop_angle_canvas_size_trim_rotate() {
    let eng = test_engine();
    eng.new_document("P5Canvas".into(), 120, 100).unwrap();
    let info1 = eng.canvas_size_pro(160, 140, "center".into(), "transparent".into(), "#000000".into()).unwrap();
    assert_eq!(info1.width, 160);
    assert_eq!(info1.height, 140);

    let info2 = eng.crop_canvas_with_angle(10, 10, 100, 80, 5.0).unwrap();
    assert_eq!(info2.width, 100);
    assert_eq!(info2.height, 80);

    let info3 = eng.rotate_canvas_arbitrary(15.0).unwrap();
    assert!(info3.width >= 100 && info3.height >= 80);

    let _ = eng.reveal_all_canvas().unwrap();
    let _ = eng.trim_canvas("transparent".into()).unwrap();
}

#[test]
fn test_v260_parca5_history_snapshots_and_export_pro() {
    let eng = test_engine();
    eng.new_document("P5Hist".into(), 64, 64).unwrap();
    let snap_data = eng.create_history_snapshot("Başlangıç".into()).unwrap();
    assert!(!snap_data.snapshots.is_empty(), "snapshot must be created");
    let snap_id = snap_data.snapshots[0].id;

    eng.apply_filter_pro("filter.render.clouds".into(), "{}".into()).unwrap();
    let h = eng.get_history_panel_data().unwrap();
    assert!(h.states.len() >= 2, "history must list states");
    eng.select_history_state(0).unwrap();
    eng.select_history_snapshot(snap_id).unwrap();
    let h_after_del = eng.delete_history_snapshot(snap_id).unwrap();
    assert!(h_after_del.snapshots.iter().all(|s| s.id != snap_id));

    // Export Pro quality + scale test
    eng.apply_filter_pro("filter.noise.addNoise".into(), r#"{"amount":40,"distribution":"gaussian","monochromatic":false}"#.into()).unwrap();
    let jpg_hi = eng.export_document_pro("jpg".into(), 95, 100).unwrap();
    let jpg_lo = eng.export_document_pro("jpg".into(), 25, 100).unwrap();
    let jpg_half = eng.export_document_pro("jpg".into(), 95, 50).unwrap();
    assert!(jpg_hi.len() > jpg_lo.len(), "quality 95 ({}) must exceed quality 25 ({})", jpg_hi.len(), jpg_lo.len());
    assert!(jpg_hi.len() > jpg_half.len(), "100% scale ({}) must exceed 50% scale ({})", jpg_hi.len(), jpg_half.len());
}

#[test]
fn test_v280_parca7_smart_object_copy_replace_and_smart_filters() {
    let eng = test_engine();
    eng.new_document("SmartP7".into(), 64, 64).unwrap();
    eng.apply_gradient_pro(0.0, 0.0, 64.0, 64.0, "linear".into(), vec!["#EF4444".into(), "#3B82F6".into()], false, false, 100.0).unwrap();
    eng.smart_object_action("convert".into()).unwrap();
    // Apply two filters onto the smart object -> become editable Smart Filters!
    eng.apply_filter_pro("filter.blur.boxBlur".into(), r#"{"radius":3}"#.into()).unwrap();
    eng.apply_filter_pro("filter.stylize.solarize".into(), "{}".into()).unwrap();
    let filters = eng.get_active_smart_filters().unwrap();
    assert!(filters.len() >= 2, "Smart object must record smart filters (got {})", filters.len());
    eng.set_smart_filter_visible(0, false).unwrap();
    let f_after = eng.get_active_smart_filters().unwrap();
    assert!(!f_after[0].visible, "Smart filter 0 must be hidden");
    eng.move_smart_filter(0, 1).unwrap();
    eng.delete_smart_filter(0).unwrap();
    eng.clear_smart_filters().unwrap();
    assert!(eng.get_active_smart_filters().unwrap().is_empty());

    // Copy & replace contents with a real encoded PNG
    let png_bytes = eng.export_document_pro("png".into(), 95, 100).unwrap();
    eng.new_smart_object_via_copy().unwrap();
    eng.replace_smart_object_contents_bytes(png_bytes, "png".into()).unwrap();
}

#[test]
fn test_p8_set_history_limit_retains_deep_undo_stack() {
    let eng = test_engine();
    eng.set_history_limit(150);
    eng.new_document("p8_hist".into(), 128, 128).expect("new_document");
    for i in 0..45 {
        let _ = eng.add_layer(format!("L{}", i)).expect("add_layer");
    }
    let hist = eng.get_history_panel_data().expect("history");
    assert!(hist.states.len() >= 45, "Expected >=45 history states, got {}", hist.states.len());
}

#[test]
fn test_p9_perspective_crop_pro_rectifies_quad() {
    let eng = test_engine();
    eng.new_document("p9_pcrop".into(), 200, 200).expect("new_document");
    let corners = "[[30,20],[170,35],[180,175],[20,165]]".to_string();
    let info = eng
        .apply_perspective_crop_pro(corners, Some(120), Some(100), "bicubic".into(), false)
        .expect("perspective crop");
    assert_eq!(info.width, 120);
    assert_eq!(info.height, 100);
}

#[test]
fn test_p9_vanishing_point_pro_pastes_layer_onto_3d_plane() {
    let eng = test_engine();
    eng.new_document("p9_vp".into(), 200, 200).expect("new_document");
    // Create a logo/patch layer to paste onto the 3D plane
    let layers = eng.add_layer("Logo".into()).expect("add logo");
    let logo_id = layers.iter().find(|l| l.name == "Logo").expect("logo_id").id;
    eng.select_layer(logo_id).expect("sel logo");
    let _ = eng.select_rect(20, 20, 60, 60, false, "replace".into()).expect("rect");
    let _ = eng.fill_selection_pixels("#2563EB".into()).expect("fill");
    let _ = eng.select_deselect().expect("desel");

    let vp_json = format!(
        r#"{{"planes":[{{"corners":[[30,40],[170,25],[175,165],[35,175]]}}],"paste":[{{"plane":0,"layer":{},"at":[0.2,0.2],"width":0.6}}],"newLayer":true}}"#,
        logo_id
    );
    let info = eng.apply_vanishing_point_pro(vp_json).expect("vanishing point paste");
    assert!(info.layer_count >= 3, "newLayer=true must create a new layer for VP paste");
}

#[test]
fn test_v2912_timeline_and_animated_gif_export() {
    let eng = test_engine();
    eng.new_document("anim_doc.png".into(), 64, 64).unwrap();
    let tl = eng.timeline_create_pro(3, 6.0).unwrap();
    assert!(tl.contains("timeline"));
    let _ = eng.timeline_add_frame_layer_pro(true).unwrap();
    let _ = eng.timeline_set_frame_pro(1, true).unwrap();
    let gif = eng.export_animated_gif_bytes(6.0, 64, true, true).unwrap();
    assert!(gif.len() > 800, "GIF must have non-trivial size");
    assert_eq!(&gif[0..6], b"GIF89a", "GIF header must be GIF89a");
    assert_eq!(*gif.last().unwrap(), 0x3B, "GIF must end with trailer 0x3B");
}

#[test]
fn test_v2919_place_image_into_frame_pro() {
    let eng = test_engine();
    eng.new_document("frame_test.png".into(), 200, 200).unwrap();
    let before_layers = eng.get_layers().unwrap().len();
    let mut rgba = vec![0u8; 32 * 32 * 4];
    for i in 0..(32 * 32) {
        rgba[i * 4] = 240;
        rgba[i * 4 + 1] = 120;
        rgba[i * 4 + 2] = 40;
        rgba[i * 4 + 3] = 255;
    }
    let info = eng
        .place_image_into_frame_pro(rgba, 32, 32, 30, 30, 120, 120, "ellipse".into())
        .unwrap();
    assert!(info.can_undo);
    // Single Undo step must restore the exact initial layer count with zero orphan layers
    eng.undo().unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), before_layers);
}

#[test]
fn test_v2924_parca2_swatches_doc_presets_and_pat_roundtrip() {
    let eng = test_engine();
    eng.new_document("parca2.png".into(), 128, 128).unwrap();

    let g = eng.new_swatch_group_pro("Marka2924".into()).unwrap();
    assert!(g.contains("Marka2924"));
    eng.add_swatch_pro("Altın".into(), "#F59E0B".into(), "Marka2924".into()).unwrap();
    let list_json = eng.list_swatches_json().unwrap();
    assert!(list_json.contains("Marka2924"));
    let aco_bytes = eng.export_swatches_bytes("aco".into(), "Marka2924".into()).unwrap();
    assert!(!aco_bytes.is_empty(), "exported .aco must be non-empty");
    let imp_res = eng.import_swatches_bytes(aco_bytes, "aco".into()).unwrap();
    assert!(imp_res.contains("imported") || imp_res.contains("count"));

    eng.save_document_preset_pro("Reels Özel".into(), 1080, 1920, 72.0).unwrap();
    let dp_list = eng.list_document_presets_json().unwrap();
    assert!(dp_list.contains("Reels Özel"));
    eng.delete_document_preset_pro("Reels Özel".into()).unwrap();

    let _ = eng.define_pattern_pro("TestDesen2924".into()).unwrap();
    let pat_bytes = eng.export_pattern_pat_bytes().unwrap();
    assert!(pat_bytes.len() > 16, "exported .pat must be valid");
    let pat_imp = eng.import_pattern_pat_bytes(pat_bytes).unwrap();
    assert!(pat_imp.contains("imported"));

    let grad_json = eng.list_gradient_presets_json().unwrap();
    assert!(grad_json.contains("groups"), "gradient presets json must contain groups");
}

#[test]
fn test_v2922_parca1_multi_align_group_copy_style_and_layer_export() {
    let eng = test_engine();
    eng.new_document("parca1.png".into(), 240, 240).unwrap();
    let l1_list = eng.add_layer("Kutu 1".into()).unwrap();
    let l1 = l1_list.iter().find(|l| l.name == "Kutu 1").unwrap().id;
    let _ = eng.select_rect(10, 10, 30, 30, false, "replace".into()).unwrap();
    let _ = eng.fill_selection_pixels("#FF0000".into()).unwrap();
    let _ = eng.select_deselect().unwrap();

    let l2_list = eng.add_layer("Kutu 2".into()).unwrap();
    let l2 = l2_list.iter().find(|l| l.name == "Kutu 2").unwrap().id;
    let _ = eng.select_rect(90, 80, 30, 30, false, "replace".into()).unwrap();
    let _ = eng.fill_selection_pixels("#00FF00".into()).unwrap();
    let _ = eng.select_deselect().unwrap();

    let l3_list = eng.add_layer("Kutu 3".into()).unwrap();
    let l3 = l3_list.iter().find(|l| l.name == "Kutu 3").unwrap().id;
    let _ = eng.select_rect(180, 150, 30, 30, false, "replace".into()).unwrap();
    let _ = eng.fill_selection_pixels("#0000FF".into()).unwrap();
    let _ = eng.select_deselect().unwrap();

    // 1) Multi-layer align + single Undo
    let past_before_align = {
        let guard = eng.core.lock();
        history_past_len(&guard.session)
    };
    let info = eng.align_layers_multi_pro("leftEdges".into(), vec![l1, l2]).unwrap();
    assert!(info.can_undo);
    eng.undo().unwrap();
    assert_eq!(
        { let guard = eng.core.lock(); history_past_len(&guard.session) },
        past_before_align,
        "align_layers_multi_pro must undo in a single step"
    );

    // 2) Distribute 3 layers + single Undo
    let past_before_dist = {
        let guard = eng.core.lock();
        history_past_len(&guard.session)
    };
    eng.distribute_layers_pro("horizontally".into(), vec![l1, l2, l3]).unwrap();
    eng.undo().unwrap();
    assert_eq!(
        { let guard = eng.core.lock(); history_past_len(&guard.session) },
        past_before_dist,
        "distribute_layers_pro must undo in a single step"
    );

    // 3) Copy/Paste Layer Style with upstream params schema + verify l2 received effect + locked layer refused
    eng.select_layer(l1).unwrap();
    let fx_json = json!([{
        "kind": "dropShadow",
        "params": { "opacity": 80, "angle": 120, "distance": 8, "size": 10, "color": "#000000" }
    }]).to_string();
    eng.apply_layer_style_stack(fx_json).unwrap();
    let copied = eng.get_layer_effects_json(l1).unwrap();
    assert!(copied.contains("copied"));

    eng.apply_layer_effects_json_pro(l2, copied.clone()).unwrap();
    {
        let guard = eng.core.lock();
        let doc = guard.session.active().unwrap().doc();
        let l2_ref = doc.layer(LayerId(l2)).unwrap();
        assert!(!l2_ref.effects.items.is_empty(), "l2 must receive copied dropShadow effect");
        assert!(l2_ref.effects.enabled);
    }

    // Locked layer (locks.all = true) must refuse paste
    {
        let mut guard = eng.core.lock();
        let ds = guard.session.active_mut().unwrap();
        let doc = Arc::make_mut(ds.doc_mut());
        doc.layer_mut(LayerId(l3)).unwrap().locks.all = true;
    }
    assert!(
        eng.apply_layer_effects_json_pro(l3, copied).is_err(),
        "locks.all layer must refuse apply_layer_effects_json_pro"
    );
    eng.select_layer(l3).unwrap();
    assert!(
        eng.paste_layer_style_to_active().is_err(),
        "locks.all layer must refuse paste_layer_style_to_active"
    );
    {
        let mut guard = eng.core.lock();
        let ds = guard.session.active_mut().unwrap();
        let doc = Arc::make_mut(ds.doc_mut());
        doc.layer_mut(LayerId(l3)).unwrap().locks.all = false;
    }

    // 4) Single-layer transparent PNG export + empty layer refuses cleanly
    let png_bytes = eng.export_layer_bytes(l1, "png".into()).unwrap();
    assert!(png_bytes.len() > 24 && &png_bytes[0..4] == b"\x89PNG");
    let empty_list = eng.add_layer("Bos".into()).unwrap();
    let empty_id = empty_list.iter().find(|l| l.name == "Bos").unwrap().id;
    assert!(eng.export_layer_bytes(empty_id, "png".into()).is_err(), "fully transparent layer must error");

    // 5) Multi-layer group + single Undo
    let before_count = eng.get_layers().unwrap().len();
    eng.group_layers_multi_pro(vec![l1, l2], "Test Grubu".into()).unwrap();
    eng.undo().unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), before_count);
}

#[test]
fn test_v2920_existing_frame_bounds_and_single_undo_tools() {
    let eng = test_engine();
    eng.new_document("v2920_test.png".into(), 200, 200).unwrap();

    // 1) Existing frame keeps its real bounds (20, 25, 80, 60) even if slider passes (0, 0, 150, 150)
    eng.create_frame_layer_pro(20, 25, 80, 60, "rectangle".into(), "Mevcut".into()).unwrap();
    let layers_with_empty_frame = eng.get_layers().unwrap().len();
    let mut rgba = vec![0u8; 40 * 40 * 4];
    for y in 0..40 {
        for x in 0..40 {
            let i = (y * 40 + x) * 4;
            rgba[i] = (x * 6) as u8;
            rgba[i + 1] = (y * 6) as u8;
            rgba[i + 2] = 180;
            rgba[i + 3] = 255;
        }
    }
    eng.place_image_into_frame_pro(rgba, 40, 40, 0, 0, 150, 150, "ellipse".into()).unwrap();
    eng.undo().unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), layers_with_empty_frame);

    // 2) apply_stroke_pro without selection collapses select.all + edit.stroke into 1 Undo step
    let eng2 = test_engine();
    eng2.new_document("stroke_undo.png".into(), 120, 120).unwrap();
    eng2.apply_stroke_pro(4.0, "#ff0000".into(), "inside".into(), 100.0, "normal".into()).unwrap();
    let after_undo = eng2.undo().unwrap();
    assert!(!after_undo.can_undo, "apply_stroke_pro must undo in a single step");

    // 3) remove_background_pro on locked Background collapses unlock + removeBackground into 1 Undo step
    let eng3 = test_engine();
    eng3.new_document("rmbg_undo.png".into(), 120, 120).unwrap();
    let _ = eng3.remove_background_pro(false, false);
    if eng3.get_document_info().unwrap().can_undo {
        let after_rmbg_undo = eng3.undo().unwrap();
        assert!(!after_rmbg_undo.can_undo, "remove_background_pro must undo in a single step");
    }
}

#[test]
fn test_v2934_parca6_multidoc_presets_history_jobs() {
    let eng = test_engine();
    eng.new_document("Tab1".into(), 120, 120).expect("tab1");

    // 1) Multi-document tabs: new tab -> list -> switch -> close
    let info2 = eng.new_document_tab_pro("Tab2".into(), 160, 100, "white".into()).expect("tab2");
    assert_eq!(info2.width, 160);
    let list_raw = eng.list_open_documents_json().expect("list docs");
    let list_val: serde_json::Value = serde_json::from_str(&list_raw).unwrap();
    assert_eq!(list_val["documents"].as_array().unwrap().len(), 2);
    let switched = eng.switch_document_tab_pro(0).expect("switch 0");
    assert_eq!(switched.width, 120);
    let after_close = eng.close_document_tab_pro(1).expect("close 1");
    assert_eq!(after_close.width, 120);
    assert!(eng.close_document_tab_pro(0).is_err(), "Cannot close last open document");

    // 2) Export presets: save -> list -> rename -> delete
    let _ = eng.save_export_preset_pro("Web JPEG".into(), "jpg".into(), 85, 100.0).expect("save exp");
    let ep_list = eng.list_export_presets_json().expect("list exp");
    assert!(ep_list.contains("Web JPEG"));
    let _ = eng.rename_export_preset_pro("Web JPEG".into(), "Sosyal Medya".into()).expect("rename exp");
    let ep_list2 = eng.list_export_presets_json().expect("list exp 2");
    assert!(ep_list2.contains("Sosyal Medya"));
    let _ = eng.delete_export_preset_pro("Sosyal Medya".into()).expect("del exp");

    // 3) Recent canvas sizes + Document preset rename
    let _ = eng.record_recent_canvas_size_pro(1080, 1350, 300.0, "white".into()).expect("recent add");
    let rec_raw = eng.list_recent_canvas_sizes_json().expect("recent list");
    assert!(rec_raw.contains("1080"));
    let _ = eng.save_document_preset_pro("Afis".into(), 1200, 1800, 300.0).expect("save doc preset");
    let _ = eng.rename_document_preset_pro("Afis".into(), "Poster A3".into()).expect("rename doc preset");
    let dp_list = eng.list_document_presets_json().expect("list doc preset");
    assert!(dp_list.contains("Poster A3"));
    let _ = eng.delete_document_preset_pro("Poster A3".into()).expect("del doc preset");

    // 4) Advanced History: renameSnapshot, newDocument, deleteState, clear
    let _ = eng.add_layer("Katman2".into()).expect("layer2");
    let h_snap = eng.create_history_snapshot("IlkHal".into()).expect("snap");
    let snap_id = h_snap.snapshots.last().unwrap().id;
    let h_ren = eng.rename_history_snapshot_pro(snap_id, "GuncelHal".into()).expect("rename snap");
    assert!(h_ren.snapshots.iter().any(|s| s.name == "GuncelHal"));
    let _ = eng.new_document_from_history_pro(None, "KopyaSekme".into()).expect("history new doc");
    let docs_after = eng.list_open_documents_json().expect("list docs 2");
    let docs_val2: serde_json::Value = serde_json::from_str(&docs_after).unwrap();
    assert_eq!(docs_val2["documents"].as_array().unwrap().len(), 2);
    let _ = eng.switch_document_tab_pro(0).expect("back to tab 0");
    let _ = eng.add_layer("Katman3".into()).expect("layer3");
    let _ = eng.delete_history_state_pro(None).expect("delete state");
    let _ = eng.clear_history_states_pro().expect("clear history");

    // 5) Cancellable Jobs: cancel
    let cancel_raw = eng.cancel_active_jobs_pro(None).expect("jobs cancel");
    assert!(cancel_raw.contains("cancelled"));
}

#[test]
fn test_v2935_lockfree_cancel_and_tab_snapshot_isolation() {
    let eng = test_engine();
    eng.new_document("Sekme1".into(), 120, 120).expect("tab1");
    let _ = eng.new_document_tab_pro("Sekme2".into(), 200, 140, "white".into()).expect("tab2");
    {
        let guard = eng.core.lock();
        let snap = guard.original_snapshot.as_ref().expect("snapshot on tab2");
        assert_eq!(snap.size.width, 200, "original_snapshot must match active Tab 2, not Tab 1");
        assert_eq!(snap.size.height, 140);
        // Prove cancel_active_jobs_pro is lock-free and never deadlocks while core mutex is held!
        let res = eng.cancel_active_jobs_pro(None).expect("lock-free cancel while busy");
        assert!(res.contains("\"deferred\":true"));
        assert!(eng.cancel_requested.load(std::sync::atomic::Ordering::SeqCst));
    }
    eng.cancel_requested.store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(!eng.cancel_requested.load(std::sync::atomic::Ordering::SeqCst));
    let _ = eng.switch_document_tab_pro(0).expect("switch back to tab1");
    let guard = eng.core.lock();
    let snap1 = guard.original_snapshot.as_ref().expect("snapshot on tab1");
    assert_eq!(snap1.size.width, 120, "original_snapshot must refresh to Tab 1 on switch");
}

#[test]
fn test_v2973_lossless_smart_object_transform_and_single_undo() {
    let eng = test_engine();
    eng.new_document("lossless_smart_tx".into(), 200, 200).expect("new_doc");
    eng.add_layer("Foto".into()).expect("add raster layer");
    eng.fill_selection_pixels("#FF4422".into()).expect("fill raster");

    let before_past = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let aid = ds.active_layer().expect("active layer");
        let l = ds.doc().layers.iter().find(|l| l.id == aid).expect("layer");
        assert!(matches!(l.content, LayerContent::Raster(_)), "must start as Raster");
        ds.history.past_len()
    };

    // 1. Scale down to 10% -> auto-converts to Smart Object and transforms in 1 Undo step
    eng.transform_active_layer_xy(0.0, 0.0, 10.0, 10.0, 0.0).expect("scale down 10%");
    {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let aid = ds.active_layer().expect("active layer");
        let l = ds.doc().layers.iter().find(|l| l.id == aid).expect("layer");
        assert!(matches!(l.content, LayerContent::Smart(_)), "raster must auto-convert to Smart on scale");
        assert_eq!(ds.history.past_len(), before_past + 1, "convert + transform must collapse to 1 Undo step");
    }

    // 2. Scale back up 1000% -> stays Smart Object (lossless from original source)
    eng.transform_active_layer_xy(0.0, 0.0, 1000.0, 1000.0, 0.0).expect("scale up 1000%");
    {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let aid = ds.active_layer().expect("active layer");
        let l = ds.doc().layers.iter().find(|l| l.id == aid).expect("layer");
        assert!(matches!(l.content, LayerContent::Smart(_)), "layer must remain Smart on subsequent scale");
        assert_eq!(ds.history.past_len(), before_past + 2, "second transform adds 1 Undo step");
    }

    // 3. Undo both steps -> returns to original Raster in exact 2 Undos (1 per transform)
    eng.undo().expect("undo scale up");
    eng.undo().expect("undo scale down + smart convert");
    {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let aid = ds.active_layer().expect("active layer");
        let l = ds.doc().layers.iter().find(|l| l.id == aid).expect("layer");
        assert!(matches!(l.content, LayerContent::Raster(_)), "single undo must revert auto-Smart back to Raster");
        assert_eq!(ds.history.past_len(), before_past);
    }
}

#[test]
fn test_v2999_blur_uses_tiled_upstream_and_respects_selection() {
    let eng = test_engine();
    eng.new_document("BlurSel.png".into(), 64, 64).unwrap();
    {
        let mut g = eng.core.lock();
        // High-contrast vertical stripe pattern across full canvas
        g.session
            .edit("Paint Stripes", |doc, _| {
                let Some(LayerContent::Raster(surf)) = doc.layers.last_mut().map(|l| &mut l.content) else {
                    return Ok(());
                };
                let mut buf = vec![0u8; 64 * 64 * 4];
                for y in 0..64 {
                    for x in 0..64 {
                        let v = if x % 2 == 0 { 255u8 } else { 0u8 };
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
        // Select left half [0..32, 0..64]
        g.session
            .execute("select.rect", json!({ "x": 0, "y": 0, "width": 32, "height": 64 }))
            .unwrap();
    }

    eng.apply_blur_fast(6.0).unwrap();

    let g = eng.core.lock();
    let doc = g.session.active().unwrap().doc();
    let surf = doc.layers.last().unwrap().surface().unwrap();
    // Inside selection (x=16, y=32): stripes must be blurred to ~0.5
    let inside_even = surf.sample_channel(16, 32, 0);
    let inside_odd = surf.sample_channel(17, 32, 0);
    assert!(
        (inside_even - inside_odd).abs() < 0.25,
        "inside selection must be blurred: even={inside_even}, odd={inside_odd}"
    );
    // Outside selection (x=48, y=32 and x=49, y=32): must remain untouched 1.0 and 0.0
    let outside_even = surf.sample_channel(48, 32, 0);
    let outside_odd = surf.sample_channel(49, 32, 0);
    assert!(
        (outside_even - 1.0).abs() < 0.01 && outside_odd.abs() < 0.01,
        "outside selection must stay untouched: even={outside_even}, odd={outside_odd}"
    );
}

#[test]
fn test_v2999_photo_mirror_respects_locks_and_selection() {
    let eng = test_engine();
    eng.new_document("MirrorLockSel.png".into(), 64, 64).unwrap();
    let (locked_id, unlocked_id) = {
        let mut g = eng.core.lock();
        // Helper to fill a 64x64 surface with left half = RED (255,0,0,255), right half = BLUE (0,0,255,255)
        let make_split_surface = || {
            let mut buf = vec![0u8; 64 * 64 * 4];
            for y in 0..64 {
                for x in 0..64 {
                    let i = (y * 64 + x) * 4;
                    if x < 32 {
                        buf[i] = 255;
                        buf[i + 3] = 255;
                    } else {
                        buf[i + 2] = 255;
                        buf[i + 3] = 255;
                    }
                }
            }
            Surface::from_interleaved(PixelFormat::RGBA8, Rect::new(0, 0, 64, 64), &buf)
        };

        let mut lid_locked = LayerId(0);
        let mut lid_unlocked = LayerId(0);
        g.session
            .edit("Setup Locked and Unlocked Layers", |doc, active| {
                doc.layers.clear();
                let mut l1 = Layer::new("Kilitli Katman", LayerContent::Raster(make_split_surface()));
                l1.locks.pixels = true;
                lid_locked = l1.id;
                let l2 = Layer::new("Açık Katman", LayerContent::Raster(make_split_surface()));
                lid_unlocked = l2.id;
                doc.layers.push(l1);
                doc.layers.push(l2);
                *active = Some(lid_unlocked);
                Ok(())
            })
            .unwrap();

        // Select only top half [0..64, 0..32]
        g.session
            .execute("select.rect", json!({ "x": 0, "y": 0, "width": 64, "height": 32 }))
            .unwrap();
        (lid_locked, lid_unlocked)
    };

    // enine_auto at ratio 0.5 mirrors left half (RED) onto right half
    eng.apply_photo_mirror("enine_auto".into(), 0.5).unwrap();

    let g = eng.core.lock();
    let doc = g.session.active().unwrap().doc();

    // 1. Locked layer must be 100% untouched everywhere (right half top & bottom remain BLUE)
    let locked_surf = doc.layer(locked_id).unwrap().surface().unwrap();
    assert!(
        locked_surf.sample_channel(48, 16, 0) < 0.01 && locked_surf.sample_channel(48, 16, 2) > 0.99,
        "locked layer right-top must stay BLUE"
    );
    assert!(
        locked_surf.sample_channel(48, 48, 0) < 0.01 && locked_surf.sample_channel(48, 48, 2) > 0.99,
        "locked layer right-bottom must stay BLUE"
    );

    // 2. Unlocked layer: right-top (inside selection) must now be RED; right-bottom (outside selection) must remain BLUE
    let unlocked_surf = doc.layer(unlocked_id).unwrap().surface().unwrap();
    assert!(
        unlocked_surf.sample_channel(48, 16, 0) > 0.99 && unlocked_surf.sample_channel(48, 16, 2) < 0.01,
        "unlocked layer right-top inside selection must be mirrored to RED"
    );
    assert!(
        unlocked_surf.sample_channel(48, 48, 0) < 0.01 && unlocked_surf.sample_channel(48, 48, 2) > 0.99,
        "unlocked layer right-bottom outside selection must remain BLUE"
    );
}

#[test]
fn test_v300_engine_version_matches_cargo() {
    let ver = crate::engine_version_info();
    assert!(
        ver.contains(env!("CARGO_PKG_VERSION")),
        "engine_version_info must contain CARGO_PKG_VERSION, got: {ver}"
    );
    assert!(!ver.contains("1.8.3.1"), "engine_version_info must not contain legacy 1.8.3.1, got: {ver}");
}
