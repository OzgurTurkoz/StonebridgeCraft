use std::sync::Arc;
use parking_lot::Mutex;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, Layer, LayerContent, LayerId};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::{EngineCore, KastamonuEngine};
use super::types::{CafSamplingStrokeInput, EngineError, PuppetPinPoint, StrokeSample, TextProExtras};
use super::helpers::{exact_layer_bounds_locked, flatten_to_surface, history_past_len};
use super::proxy::{ensure_proxy_preview_locked, ensure_proxy_preview_sized_locked, write_proxy_target_surface};
use super::layers::apply_cast_shadow_on_session;
use super::text_vector::build_shape_params;


fn test_engine() -> KastamonuEngine {
    KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())))
}

fn test_exec(eng: &KastamonuEngine, command_id: &str, params_json: &str) -> Result<String, EngineError> {
    let params: Value = serde_json::from_str(params_json)
        .map_err(|e| EngineError::InvalidParams { detail: e.to_string() })?;
    let mut guard = eng.core.lock();
    let val = guard
        .session
        .execute(command_id, params)
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    guard.mark_full_dirty();
    Ok(val.to_string())
}

#[test]
fn test_v08_content_aware_remove_replaces_selected_object() {
    let eng = test_engine();
    let w = 160u32;
    let h = 120u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    // Green background with a red 20x20 object in the center
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let in_blob = (70..90).contains(&x) && (50..70).contains(&y);
            rgba[i] = if in_blob { 220 } else { 40 };
            rgba[i + 1] = if in_blob { 30 } else { 180 };
            rgba[i + 2] = 40;
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("test.png".into(), w, h, rgba).expect("open_rgba_bytes");
    let sel = eng
        .select_rect(68, 48, 24, 24, false, "replace".into())
        .expect("select_rect");
    assert!(sel.is_some());
    let info = eng.content_aware_remove().expect("content_aware_remove");
    assert_eq!(info.width, w);
    assert!(eng.get_selection_bounds().is_none(), "selection cleared after remove");
}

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
fn test_v08_curves_adjustment_layer_and_thumbnail() {
    let eng = test_engine();
    eng.new_document("curves".into(), 128, 128).expect("new_document");
    let before = eng.get_layers().expect("layers").len();
    let info = eng
        .apply_adjustment_once(
            "curves".into(),
            r#"{"points":[[0,0],[64,48],[128,128],[192,210],[255,255]]}"#.into(),
        )
        .expect("curves adjustment");
    assert_eq!(info.layer_count as usize, before + 1);

    let layers = eng.get_layers().expect("layers");
    let bg = layers.iter().find(|l| l.is_background).expect("bg layer");
    let thumb = eng
        .get_layer_thumbnail(bg.id, 64)
        .expect("thumbnail")
        .expect("raster thumb");
    assert_eq!(thumb.width, 64);
    assert_eq!(thumb.rgba.len(), (thumb.width * thumb.height * 4) as usize);
}

#[test]
fn test_v07_manual_selection_paint_and_erase() {
    let eng = test_engine();
    eng.new_document("sel".into(), 128, 128).expect("new_document");
    let pts = vec![
        StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 80.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let added = eng.paint_selection_stroke(pts.clone(), 24.0, false).expect("paint add");
    assert!(added.is_some());
    let erased = eng.paint_selection_stroke(pts, 40.0, true).expect("paint erase");
    assert!(erased.is_none(), "full erase clears selection");
}

#[test]
fn test_v082_proxy_preview_exact_blur_and_hue_saturation() {
    let eng = test_engine();
    eng.new_document("proxy".into(), 640, 480).expect("new_document");
    eng.begin_proxy_preview().expect("begin_proxy_preview");
    eng.update_proxy_adjustment("hueSaturation".into(), r#"{"hue":0,"saturation":100,"lightness":0}"#.into())
        .expect("proxy hueSaturation");
    eng.update_proxy_blur(40.0).expect("proxy blur");
    eng.update_proxy_sharpen(80.0).expect("proxy sharpen");
    eng.end_proxy_preview();
    let info = eng.get_document_info().expect("doc info");
    assert_eq!((info.width, info.height), (640, 480));
}

#[test]
fn test_v082_transform_active_layer_independently() {
    let eng = test_engine();
    eng.new_document("xf".into(), 200, 200).expect("new_document");
    let _ = eng.add_layer("Layer 1".into()).expect("add layer");
    let _ = eng.select_rect(40, 40, 60, 60, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#FF0000".into()).expect("fill");
    let _ = eng.select_deselect().expect("desel");
    let bounds = eng.get_active_layer_bounds().expect("active layer bounds");
    assert!(bounds.x1 > bounds.x0);
    let _ = eng.transform_active_layer(25.0, -15.0, 75.0, 15.0).expect("transform_active_layer");
    let _ = eng.undo().expect("undo transform");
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
fn test_v090_layer_effects_before_after_and_pcraft_roundtrip() {
    let eng = test_engine();
    eng.new_document("fx".into(), 128, 128).expect("new_document");
    let _ = eng.select_rect(30, 30, 50, 50, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#FF4D4F".into()).expect("fill");
    let _ = eng.select_deselect().expect("desel");

    let _ = eng.apply_layer_effect("dropShadow".into(), "#000000".into(), 12.0, 75.0, 8.0).expect("dropShadow");
    let _ = eng.apply_layer_effect("stroke".into(), "#FFFFFF".into(), 4.0, 100.0, 0.0).expect("stroke");
    let _ = eng.apply_layer_effect("outerGlow".into(), "#4F9CFF".into(), 16.0, 80.0, 0.0).expect("outerGlow");
    let _ = eng.apply_layer_effect("colorOverlay".into(), "#52C41A".into(), 1.0, 50.0, 0.0).expect("colorOverlay");

    eng.set_compare_original(true);
    eng.set_compare_original(false);

    let pcraft_bytes = eng.export_document_bytes("pcraft".into()).expect("export pcraft");
    assert!(!pcraft_bytes.is_empty());
    let reopened = eng.open_document_bytes("saved.pcraft".into(), pcraft_bytes).expect("reopen pcraft");
    assert!(reopened.layer_count >= 1, "pcraft preserved layer and effects");

    let _ = eng.clear_layer_effects().expect("clear fx");
}

#[test]
fn test_v091_live_proxy_layer_effect_preview() {
    let eng = test_engine();
    eng.new_document("fx_proxy".into(), 320, 240).expect("new_document");
    eng.begin_layer_proxy_preview().expect("begin_layer_proxy_preview");
    eng.update_proxy_layer_effect("colorOverlay".into(), "#4F9CFF".into(), 10.0, 60.0, 0.0)
        .expect("proxy colorOverlay");
    eng.update_proxy_layer_effect("stroke".into(), "#FFFFFF".into(), 12.0, 100.0, 0.0)
        .expect("proxy stroke");
    eng.end_proxy_preview();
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
fn test_v092_proxy_preserves_alpha_and_selection_masked_blur_and_1px_brush() {
    let eng = test_engine();
    let w = 80u32;
    let h = 80u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let inside = (24..56).contains(&x) && (24..56).contains(&y);
            rgba[i] = if inside { 240 } else { 0 };
            rgba[i + 1] = 0;
            rgba[i + 2] = 0;
            rgba[i + 3] = if inside { 255 } else { 0 };
        }
    }
    eng.open_rgba_bytes("alpha_test.png".into(), w, h, rgba).expect("open");

    // Proxy preview must NOT flatten transparent background to solid white
    eng.begin_proxy_preview().expect("begin_proxy_preview");
    eng.update_proxy_sharpen(150.0).expect("proxy sharpen");
    {
        let guard = eng.core.lock();
        let (pdoc, _) = guard.active_document_and_display_size().expect("proxy doc");
        let LayerContent::Raster(surf) = &pdoc.layers[0].content else { panic!("raster") };
        let corner = surf.read_region(Rect::new(1, 1, 2, 2));
        assert!(corner[3] < 0.01, "proxy preview must keep transparent corner transparent, got alpha={}", corner[3]);
    }
    eng.end_proxy_preview();

    // Selection-masked blur must leave unselected pixels untouched
    let _ = eng.select_rect(0, 0, 20, 20, false, "replace".into()).expect("sel");
    eng.apply_blur_fast(10.0).expect("masked blur");
    let _ = eng.select_deselect().expect("desel");

    // 1px brush & 1px manual selection stroke must both succeed cleanly
    eng.set_brush(1.0, 1.0, 1.0, 1.0, "#FFFFFF".into()).expect("1px brush");
    let pts = vec![
        StrokeSample { x: 10.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 20.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let sel1px = eng.paint_selection_stroke(pts, 1.0, false).expect("1px selection stroke");
    assert!(sel1px.is_some(), "1px selection stroke should select pixels");
}

#[test]
fn test_v095_camera_light_proxy_and_apply_preserves_alpha() {
    let eng = test_engine();
    let w = 96u32;
    let h = 96u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let inside = (24..72).contains(&x) && (24..72).contains(&y);
            rgba[i] = if inside { 90 } else { 0 };
            rgba[i + 1] = if inside { 80 } else { 0 };
            rgba[i + 2] = if inside { 70 } else { 0 };
            rgba[i + 3] = if inside { 255 } else { 0 };
        }
    }
    eng.open_rgba_bytes("cam.png".into(), w, h, rgba).expect("open");
    eng.begin_proxy_preview().expect("begin proxy");
    eng.update_proxy_camera_light(1.2, 45.0, -30.0, 35.0, 20.0, 0.0, 25.0, 10.0)
        .expect("proxy camera light");
    eng.end_proxy_preview();
    let info = eng
        .apply_camera_light(1.2, 45.0, -30.0, 35.0, 20.0, 0.0, 25.0, 10.0)
        .expect("apply camera light");
    assert_eq!((info.width, info.height), (w, h));
    // Verify transparent corner stays transparent after Camera Raw develop
    let guard = eng.core.lock();
    let doc = guard.active_document().unwrap();
    let LayerContent::Raster(surf) = &doc.layers[0].content else { panic!("raster") };
    let corner = surf.read_region(Rect::new(2, 2, 3, 3));
    assert!(corner[3] < 0.01, "camera light must preserve transparency");
}

#[test]
fn test_v095_gradient_fill_proxy_and_apply_creates_layer() {
    let eng = test_engine();
    eng.new_document("grad".into(), 160, 160).expect("new_document");
    let before = eng.get_layers().expect("layers").len();
    eng.begin_proxy_preview().expect("begin proxy");
    eng.update_proxy_gradient(10.0, 10.0, 150.0, 150.0, "linear".into(), "#4F9CFF".into(), "#FF4D4F".into(), 85.0)
        .expect("proxy gradient");
    eng.end_proxy_preview();
    let info = eng
        .apply_gradient_fill(10.0, 10.0, 150.0, 150.0, "radial".into(), "#4F9CFF".into(), "#FF4D4F".into(), 85.0)
        .expect("apply gradient");
    assert_eq!(info.layer_count as usize, before + 1);
}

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
fn test_v098_liquify_forward_warp_bloat_reset_and_commit_undo() {
    let eng = test_engine();
    let w = 128u32;
    let h = 128u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let inside = (32..96).contains(&x) && (32..96).contains(&y);
            rgba[i] = if inside { 220 } else { 0 };
            rgba[i + 1] = if inside { 40 } else { 0 };
            rgba[i + 2] = if inside { 40 } else { 0 };
            rgba[i + 3] = if inside { 255 } else { 0 };
        }
    }
    eng.open_rgba_bytes("liq.png".into(), w, h, rgba).expect("open");

    eng.begin_liquify_session().expect("begin liquify");
    eng.liquify_stroke_begin("forwardWarp".into(), 60.0, 80.0, 50.0, 64.0, 64.0).expect("begin stroke");
    eng.liquify_stroke_move(88.0, 64.0).expect("move stroke");
    eng.liquify_stroke_end();

    eng.reset_liquify_session().expect("reset liquify");
    {
        let guard = eng.core.lock();
        assert!(guard.live_liquify.as_ref().unwrap().field.is_identity());
    }

    eng.liquify_stroke_begin("bloat".into(), 64.0, 85.0, 50.0, 64.0, 64.0).expect("bloat");
    eng.liquify_stroke_move(66.0, 64.0).expect("bloat move");
    eng.liquify_stroke_end();
    let info = eng.commit_liquify_session().expect("commit liquify");
    assert_eq!((info.width, info.height), (w, h));
    let _ = eng.undo().expect("undo liquify");
}

#[test]
fn test_v098_liquify_cancel_leaves_document_untouched() {
    let eng = test_engine();
    eng.new_document("liq_cancel".into(), 96, 96).expect("new_document");
    eng.begin_liquify_session().expect("begin");
    eng.liquify_stroke_begin("twirlCw".into(), 48.0, 70.0, 50.0, 48.0, 48.0).expect("twirl");
    eng.liquify_stroke_move(52.0, 52.0).expect("move");
    eng.liquify_stroke_end();
    eng.cancel_liquify_session();
    let guard = eng.core.lock();
    assert!(guard.live_liquify.is_none());
}

#[test]
fn test_v099_auto_enhance_tone_color_contrast() {
    let eng = test_engine();
    let w = 64u32;
    let h = 64u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = (60 + x * 2) as u8;
            rgba[i + 1] = (70 + y) as u8;
            rgba[i + 2] = 90;
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("auto.png".into(), w, h, rgba).expect("open");
    for mode in ["tone", "color", "contrast"] {
        let info = eng.apply_auto_enhance(mode.into()).expect("auto enhance");
        assert_eq!((info.width, info.height), (w, h));
        let _ = eng.undo().expect("undo auto");
    }
}

#[test]
fn test_v099_cinema_look_vignette_grain_proxy_and_apply() {
    let eng = test_engine();
    eng.new_document("cinema".into(), 128, 128).expect("new_document");
    eng.begin_proxy_preview().expect("begin proxy");
    eng.update_proxy_cinema_look("tealOrange".into(), 80.0, -35.0, 20.0).expect("proxy cinema");
    eng.end_proxy_preview();
    let info = eng.apply_cinema_look("golden".into(), 90.0, -30.0, 15.0).expect("apply cinema");
    assert_eq!((info.width, info.height), (128, 128));
}

#[test]
fn test_v099_motion_and_radial_blur_proxy_and_apply() {
    let eng = test_engine();
    eng.new_document("blurs".into(), 128, 128).expect("new_document");
    eng.begin_proxy_preview().expect("begin proxy");
    eng.update_proxy_motion_blur(45.0, 24.0).expect("proxy motion");
    eng.update_proxy_radial_blur(15.0, "zoom".into()).expect("proxy radial");
    eng.end_proxy_preview();
    let _ = eng.apply_motion_blur(30.0, 18.0).expect("apply motion");
    let info = eng.apply_radial_blur(12.0, "spin".into()).expect("apply radial");
    assert_eq!((info.width, info.height), (128, 128));
}

#[test]
fn test_v0995_liquify_per_stroke_undo_redo_repeatedly() {
    let eng = test_engine();
    eng.new_document("liq_ur".into(), 128, 128).expect("new_document");
    eng.begin_liquify_session().expect("begin");

    let s0 = eng.get_liquify_history_state();
    assert!(!s0.can_undo && !s0.can_redo);

    // Stroke 1
    eng.liquify_stroke_begin("forwardWarp".into(), 48.0, 80.0, 50.0, 40.0, 40.0).expect("s1");
    eng.liquify_stroke_move(70.0, 40.0).expect("s1m");
    eng.liquify_stroke_end();
    // Stroke 2
    eng.liquify_stroke_begin("bloat".into(), 48.0, 80.0, 50.0, 80.0, 80.0).expect("s2");
    eng.liquify_stroke_move(82.0, 80.0).expect("s2m");
    eng.liquify_stroke_end();

    let s1 = eng.liquify_undo().expect("undo 1");
    assert!(s1.can_undo && s1.can_redo, "after 1st undo, both undo and redo must be available");
    let s2 = eng.liquify_undo().expect("undo 2");
    assert!(!s2.can_undo && s2.can_redo, "after 2nd undo, redo must still work");
    let s3 = eng.liquify_redo().expect("redo 1");
    assert!(s3.can_undo && s3.can_redo, "after redo, undo must work again");
    eng.cancel_liquify_session();
}

#[test]
fn test_v0995_sample_loupe_patch_returns_crisp_center_pixels() {
    let eng = test_engine();
    let w = 64u32;
    let h = 64u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = 250;
            rgba[i + 1] = 20;
            rgba[i + 2] = 30;
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("loupe.png".into(), w, h, rgba).expect("open");
    let patch = eng.sample_loupe_patch(32.0, 32.0, 12.0, 48).expect("loupe patch");
    assert_eq!((patch.width, patch.height), (48, 48));
    assert_eq!(patch.rgba.len(), 48 * 48 * 4);
    let center_idx = (24 * 48 + 24) * 4;
    assert!(patch.rgba[center_idx] > 230 && patch.rgba[center_idx + 1] < 40, "center pixel must match red photo");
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
fn test_v110_smart_remove_background_and_portrait_blur() {
    let eng = test_engine();
    let w = 128u32;
    let h = 128u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let subject = (36..92).contains(&x) && (36..92).contains(&y);
            rgba[i] = if subject { 230 } else { 20 };
            rgba[i + 1] = if subject { 40 } else { 150 };
            rgba[i + 2] = if subject { 50 } else { 210 };
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("subj.png".into(), w, h, rgba).expect("open");
    let info_blur = eng.smart_portrait_blur(12.0).expect("smart portrait blur");
    assert_eq!((info_blur.width, info_blur.height), (w, h));
    let info_rm = eng.smart_remove_background().expect("smart remove bg");
    assert_eq!((info_rm.width, info_rm.height), (w, h));
}

#[test]
fn test_v110_live_cinema_look_thumbs_returns_7_previews() {
    let eng = test_engine();
    eng.new_document("thumbs".into(), 120, 90).expect("new_document");
    let thumbs = eng.render_cinema_look_thumbs(64).expect("cinema thumbs");
    assert_eq!(thumbs.len(), 7, "must return all 7 live cinema look preview thumbnails");
    assert!(thumbs[0].width <= 64 && thumbs[0].height <= 64 && !thumbs[0].rgba.is_empty());
}

#[test]
fn test_v110_8channel_hsl_mixer_proxy_and_apply() {
    let eng = test_engine();
    let w = 64u32;
    let h = 64u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for px in rgba.chunks_exact_mut(4) {
        px.copy_from_slice(&[220, 40, 40, 255]); // Vivid red
    }
    eng.open_rgba_bytes("red.png".into(), w, h, rgba).expect("open");
    let hue = vec![80.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let sat = vec![-50.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let lum = vec![0.0; 8];
    eng.begin_proxy_preview().expect("begin proxy");
    eng.update_proxy_hsl_mixer(hue.clone(), sat.clone(), lum.clone()).expect("proxy hsl");
    eng.end_proxy_preview();
    let info = eng.apply_hsl_mixer(hue, sat, lum).expect("apply hsl");
    assert_eq!((info.width, info.height), (w, h));
    let guard = eng.core.lock();
    let doc = guard.active_document().unwrap();
    let LayerContent::Raster(surf) = &doc.layers[0].content else { panic!("raster") };
    let c = surf.rgba(32, 32);
    assert!(c[1] > 0.30, "shifting red hue +80 must noticeably increase green channel, got {:?}", c);
}

#[test]
fn test_v110_paint_bucket_and_posterize_threshold() {
    let eng = test_engine();
    eng.new_document("bucket".into(), 96, 96).expect("new_document");
    let _ = eng.apply_paint_bucket(48, 48, "#4F9CFF".into(), 32, true).expect("paint bucket");
    let _ = eng.apply_adjustment_once("posterize".into(), r#"{"levels":5}"#.into()).expect("posterize");
    let info = eng.apply_adjustment_once("threshold".into(), r#"{"level":128}"#.into()).expect("threshold");
    assert!(info.layer_count >= 3);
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
fn test_v120_filter_gallery_live_thumbs_returns_10_previews() {
    let eng = test_engine();
    eng.new_document("gal_thumbs".into(), 96, 72).expect("new_document");
    let thumbs = eng.render_filter_gallery_thumbs(64).expect("gallery thumbs");
    assert_eq!(thumbs.len(), 10, "must return Orijinal + 9 live filter preview thumbnails");
    assert!(thumbs[0].width <= 64 && !thumbs[0].rgba.is_empty());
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
fn test_reset_proxy_preview_restores_original_pixels() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 64, 64).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_adjustment("posterize".into(), r#"{"levels":3}"#.into()).unwrap();
    eng.reset_proxy_preview().unwrap();
    let g = eng.core.lock();
    let proxy = g.proxy_preview.as_ref().expect("proxy must remain active after reset");
    let cur = proxy.session.active().unwrap().doc();
    assert_eq!(cur.layers.len(), proxy.base_doc.layers.len(), "reset_proxy_preview must restore exact original layer stack");
}

#[test]
fn test_hsl_mixer_leaves_near_black_neutral_untouched() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 32, 32).unwrap();
    {
        let mut g = eng.core.lock();
        let ds = g.session.active_mut().unwrap();
        let doc = Arc::make_mut(ds.doc_mut());
        let bounds = doc.bounds();
        let LayerContent::Raster(surf) = &mut doc.layers[0].content else { panic!("expected raster"); };
        let ch = surf.format().channels();
        let mut buf = vec![0.0f32; 32 * 32 * ch];
        for i in 0..(32 * 32) {
            buf[i * ch] = 0.04;
            buf[i * ch + 1] = 0.04;
            buf[i * ch + 2] = 0.06;
            if ch > 3 { buf[i * ch + 3] = 1.0; }
        }
        surf.write_region_par(bounds, &buf);
    }
    let mut blue_max = vec![0.0f32; 8];
    blue_max[4] = 100.0;
    blue_max[5] = 100.0;
    eng.apply_hsl_mixer(blue_max.clone(), blue_max.clone(), blue_max).unwrap();
    let g = eng.core.lock();
    let doc = g.session.active().unwrap().doc();
    let LayerContent::Raster(surf) = &doc.layers[0].content else { panic!("expected raster"); };
    let px = surf.read_region(doc.bounds());
    assert!((px[0] - 0.04).abs() < 0.005 && (px[1] - 0.04).abs() < 0.005 && (px[2] - 0.06).abs() < 0.005,
        "Near-black neutral pixels must stay untouched by HSL, got ({}, {}, {})", px[0], px[1], px[2]);
}

#[test]
fn test_light_distort_all_five_effects_run_cleanly() {
    let cases = [
        ("lensFlare", 60.0f32, 50.0f32, 35.0f32, 30.0f32, "moviePrime"),
        ("lensBlur", 35.0, 45.0, 50.0, 50.0, "hexagon"),
        ("wave", 40.0, 50.0, 50.0, 50.0, "sine"),
        ("spherize", 55.0, 50.0, 50.0, 50.0, "normal"),
        ("twirl", 90.0, 50.0, 50.0, 50.0, ""),
    ];
    for (kind, amt, det, px, py, var) in cases {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 64, 64).unwrap();
        let info = eng
            .apply_light_distort(kind.into(), amt, det, px, py, var.into())
            .unwrap_or_else(|e| panic!("light_distort {kind} failed: {e:?}"));
        assert!(info.can_undo, "{kind} must push an undo step");
    }
}

#[test]
fn test_render_light_distort_thumbs_returns_6_cards() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 96, 96).unwrap();
    let thumbs = eng.render_light_distort_thumbs(64).unwrap();
    assert_eq!(thumbs.len(), 6, "Expected 6 Light & Distort preview thumbnails (Orijinal + 5 effects)");
    for (i, t) in thumbs.iter().enumerate() {
        assert!(t.width > 0 && t.height > 0, "Thumb {i} has empty dimensions");
        assert_eq!(t.rgba.len(), (t.width * t.height * 4) as usize, "Thumb {i} RGBA size mismatch");
    }
}

#[test]
fn test_light_distort_proxy_and_none_reset() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 64, 64).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_light_distort("twirl".into(), 120.0, 50.0, 50.0, 50.0, "".into()).unwrap();
    eng.update_proxy_light_distort("none".into(), 0.0, 0.0, 50.0, 50.0, "".into()).unwrap();
    let g = eng.core.lock();
    assert!(g.proxy_preview.is_some());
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
fn test_puppet_warp_proxy_and_apply_succeeds() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 128, 128).unwrap();
    let pins = vec![
        PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 32.0, src_y: 32.0, dst_x: 32.0, dst_y: 32.0 },
        PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 96.0, src_y: 32.0, dst_x: 96.0, dst_y: 32.0 },
        PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 64.0, src_y: 96.0, dst_x: 78.0, dst_y: 84.0 },
    ];
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_puppet_warp(pins.clone(), "normal".into(), "normal".into(), 2.0).unwrap();
    let info = eng.apply_puppet_warp(pins, "normal".into(), "normal".into(), 2.0).unwrap();
    assert!(info.can_undo, "apply_puppet_warp must push an undo step");
}

#[test]
fn test_puppet_warp_all_modes_rigid_normal_distort() {
    for mode in ["rigid", "normal", "distort"] {
        let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
        eng.new_document("Test".into(), 96, 96).unwrap();
        let pins = vec![
            PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 24.0, src_y: 48.0, dst_x: 24.0, dst_y: 48.0 },
            PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 72.0, src_y: 48.0, dst_x: 72.0, dst_y: 62.0 },
        ];
        eng.apply_puppet_warp(pins, mode.into(), "normal".into(), 2.0)
            .unwrap_or_else(|e| panic!("puppetWarp mode {mode} failed: {e:?}"));
    }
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
fn test_v144_free_xy_transform_and_bounds_preview() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    let rgba = vec![80u8, 160, 240, 255].repeat(80 * 40);
    let _ = eng.open_rgba_bytes("wide.png".into(), 80, 40, rgba).unwrap();
    let bg = eng.get_layers().unwrap()[0].id;
    eng.set_layer_locked(bg, false).unwrap();
    let prev = eng.get_layer_bounds_preview(bg, 256).unwrap().expect("bounds preview");
    assert_eq!((prev.width, prev.height), (80, 40));

    // Stretch Y independently (100% X, 180% Y) in 1 clean Undo step
    let info = eng.transform_active_layer_xy(0.0, -5.0, 100.0, 180.0, 0.0).unwrap();
    assert!(info.can_undo);
    let undone = eng.undo().unwrap();
    assert!(!undone.can_undo, "Free XY transform must be a single clean undo step");
}

#[test]
fn test_v150_layer_mask_reveal_hide_paint_invert_toggle_and_delete() {
    let eng = test_engine();
    let rgba = vec![220u8, 60, 60, 255].repeat(48 * 48);
    eng.open_rgba_bytes("mask_test.png".into(), 48, 48, rgba).unwrap();
    let _ = eng.add_layer_mask("revealAll".into()).unwrap();
    let layers = eng.get_layers().unwrap();
    assert!(layers[0].has_mask && layers[0].mask_enabled);

    // Paint black onto mask via live stroke in mask_paint_mode
    eng.set_mask_paint_mode(true);
    eng.set_brush(16.0, 1.0, 1.0, 1.0, "#000000".into()).unwrap();
    eng.begin_live_stroke(StrokeSample { x: 24.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }, "#000000".into(), false).unwrap();
    let _ = eng.finish_live_stroke().unwrap();
    eng.set_mask_paint_mode(false);

    // Invert, disable, re-enable, then delete mask
    let _ = eng.invert_active_layer_mask().unwrap();
    let id = eng.get_layers().unwrap()[0].id;
    let _ = eng.toggle_layer_mask_enabled(id, false).unwrap();
    assert!(!eng.get_layers().unwrap()[0].mask_enabled);
    let _ = eng.toggle_layer_mask_enabled(id, true).unwrap();
    assert!(eng.get_layers().unwrap()[0].mask_enabled);
    let _ = eng.delete_active_layer_mask().unwrap();
    assert!(!eng.get_layers().unwrap()[0].has_mask);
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
fn test_v150_layer_group_and_ungroup_walk_depth() {
    let eng = test_engine();
    eng.new_document("grp".into(), 64, 64).unwrap();
    let _ = eng.add_layer("Child".into()).unwrap();
    let _ = eng.group_active_layer("Klasör 1".into()).unwrap();
    let layers = eng.get_layers().unwrap();
    assert!(layers.iter().any(|l| l.is_group && l.name == "Klasör 1"));
    assert!(layers.iter().any(|l| l.name == "Child" && l.depth >= 1));

    let _ = eng.ungroup_active_layer().unwrap();
    let after = eng.get_layers().unwrap();
    assert!(!after.iter().any(|l| l.is_group));
}

#[test]
fn test_v150_new_layer_fx_inner_shadow_inner_glow_gradient_overlay() {
    let eng = test_engine();
    eng.new_document("fx150".into(), 96, 96).unwrap();
    eng.begin_layer_proxy_preview().unwrap();
    for kind in ["innerShadow", "innerGlow", "gradientOverlay"] {
        eng.update_proxy_layer_effect(kind.into(), "#4F9CFF".into(), 12.0, 75.0, 45.0).unwrap();
        let info = eng.apply_layer_effect(kind.into(), "#4F9CFF".into(), 12.0, 75.0, 45.0).unwrap();
        assert!(info.can_undo, "{kind} must apply cleanly");
    }
}

#[test]
fn test_v150_blend_if_live_proxy_apply_and_reset() {
    let eng = test_engine();
    let rgba = vec![120u8, 180, 240, 255].repeat(48 * 48);
    eng.open_rgba_bytes("blendif.png".into(), 48, 48, rgba).unwrap();
    eng.begin_layer_proxy_preview().unwrap();
    eng.update_proxy_blend_if(40, 210, 20, 235, 25).unwrap();
    let info = eng.apply_blend_if(40, 210, 20, 235, 25).unwrap();
    assert!(info.can_undo);
    let _ = eng.reset_blend_if().unwrap();
}

#[test]
fn test_v160_hide_all_mask_invert_reveals_photo_pixels() {
    let eng = test_engine();
    let rgba = vec![240u8, 80, 40, 255].repeat(32 * 32);
    eng.open_rgba_bytes("inv_mask.png".into(), 32, 32, rgba).unwrap();
    let _ = eng.add_layer_mask("hideAll".into()).unwrap();
    // Before invert: untouched black mask hides photo (alpha == 0)
    {
        let guard = eng.core.lock();
        let flat = photocraft_compose::flatten(guard.active_document().unwrap().as_ref());
        assert!(flat.px[16 * 32 + 16][3] < 0.01, "hideAll must hide pixels");
    }
    // After invert: mask becomes white and reveals photo (alpha ~ 1.0)
    let _ = eng.invert_active_layer_mask().unwrap();
    {
        let guard = eng.core.lock();
        let flat = photocraft_compose::flatten(guard.active_document().unwrap().as_ref());
        assert!(flat.px[16 * 32 + 16][3] > 0.99, "invert on untouched hideAll must reveal pixels!");
    }
}

#[test]
fn test_v160_single_layer_clipping_mask_is_refused() {
    let eng = test_engine();
    eng.new_document("single_clip".into(), 32, 32).unwrap();
    let res = eng.toggle_clipping_mask();
    assert!(res.is_err(), "Bottom/single layer must refuse clipping mask");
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
fn test_v160_lens_correction_proxy_and_apply() {
    let eng = test_engine();
    let rgba = vec![100u8, 150, 200, 255].repeat(48 * 48);
    eng.open_rgba_bytes("lens.png".into(), 48, 48, rgba).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_lens_correction(-25.0, -15.0, 10.0, -10.0, 5.0, 0.0).unwrap();
    let info = eng.apply_lens_correction(-25.0, -15.0, 10.0, -10.0, 5.0, 0.0).unwrap();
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
fn test_v160_rgb_curves_and_three_tone_color_balance() {
    let eng = test_engine();
    let rgba = vec![120u8, 120, 120, 255].repeat(32 * 32);
    eng.open_rgba_bytes("rgb_cb.png".into(), 32, 32, rgba).unwrap();
    let c_info = eng.apply_adjustment_once(
        "curves".into(),
        r#"{"points":[[0,0],[128,128],[255,255]],"red":[[0,0],[128,160],[255,255]],"green":[[0,0],[128,128],[255,255]],"blue":[[0,0],[128,96],[255,255]]}"#.into(),
    ).unwrap();
    assert!(c_info.can_undo);
    let cb_info = eng.apply_adjustment_once(
        "colorBalance".into(),
        r#"{"shadows":[-20,0,25],"midtones":[10,-5,0],"highlights":[25,5,-20],"preserveLuminosity":true}"#.into(),
    ).unwrap();
    assert!(cb_info.can_undo);
}

#[test]
fn test_v170_brush_dynamics_and_preset_reset() {
    let eng = test_engine();
    eng.new_document("dyn.png".into(), 64, 64).unwrap();
    eng.set_brush(16.0, 0.8, 0.9, 1.0, "#FF4422".into()).unwrap();
    eng.set_brush_dynamics(0.35, 1.2, 0.5, 0.4, 0.3).unwrap();
    eng.begin_live_stroke(StrokeSample { x: 10.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }, "#FF4422".into(), false).unwrap();
    eng.push_live_stroke(vec![StrokeSample { x: 50.0, y: 50.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }]).unwrap();
    let info = eng.finish_live_stroke().unwrap();
    assert!(info.can_undo);
    eng.reset_brush_to_round().unwrap();
    let presets = eng.get_brush_presets().unwrap();
    if let Some(first) = presets.first() {
        let sel = eng.select_brush_preset(first.name.clone()).unwrap();
        assert_eq!(sel.name, first.name);
    }
}

#[test]
fn test_v170_mixer_brush_live_stroke() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let i = (y * 64 + x) * 4;
            if x < 32 { rgba[i] = 220; rgba[i+1] = 40; rgba[i+2] = 40; rgba[i+3] = 255; }
            else { rgba[i] = 40; rgba[i+1] = 80; rgba[i+2] = 220; rgba[i+3] = 255; }
        }
    }
    eng.open_rgba_bytes("mix.png".into(), 64, 64, rgba).unwrap();
    eng.begin_live_mixer(
        StrokeSample { x: 16.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        20.0, 0.5, 60.0, 50.0, 50.0, 100.0, "#22CC66".into(), false,
    ).unwrap();
    eng.push_live_mixer(vec![
        StrokeSample { x: 32.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 48.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ]).unwrap();
    let info = eng.finish_live_mixer().unwrap();
    assert!(info.can_undo);
}

#[test]
fn test_v170_color_replacement_brush_live() {
    let eng = test_engine();
    let rgba = vec![220u8, 50, 50, 255].repeat(48 * 48);
    eng.open_rgba_bytes("crepl.png".into(), 48, 48, rgba).unwrap();
    eng.begin_live_color_replacement(
        StrokeSample { x: 12.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        18.0, 0.8, "#22AA44".into(), "color".into(), 40.0,
    ).unwrap();
    eng.push_live_dab(vec![StrokeSample { x: 36.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }]).unwrap();
    let info = eng.finish_live_dab().unwrap();
    assert!(info.can_undo);
}

#[test]
fn test_v170_sponge_blur_sharpen_dabs() {
    let eng = test_engine();
    let rgba = vec![180u8, 90, 60, 255].repeat(48 * 48);
    eng.open_rgba_bytes("dabs.png".into(), 48, 48, rgba).unwrap();
    for tool in ["sponge_saturate", "sponge_desaturate", "blur_brush", "sharpen_brush"] {
        eng.begin_live_dab(
            tool.into(),
            StrokeSample { x: 16.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            16.0, 0.5, 50.0,
        ).unwrap();
        eng.push_live_dab(vec![StrokeSample { x: 32.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }]).unwrap();
        let info = eng.finish_live_dab().unwrap();
        assert!(info.can_undo, "tool {tool} should commit undoable edit");
    }
}

#[test]
fn test_v170_patch_tool_source_mode() {
    let eng = test_engine();
    let mut rgba = vec![120u8, 130, 140, 255].repeat(64 * 64);
    for y in 10..20 {
        for x in 10..20 {
            let i = (y * 64 + x) * 4;
            rgba[i] = 250; rgba[i+1] = 20; rgba[i+2] = 20;
        }
    }
    eng.open_rgba_bytes("patch.png".into(), 64, 64, rgba).unwrap();
    eng.select_rect(10, 10, 10, 10, false, "replace".into()).unwrap();
    let info = eng.apply_patch_tool(24, 24, "source".into()).unwrap();
    assert!(info.can_undo);
}

#[test]
fn test_v170_red_eye_removal_click() {
    let eng = test_engine();
    let mut rgba = vec![200u8, 170, 150, 255].repeat(64 * 64);
    for y in 26..38 {
        for x in 26..38 {
            let dx = x as i32 - 32;
            let dy = y as i32 - 32;
            if dx * dx + dy * dy <= 25 {
                let i = (y * 64 + x) * 4;
                rgba[i] = 230; rgba[i+1] = 20; rgba[i+2] = 20;
            }
        }
    }
    eng.open_rgba_bytes("redeye.png".into(), 64, 64, rgba).unwrap();
    let info = eng.apply_red_eye(32.0, 32.0, 50.0, 60.0).unwrap();
    assert!(info.can_undo);
}


#[test]
fn test_v173_multi_fx_stack_and_layer_badges() {
    let eng = test_engine();
    eng.new_document("fxstack.png".into(), 96, 96).unwrap();
    eng.add_layer("Başlık".into()).unwrap();
    let stack = serde_json::json!([
        {"kind": "stroke", "params": {"color": "#8A2BE2", "size": 6.0, "opacity": 100.0, "position": "outside", "blend": "Normal"}},
        {"kind": "outerGlow", "params": {"color": "#A855F7", "size": 10.0, "opacity": 85.0, "blend": "Screen"}},
        {"kind": "gradientOverlay", "params": {"from": "#FF2A5F", "to": "#7B2CFF", "opacity": 100.0, "angle": 90.0, "style": "linear", "blend": "Normal"}},
        {"kind": "dropShadow", "params": {"color": "#000000", "size": 8.0, "distance": 4.0, "angle": 120.0, "opacity": 80.0, "blend": "Multiply"}},
        {"kind": "bevelEmboss", "params": {"depth": 100.0, "size": 4.0, "angle": 120.0, "opacity": 75.0}}
    ]).to_string();
    let info = eng.apply_layer_style_stack(stack).unwrap();
    assert!(info.can_undo);
    let layers = eng.get_layers().unwrap();
    let active = layers.iter().find(|l| l.is_active).unwrap();
    assert!(active.fx_badges.contains(&"Kontur".to_string()));
    assert!(active.fx_badges.contains(&"Dış Işıma".to_string()));
    assert!(active.fx_badges.contains(&"Degrade".to_string()));
    assert!(active.fx_badges.contains(&"Gölge".to_string()));
    assert!(active.fx_badges.contains(&"Kabartma".to_string()));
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
fn test_v173_proxy_multi_fx_stack() {
    let eng = test_engine();
    eng.new_document("fxproxy.png".into(), 64, 64).unwrap();
    eng.begin_proxy_preview().unwrap();
    let stack = serde_json::json!([
        {"kind": "colorOverlay", "params": {"color": "#3366FF", "opacity": 80.0}},
        {"kind": "innerGlow", "params": {"color": "#FFFFFF", "size": 6.0, "opacity": 70.0, "source": "edge", "blend": "Screen"}}
    ]).to_string();
    eng.update_proxy_layer_style_stack(stack).unwrap();
    eng.end_proxy_preview();
}


#[test]
fn test_v176_puppet_warp_rotate_depth_density_expansion() {
    let eng = test_engine();
    let rgba = vec![80u8, 160, 220, 255].repeat(64 * 64);
    eng.open_rgba_bytes("puppet_pro.png".into(), 64, 64, rgba).unwrap();
    let bg_id = eng.get_layers().unwrap()[0].id;
    eng.set_layer_locked(bg_id, false).unwrap();
    let pins = vec![
        PuppetPinPoint { src_x: 16.0, src_y: 32.0, dst_x: 16.0, dst_y: 32.0, rotate_deg: Some(25.0), depth: 1 },
        PuppetPinPoint { src_x: 48.0, src_y: 32.0, dst_x: 42.0, dst_y: 26.0, rotate_deg: None, depth: -1 },
    ];
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_puppet_warp(pins.clone(), "rigid".into(), "more".into(), 4.0).unwrap();
    let info = eng.apply_puppet_warp(pins, "rigid".into(), "more".into(), 4.0).unwrap();
    assert!(info.can_undo);
}

#[test]
fn test_v176_puppet_mesh_segments_output() {
    let eng = test_engine();
    let rgba = vec![100u8, 200, 120, 255].repeat(64 * 64);
    eng.open_rgba_bytes("puppet_mesh.png".into(), 64, 64, rgba).unwrap();
    eng.begin_proxy_preview().unwrap();
    let segs = eng.get_puppet_mesh_segments(Vec::new(), "normal".into(), "normal".into(), 2.0).unwrap();
    assert!(segs.len() >= 12 && segs.len() % 4 == 0, "Expected non-empty triangle edge segments");
}


#[test]
fn test_v180_content_aware_fill_proxy_and_apply() {
    let eng = test_engine();
    let rgba = vec![90u8, 140, 200, 255].repeat(64 * 64);
    eng.open_rgba_bytes("caf.png".into(), 64, 64, rgba).unwrap();
    eng.select_rect(20, 20, 16, 16, false, "replace".into()).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_content_aware_fill(
        "auto".into(), "default".into(), "low".into(), false, false, false, "current".into()
    ).unwrap();
    let info = eng.apply_content_aware_fill(
        "auto".into(), "high".into(), "none".into(), false, false, false, "new".into()
    ).unwrap();
    assert!(info.can_undo);
    assert!(info.layer_count >= 2, "output='new' should create a new fill layer");
}

#[test]
fn test_v180_remove_tool_stroke_and_close_loops() {
    let eng = test_engine();
    let rgba = vec![120u8, 160, 110, 255].repeat(64 * 64);
    eng.open_rgba_bytes("remove.png".into(), 64, 64, rgba).unwrap();
    let pts = vec![
        StrokeSample { x: 24.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 36.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 36.0, y: 36.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 24.0, y: 36.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 24.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let info = eng.apply_remove_tool(pts, 8.0, true, false, false).unwrap();
    assert!(info.can_undo);
}

#[test]
fn test_v180_content_aware_move_and_extend() {
    let eng = test_engine();
    let rgba = vec![140u8, 110, 180, 255].repeat(64 * 64);
    eng.open_rgba_bytes("camove.png".into(), 64, 64, rgba).unwrap();
    eng.select_rect(10, 10, 16, 16, false, "replace".into()).unwrap();
    let info = eng.apply_content_aware_move(
        18.0, 12.0, "move".into(), 4, 2, 100.0, 100.0, 0.0, false
    ).unwrap();
    assert!(info.can_undo);
    let info2 = eng.apply_content_aware_move(
        -8.0, 6.0, "extend".into(), 5, 0, 110.0, 110.0, 15.0, false
    ).unwrap();
    assert!(info2.can_undo);
}

#[test]
fn test_v180_content_aware_scale_proxy_and_apply() {
    let eng = test_engine();
    let rgba = vec![180u8, 130, 100, 255].repeat(64 * 64);
    eng.open_rgba_bytes("cascale.png".into(), 64, 64, rgba).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_content_aware_scale(120.0, 100.0, 100.0, true).unwrap();
    let info = eng.apply_content_aware_scale(120.0, 100.0, 100.0, true).unwrap();
    assert!(info.can_undo);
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
fn test_v182_modify_expand_contract_border_grow_similar() {
    let eng = test_engine();
    let rgba = vec![100u8, 150, 200, 255].repeat(64 * 64);
    eng.open_rgba_bytes("modsel.png".into(), 64, 64, rgba).unwrap();
    eng.select_rect(20, 20, 20, 20, false, "replace".into()).unwrap();
    eng.modify_selection("expand".into(), 4.0).unwrap();
    eng.modify_selection("contract".into(), 2.0).unwrap();
    eng.modify_selection("border".into(), 3.0).unwrap();
    eng.modify_selection("smooth".into(), 2.0).unwrap();
    eng.grow_or_similar_selection(false, 32.0, true).unwrap();
    eng.grow_or_similar_selection(true, 32.0, true).unwrap();
    assert!(eng.get_selection_bounds().is_some());
}

#[test]
fn test_v182_quick_mask_toggle_roundtrip() {
    let eng = test_engine();
    let rgba = vec![120u8, 140, 160, 255].repeat(64 * 64);
    eng.open_rgba_bytes("qmask.png".into(), 64, 64, rgba).unwrap();
    eng.select_rect(10, 10, 24, 24, false, "replace".into()).unwrap();
    assert!(eng.toggle_quick_mask_mode(true).unwrap());
    assert!(!eng.toggle_quick_mask_mode(false).unwrap());
    assert!(eng.get_selection_bounds().is_some());
}


#[test]
fn test_v183_symmetry_modes_and_disable() {
    let eng = test_engine();
    eng.new_document("sym.png".into(), 64, 64).unwrap();
    assert_eq!(eng.set_symmetry_mode("vertical".into(), 0.0).unwrap(), "vertical");
    assert_eq!(eng.set_symmetry_mode("dual".into(), 45.0).unwrap(), "dual");
    assert_eq!(eng.set_symmetry_mode("diagonal".into(), 0.0).unwrap(), "diagonal");
    assert_eq!(eng.set_symmetry_mode("off".into(), 0.0).unwrap(), "off");
}

#[test]
fn test_v183_pencil_stroke() {
    let eng = test_engine();
    eng.new_document("pencil.png".into(), 64, 64).unwrap();
    let pts = vec![
        StrokeSample { x: 10.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 40.0, y: 30.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let info = eng.apply_pencil_stroke(pts, 4.0, 1.0, "#FF3366".into()).unwrap();
    assert!(info.can_undo);
}

#[test]
fn test_v183_magic_and_background_eraser_on_photo() {
    let eng = test_engine();
    let rgba = vec![80u8, 160, 230, 255].repeat(64 * 64);
    eng.open_rgba_bytes("erase.png".into(), 64, 64, rgba).unwrap();
    let info1 = eng.apply_magic_eraser(10.0, 10.0, 32.0, true, false, 1.0).unwrap();
    assert!(info1.can_undo);
    let pts = vec![
        StrokeSample { x: 20.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 44.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let info2 = eng.apply_background_eraser(pts, 12.0, 0.8, 50.0, "contiguous".into(), false).unwrap();
    assert!(info2.can_undo);
}

#[test]
fn test_v183_adjustment_brush_add_and_subtract() {
    let eng = test_engine();
    let rgba = vec![100u8, 120, 140, 255].repeat(64 * 64);
    eng.open_rgba_bytes("adjb.png".into(), 64, 64, rgba).unwrap();
    let pts = vec![
        StrokeSample { x: 16.0, y: 16.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let info1 = eng.apply_adjustment_brush(pts.clone(), "exposure".into(), false, 16.0, 0.5, 1.0).unwrap();
    assert!(info1.layer_count >= 2);
    let info2 = eng.apply_adjustment_brush(pts, "exposure".into(), true, 12.0, 0.5, 1.0).unwrap();
    assert!(info2.can_undo);
}

#[test]
fn test_v183_history_and_art_history_brush() {
    let eng = test_engine();
    let rgba = vec![120u8, 150, 180, 255].repeat(64 * 64);
    eng.open_rgba_bytes("hist.png".into(), 64, 64, rgba).unwrap();
    let pts = vec![
        StrokeSample { x: 12.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 50.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    eng.apply_pencil_stroke(pts.clone(), 10.0, 1.0, "#FF0000".into()).unwrap();
    let info1 = eng.apply_history_brush(pts.clone(), 12.0, 0.8, 1.0).unwrap();
    assert!(info1.can_undo);
    let info2 = eng.apply_art_history_brush(pts, 10.0, 0.8, 1.0, "tightMedium".into(), 40.0, 0.0).unwrap();
    assert!(info2.can_undo);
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
fn test_v201_proxy_content_aware_move_live_on_locked_layer() {
    let eng = test_engine();
    let rgba = vec![100u8, 120, 140, 255].repeat(80 * 80);
    eng.open_rgba_bytes("cam.png".into(), 80, 80, rgba).unwrap();
    eng.select_rect(10, 10, 24, 24, false, "replace".into()).unwrap();
    {
        let mut g = eng.core.lock();
        if let Some(ds) = g.session.active_mut() {
            if let Some(id) = ds.active_layer() {
                let doc = Arc::make_mut(ds.doc_mut());
                if let Some(l) = doc.layers.iter_mut().find(|l| l.id == id) {
                    l.locks.pixels = true;
                }
            }
        }
    }
    eng.begin_proxy_preview().unwrap();
    let res = eng.update_proxy_content_aware_move(
        24.0, 16.0, "move".into(), 4, 0, 100.0, 100.0, 0.0, false
    );
    assert!(res.is_err(), "v2.9.48: Proxy CAM move must respect user pixel lock and refuse locked non-background layer");
}

#[test]
fn test_v183_healing_brush_with_source() {
    let eng = test_engine();
    let rgba = vec![140u8, 130, 110, 255].repeat(64 * 64);
    eng.open_rgba_bytes("heal.png".into(), 64, 64, rgba).unwrap();
    let pts = vec![
        StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 46.0, y: 42.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let info = eng.apply_healing_brush(pts, 10.0, 0.7, 16.0, 16.0, false).unwrap();
    assert!(info.can_undo);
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
fn test_v230_parca2_all_adjustments_real_pixel_diff() {
    let cases: &[(&str, &str)] = &[
        ("levels", r#"{"inBlack":20,"gamma":1.2,"inWhite":220,"outBlack":15,"outWhite":240,"red":{"inBlack":10,"gamma":1.3,"inWhite":230,"outBlack":0,"outWhite":255}}"#),
        ("curves", r#"{"points":[[0,0],[40,25],[90,115],[150,180],[210,235],[255,255]],"red":[[0,0],[128,165],[255,255]],"green":[[0,0],[255,255]],"blue":[[0,0],[128,95],[255,255]]}"#),
        ("colorBalance", r#"{"shadows":[25,-15,10],"midtones":[15,5,-20],"highlights":[-10,10,20],"preserveLuminosity":false}"#),
        ("blackWhite", r##"{"reds":120,"yellows":80,"greens":20,"cyans":40,"blues":-20,"magentas":60,"tint":true,"tintColor":"#D9B88C"}"##),
        ("photoFilter", r##"{"color":"#EC8A00","density":45,"preserveLuminosity":true}"##),
        ("selectiveColor", r#"{"method":"relative","reds":[20,-10,30,5],"neutrals":[-10,5,10,0]}"#),
        ("channelMixer", r#"{"red":[110,-10,0,0],"green":[10,90,0,0],"blue":[0,15,85,0],"monochrome":false}"#),
        ("gradientMap", r##"{"stops":[[0.0,"#141B3A"],[0.5,"#B84A39"],[1.0,"#F7D488"]],"reverse":false,"dither":false}"##),
    ];

    for &(kind, json_str) in cases {
        let eng = test_engine();
        let mut rgba = Vec::with_capacity(48 * 48 * 4);
        for y in 0..48u8 {
            for x in 0..48u8 {
                rgba.extend_from_slice(&[
                    60u8.saturating_add(x * 3),
                    50u8.saturating_add(y * 3),
                    80u8.saturating_add((x + y) * 2),
                    255,
                ]);
            }
        }
        eng.open_rgba_bytes(format!("{kind}.png"), 48, 48, rgba).unwrap();
        let before = {
            let g = eng.core.lock();
            photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
        };
        let info = eng.apply_adjustment_once(kind.into(), json_str.into()).unwrap();
        assert!(info.can_undo, "{kind} must be undoable");
        let after = {
            let g = eng.core.lock();
            photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
        };
        let diff_px = before.iter().zip(after.iter()).filter(|(a, b)| {
            (a[0] - b[0]).abs() > 0.01 || (a[1] - b[1]).abs() > 0.01 || (a[2] - b[2]).abs() > 0.01
        }).count();
        assert!(diff_px > 100, "{kind} must visibly mutate pixels (got diff_px={diff_px})");
    }
}


#[test]
fn test_v240_liquify_freeze_pin_reconstruct_lasso() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(96 * 96 * 4);
    for y in 0..96u8 {
        for x in 0..96u8 {
            rgba.extend_from_slice(&[x * 2, y * 2, 120, 255]);
        }
    }
    eng.open_rgba_bytes("liq_pro.png".into(), 96, 96, rgba).unwrap();
    eng.begin_liquify_session().unwrap();
    eng.set_liquify_pin_edges(true);

    eng.liquify_mask_action("freezeAll".into()).unwrap();
    eng.liquify_stroke_begin_pro("forwardWarp".into(), 40.0, 90.0, 70.0, 80.0, 48.0, 48.0).unwrap();
    eng.liquify_stroke_move(64.0, 48.0).unwrap();
    eng.liquify_stroke_end();
    {
        let g = eng.core.lock();
        let liq = g.live_liquify.as_ref().unwrap();
        assert!(liq.field.max_displacement() < 0.05, "FreezeAll must block warp displacement");
    }

    eng.liquify_mask_action("thawAll".into()).unwrap();
    eng.liquify_stroke_begin_pro("pushLeft".into(), 40.0, 90.0, 70.0, 80.0, 48.0, 48.0).unwrap();
    eng.liquify_stroke_move(48.0, 72.0).unwrap();
    eng.liquify_stroke_end();
    {
        let g = eng.core.lock();
        let liq = g.live_liquify.as_ref().unwrap();
        assert!(liq.field.max_displacement() > 0.5, "PushLeft after ThawAll must displace field");
        assert_eq!(liq.field.d[0], [0.0, 0.0], "PinEdges must lock border");
    }
    eng.liquify_reconstruct_all(100.0).unwrap();
    {
        let g = eng.core.lock();
        let liq = g.live_liquify.as_ref().unwrap();
        assert!(liq.field.max_displacement() < 0.05, "ReconstructAll(100) must restore field");
    }

    let poly = vec![
        StrokeSample { x: 20.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 70.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 70.0, y: 70.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 20.0, y: 70.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    eng.liquify_lasso_mask(poly, true).unwrap();
    {
        let g = eng.core.lock();
        let liq = g.live_liquify.as_ref().unwrap();
        assert!(liq.field.freeze_at(45.0, 45.0) > 0.9, "LassoMask must freeze interior");
    }
    eng.cancel_liquify_session();
}

#[test]
fn test_v240_clone_source_and_retouch_pro_real_pixel_diff() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            let r = if x < 32 { 220 } else { 40 };
            let g = if y < 32 { 60 } else { 200 };
            rgba.extend_from_slice(&[r, g, 110, 255]);
        }
    }
    eng.open_rgba_bytes("retouch_pro.png".into(), 64, 64, rgba).unwrap();

    eng.configure_clone_source(1, 100.0, 100.0, 15.0, true, false, true, 50.0).unwrap();
    let pts = vec![
        StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 52.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let before_clone = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    eng.begin_live_clone(pts[0].clone(), 16.0, 16.0, 18.0, 0.8, 1.0).unwrap();
    eng.push_live_clone(vec![pts[1].clone()]).unwrap();
    let info_clone = eng.finish_live_clone().unwrap();
    assert!(info_clone.can_undo);
    let after_clone = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    let clone_diff = before_clone
        .iter()
        .zip(after_clone.iter())
        .filter(|(a, b)| (a[0] - b[0]).abs() > 0.05 || (a[1] - b[1]).abs() > 0.05)
        .count();
    assert!(clone_diff > 10, "live clone stamp must copy source pixels to target ROI (diff={clone_diff})");
    eng.reset_clone_source_transform(1).unwrap();

    let info2 = eng.apply_healing_brush_pro(pts.clone(), 14.0, 0.7, 16.0, 16.0, false, "all".into(), "normal".into()).unwrap();
    assert!(info2.can_undo);
    let info3 = eng.apply_spot_healing_pro(pts.clone(), 14.0, 0.8, "proximityMatch".into(), false).unwrap();
    assert!(info3.can_undo);
    let info4 = eng.apply_retouch_pro("dodge".into(), pts.clone(), 16.0, 0.5, 65.0, "shadows".into(), true, false, false, false).unwrap();
    assert!(info4.can_undo);
    let info5 = eng.apply_retouch_pro("smudge".into(), pts.clone(), 16.0, 0.5, 60.0, "midtones".into(), true, true, false, false).unwrap();
    assert!(info5.can_undo);
    let info6 = eng.apply_retouch_pro("sharpen_brush".into(), pts, 16.0, 0.5, 60.0, "midtones".into(), true, false, true, false).unwrap();
    assert!(info6.can_undo);
}

#[test]
fn test_v240_caf_sampling_strokes_and_cas_protect_mask() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            rgba.extend_from_slice(&[80u8.saturating_add(x * 2), 110u8.saturating_add(y), 140, 255]);
        }
    }
    eng.open_rgba_bytes("caf_cas.png".into(), 64, 64, rgba).unwrap();
    eng.select_rect(24, 24, 16, 16, false, "replace".into()).unwrap();
    let strokes = vec![CafSamplingStrokeInput {
        add: true,
        size: 16.0,
        points: vec![
            StrokeSample { x: 8.0, y: 8.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 20.0, y: 8.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ],
    }];
    let info_caf = eng.apply_content_aware_fill_pro("custom".into(), "default".into(), "none".into(), false, false, false, "current".into(), strokes.clone()).unwrap();
    assert!(info_caf.can_undo);
    test_exec(&eng, "select.deselect", "{}").unwrap();
    let info_cas = eng.apply_content_aware_scale_pro(85.0, 100.0, 100.0, true, strokes).unwrap();
    assert!(info_cas.can_undo);
}

#[test]
fn test_v250_parca4_layers_locks_fill_label_align_smart_matting() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            let inside = x >= 16 && x < 48 && y >= 16 && y < 48;
            if inside {
                rgba.extend_from_slice(&[220, 60, 40, 255]);
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    eng.open_rgba_bytes("p4_layers.png".into(), 64, 64, rgba).unwrap();
    let layers0 = eng.get_layers().unwrap();
    let lid = layers0[0].id;

    // Fill opacity + real pixel diff
    let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    eng.set_layer_fill_opacity(lid, 0.35).unwrap();
    let l1 = eng.get_layers().unwrap();
    assert!((l1[0].fill_opacity - 0.35).abs() < 0.02, "fill_opacity must update");
    let after_fill = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let diff_fill = before.iter().zip(after_fill.iter()).filter(|(a, b)| (a[3] - b[3]).abs() > 0.2).count();
    assert!(diff_fill > 100, "fill_opacity must change rendered alpha (diff={diff_fill})");

    // Alpha lock + label color
    eng.set_layer_lock(lid, "transparency".into(), true).unwrap();
    eng.set_layer_label_color(lid, "red".into()).unwrap();
    let l2 = eng.get_layers().unwrap();
    assert!(l2[0].lock_transparency, "transparency lock must be true");
    assert_eq!(l2[0].label_color, "red", "label_color must be red");
    eng.set_layer_lock(lid, "transparency".into(), false).unwrap();

    // Unlock position before aligning Background to canvas
    eng.set_layer_locked(lid, false).unwrap();
    // Align left edges to canvas
    eng.align_active_layer("leftEdges".into(), "canvas".into()).unwrap();

    // Matting defringe & removeBlackMatte
    eng.layer_matting_action("defringe".into(), 100.0, 2.0).unwrap();
    eng.layer_matting_action("removeBlackMatte".into(), 100.0, 1.0).unwrap();

    // Smart Object convert -> resetTransform -> rasterize
    eng.smart_object_action("convert".into()).unwrap();
    let l_sm = eng.get_layers().unwrap();
    assert!(l_sm[0].is_smart_object, "must convert to smart object");
    eng.smart_object_action("resetTransform".into()).unwrap();
    eng.smart_object_action("rasterize".into()).unwrap();
    let l_rast = eng.get_layers().unwrap();
    assert!(!l_rast[0].is_smart_object, "must rasterize back");

    // Solid color fill layer + isolate toggle
    let count_before = eng.get_layers().unwrap().len();
    eng.add_solid_color_layer("#33AAFF".into()).unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), count_before + 1);
    let iso = eng.toggle_isolate_active_layer().unwrap();
    assert!(iso);
    let iso_off = eng.toggle_isolate_active_layer().unwrap();
    assert!(!iso_off);
}

#[test]
fn test_v250_parca4_mask_props_and_view_modes() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for _ in 0..(64 * 64) {
        rgba.extend_from_slice(&[200, 100, 50, 255]);
    }
    eng.open_rgba_bytes("p4_mask.png".into(), 64, 64, rgba).unwrap();
    eng.select_rect(16, 16, 32, 32, false, "replace".into()).unwrap();
    test_exec(&eng, "layer.layerMask.revealSelection", "{}").unwrap();

    let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    eng.apply_layer_mask_props(45.0, 6.0).unwrap();
    let layers = eng.get_layers().unwrap();
    assert!(layers[0].has_mask);
    assert!((layers[0].mask_density - 45.0).abs() < 1.0, "mask_density must be ~45");
    assert!((layers[0].mask_feather - 6.0).abs() < 0.5, "mask_feather must be ~6");
    let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[3] - b[3]).abs() > 0.1).count();
    assert!(diff > 100, "mask density+feather must change pixels (diff={diff})");

    assert_eq!(eng.set_mask_view_mode("overlay".into()).unwrap(), "overlay");
    assert_eq!(eng.set_mask_view_mode("gray".into()).unwrap(), "gray");
    assert_eq!(eng.set_mask_view_mode("off".into()).unwrap(), "off");
}

#[test]
fn test_v250_parca4_transform_pro_and_warp_pro() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            if x >= 16 && x < 48 && y >= 16 && y < 48 {
                rgba.extend_from_slice(&[40, 210, 90, 255]);
            } else {
                rgba.extend_from_slice(&[10, 10, 20, 255]);
            }
        }
    }
    eng.open_rgba_bytes("p4_tx.png".into(), 64, 64, rgba).unwrap();
    let bg_id = eng.get_layers().unwrap()[0].id;
    eng.set_layer_locked(bg_id, false).unwrap();
    let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };

    // Transform Pro with skew + perspective + rotation + pivot
    eng.apply_transform_pro(4.0, -3.0, 90.0, 90.0, 14.0, 12.0, -6.0, 15.0, 0.0, false, false, "topLeft".into(), "bicubic".into()).unwrap();
    let after_tx = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let diff_tx = before.iter().zip(after_tx.iter()).filter(|(a, b)| (a[1] - b[1]).abs() > 0.2).count();
    assert!(diff_tx > 80, "transform_pro must mutate pixels (diff={diff_tx})");

    // Warp Pro (arc bend)
    eng.apply_warp_pro("arc".into(), 45.0, 10.0, 0.0, false, "bicubic".into()).unwrap();
    let after_warp = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let diff_warp = after_tx.iter().zip(after_warp.iter()).filter(|(a, b)| (a[1] - b[1]).abs() > 0.2).count();
    assert!(diff_warp > 80, "warp_pro must mutate pixels (diff={diff_warp})");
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
fn test_v260_parca5_multistop_gradient_stroke_fade() {
    let eng = test_engine();
    eng.new_document("P5Grad".into(), 64, 64).unwrap();
    let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };

    eng.apply_gradient_pro(
        0.0, 0.0, 64.0, 64.0, "linear".into(),
        vec!["#FF3B30".into(), "#FFCC00".into(), "#007AFF".into()],
        false, true, 1.0,
    ).unwrap();
    let after_grad = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let diff_grad = before.iter().zip(after_grad.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.1).count();
    assert!(diff_grad > 500, "multi-stop gradient must paint pixels (diff={diff_grad})");

    // Stroke on a raster layer with selection + Fade
    eng.add_layer("StrokeTarget".into()).unwrap();
    eng.select_rect(12, 12, 40, 40, false, "replace".into()).unwrap();
    eng.apply_stroke_pro(4.0, "#00FF88".into(), "center".into(), 100.0, "normal".into()).unwrap();
    let after_stroke = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let diff_stroke = after_grad.iter().zip(after_stroke.iter()).filter(|(a, b)| (a[1] - b[1]).abs() > 0.1).count();
    assert!(diff_stroke > 50, "edit.stroke must paint border pixels (diff={diff_stroke})");

    eng.apply_fade_last_edit(40.0, "normal".into()).unwrap();
}

#[test]
fn test_v260_parca5_filter_studio_pro_real_pixels() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            let base = if (x / 8 + y / 8) % 2 == 0 { 190u8 } else { 55u8 };
            let jitter = ((x.wrapping_mul(13) ^ y.wrapping_mul(7)) % 24) as u8;
            let c = base.saturating_add(jitter);
            rgba.extend_from_slice(&[c, c.saturating_sub(20), 255u8.saturating_sub(c), 255]);
        }
    }
    eng.open_rgba_bytes("p5_filters.png".into(), 64, 64, rgba).unwrap();

    for (cmd, params) in [
        ("filter.blur.surfaceBlur", r#"{"radius":4,"threshold":40}"#),
        ("filter.sharpen.unsharpMask", r#"{"amount":120,"radius":2,"threshold":0}"#),
        ("filter.sharpen.smartSharpen", r#"{"amount":120,"radius":2,"reduceNoise":15}"#),
        ("filter.other.highPass", r#"{"radius":4}"#),
        ("filter.noise.addNoise", r#"{"amount":25,"distribution":"gaussian","monochromatic":true}"#),
        ("filter.noise.median", r#"{"radius":2}"#),
        ("filter.stylize.findEdges", r#"{}"#),
        ("filter.stylize.solarize", r#"{}"#),
        ("filter.render.clouds", r#"{}"#),
        ("filter.other.offset", r#"{"horizontal":12,"vertical":8,"undefinedAreas":"wrap"}"#),
        ("filter.stylize.wind", r#"{"method":"wind","direction":"fromRight"}"#),
        ("image.adjustments.hdrToning", r#"{"strength":1.5,"detail":40,"saturation":20}"#),
    ] {
        eng.update_proxy_filter_pro(cmd.into(), params.into()).unwrap();
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        eng.apply_filter_pro(cmd.into(), params.into()).unwrap();
        let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[1] - b[1]).abs() > 0.02).count();
        assert!(diff > 20, "Filter {cmd} must mutate pixels (diff={diff})");
        eng.undo().unwrap();
    }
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
fn test_v261_liquify_preserves_other_layers_in_preview() {
    let eng = test_engine();
    eng.new_document("LiqMulti".into(), 64, 64).unwrap();
    // Fill background layer with solid red, then add a transparent upper layer with a small blue square
    eng.apply_gradient_pro(0.0, 0.0, 64.0, 64.0, "linear".into(), vec!["#FF0000".into(), "#FF0000".into()], false, false, 100.0).unwrap();
    eng.add_layer("Top".into()).unwrap();
    eng.begin_liquify_session().unwrap();
    let layer_count = {
        let g = eng.core.lock();
        g.live_liquify.as_ref().map(|l| l.preview_doc.layers.len()).unwrap_or(0)
    };
    assert!(layer_count >= 2, "Liquify preview_doc must preserve all document layers (got {layer_count})");
    eng.cancel_liquify_session();
}

#[test]
fn test_v261_merge_down_preserves_layer_fx_pixels() {
    let eng = test_engine();
    eng.new_document("MergeFx".into(), 64, 64).unwrap();
    eng.add_layer("Styled".into()).unwrap();
    // Paint a small white dot in center and apply a bright red outer stroke / drop shadow fx
    eng.select_rect(22, 22, 20, 20, false, "replace".into()).unwrap();
    eng.apply_stroke_pro(4.0, "#FFFFFF".into(), "inside".into(), 100.0, "normal".into()).unwrap();
    eng.select_deselect().unwrap();
    eng.apply_layer_style_stack(r##"[{"kind":"stroke","params":{"color":"#FF0000","size":4.0,"opacity":100.0,"position":"outside","blend":"Normal"}}]"##.into()).unwrap();
    let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    eng.merge_layer_down().unwrap();
    let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let red_before = before.iter().filter(|p| p[0] > 0.7 && p[1] < 0.2).count();
    let red_after = after.iter().filter(|p| p[0] > 0.7 && p[1] < 0.2).count();
    assert!(red_before > 10, "Pre-merge fx must have red stroke pixels ({red_before})");
    assert!(red_after >= red_before / 2, "Post-merge must preserve fx red stroke pixels (before={red_before}, after={red_after})");
}

#[test]
fn test_v261_gradient_opacity_and_parca5_live_proxies() {
    let eng = test_engine();
    eng.new_document("P5Proxy".into(), 64, 64).unwrap();
    eng.apply_gradient_pro(0.0, 0.0, 64.0, 0.0, "linear".into(), vec!["#FF0000".into(), "#0000FF".into()], false, false, 30.0).unwrap();
    let px30 = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    eng.undo().unwrap();
    eng.apply_gradient_pro(0.0, 0.0, 64.0, 0.0, "linear".into(), vec!["#FF0000".into(), "#0000FF".into()], false, false, 100.0).unwrap();
    let px100 = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let diff = px30.iter().zip(px100.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.1).count();
    assert!(diff > 100, "Gradient opacity 30% vs 100% must produce distinct pixels (diff={diff})");

    // Verify all new v2.6.1 live proxies run cleanly
    eng.update_proxy_stroke_pro(8.0, "#00FF00".into(), "inside".into(), 100.0, "normal".into()).unwrap();
    eng.update_proxy_rotate_arbitrary(15.0).unwrap();
    eng.update_proxy_canvas_size(80, 80, "center".into(), "white".into(), "#FFFFFF".into()).unwrap();
    eng.update_proxy_fade_last_edit(50.0, "normal".into()).unwrap();
    eng.update_proxy_filter_pro("filter.noise.median".into(), r#"{"radius":2}"#.into()).unwrap();
    eng.end_proxy_preview();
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
fn test_v270_parca6_bevel_emboss_satin_pattern_overlay_pixels() {
    let eng = test_engine();
    eng.new_document("Fx3Test".into(), 96, 96).unwrap();
    eng.create_shape_layer("rect".into(), 20.0, 20.0, 76.0, 76.0, "#3B82F6".into(), "#000000".into(), 0.0, 8.0, 4, 0.0).unwrap();
    let base_px = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let stack = serde_json::json!([
        {"kind": "bevelEmboss", "params": {"style": "inner", "technique": "smooth", "depth": 180, "direction": "up", "size": 8, "soften": 0, "angle": 120, "useGlobalLight": true, "altitude": 30, "highlightBlend": "Screen", "highlightColor": "#FFFFFF", "highlightOpacity": 85, "shadowBlend": "Multiply", "shadowColor": "#000000", "shadowOpacity": 80}},
        {"kind": "satin", "params": {"blend": "Multiply", "color": "#1E1B4B", "opacity": 55, "angle": 45, "distance": 12, "size": 18, "contour": "Linear", "antiAlias": true, "invert": true}},
        {"kind": "patternOverlay", "params": {"blend": "Normal", "opacity": 40, "pattern": "", "angle": 0, "scale": 100, "link": true}}
    ]).to_string();
    eng.update_proxy_layer_style_stack(stack.clone()).unwrap();
    eng.apply_layer_style_stack(stack).unwrap();
    let fx_px = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
    let diff = base_px.iter().zip(fx_px.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.03 || (a[2] - b[2]).abs() > 0.03).count();
    assert!(diff > 50, "Bevel/Satin/Pattern must mutate pixels (diff={diff})");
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
fn test_v270_parca6_frame_and_distribute_layers() {
    let eng = test_engine();
    eng.new_document("FrmDist".into(), 120, 120).unwrap();
    eng.update_proxy_frame_layer_pro(10, 10, 60, 60, "ellipse".into()).unwrap();
    eng.create_frame_layer_pro(10, 10, 60, 60, "ellipse".into(), "Avatar Çerçeve".into()).unwrap();
    // Also test converting a shape layer to a Frame
    eng.create_shape_layer("rect".into(), 10.0, 10.0, 50.0, 50.0, "#F59E0B".into(), "#000000".into(), 0.0, 0.0, 4, 0.0).unwrap();
    eng.convert_active_layer_to_frame("Dönüşen Çerçeve".into()).unwrap();
    // Fit on an empty frame cleanly returns a descriptive error (never panics)
    assert!(eng.fit_active_frame_content("contentToFrame".into()).is_err());

    // Create 3 shape layers at uneven positions and distribute horizontally
    eng.create_shape_layer("rect".into(), 4.0, 20.0, 24.0, 40.0, "#FF0000".into(), "#000000".into(), 0.0, 0.0, 4, 0.0).unwrap();
    eng.create_shape_layer("rect".into(), 12.0, 20.0, 32.0, 40.0, "#00FF00".into(), "#000000".into(), 0.0, 0.0, 4, 0.0).unwrap();
    eng.create_shape_layer("rect".into(), 90.0, 20.0, 110.0, 40.0, "#0000FF".into(), "#000000".into(), 0.0, 0.0, 4, 0.0).unwrap();
    eng.distribute_layers_pro("horizontalCenters".into(), vec![]).unwrap();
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
fn test_v280_parca7_gallery_artistic_filters_real_pixels() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            let r = (x.wrapping_mul(4)).saturating_add((y / 4) * 3);
            let g = (y.wrapping_mul(4)).saturating_add(((x ^ y) % 32));
            let b = 255u8.saturating_sub(r / 2);
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    eng.open_rgba_bytes("p7_gal.png".into(), 64, 64, rgba).unwrap();

    for cmd in [
        "filter.gallery.dryBrush",
        "filter.gallery.filmGrain",
        "filter.gallery.neonGlow",
        "filter.gallery.posterEdges",
        "filter.gallery.crosshatch",
        "filter.gallery.charcoal",
        "filter.gallery.stainedGlass",
        "filter.gallery.mosaicTiles",
    ] {
        eng.update_proxy_filter_pro(cmd.into(), "{}".into()).unwrap();
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        eng.apply_filter_pro(cmd.into(), "{}".into()).unwrap();
        let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[1] - b[1]).abs() > 0.02).count();
        assert!(diff > 20, "Gallery filter {cmd} must mutate pixels (diff={diff})");
        eng.undo().unwrap();
    }
}

#[test]
fn test_v280_parca7_render_lighting_relight_tree_frame_fibers() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            rgba.extend_from_slice(&[60u8.saturating_add(x * 2), 90u8.saturating_add(y * 2), 140, 255]);
        }
    }
    eng.open_rgba_bytes("p7_ren.png".into(), 64, 64, rgba).unwrap();

    for (cmd, params) in [
        ("filter.render.lightingEffects", "{}"),
        ("filter.render.relight", "{}"),
        ("filter.render.fibers", "{}"),
        ("filter.render.differenceClouds", "{}"),
        ("filter.render.tree", "{}"),
        ("filter.render.pictureFrame", "{}"),
    ] {
        eng.update_proxy_filter_pro(cmd.into(), params.into()).unwrap();
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        eng.apply_filter_pro(cmd.into(), params.into()).unwrap();
        let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[1] - b[1]).abs() > 0.02).count();
        assert!(diff > 15, "Render filter {cmd} must mutate pixels (diff={diff})");
        eng.undo().unwrap();
    }
}

#[test]
fn test_v280_parca7_blur_gallery_and_distort_stylize_real_pixels() {
    let eng = test_engine();
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u8 {
        for x in 0..64u8 {
            let c = if (x / 8 + y / 8) % 2 == 0 { 220u8 } else { 40u8 };
            rgba.extend_from_slice(&[c, 255u8.saturating_sub(c), (x.wrapping_mul(3)), 255]);
        }
    }
    eng.open_rgba_bytes("p7_dist.png".into(), 64, 64, rgba).unwrap();

    for (cmd, params) in [
        ("filter.blurGallery.fieldBlur", "{}"),
        ("filter.blurGallery.spinBlur", "{}"),
        ("filter.blurGallery.pathBlur", "{}"),
        ("filter.blur.shapeBlur", "{}"),
        ("filter.distort.pinch", r#"{"amount":65}"#),
        ("filter.distort.ripple", r#"{"amount":180,"size":"medium"}"#),
        ("filter.distort.polarCoordinates", r#"{"mode":"rectangularToPolar"}"#),
        ("filter.distort.zigZag", "{}"),
        ("filter.stylize.tiles", "{}"),
        ("filter.stylize.diffuse", "{}"),
    ] {
        eng.update_proxy_filter_pro(cmd.into(), params.into()).unwrap();
        let before = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        eng.apply_filter_pro(cmd.into(), params.into()).unwrap();
        let after = { let g = eng.core.lock(); photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone() };
        let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.02 || (a[1] - b[1]).abs() > 0.02).count();
        assert!(diff > 15, "Blur/Distort/Stylize filter {cmd} must mutate pixels (diff={diff})");
        eng.undo().unwrap();
    }
}

#[test]
fn test_a1_hit_test_layer_at_picks_topmost_opaque_layer() {
    let eng = test_engine();
    eng.new_document("a1_hit".into(), 256, 256).expect("new_document");
    // Hide opaque white background so empty corners return None
    let init_layers = eng.get_layers().expect("layers");
    if let Some(bg) = init_layers.first() {
        eng.set_layer_visibility(bg.id, false).expect("hide bg");
    }

    // Create bottom red box layer at (20..100, 20..100)
    let l1 = eng.add_layer("Alt Kutu".into()).expect("add l1");
    let l1_id = l1.iter().find(|l| l.name == "Alt Kutu").expect("l1 id").id;
    eng.select_layer(l1_id).expect("select l1");
    eng.select_rect(20, 20, 80, 80, false, "replace".into()).expect("rect1");
    eng.fill_selection_pixels("#FF0000".into()).expect("fill1");
    eng.select_deselect().expect("none1");

    // Create top blue box layer at (60..140, 60..140) overlapping (60..100)
    let l2 = eng.add_layer("Ust Kutu".into()).expect("add l2");
    let l2_id = l2.iter().find(|l| l.name == "Ust Kutu").expect("l2 id").id;
    eng.select_layer(l2_id).expect("select l2");
    eng.select_rect(60, 60, 80, 80, false, "replace".into()).expect("rect2");
    eng.fill_selection_pixels("#0000FF".into()).expect("fill2");
    eng.select_deselect().expect("none2");

    // Overlap region (80, 80) must hit top layer l2
    assert_eq!(eng.hit_test_layer_at(80.0, 80.0), Some(l2_id));
    // Non-overlap region of l1 (35, 35) must skip transparent l2 and hit l1
    assert_eq!(eng.hit_test_layer_at(35.0, 35.0), Some(l1_id));
    // Empty transparent corner (230, 230) must return None
    assert_eq!(eng.hit_test_layer_at(230.0, 230.0), None);
}

#[test]
fn test_a1_get_all_layer_bounds_and_direct_translate() {
    let eng = test_engine();
    eng.new_document("a1_bounds".into(), 256, 256).expect("new_document");
    let layers = eng.add_layer("Kutu".into()).expect("add layer");
    let lid = layers.iter().find(|l| l.name == "Kutu").expect("lid").id;
    eng.select_layer(lid).expect("select");
    eng.select_rect(40, 50, 60, 40, false, "replace".into()).expect("rect");
    eng.fill_selection_pixels("#00FF00".into()).expect("fill");
    eng.select_deselect().expect("none");

    let bounds_before = eng.get_all_layer_bounds();
    let entry_before = bounds_before.iter().find(|b| b.layer_id == lid).expect("entry before");
    assert!(entry_before.x0 >= 38 && entry_before.x0 <= 42);
    assert!(entry_before.y0 >= 48 && entry_before.y0 <= 52);

    eng.transform_active_layer(30.0, 20.0, 100.0, 0.0).expect("translate");
    let bounds_after = eng.get_all_layer_bounds();
    let entry_after = bounds_after.iter().find(|b| b.layer_id == lid).expect("entry after");
    assert!(entry_after.x0 >= 68 && entry_after.x0 <= 72, "x0 shifted by +30: {}", entry_after.x0);
    assert!(entry_after.y0 >= 68 && entry_after.y0 <= 72, "y0 shifted by +20: {}", entry_after.y0);
}

#[test]
fn test_a2_proxy_quality_tier_scales_preview_resolution() {
    let eng = test_engine();
    eng.new_document("a2_quality".into(), 1600, 1200).expect("new_document");

    // Potato tier: 320px
    eng.set_proxy_quality(320);
    {
        let mut guard = eng.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512).expect("potato proxy");
        let p = guard.proxy_preview.as_ref().expect("proxy exists");
        assert_eq!(p.base_doc.size.width, 320);
        assert_eq!(p.base_doc.size.height, 240);
    }

    // High tier: 1280px — must invalidate 320px proxy and rebuild at 1280x960
    eng.set_proxy_quality(1280);
    {
        let mut guard = eng.core.lock();
        ensure_proxy_preview_sized_locked(&mut guard, 512).expect("high proxy");
        let p = guard.proxy_preview.as_ref().expect("proxy exists");
        assert_eq!(p.base_doc.size.width, 1280);
        assert_eq!(p.base_doc.size.height, 960);
    }
}

#[test]
fn test_a3_render_filter_pro_thumbnail_produces_valid_88px_preview() {
    let eng = test_engine();
    eng.new_document("a3_thumb".into(), 320, 240).expect("new_document");
    let t = eng
        .render_filter_pro_thumbnail("filter.gallery.dryBrush".into(), "{}".into(), 88)
        .expect("render_filter_pro_thumbnail");
    assert_eq!(t.width, 88);
    assert_eq!(t.height, 66);
    assert_eq!(t.rgba.len(), (88 * 66 * 4) as usize);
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
fn test_p8_extract_dominant_palette_returns_valid_hex_colors() {
    let eng = test_engine();
    eng.new_document("p8_pal".into(), 128, 128).expect("new_document");
    let _ = eng.select_rect(0, 0, 64, 128, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#FF2200".into()).expect("fill");
    let _ = eng.select_deselect().expect("desel");
    let pal = eng.extract_dominant_palette(5).expect("palette");
    assert!(!pal.is_empty());
    assert!(pal.iter().all(|h| h.starts_with('#') && h.len() == 7));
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
fn test_p9_remove_background_pro_creates_non_destructive_mask() {
    let eng = test_engine();
    eng.new_document("p9_rembg".into(), 160, 160).expect("new_document");
    // Draw a distinct centered dark-red subject on white background
    let _ = eng.select_rect(45, 45, 70, 70, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#B91C1C".into()).expect("fill");
    let _ = eng.select_deselect().expect("desel");
    let info = eng.remove_background_pro(true, false).expect("remove_background_pro");
    assert_eq!(info.width, 160);
    let layers = eng.get_layers().expect("layers");
    assert!(layers.iter().any(|l| l.has_mask), "Remove Background must create a non-destructive layer mask");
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
fn test_v2910_mesh_warp_and_free_distort_pro() {
    let eng = test_engine();
    eng.new_document("warp_distort.png".into(), 120, 120).unwrap();
    let layers = eng.add_layer("Box".into()).unwrap();
    let lid = layers.iter().find(|l| l.name == "Box").unwrap().id;
    eng.select_layer(lid).unwrap();
    let _ = eng.select_rect(20, 20, 80, 80, false, "replace".into()).unwrap();
    let _ = eng.fill_selection_pixels("#2563EB".into()).unwrap();
    let _ = eng.select_deselect().unwrap();

    let quad_json = json!({
        "rect": [20.0, 20.0, 100.0, 100.0],
        "quad": [[25.0, 18.0], [98.0, 26.0], [104.0, 96.0], [16.0, 102.0]],
        "interpolation": "bicubic"
    }).to_string();
    eng.update_proxy_free_distort_pro(quad_json.clone()).unwrap();
    let info = eng.apply_free_distort_pro(quad_json).unwrap();
    assert!(info.can_undo);

    let mut pts = Vec::new();
    for r in 0..4 {
        for c in 0..4 {
            let x = 20.0 + (c as f64) * 80.0 / 3.0;
            let y = 20.0 + (r as f64) * 80.0 / 3.0 + if r == 1 && c == 1 { 8.0 } else { 0.0 };
            pts.push(json!([x, y]));
        }
    }
    let warp_json = json!({
        "style": "custom",
        "rect": [20.0, 20.0, 100.0, 100.0],
        "mesh": { "us": [0.0, 1.0], "vs": [0.0, 1.0], "points": pts },
        "interpolation": "bicubic"
    }).to_string();
    eng.update_proxy_mesh_warp_pro(warp_json.clone()).unwrap();
    let info2 = eng.apply_mesh_warp_pro(warp_json).unwrap();
    assert!(info2.can_undo);
}

#[test]
fn test_v2910_color_to_alpha_cast_shadow_light_wrap_and_tilt_iris() {
    let eng = test_engine();
    eng.new_document("manip.png".into(), 96, 96).unwrap();
    let layers = eng.add_layer("Subject".into()).unwrap();
    let lid = layers.iter().find(|l| l.name == "Subject").unwrap().id;
    eng.select_layer(lid).unwrap();
    let _ = eng.select_rect(24, 24, 48, 48, false, "replace".into()).unwrap();
    let _ = eng.fill_selection_pixels("#E11D48".into()).unwrap();
    let _ = eng.select_deselect().unwrap();

    eng.update_proxy_color_to_alpha_pro("#FFFFFF".into(), 0.0, 1.0).unwrap();
    let i1 = eng.apply_color_to_alpha_pro("#FFFFFF".into(), 0.0, 1.0).unwrap();
    assert!(i1.can_undo);

    eng.update_proxy_cast_shadow_pro(25.0, 55.0, 8.0, 0.55, 0.0).unwrap();
    let i2 = eng.apply_cast_shadow_pro(25.0, 55.0, 8.0, 0.55, 0.0).unwrap();
    assert!(i2.layer_count >= 3 && i2.can_undo);

    eng.update_proxy_light_wrap_pro(10.0, 0.45).unwrap();
    let i3 = eng.apply_light_wrap_pro(10.0, 0.45).unwrap();
    assert!(i3.can_undo);

    eng.update_proxy_tilt_iris_pro("tiltShift".into(), 48.0, 48.0, 24.0, 24.0, 0.0, 12.0, 0.4).unwrap();
    let i4 = eng.apply_tilt_iris_pro("irisBlur".into(), 48.0, 48.0, 24.0, 24.0, 0.0, 12.0, 0.4).unwrap();
    assert!(i4.can_undo);
}

#[test]
fn test_v298_symmetry_pro_radial_mandala_and_off() {
    let eng = test_engine();
    eng.new_document("sym_pro.png".into(), 128, 128).unwrap();
    assert_eq!(eng.set_symmetry_pro("vertical".into(), 64.0, 64.0, 15.0, 6).unwrap(), "vertical");
    assert_eq!(eng.set_symmetry_pro("radial".into(), 64.0, 64.0, 0.0, 6).unwrap(), "radial");
    eng.begin_live_stroke(
        StrokeSample { x: 84.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        "#FF0000".into(), false,
    ).unwrap();
    eng.push_live_stroke(vec![StrokeSample { x: 94.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }]).unwrap();
    eng.finish_live_stroke().unwrap();

    assert_eq!(eng.set_symmetry_pro("mandala".into(), 64.0, 64.0, 30.0, 4).unwrap(), "mandala");
    eng.begin_live_stroke(
        StrokeSample { x: 80.0, y: 50.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        "#00FF00".into(), false,
    ).unwrap();
    eng.finish_live_stroke().unwrap();

    assert_eq!(eng.set_symmetry_pro("off".into(), 64.0, 64.0, 0.0, 6).unwrap(), "off");
}

#[test]
fn test_v298_photomerge_and_hdr_pro() {
    let eng = test_engine();
    let dir = std::env::temp_dir().join("sb_parca10_test");
    let _ = std::fs::create_dir_all(&dir);
    let p1 = dir.join("img1.png");
    let p2 = dir.join("img2.png");

    eng.new_document("src1.png".into(), 180, 180).unwrap();
    // Create rich high-contrast corner features for Photomerge keypoint registration
    let colors = ["#E11D48", "#2563EB", "#16A34A", "#F59E0B", "#7C3AED", "#0EA5E9"];
    for gy in 0..5 {
        for gx in 0..5 {
            let x = 10 + gx * 32 + ((gy * 7) % 9);
            let y = 10 + gy * 32 + ((gx * 5) % 9);
            let c = colors[(gx + gy * 3) % colors.len()];
            let _ = eng.select_rect(x as i32, y as i32, 18, 18, false, "replace".into()).unwrap();
            let _ = eng.fill_selection_pixels(c.into()).unwrap();
        }
    }
    let _ = eng.select_deselect().unwrap();
    let b1 = eng.export_document_bytes("png".into()).unwrap();
    std::fs::write(&p1, &b1).unwrap();
    std::fs::write(&p2, &b1).unwrap();

    let hdr_json = json!({
        "paths": [p1.to_string_lossy(), p2.to_string_lossy()],
        "align": false,
        "mode": "8",
        "method": "localAdaptation",
        "radius": 7.0,
        "strength": 0.52,
        "detail": 25.0
    }).to_string();
    let hdr_info = eng.merge_to_hdr_pro(hdr_json).unwrap();
    assert!(hdr_info.width >= 64 && hdr_info.height >= 64);
    assert!(hdr_info.can_undo, "HDR Pro must preserve Undo history!");

    let pano_json = json!({
        "paths": [p1.to_string_lossy(), p2.to_string_lossy()],
        "layout": "reposition",
        "blend": true
    }).to_string();
    let pano_info = eng.photomerge_pro(pano_json).unwrap();
    assert!(pano_info.width >= 64 && pano_info.height >= 64);
    assert!(pano_info.can_undo, "Photomerge must preserve Undo history!");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_v295_proxy_vanishing_point_live_preview_modifies_proxy_pixels() {
    let eng = test_engine();
    eng.new_document("vp_proxy".into(), 200, 200).expect("new_document");
    let layers = eng.add_layer("Logo".into()).expect("add logo");
    let logo_id = layers.iter().find(|l| l.name == "Logo").expect("logo_id").id;
    eng.select_layer(logo_id).expect("sel logo");
    let _ = eng.select_rect(10, 10, 80, 80, false, "replace".into()).expect("rect");
    let _ = eng.fill_selection_pixels("#E11D48".into()).expect("fill");
    let _ = eng.select_deselect().expect("desel");

    let vp_json = format!(
        r#"{{"planes":[{{"corners":[[30,40],[170,25],[175,165],[35,175]]}}],"paste":[{{"plane":0,"layer":{},"at":[0.2,0.2],"width":0.6}}],"newLayer":true}}"#,
        logo_id
    );
    eng.update_proxy_vanishing_point(vp_json).expect("proxy vp");
    let guard = eng.core.lock();
    let proxy = guard.proxy_preview.as_ref().expect("proxy active");
    let pdoc = proxy.session.active().expect("proxy doc").doc();
    assert!(pdoc.layers.len() >= 3, "proxy VP with newLayer=true must show live pasted layer");
}

#[test]
fn test_v2911_mesh_warp_and_free_distort_auto_unlock_background() {
    let eng = test_engine();
    eng.new_document("bg_test.png".into(), 128, 128).unwrap();
    let _ = test_exec(&eng, "layer.new.backgroundFromLayer", "{}");

    let mut pts = Vec::new();
    for r in 0..4 {
        for c in 0..4 {
            let x = 10.0 + (c as f64) * 108.0 / 3.0;
            let y = 10.0 + (r as f64) * 108.0 / 3.0 + if r == 1 && c == 1 { 6.0 } else { 0.0 };
            pts.push(json!([x, y]));
        }
    }
    let warp_params = json!({
        "style": "custom",
        "rect": [10.0, 10.0, 118.0, 118.0],
        "mesh": { "us": [0.0, 1.0], "vs": [0.0, 1.0], "points": pts },
        "interpolation": "bicubic"
    }).to_string();
    eng.update_proxy_mesh_warp_pro(warp_params.clone()).expect("proxy mesh warp on bg");
    let info = eng.apply_mesh_warp_pro(warp_params).expect("apply mesh warp on bg");
    assert!(info.can_undo);

    let _ = test_exec(&eng, "layer.new.backgroundFromLayer", "{}");
    let fd_params = json!({
        "rect": [10.0, 10.0, 118.0, 118.0],
        "quad": [[12.0, 14.0], [116.0, 10.0], [114.0, 118.0], [10.0, 114.0]],
        "interpolation": "bicubic"
    }).to_string();
    eng.update_proxy_free_distort_pro(fd_params.clone()).expect("proxy free distort on bg");
    let info2 = eng.apply_free_distort_pro(fd_params).expect("apply free distort on bg");
    assert!(info2.can_undo);
}

#[test]
fn test_v2911_active_layer_has_transparency() {
    let eng = test_engine();
    eng.new_document("opaque_doc.png".into(), 64, 64).unwrap();
    assert!(!eng.active_layer_has_transparency(), "solid opaque layer must return false");

    let layers = eng.add_layer("Trans".into()).unwrap();
    let lid = layers.iter().find(|l| l.name == "Trans").unwrap().id;
    eng.select_layer(lid).unwrap();
    assert!(eng.active_layer_has_transparency(), "transparent layer must return true");
}

#[test]
fn test_v2912_local_light_mask_nondestructive_stack() {
    let eng = test_engine();
    eng.new_document("local_light.png".into(), 96, 96).unwrap();
    let before_layers = eng.get_layers().unwrap().len();

    eng.update_proxy_local_light_mask_pro(
        "linear".into(), 0.2, 0.2, 0.8, 0.8, 0.4, false, 0.8, 0.2, 0.3, 0.1, 0.2,
    ).unwrap();
    let info1 = eng.apply_local_light_mask_pro(
        "linear".into(), 0.2, 0.2, 0.8, 0.8, 0.4, false, 0.8, 0.2, 0.3, 0.1, 0.2,
    ).unwrap();
    assert!(info1.can_undo);
    assert_eq!(eng.get_layers().unwrap().len(), before_layers + 1);

    // Stack a second radial local light mask on top
    let info2 = eng.apply_local_light_mask_pro(
        "radial".into(), 0.5, 0.5, 0.85, 0.5, 0.5, true, -0.6, 0.15, -0.2, 0.0, 0.0,
    ).unwrap();
    assert!(info2.can_undo);
    assert_eq!(eng.get_layers().unwrap().len(), before_layers + 2);
}

#[test]
fn test_v2912_frequency_separation_two_layers() {
    let eng = test_engine();
    eng.new_document("freq_sep.png".into(), 96, 96).unwrap();
    let before = eng.get_layers().unwrap().len();
    eng.update_proxy_frequency_separation_pro(4.0, "high".into()).unwrap();
    let info = eng.apply_frequency_separation_pro(4.0).unwrap();
    assert!(info.can_undo);
    let layers = eng.get_layers().unwrap();
    assert_eq!(layers.len(), before + 2);
    assert!(layers.iter().any(|l| l.name.contains("Düşük Frekans")));
    assert!(layers.iter().any(|l| l.name.contains("Yüksek Frekans")));
}

#[test]
fn test_v2912_pattern_define_list_and_fill() {
    let eng = test_engine();
    eng.new_document("pat_doc.png".into(), 64, 64).unwrap();
    let defined = eng.define_pattern_pro("TestDesen".into()).unwrap();
    assert!(defined.contains("TestDesen") || !defined.is_empty());
    let list_json = eng.list_patterns_json().unwrap();
    assert!(list_json.contains("Checkerboard"));
    eng.update_proxy_pattern_fill_pro("Checkerboard".into(), 120.0, 15.0, 0.0, 0.0, 0.8).unwrap();
    let before_layers = eng.get_layers().unwrap().len();
    let info = eng.apply_pattern_fill_pro("Checkerboard".into(), 120.0, 15.0, 0.0, 0.0, 0.8).unwrap();
    assert!(info.can_undo);
    assert_eq!(eng.get_layers().unwrap().len(), before_layers + 1);
    // Single undo must remove the pattern fill layer completely (no double undo!)
    eng.undo().unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), before_layers, "apply_pattern_fill_pro must be a single undo step");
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
fn test_v2914_fast_cached_tilt_iris_and_bilinear_warp_proxy() {
    let eng = test_engine();
    eng.new_document("perf_test.png".into(), 160, 160).unwrap();
    // First call builds blur cache; second call with moved focus center reuses cached blur
    eng.update_proxy_tilt_iris_pro("tiltShift".into(), 80.0, 80.0, 40.0, 30.0, 0.0, 24.0, 0.5).unwrap();
    eng.update_proxy_tilt_iris_pro("tiltShift".into(), 80.0, 95.0, 40.0, 30.0, 15.0, 24.0, 0.6).unwrap();
    eng.update_proxy_tilt_iris_pro("irisBlur".into(), 70.0, 75.0, 35.0, 35.0, 0.0, 32.0, 0.4).unwrap();
    eng.end_proxy_preview();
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
fn test_v2916_radial_array_proxy_and_apply() {
    let eng = test_engine();
    eng.new_document("rad_doc.png".into(), 128, 128).unwrap();
    let layers = eng.add_layer("Petal".into()).unwrap();
    let lid = layers.iter().find(|l| l.name == "Petal").unwrap().id;
    eng.select_layer(lid).unwrap();
    let _ = eng.select_rect(54, 20, 20, 30, false, "replace".into()).unwrap();
    let _ = eng.fill_selection_pixels("#F59E0B".into()).unwrap();
    let _ = eng.select_deselect().unwrap();
    eng.update_proxy_radial_array_pro(8, 30.0, 0.0, true).unwrap();
    let info = eng.apply_radial_array_pro(8, 30.0, 0.0, true).unwrap();
    assert!(info.can_undo);
    assert!(eng.get_layers().unwrap().iter().any(|l| l.name.contains("Dairesel")));
}


#[test]
fn test_v2918_cached_local_light_and_fs_proxy_and_quality_cap() {
    let eng = test_engine();
    eng.new_document("perf_v2918.png".into(), 600, 600).unwrap();
    // Potato quality cap (256px) must cap 384px proxy to 256px
    eng.set_proxy_quality(256);
    eng.update_proxy_local_light_mask_pro(
        "radial".into(), 0.5, 0.5, 0.8, 0.5, 0.4, false, 0.5, 0.2, 0.1, 0.1, 0.5
    ).unwrap();
    // Second call moves handle and reuses clarity_blur_cache without re-flattening
    eng.update_proxy_local_light_mask_pro(
        "radial".into(), 0.4, 0.4, 0.7, 0.4, 0.4, false, 0.5, 0.2, 0.1, 0.1, 0.5
    ).unwrap();
    // Frequency separation preview reuses base_rgba & fs_blur_cache across mode switches
    eng.update_proxy_frequency_separation_pro(6.0, "low".into()).unwrap();
    eng.update_proxy_frequency_separation_pro(6.0, "high".into()).unwrap();
    eng.update_proxy_frequency_separation_pro(6.0, "combined".into()).unwrap();
    eng.end_proxy_preview();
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
fn test_v2928_parca4_brush_pattern_stamp_dual_color_fill_stamp_bw_lut_last_filter() {
    let eng = test_engine();
    eng.new_document("parca4.png".into(), 160, 160).unwrap();

    // 1) Dual colors: set -> swap -> default
    let set_c = eng.set_dual_colors_pro("#FF2200".into(), "#0044FF".into()).unwrap();
    assert!(set_c.contains("#FF2200") && set_c.contains("#0044FF"));
    let swapped = eng.swap_dual_colors_pro().unwrap();
    let sw_v: serde_json::Value = serde_json::from_str(&swapped).unwrap();
    assert_eq!(sw_v["foreground"].as_str(), Some("#0044FF"));
    assert_eq!(sw_v["background"].as_str(), Some("#FF2200"));
    let def_c = eng.default_dual_colors_pro().unwrap();
    assert!(def_c.contains("#000000") && def_c.contains("#FFFFFF"));

    // 2) Quick Fill (fg + fg_preserve) & Stamp Visible
    eng.add_layer("Boya".into()).unwrap();
    let _ = eng.set_dual_colors_pro("#11AA55".into(), "#EEEEEE".into()).unwrap();
    let _ = eng.quick_fill_pro("fg".into()).unwrap();
    let _ = eng.set_dual_colors_pro("#CC3344".into(), "#EEEEEE".into()).unwrap();
    let _ = eng.quick_fill_pro("fg_preserve".into()).unwrap();
    let layers_before_stamp = eng.get_layers().unwrap().len();
    let _ = eng.stamp_visible_pro().unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), layers_before_stamp + 1, "stamp_visible must create stamped layer");

    // 3) Brush tip rotate + brush texture pattern + Pattern Stamp stroke
    let _ = eng.rotate_brush_tip_pro(30.0).unwrap();
    let _ = eng.define_pattern_pro("P4Desen".into()).unwrap();
    let _ = eng.set_brush_texture_pattern_pro("P4Desen".into(), 120.0, true).unwrap();
    let stroke_pts = vec![
        StrokeSample { x: 20.0, y: 20.0, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 80.0, y: 80.0, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let _ = eng.apply_pattern_stamp_stroke(
        stroke_pts,
        "P4Desen".into(),
        100.0,
        0.0,
        true,
        false,
        24.0,
        0.65,
        0.9,
        "normal".into(),
    ).unwrap();
    let bp_json = eng.list_brush_presets_json().unwrap();
    assert!(bp_json.contains("presets"), "brush presets list must return presets");
    let bp_val: serde_json::Value = serde_json::from_str(&bp_json).unwrap();
    if let Some(first_bp) = bp_val["presets"].as_array().and_then(|a| a.first()).and_then(|v| v["name"].as_str()) {
        let _ = eng.select_brush_preset_pro(first_bp.to_string()).unwrap();
    }

    // 4) B&W Auto + Built-in Color Lookups list & apply (single Undo)
    let bw_auto = eng.black_white_auto_json().unwrap();
    assert!(bw_auto.contains("reds") && bw_auto.contains("blues"));
    let looks_raw = eng.list_builtin_color_lookups_json().unwrap();
    let looks_arr: serde_json::Value = serde_json::from_str(&looks_raw).unwrap();
    let first_id = looks_arr.as_array().unwrap()[0]["id"].as_str().unwrap().to_string();
    let layers_before_lut = eng.get_layers().unwrap().len();
    let _ = eng.apply_builtin_color_lookup_pro(first_id, 0.8).unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), layers_before_lut + 1);
    eng.undo().unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), layers_before_lut, "builtin LUT must undo in 1 step");

    // 5) Last Filter repeat (after applying a filter on raster layer)
    let _ = eng.apply_radial_blur(5.0, "spin".into()).unwrap();
    let _ = eng.repeat_last_filter_pro().unwrap();
}

#[test]
fn test_v2926_parca3_actions_atn_faces_and_color_samplers() {
    let eng = test_engine();
    eng.new_document("parca3.png".into(), 200, 200).unwrap();

    // 1) Actions record -> execute command -> stop -> get -> toggle -> play -> export .atn -> import .atn
    let _ = eng.actions_new_set("OzelSet".into()).unwrap();
    let rec = eng.actions_record_start("HizliEfekt".into(), "OzelSet".into(), false).unwrap();
    assert!(rec.contains("HizliEfekt"));
    eng.add_layer("MakroKatman".into()).unwrap();
    let stopped = eng.actions_record_stop().unwrap();
    assert!(stopped.contains("HizliEfekt"));

    let list_a = eng.actions_list_json().unwrap();
    assert!(list_a.contains("HizliEfekt"));
    let get_a = eng.actions_get_json("HizliEfekt".into()).unwrap();
    assert!(get_a.contains("steps"));

    let atn_bytes = eng.actions_export_atn_bytes("OzelSet".into()).unwrap();
    assert!(atn_bytes.len() > 8, "exported .atn must be non-empty");
    let imp_a = eng.actions_import_atn_bytes(atn_bytes, "IthalSet".into(), false).unwrap();
    assert!(imp_a.contains("actions") || imp_a.contains("sets"));

    let played = eng.actions_play("HizliEfekt".into(), 0, true).unwrap();
    assert!(played.contains("HizliEfekt"));
    let dup = eng.actions_duplicate("HizliEfekt".into()).unwrap();
    assert!(dup.contains("action"));
    let _ = eng.actions_rename("HizliEfekt".into(), "HizliEfekt2".into()).unwrap();
    let _ = eng.actions_delete("HizliEfekt2".into(), -1).unwrap();

    // 2) Offline AI Face Detection (returns valid JSON on plain canvas) + Portrait Retouch single-step Undo
    let faces_json = eng.detect_faces_json(0.5, true).unwrap();
    assert!(faces_json.contains("faces"));
    let layers_before = eng.get_layers().unwrap().len();
    let _ = eng.apply_face_portrait_pro(
        vec![40.0, 40.0, 100.0, 120.0],
        vec![70.0, 82.0, 110.0, 82.0, 90.0, 105.0, 74.0, 132.0, 106.0, 132.0],
        60.0,
        40.0,
        35.0,
        25.0,
    ).unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), layers_before + 1);
    eng.undo().unwrap();
    assert_eq!(eng.get_layers().unwrap().len(), layers_before, "portrait retouch must undo in 1 step");

    // 3) Persistent Color Samplers (add, move, list with sample size, real RGB array check, delete, clear)
    let _ = eng.select_rect(10, 10, 60, 60, false, "replace".into()).unwrap();
    let _ = eng.fill_selection_pixels("#FF0000".into()).unwrap();
    let _ = eng.select_deselect().unwrap();
    let s1 = eng.color_samplers_add_json(25.0, 35.0, 5).unwrap();
    assert!(s1.contains("rgb") && s1.contains("cmyk"));
    let s2 = eng.color_samplers_add_json(80.0, 90.0, 11).unwrap();
    assert!(s2.contains("number"));
    let moved = eng.color_samplers_move_json(0, 40.0, 40.0, 3).unwrap();
    assert!(moved.contains("40"));
    let listed = eng.color_samplers_list_json(5).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&listed).unwrap();
    let rgb_arr = parsed["samplers"][0]["rgb"].as_array().expect("rgb must be a JSON array [r,g,b]");
    assert_eq!(rgb_arr.len(), 3);
    assert!(rgb_arr[0].as_i64().unwrap_or(0) >= 250, "red channel must reflect painted #FF0000: {:?}", rgb_arr);
    assert!(rgb_arr[1].as_i64().unwrap_or(255) <= 5, "green channel must reflect painted #FF0000: {:?}", rgb_arr);
    assert!(rgb_arr[2].as_i64().unwrap_or(255) <= 5, "blue channel must reflect painted #FF0000: {:?}", rgb_arr);
    let _ = eng.color_samplers_delete_json(1).unwrap();
    let cleared = eng.color_samplers_clear_json().unwrap();
    assert!(cleared.contains("remaining"));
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
fn test_v2933_locked_layer_refuses_background_removal() {
    let eng = test_engine();
    eng.new_document("v2933_lock_test".into(), 160, 160).expect("new_document");
    let layers = eng.add_layer("KilitliFoto".into()).expect("add_layer");
    let top_id = layers.iter().find(|l| l.name == "KilitliFoto").expect("top").id;
    let _ = eng.select_rect(40, 40, 80, 80, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#DC2626".into()).expect("fill");
    let _ = eng.select_deselect().expect("desel");
    let _ = eng.set_layer_locked(top_id, true).expect("lock");
    let err1 = eng.remove_background_pro(true, false);
    assert!(err1.is_err(), "Locked non-background layer must refuse remove_background_pro");
    let err2 = eng.smart_remove_background();
    assert!(err2.is_err(), "Locked non-background layer must refuse smart_remove_background");
    let after = eng.get_layers().expect("layers");
    assert!(after.iter().find(|l| l.id == top_id).expect("top").locked, "Layer lock must never be stripped");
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
fn test_v2936_parca7_fonts_float_clone_tool_presets() {
    let eng = test_engine();
    eng.new_document("parca7".into(), 160, 160).expect("new_doc");

    // 1) Font Favorites & Library
    let fav1 = eng.toggle_favorite_font_pro("Montserrat".into()).expect("fav toggle on");
    assert!(fav1.contains("Montserrat"));
    let lib = eng.list_favorite_fonts_json().expect("font library");
    assert!(lib.contains("Montserrat"));
    let _ = eng.toggle_favorite_font_pro("Montserrat".into()).expect("fav toggle off");

    // 2) Float Selection & Drop
    let _ = eng.add_layer("Boyama".into()).expect("layer");
    let _ = eng.select_rect(20, 20, 50, 50, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#2563EB".into()).expect("fill");
    let _ = eng.float_selection_pro(true, 10, 10).expect("float copy");
    let _ = eng.drop_floating_selection_pro().expect("drop float");

    // 3) 5-Slot Clone Source list
    let _ = eng.configure_clone_source(2, 120.0, 120.0, 15.0, true, false, true, 60.0).expect("clone cfg");
    let cs_list = eng.list_clone_sources_json().expect("clone list");
    assert!(cs_list.contains("sources") || cs_list.contains("active"));

    // 4) Tool Presets: list -> save -> select -> rename -> delete -> reset
    let tp_list = eng.list_tool_presets_json(String::new()).expect("tp list");
    assert!(tp_list.contains("presets"));
    let _ = eng.save_tool_preset_pro("BenimFircam".into(), "brush".into()).expect("tp save");
    let sel = eng.select_tool_preset_pro("BenimFircam".into()).expect("tp select");
    assert!(sel.contains("BenimFircam"));
    let _ = eng.rename_tool_preset_pro("BenimFircam".into(), "InceFirca".into()).expect("tp rename");
    let tp_list2 = eng.list_tool_presets_json(String::new()).expect("tp list2");
    assert!(tp_list2.contains("InceFirca"));
    let _ = eng.delete_tool_preset_pro("InceFirca".into()).expect("tp delete");
    let _ = eng.reset_tool_presets_pro().expect("tp reset");
}

#[test]
fn test_v2938_parca8_notes_variables_channels_trap() {
    let eng = test_engine();
    eng.new_document("parca8".into(), 160, 160).expect("new_doc");

    // 1) Notes: add -> list -> update -> delete
    let _ = eng.add_note_pro(20.0, 30.0, "Logo ortalanacak".into(), "Tasarimci".into(), "#FFF59D".into()).expect("add note");
    let n_list = eng.list_notes_json().expect("list notes");
    assert!(n_list.contains("Logo ortalanacak"));
    let _ = eng.update_note_pro(0, "Logo ortalandi".into(), "Tasarimci".into(), "#A7F3D0".into()).expect("update note");
    let n_list2 = eng.list_notes_json().expect("list notes 2");
    assert!(n_list2.contains("Logo ortalandi"));
    let _ = eng.delete_note_pro(Some(0)).expect("delete note");

    // 2) Variables & Data Sets: define -> save dataset -> apply dataset
    let _ = eng.add_or_edit_text_layer(
        None, "Merhaba".into(), 80.0, 80.0, 32.0, "#111111".into(), "center".into(),
        String::new(), false, false, false, false, "normal".into(), 100.0, 100.0, 0.0, 1.2,
        false, "none".into(), 0.0, 0.0, 0.0
    ).expect("text layer");
    let layers = eng.get_layers().expect("layers");
    let txt_id = layers.iter().find(|l| l.is_text).expect("text").id;
    let _ = eng.define_variable_pro("Baslik".into(), txt_id, "textReplacement".into()).expect("define var");
    let _ = eng.save_variable_dataset_pro("Set1".into(), "Baslik".into(), "text".into(), "Kampanya 2026".into()).expect("save ds");
    let v_list = eng.list_variables_json().expect("list vars");
    assert!(v_list.contains("Baslik") && v_list.contains("Set1"));
    let _ = eng.apply_variable_dataset_pro("Set1".into()).expect("apply ds");

    // 3) Channels: list -> new alpha -> new spot -> load selection -> delete -> split -> multichannel
    let ch_list = eng.list_channels_json().expect("ch list");
    assert!(ch_list.contains("Red") || ch_list.contains("channels"));
    let _ = eng.new_alpha_channel_pro("Alfa1".into(), false).expect("new alpha");
    let _ = eng.new_spot_channel_pro("PantoneKirmizi".into(), "#E11D48".into(), 50.0).expect("new spot");
    let _ = eng.load_channel_as_selection_pro("Alfa1".into(), false).expect("load sel");
    let _ = eng.delete_channel_pro("Alfa1".into()).expect("del alpha");
    let orig_layers_before = eng.get_layers().expect("orig layers before").len();
    assert!(orig_layers_before >= 2, "Expected multi-layer doc before split");
    let _ = eng.split_channels_pro().expect("split channels");
    let _ = eng.switch_document_tab_pro(0).expect("switch back to orig tab");
    assert_eq!(eng.get_layers().expect("orig layers after").len(), orig_layers_before, "Original multi-layer tab must remain untouched after split_channels_pro");

    // 4) Multichannel conversion & CMYK Trap
    let eng2 = test_engine();
    eng2.new_document("parca8_cmyk".into(), 64, 64).expect("cmyk doc");
    let _ = eng2.core.lock().session.execute("image.mode.cmyk", json!({})).expect("to cmyk");
    let _ = eng2.apply_trap_pro(2).expect("trap cmyk");
    let _ = eng2.convert_multichannel_pro().expect("multichannel");
}

#[test]
fn test_v2939_paint_eraser_restores_original_without_holes() {
    let eng = test_engine();
    eng.new_document("paint_eraser_test".into(), 120, 120).expect("new_doc");
    // Paint a bright red patch over the white background
    let _ = eng.select_rect(35, 35, 50, 50, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#FF0000".into()).expect("fill red");
    let _ = eng.select_deselect().expect("desel");
    // Erase painted area with Paint Eraser (eraseToHistory: true)
    let stroke = vec![
        StrokeSample { x: 45.0, y: 60.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 75.0, y: 60.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    let _ = eng.apply_paint_eraser_stroke(stroke, 36.0, 1.0, 1.0).expect("paint eraser");
    // Center pixel (60, 60) must be restored to opaque white (alpha >= 0.99, no transparent hole!)
    let guard = eng.core.lock();
    let doc = guard.active_document().expect("doc");
    let flat = photocraft_compose::flatten(&doc);
    let [r, g, b, a] = flat.px[(60 * doc.size.width + 60) as usize];
    assert!(a >= 0.98, "Paint eraser must not punch transparent holes (alpha={a})");
    assert!(r >= 0.94 && g >= 0.94 && b >= 0.94, "Paint eraser must restore original white pixels, got ({r},{g},{b},{a})");
}

#[test]
fn test_v2941_mobile_pack1_selection_cut_merged_brush() {
    let eng = test_engine();
    eng.new_document("mobile_pack1".into(), 96, 96).expect("new_doc");
    // 1. Select rect -> deselect -> reselect_pro must restore bounds
    let _ = eng.select_rect(16, 16, 40, 40, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#2255CC".into()).expect("fill");
    let _ = eng.select_deselect().expect("deselect");
    let restored = eng.reselect_pro().expect("reselect").expect("bounds");
    assert_eq!((restored.x0, restored.y0, restored.x1, restored.y1), (16, 16, 56, 56));

    // 2. Define brush from selection -> must succeed, appear in presets, AND be the active current preset
    let bname = eng.define_brush_from_selection_pro("İmza Damga".into()).expect("define brush");
    assert_eq!(bname, "İmza Damga");
    let presets_json = eng.list_brush_presets_json().expect("list presets");
    assert!(presets_json.contains("İmza Damga"), "defined brush must be listed: {presets_json}");
    {
        let guard = eng.core.lock();
        assert_eq!(
            guard.session.tools.current_preset.as_deref(),
            Some("İmza Damga"),
            "defined brush must be set as active current_preset"
        );
    }

    // 3. Layer via cut on default background -> succeeds in 1 undo step, adds 1 layer
    let before_layers = eng.get_layers().expect("layers").len();
    let _ = eng.layer_via_cut_pro().expect("layer via cut");
    let after_layers = eng.get_layers().expect("layers").len();
    assert_eq!(after_layers, before_layers + 1);

    // 4. Locked non-background layer must be refused cleanly by layer_via_cut_pro
    let active_id = eng.get_layers().expect("layers").first().unwrap().id;
    let _ = eng.set_layer_locked(active_id, true).expect("lock pixels");
    let _ = eng.select_rect(20, 20, 20, 20, false, "replace".into()).expect("sel locked");
    let locked_err = eng.layer_via_cut_pro();
    assert!(locked_err.is_err(), "locked non-background layer must refuse layer_via_cut_pro");
    let _ = eng.set_layer_locked(active_id, false).expect("unlock");

    // 5. Copy merged to new layer -> adds 1 new merged layer
    let before_merged = eng.get_layers().expect("layers").len();
    let _ = eng.copy_merged_to_new_layer_pro().expect("copy merged");
    let after_merged = eng.get_layers().expect("layers").len();
    assert_eq!(after_merged, before_merged + 1);

    // 6. Load luminosity selection -> returns non-empty selection bounds
    let lum = eng.load_luminosity_selection_pro().expect("luminosity");
    assert!(lum.is_some(), "luminosity selection should select bright pixels");
}

#[test]
fn test_v2943_mobile_pack2_gallery_stack_flame_proof() {
    let eng = test_engine();
    eng.new_document("mobile_pack2".into(), 96, 96).expect("new_doc");
    // Paint a colorful rect so artistic filters have real edges & color contrast
    let _ = eng.select_rect(16, 16, 64, 64, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#E11D48".into()).expect("fill");
    let _ = eng.select_deselect().expect("desel");

    // 1. Multi-effect stacked Filter Gallery (`filter.filterGallery`)
    let stack_json = json!({
        "effects": [
            { "filter": "dryBrush", "params": {}, "visible": true },
            { "filter": "filmGrain", "params": { "grain": 6, "intensity": 8 }, "visible": true }
        ]
    }).to_string();
    let _ = eng.apply_filter_pro("filter.filterGallery".into(), stack_json).expect("gallery stack");

    // 2. Flame generator with custom parameters on a new layer
    let before_layers = eng.get_layers().expect("layers").len();
    let flame_json = json!({
        "flameType": "candleLight",
        "flameStyle": "violent",
        "length": 120,
        "width": 36,
        "turbulent": 40,
        "opacity": 85,
        "useCustomColor": true,
        "color": "#38BDF8",
        "newLayer": true
    }).to_string();
    let _ = eng.apply_filter_pro("filter.render.flame".into(), flame_json).expect("flame");
    assert_eq!(eng.get_layers().expect("layers").len(), before_layers + 1);

    // 3. Color Blindness Proofing (Protanopia -> Deuteranopia -> Off)
    assert_eq!(eng.get_color_blindness_proof_pro(), "off");
    assert_eq!(eng.set_color_blindness_proof_pro("protanopia".into()).expect("protan"), "protanopia");
    assert_eq!(eng.get_color_blindness_proof_pro(), "protanopia");
    assert_eq!(eng.set_color_blindness_proof_pro("deuteranopia".into()).expect("deutan"), "deuteranopia");
    assert_eq!(eng.get_color_blindness_proof_pro(), "deuteranopia");
    assert_eq!(eng.set_color_blindness_proof_pro("off".into()).expect("off"), "off");
    assert_eq!(eng.get_color_blindness_proof_pro(), "off");

    // 4. Saved paths list starts empty on fresh doc
    assert!(eng.list_saved_paths_pro().expect("paths").is_empty());
}

#[test]
fn test_v2945_mobile_pack3_duplicate_isolate_purge() {
    let eng = test_engine();
    eng.new_document("pack3_orig".into(), 64, 64).expect("new_doc");
    let _ = eng.add_layer("Katman 2".into()).expect("add layer");

    // 1. Toggle isolate active layer ON -> returns 1 isolated layer ID, toggle OFF -> empty
    let iso_on = eng.toggle_isolate_active_layer_pro().expect("iso on");
    assert_eq!(iso_on.len(), 1);
    let iso_off = eng.toggle_isolate_active_layer_pro().expect("iso off");
    assert!(iso_off.is_empty());

    // 2. Duplicate document -> opens a 2nd tab with exact copy
    let dup_info = eng.duplicate_document_pro("pack3_kopya".into(), false).expect("dup");
    assert_eq!(dup_info.name, "pack3_kopya");
    let docs_json = eng.list_open_documents_json().expect("docs");
    assert!(docs_json.contains("pack3_orig") && docs_json.contains("pack3_kopya"));

    // 3. Make an edit so history is non-empty, then purge history RAM
    let _ = eng.select_rect(4, 4, 20, 20, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#10B981".into()).expect("fill");
    let msg = eng.purge_history_ram_pro().expect("purge");
    assert!(!msg.is_empty());
}

#[test]
fn test_v2947_tool_registry_reachability_and_no_orphans() {
    let reg_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../android/app/src/main/java/com/kastamonushop/app/ToolRegistryV2.kt");
    let src = std::fs::read_to_string(&reg_path)
        .unwrap_or_else(|e| panic!("Failed to read ToolRegistryV2.kt at {:?}: {e}", reg_path));

    // 1. Collect all StudioToolSpec id = "..." values and assert uniqueness
    let needle = "id = \"";
    let mut ids = std::collections::HashSet::new();
    let list_start = src.find("val allTools: List<StudioToolSpec> = listOf(").expect("allTools list missing");
    let mut cursor = &src[list_start..];
    while let Some(pos) = cursor.find("StudioToolSpec(") {
        cursor = &cursor[pos + "StudioToolSpec(".len()..];
        let id_pos = cursor.find(needle).expect("StudioToolSpec missing id");
        let after_id = &cursor[id_pos + needle.len()..];
        let end_q = after_id.find('"').expect("unterminated id string");
        let id = &after_id[..end_q];
        assert!(!id.is_empty(), "ToolRegistryV2 contains an empty tool id");
        assert!(ids.insert(id.to_string()), "Duplicate ToolRegistryV2 tool id: {id}");
    }
    assert!(ids.len() >= 130, "Expected at least 130 registered tools, found {}", ids.len());

    // 2. Assert critical panels & tools can never be silently dropped from ToolRegistryV2
    for required in [
        "LIGHT_DISTORT_EDIT",
        "FILTER_GALLERY_EDIT",
        "ART_GALLERY_PRO_EDIT",
        "RENDER_STUDIO_PRO_EDIT",
        "PATTERN_STAMP",
        "PERSPECTIVE_CROP_EDIT",
        "smartPortraitBlur",
        r#"id = "light_distort""#,
        r#"id = "filter_gallery""#,
        r#"id = "smart_portrait_blur""#,
        r#"id = "remove_bg_pro""#,
        r#"id = "paint_eraser""#,
        r#"id = "proof_protanopia_pro""#,
        r#"id = "proof_deuteranopia_pro""#,
        r#"id = "duplicate_doc_pro""#,
        r#"id = "isolate_layer_pro""#,
        r#"id = "purge_history_ram_pro""#,
        r#"id = "reselect_pro""#,
        r#"id = "layer_via_cut_pro""#,
        r#"id = "copy_merged_pro""#,
        r#"id = "define_brush_selection_pro""#,
    ] {
        assert!(
            src.contains(required),
            "REGRESSION: Required feature `{required}` is missing from ToolRegistryV2.kt!"
        );
    }
}

#[test]
fn test_v2948_cilalama_v1_commands_locks_and_proxy() {
    let eng = test_engine();
    eng.new_document("cilalama_v1".into(), 96, 96).expect("new_doc");

    // 1. Vector Pen "stroke" must use real `paint.stroke` and actually paint red pixels
    let pts_json = json!([[16.0, 48.0], [80.0, 48.0]]).to_string();
    eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 10.0, "#FF0000".into())
        .expect("pen stroke must succeed via paint.stroke");
    {
        let guard = eng.core.lock();
        let flat = photocraft_compose::flatten(guard.active_document().unwrap().as_ref());
        let [r, g, b, _] = flat.px[(48 * 96 + 48) as usize];
        assert!(r > 0.8 && g < 0.2 && b < 0.2, "pen stroke must paint red pixel, got ({r},{g},{b})");
    }

    // 2. Content-Aware Move proxy must use real `paint.contentAwareMove` without error
    let _ = eng.select_rect(16, 40, 20, 16, false, "replace".into()).expect("sel");
    eng.begin_proxy_preview().expect("begin proxy");
    eng.update_proxy_content_aware_move(24.0, 0.0, "move".into(), 4, 0, 100.0, 100.0, 0.0, false)
        .expect("content-aware move proxy must succeed via paint.contentAwareMove");
    eng.end_proxy_preview();
    let _ = eng.select_deselect().expect("desel");

    // 3. User-locked non-background layer must be REFUSED and lock NEVER stripped
    let layers = eng.add_layer("KilitliBoyama".into()).expect("add layer");
    let lid = layers.iter().find(|l| l.name == "KilitliBoyama").unwrap().id;
    let _ = eng.select_rect(20, 20, 30, 30, false, "replace".into()).expect("sel2");
    let _ = eng.fill_selection_pixels("#3366FF".into()).expect("fill");
    let _ = eng.select_deselect().expect("desel2");
    let _ = eng.set_layer_locked(lid, true).expect("lock layer");

    let stroke = vec![
        StrokeSample { x: 25.0, y: 25.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    assert!(
        eng.apply_pencil_stroke(stroke.clone(), 8.0, 1.0, "#00FF00".into()).is_err(),
        "locked non-background layer must refuse pencil stroke"
    );
    assert!(
        eng.apply_magic_eraser(30.0, 30.0, 20.0, true, false, 1.0).is_err(),
        "locked non-background layer must refuse magic eraser"
    );
    let _ = eng.select_rect(20, 20, 16, 16, false, "replace".into()).expect("sel locked cam");
    eng.begin_proxy_preview().expect("begin proxy locked");
    assert!(
        eng.update_proxy_content_aware_move(10.0, 0.0, "move".into(), 4, 0, 100.0, 100.0, 0.0, false).is_err(),
        "locked non-background layer must refuse content-aware move proxy"
    );
    eng.end_proxy_preview();
    // Verify lock is still intact!
    let after = eng.get_layers().expect("layers");
    assert!(
        after.iter().find(|l| l.id == lid).unwrap().locked,
        "user layer lock must never be stripped"
    );
}

#[test]
fn test_v2950_brush_pro_engine_dynamics() {
    let eng = test_engine();
    eng.new_document("brush_pro_dyn".into(), 96, 96).expect("new_doc");
    eng.set_brush_pro_engine_dynamics(
        0.65, true, 0.35, true, true, 0.4, 0.25, 0.2, true, 18.0, 1.2,
    )
    .expect("set pro brush dynamics");

    {
        let guard = eng.core.lock();
        let b = &guard.session.tools.brush;
        assert!(b.smoothing.enabled && b.smoothing.pulled_string && (b.smoothing.amount - 0.65).abs() < 1e-4);
        assert!((b.roundness - 0.35).abs() < 1e-4);
        assert!(b.wet_edges && b.noise);
        assert!(b.color_dynamics.enabled && (b.color_dynamics.hue_jitter - 0.4).abs() < 1e-4);
        assert!(b.dual_brush.enabled && (b.dual_brush.size - 18.0).abs() < 1e-4);
    }

    // Verify painting a stroke with all 6 dynamics enabled succeeds cleanly
    let pts_json = json!([[16.0, 48.0], [48.0, 40.0], [80.0, 52.0]]).to_string();
    eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 14.0, "#2563EB".into())
        .expect("stroke with pro dynamics must succeed");
}

#[test]
fn test_v2952_art_filter_gallery_catalog_and_params() {
    let eng = test_engine();
    eng.new_document("art_gallery_params".into(), 96, 96).expect("new_doc");
    // Paint a colorful gradient/stroke so filters have rich pixel content to transform
    let pts_json = json!([[8.0, 16.0], [48.0, 48.0], [88.0, 80.0]]).to_string();
    eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 22.0, "#E11D48".into())
        .expect("seed stroke");

    // 1. Verify upstream catalogue exposes all 6 categories and all 47 filters with non-empty params
    let cat_json = eng.get_art_filter_gallery_catalog_json().expect("catalog json");
    let cat: Value = serde_json::from_str(&cat_json).expect("valid json");
    let cats = cat["categories"].as_array().expect("categories array");
    let filters = cat["filters"].as_array().expect("filters array");
    assert_eq!(cats.len(), 6, "must expose all 6 gallery categories");
    assert_eq!(filters.len(), 47, "must expose all 47 gallery filters");
    for f in filters {
        assert!(!f["key"].as_str().unwrap_or("").is_empty());
        assert!(f["command"].as_str().unwrap_or("").starts_with("filter.gallery."));
        assert!(f["params"].as_str().unwrap_or("").starts_with('{'));
    }

    // 2. Single filter with Range + Choice params (Paint Daubs)
    let before = eng.export_document_bytes("png".into()).expect("before png");
    eng.apply_filter_pro(
        "filter.gallery.paintDaubs".into(),
        json!({"brushSize": 18, "sharpness": 12, "brushType": "sparkle"}).to_string(),
    )
    .expect("paintDaubs with custom params");
    let after_daubs = eng.export_document_bytes("png".into()).expect("after daubs");
    assert_ne!(before, after_daubs, "paintDaubs with params must modify pixels");

    // 3. Single filter with Color + Range params (Neon Glow)
    eng.apply_filter_pro(
        "filter.gallery.neonGlow".into(),
        json!({"glowSize": 12, "glowBrightness": 30, "glowColor": "#FF2D95"}).to_string(),
    )
    .expect("neonGlow with custom color");

    // 4. Single filter with Bool + Choice + Range params (Texturizer)
    eng.apply_filter_pro(
        "filter.gallery.texturizer".into(),
        json!({"texture": "brick", "scaling": 140, "relief": 25, "light": "topLeft", "invert": true}).to_string(),
    )
    .expect("texturizer with bool+choice+range");

    // 5. Multi-effect stack via filter.filterGallery with per-effect custom params & colours
    let stack_json = json!({
        "effects": [
            {
                "filter": "coloredPencil",
                "params": {"pencilWidth": 8, "strokePressure": 10, "paperBrightness": 30},
                "visible": true
            },
            {
                "filter": "halftonePattern",
                "params": {"size": 3, "contrast": 20, "patternType": "circle", "foreground": "#1B365D", "background": "#F5EFE0"},
                "visible": true
            }
        ]
    })
    .to_string();
    eng.apply_filter_pro("filter.filterGallery".into(), stack_json)
        .expect("multi-effect gallery stack with custom params");
}

#[test]
fn test_v2953_render_lighting_and_ten_filter_studio_params() {
    let eng = test_engine();
    eng.new_document("render_and_10_filters".into(), 96, 96).expect("new_doc");
    let pts_json = json!([[10.0, 20.0], [48.0, 50.0], [86.0, 76.0]]).to_string();
    eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 20.0, "#2563EB".into())
        .expect("seed stroke");

    let cases: &[(&str, Value)] = &[
        ("filter.render.lightingEffects", json!({
            "lightType": "spot", "intensity": 80, "angle": 120, "elevation": 45,
            "cone": 50, "hotspot": 55, "gloss": 15, "metallic": 10,
            "exposure": 5, "ambience": 12, "texture": "luminance", "height": 40, "whiteIsHigh": true
        })),
        ("filter.render.relight", json!({
            "angle": 60, "elevation": 35, "intensity": 55, "ambient": 50, "warmth": 20, "softness": 30
        })),
        ("filter.blurGallery.fieldBlur", json!({"blur": 12.0, "centerX": 0.5, "centerY": 0.5})),
        ("filter.blurGallery.spinBlur", json!({"blurAngle": 20.0, "centerX": 0.5, "centerY": 0.5, "radiusX": 0.35, "radiusY": 0.35})),
        ("filter.blurGallery.pathBlur", json!({"speed": 30.0, "taper": 15.0, "startX": 0.2, "startY": 0.5, "endX": 0.8, "endY": 0.5})),
        ("filter.blur.shapeBlur", json!({"radius": 8.0, "shape": "hexagon"})),
        ("filter.distort.zigZag", json!({"amount": 25.0, "ridges": 6, "style": "pondRipples"})),
        ("filter.distort.shear", json!({"amount": 20.0, "undefinedAreas": "wrap"})),
        ("filter.stylize.extrude", json!({"type": "blocks", "size": 16, "depth": 20, "depthMode": "random"})),
        ("filter.stylize.traceContour", json!({"level": 128, "edge": "lower"})),
        ("filter.stylize.tiles", json!({"count": 12, "maxOffset": 10, "fill": "background"})),
        ("filter.stylize.diffuse", json!({"mode": "anisotropic"})),
    ];

    for (cmd_id, params) in cases {
        eng.apply_filter_pro((*cmd_id).to_string(), params.to_string())
            .unwrap_or_else(|e| panic!("{cmd_id} failed with params {params}: {e:?}"));
    }
}

#[test]
fn test_v2954_live_paint_eraser_and_flat_jpg_guard() {
    let eng = test_engine();
    eng.new_document("live_pe_test".into(), 96, 96).expect("new_doc");

    // 1. Fresh document with 0 history steps must return clear Turkish flat-JPG warning
    let sample = |x: f32, y: f32| StrokeSample { x, y, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 };
    let err = eng
        .begin_live_paint_eraser(sample(48.0, 48.0), 24.0, 1.0, 1.0)
        .expect_err("must reject paint eraser when history_past_len == 0");
    assert!(
        format!("{err:?}").contains("Düz JPG'de eski çizim katmanı yok"),
        "unexpected error: {err:?}"
    );

    // 2. Paint a red stroke so history_past_len >= 1
    let pts_json = json!([[16.0, 48.0], [48.0, 48.0], [80.0, 48.0]]).to_string();
    eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 20.0, "#EF4444".into())
        .expect("seed paint stroke");
    let after_paint_png = eng.export_document_bytes("png".into()).expect("after paint");
    let past_before_erase = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert!(past_before_erase >= 1);

    // 3. Live erase across multiple drag batches -> erases immediately & collapses to 1 Undo step
    eng.begin_live_paint_eraser(sample(20.0, 48.0), 32.0, 1.0, 1.0)
        .expect("begin live paint eraser");
    eng.push_live_paint_eraser(vec![
        sample(40.0, 48.0),
        sample(60.0, 48.0),
    ])
    .expect("push batch 1");
    eng.push_live_paint_eraser(vec![
        sample(76.0, 48.0),
    ])
    .expect("push batch 2");
    let _ = eng.finish_live_paint_eraser().expect("finish live paint eraser");

    let after_erase_png = eng.export_document_bytes("png".into()).expect("after erase");
    assert_ne!(after_paint_png, after_erase_png, "live paint eraser must restore original pixels");

    let past_after_erase = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert_eq!(
        past_after_erase,
        past_before_erase + 1,
        "entire multi-batch live paint eraser drag must collapse into 1 Undo step"
    );
}

#[test]
fn test_v2955_tree_frame_new_layer_and_flame_proxy_visibility() {
    let eng = test_engine();
    eng.new_document("render_v2955".into(), 256, 256).expect("new_doc");
    let base_layers = eng.get_layers().expect("layers").len();

    // 1. Tree with newLayer:true creates a separate movable layer
    eng.apply_filter_pro(
        "filter.render.tree".into(),
        json!({"baseTreeType": 1, "leavesAmount": 55, "branchesHeight": 100, "newLayer": true}).to_string(),
    )
    .expect("tree newLayer");
    assert_eq!(eng.get_layers().expect("layers").len(), base_layers + 1);

    // 2. Picture Frame with newLayer:true creates a separate movable layer
    eng.apply_filter_pro(
        "filter.render.pictureFrame".into(),
        json!({"frame": "vineWithFlowers", "newLayer": true}).to_string(),
    )
    .expect("pictureFrame newLayer");
    assert_eq!(eng.get_layers().expect("layers").len(), base_layers + 2);

    // 3. Flame proxy preview on 256px canvas renders cleanly with visible bounds
    eng.begin_proxy_preview().expect("begin proxy");
    eng.update_proxy_filter_pro(
        "filter.render.flame".into(),
        json!({"flameType": "candleLight", "flameStyle": "normal", "length": 320, "width": 90, "turbulent": 25, "opacity": 80, "newLayer": true}).to_string(),
    )
    .expect("flame proxy preview");
    eng.end_proxy_preview();
}

#[test]
fn test_v2957_render_pro_live_offset_and_scale() {
    let eng = test_engine();
    eng.new_document("render_transform_v2957".into(), 256, 256).expect("new_doc");
    let past_before = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    eng.apply_filter_pro(
        "filter.render.tree".into(),
        json!({
            "baseTreeType": 1,
            "leavesAmount": 55,
            "branchesHeight": 100,
            "newLayer": true,
            "offsetXNorm": 0.15,
            "offsetYNorm": -0.1,
            "renderScale": 1.35
        })
        .to_string(),
    )
    .expect("tree with offset+scale");
    let past_after = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert_eq!(past_after, past_before + 1, "tree + transform must collapse into 1 Undo step");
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
fn test_v2976_smart_object_oriented_bounds_and_rot_deg() {
    let eng = test_engine();
    eng.new_document("obb_smart_test".into(), 300, 300).expect("new_doc");
    eng.add_layer("Obj".into()).expect("add layer");
    eng.fill_selection_pixels("#3399FF".into()).expect("fill raster");

    // Scale to 50% and rotate +30 deg -> auto-converts to Smart Object
    eng.transform_active_layer_xy(0.0, 0.0, 50.0, 50.0, 30.0).expect("rotate +30");
    let active_id = eng.get_layers().expect("layers").into_iter().find(|l| l.is_active).expect("active").id;
    let bounds_30 = eng.get_all_layer_bounds().into_iter().find(|b| b.layer_id == active_id).expect("bounds 30");
    assert_eq!(bounds_30.layer_kind, "smart");
    assert!((bounds_30.rot_deg - 30.0).abs() < 1.0, "expected ~30 deg, got {}", bounds_30.rot_deg);
    assert!(bounds_30.oriented_w >= 120.0 && bounds_30.oriented_w <= 180.0, "oriented_w={}", bounds_30.oriented_w);
    assert!(bounds_30.oriented_h >= 120.0 && bounds_30.oriented_h <= 180.0, "oriented_h={}", bounds_30.oriented_h);

    // Rotate back -30 deg -> rot_deg returns to ~0 deg
    eng.transform_active_layer_xy(0.0, 0.0, 100.0, 100.0, -30.0).expect("rotate -30");
    let bounds_0 = eng.get_all_layer_bounds().into_iter().find(|b| b.layer_id == active_id).expect("bounds 0");
    assert!(bounds_0.rot_deg.abs() < 1.0, "expected ~0 deg after -30 undo rotation, got {}", bounds_0.rot_deg);
}

#[test]
fn test_v2977_local_axis_smart_stretch_zero_shear_and_locked_bg_on_open() {
    let eng = test_engine();
    // 1. Newly opened photo starts with unlocked Background (v3.0.10)
    let rgba = vec![120u8, 180, 220, 255].repeat(64 * 64);
    eng.open_rgba_bytes("bg_lock_check.png".into(), 64, 64, rgba).expect("open photo");
    let layers = eng.get_layers().expect("layers");
    assert_eq!(layers.len(), 1);
    assert!(!layers[0].locked, "Background layer must start unlocked on photo open");
    assert!(!layers[0].lock_position, "Background layer must start without position lock");

    // 2. Rotated +30 deg SmartObject stretched non-uniformly (100% X, 200% Y) keeps orthogonal axes (zero shear) & ~30 deg
    eng.new_document("local_stretch_zero_shear".into(), 300, 300).expect("new_doc");
    eng.add_layer("Card".into()).expect("add layer");
    eng.fill_selection_pixels("#FF8800".into()).expect("fill raster");
    eng.transform_active_layer_xy(0.0, 0.0, 40.0, 40.0, 30.0).expect("scale 40% + rot 30");
    eng.transform_active_layer_xy(0.0, 0.0, 100.0, 200.0, 0.0).expect("local Y stretch 200%");

    let active_id = eng.get_layers().expect("layers").into_iter().find(|l| l.is_active).expect("active").id;
    {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let l = ds.doc().layers.iter().find(|l| l.id.0 == active_id).expect("smart layer");
        let LayerContent::Smart(sm) = &l.content else {
            panic!("expected SmartObject");
        };
        let [a, b, c, d, _, _] = sm.transform.m;
        let dot = a * c + b * d;
        assert!(dot.abs() < 1e-3, "SmartObject axes must stay orthogonal (zero shear), dot={dot}");
        let rot_deg = b.atan2(a).to_degrees();
        assert!((rot_deg - 30.0).abs() < 1.0, "SmartObject rot_deg must remain ~30 deg, got {rot_deg}");
    }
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

    // 4. layer_via_cut_pro clears selection_bounds and marks selection dirty
    eng.add_layer("CutSrc".into()).expect("add cut src");
    eng.fill_selection_pixels("#88CC22".into()).expect("fill cut src");
    eng.select_rect(20, 20, 60, 60, false, "replace".into()).expect("select for cut");
    eng.layer_via_cut_pro().expect("layer_via_cut_pro");
    assert!(eng.get_selection_bounds().is_none(), "selection_bounds must be None after layer_via_cut_pro");
}

#[test]
fn test_v2981_draw_retouch_part1_mixer_and_brush_presets() {
    let eng = test_engine();
    eng.new_document("draw_retouch_p1".into(), 128, 128).expect("new_doc");
    eng.add_layer("Paint".into()).expect("add layer");
    eng.fill_selection_pixels("#3366CC".into()).expect("fill layer");

    // 1. Mixer Brush (7 commands): load color, load from canvas, sample (full + empty guard), clean, 3 toggles
    eng.mixer_brush_load_color_pro(Some("#FF2200".into())).expect("mixer load color");
    eng.mixer_brush_load_from_canvas_pro(32.0, 32.0, true).expect("mixer load from canvas");
    eng.mixer_brush_sample_stroke_pro(Vec::new(), 24.0, true).expect("empty samples must early Ok(())");
    eng.mixer_brush_sample_stroke_pro(
        vec![StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 }],
        24.0,
        true,
    )
    .expect("mixer sample stroke");
    eng.mixer_brush_clean_pro().expect("mixer clean");
    assert!(eng.mixer_brush_toggle_pro("autoLoad".into(), Some(true)).expect("autoLoad"));
    assert!(eng.mixer_brush_toggle_pro("autoClean".into(), Some(true)).expect("autoClean"));
    assert!(!eng.mixer_brush_toggle_pro("sampleAllLayers".into(), Some(false)).expect("sampleAllLayers"));

    // 2. Brush Preset & Group Management
    let list_json = eng
        .save_brush_preset_pro("BenimFircam".into(), true, true, false)
        .expect("save preset");
    assert!(list_json.contains("BenimFircam"), "preset list must include saved preset");
    eng.update_brush_preset_pro(Some("BenimFircam".into())).expect("update preset");
    eng.rename_brush_preset_pro("BenimFircam".into(), "Firca2".into()).expect("rename preset");
    eng.delete_brush_preset_pro("Firca2".into()).expect("delete preset");

    // 3. Live Brush Read & Factory Reset
    let brush_json = eng.get_brush_settings_json().expect("brush.get");
    let parsed_get: Value = serde_json::from_str(&brush_json).expect("valid brush.get JSON");
    assert!(parsed_get.is_object(), "brush.get must return JSON object");
    let reset_json = eng.reset_brush_settings_pro().expect("reset brush");
    let parsed_reset: Value = serde_json::from_str(&reset_json).expect("valid reset JSON");
    assert!(parsed_reset.is_object(), "reset_brush_settings_pro must return valid JSON object");
}

#[test]
fn test_v2982_draw_retouch_part2_gradient_pattern_and_brush_groups() {
    let eng = test_engine();
    eng.new_document("draw_retouch_p2".into(), 128, 128).expect("new_doc");
    eng.add_layer("Canvas".into()).expect("add layer");
    eng.fill_selection_pixels("#111111".into()).expect("fill dark");

    // 1. paint_gradient_pro mutates pixels on unlocked raster layer & refuses locked layer
    let before = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    eng.paint_gradient_pro(
        0.0,
        0.0,
        128.0,
        128.0,
        "linear".into(),
        r##"[[0.0,"#FF0000"],[1.0,"#0000FF"]]"##.into(),
        false,
        true,
        100.0,
        "normal".into(),
        "pixels".into(),
    )
    .expect("paint_gradient_pro");
    let after = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    let diff = before.iter().zip(after.iter()).filter(|(a, b)| (a[0] - b[0]).abs() > 0.1 || (a[2] - b[2]).abs() > 0.1).count();
    assert!(diff > 500, "paint_gradient_pro must paint pixels (diff={diff})");

    let active_id = eng.get_layers().expect("layers").into_iter().find(|l| l.is_active).expect("active").id;
    eng.set_layer_locked(active_id, true).expect("lock layer");
    let locked_res = eng.paint_gradient_pro(
        0.0, 0.0, 64.0, 64.0, "linear".into(), String::new(), false, true, 100.0, "normal".into(), "pixels".into(),
    );
    assert!(locked_res.is_err(), "paint_gradient_pro must refuse pixel-locked layer");
    eng.set_layer_locked(active_id, false).expect("unlock layer");

    // 2. Live Gradient Fill layer: create -> get -> set -> stop(add) -> verify radial + reverse
    {
        let mut g = eng.core.lock();
        g.session
            .execute("gradient.fill.create", json!({"from": [0.0, 0.0], "to": [128.0, 128.0], "style": "linear"}))
            .expect("gradient.fill.create");
    }
    let gf0 = eng.get_gradient_fill_json().expect("gradient.fill.get");
    let gf0_val: Value = serde_json::from_str(&gf0).expect("valid gf0 json");
    assert!(gf0_val.is_object());
    eng.set_gradient_fill_pro(r#"{"style":"radial","angle":45.0,"reverse":true}"#.into())
        .expect("gradient.fill.set");
    eng.edit_gradient_fill_stop_pro(
        "add".into(),
        "color".into(),
        None,
        Some(0.5),
        Some("#00FF88".into()),
        None,
    )
    .expect("gradient.fill.stop add");
    let gf1 = eng.get_gradient_fill_json().expect("gradient.fill.get after");
    let gf1_val: Value = serde_json::from_str(&gf1).expect("valid gf1 json");
    assert_eq!(gf1_val.get("style").and_then(Value::as_str), Some("radial"), "expected radial style: {gf1}");
    assert_eq!(gf1_val.get("reverse").and_then(Value::as_bool), Some(true), "expected reverse=true: {gf1}");

    // 3. export_patterns_pat_pro writes non-empty .pat file
    let tmp_pat = std::env::temp_dir().join("stonebridge_test_v2982.pat");
    let tmp_pat_str = tmp_pat.to_string_lossy().to_string();
    let _ = std::fs::remove_file(&tmp_pat);
    let pat_res = eng.export_patterns_pat_pro(tmp_pat_str.clone(), Vec::new()).expect("pattern.export");
    let pat_val: Value = serde_json::from_str(&pat_res).expect("valid pat json");
    assert!(pat_val.is_object());
    let meta = std::fs::metadata(&tmp_pat).expect("exported .pat file must exist");
    assert!(meta.len() > 0, "exported .pat file must be non-empty");
    let _ = std::fs::remove_file(&tmp_pat);

    // 4. Part 1 audit: brush preset group move -> renameGroup -> move back to ungrouped root ("") -> delete
    eng.save_brush_preset_pro("GrupFirca".into(), true, true, false).expect("save GrupFirca");
    eng.move_brush_preset_pro("GrupFirca".into(), Some("OzelGrup".into()), None).expect("move to OzelGrup");
    eng.brush_preset_group_action_pro("renameGroup".into(), "OzelGrup".into(), Some("YeniGrup".into()))
        .expect("renameGroup");
    eng.move_brush_preset_pro("GrupFirca".into(), Some(String::new()), None)
        .expect("move back to ungrouped root");
    eng.delete_brush_preset_pro("GrupFirca".into()).expect("cleanup GrupFirca");
}

#[test]
fn test_v2984_brush_preset_selection_changes_engine_and_rendered_pixels() {
    let eng = test_engine();
    eng.new_document("brush_presets_verify".into(), 128, 128).expect("new_doc");
    eng.add_layer("Draw".into()).expect("add layer");

    let mut snapshots: Vec<(f32, f32, f32, f32, bool)> = Vec::new();
    for preset in ["Hard Round", "Soft Round", "Hard Round Fine", "Calligraphy Flat", "Chalk"] {
        let raw = eng.select_brush_preset_pro(preset.into()).expect("select preset");
        let parsed: Value = serde_json::from_str(&raw).expect("valid JSON");
        assert!(parsed.is_object(), "tools.setBrush must return brush JSON for {preset}");
        let g = eng.core.lock();
        let b = &g.session.tools.brush;
        snapshots.push((b.size, b.hardness, b.roundness, b.spacing, b.scattering.enabled));
    }
    // Verify distinct brush properties across the 5 built-in presets
    assert!(
        (snapshots[0].1 - snapshots[1].1).abs() > 0.3,
        "Hard Round vs Soft Round hardness must differ: {:?} vs {:?}",
        snapshots[0],
        snapshots[1]
    );
    assert!(
        (snapshots[0].0 - snapshots[2].0).abs() > 1.0,
        "Hard Round vs Hard Round Fine size must differ: {:?} vs {:?}",
        snapshots[0],
        snapshots[2]
    );
    assert!(
        snapshots[3].2 < 0.8,
        "Calligraphy Flat roundness must be flat (< 0.8): {:?}",
        snapshots[3]
    );

    // Draw identical stroke with Hard Round vs Soft Round and verify pixel buffers differ byte-for-byte
    let render_with_preset = |preset_name: &str| -> Vec<u8> {
        let e = test_engine();
        e.new_document("cmp".into(), 128, 128).expect("new_doc");
        e.add_layer("L".into()).expect("add layer");
        e.select_brush_preset_pro(preset_name.into()).expect("select");
        e.begin_live_stroke(
            StrokeSample { x: 24.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            "#FF3300".into(),
            false,
        )
        .expect("begin");
        e.push_live_stroke(vec![
            StrokeSample { x: 64.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
            StrokeSample { x: 104.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
        ])
        .expect("push");
        e.finish_live_stroke().expect("finish");
        let g = e.core.lock();
        let flat = photocraft_compose::flatten(g.active_document().unwrap().as_ref());
        flat.px.iter().flat_map(|c| c.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)).collect()
    };

    let hard_px = render_with_preset("Hard Round");
    let soft_px = render_with_preset("Soft Round");
    assert_ne!(hard_px, soft_px, "Hard Round and Soft Round strokes must produce distinct RGBA pixel buffers");
}

#[test]
fn test_v2988_single_layer_vs_all_layers_adjustment_clipping() {
    let e = test_engine();
    e.new_document("v2988_clip".into(), 64, 64).expect("new_doc");
    // Fill Background (Layer 0) solid blue #0000FF
    {
        let mut g = e.core.lock();
        let bg_id = g.session.active().expect("doc").doc().layers[0].id;
        g.session.edit("fill blue", |doc, _| {
            if let Some(l) = doc.layer_mut(bg_id) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for c in px.chunks_exact_mut(4) {
                    c[0] = 0; c[1] = 0; c[2] = 255; c[3] = 255;
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).expect("fill blue");
    }
    // Add Layer 2 with centered 32x32 red #FF0000 square (16..48, 16..48) and transparent border
    e.add_layer("RedSquare".into()).expect("add layer");
    let top_id = {
        let mut g = e.core.lock();
        let tid = g.session.active().expect("doc").active_layer().expect("active");
        g.session.edit("fill red square", |doc, _| {
            if let Some(l) = doc.layer_mut(tid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 16..48 {
                    for x in 16..48 {
                        let o = (y * 64 + x) * 4;
                        px[o] = 255; px[o + 1] = 0; px[o + 2] = 0; px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).expect("fill red square");
        tid.0
    };
    e.select_layer(top_id).expect("select top");

    // Mode 1: Single Layer Only (false) -> invert only Layer 2, NOT Background
    assert!(!e.set_effect_target_all_layers(false).expect("set false"));
    e.update_proxy_adjustment("invert".into(), "{}".into()).expect("proxy invert single");
    let (corner_s, center_s) = {
        let g = e.core.lock();
        let pdoc = g.proxy_preview.as_ref().expect("proxy").session.active().expect("pdoc").doc();
        let flat = photocraft_compose::flatten(pdoc);
        let sample = |x: usize, y: usize| -> [u8; 4] {
            let p = flat.px[y * 64 + x];
            [
                (p[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (p[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (p[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                (p[3].clamp(0.0, 1.0) * 255.0).round() as u8,
            ]
        };
        (sample(2, 2), sample(32, 32))
    };
    assert!(corner_s[2] > 200 && corner_s[0] < 50, "Background corner must remain blue in single-layer mode: {:?}", corner_s);
    assert!(center_s[0] < 50 && center_s[1] > 200 && center_s[2] > 200, "Top red square must invert to cyan in single-layer mode: {:?}", center_s);

    // Mode 2: All Layers (true) -> invert BOTH Background and Layer 2
    assert!(e.set_effect_target_all_layers(true).expect("set true"));
    e.update_proxy_adjustment("invert".into(), "{}".into()).expect("proxy invert all");
    let corner_all = {
        let g = e.core.lock();
        let pdoc = g.proxy_preview.as_ref().expect("proxy").session.active().expect("pdoc").doc();
        let flat = photocraft_compose::flatten(pdoc);
        let p = flat.px[2 * 64 + 2];
        [
            (p[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (p[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (p[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            (p[3].clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    };
    assert!(corner_all[0] > 200 && corner_all[2] < 50, "Background corner must also invert (yellow) in all-layers mode: {:?}", corner_all);
}

#[test]
fn test_v2988_puppet_warp_targets_selected_smart_object_not_background() {
    let e = test_engine();
    e.new_document("v2988_puppet_so".into(), 64, 64).expect("new_doc");
    // Fill Background solid red #FF0000
    {
        let mut g = e.core.lock();
        let bg_id = g.session.active().expect("doc").doc().layers[0].id;
        g.session.edit("fill red bg", |doc, _| {
            if let Some(l) = doc.layer_mut(bg_id) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for c in px.chunks_exact_mut(4) {
                    c[0] = 255; c[1] = 0; c[2] = 0; c[3] = 255;
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).expect("fill red bg");
    }
    // Add Layer 2 with green square (16..44, 16..44) and convert to Smart Object
    e.add_layer("GreenSO".into()).expect("add layer");
    let so_id = {
        let mut g = e.core.lock();
        let tid = g.session.active().expect("doc").active_layer().expect("active");
        g.session.edit("fill green square", |doc, _| {
            if let Some(l) = doc.layer_mut(tid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 16..44 {
                    for x in 16..44 {
                        let o = (y * 64 + x) * 4;
                        px[o] = 0; px[o + 1] = 255; px[o + 2] = 0; px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).expect("fill green square");
        g.session.execute("layer.smartObjects.convertToSmartObject", json!({})).expect("convert SO");
        g.session.active().expect("doc").active_layer().expect("so active").0
    };
    e.select_layer(so_id).expect("select SO");
    e.set_effect_target_all_layers(false).expect("single mode");

    // Warp the green Smart Object rightwards by +14px using 2 pins
    let pins = vec![
        PuppetPinPoint { src_x: 22.0, src_y: 30.0, dst_x: 22.0, dst_y: 30.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 38.0, src_y: 30.0, dst_x: 52.0, dst_y: 30.0, rotate_deg: None, depth: 0 },
    ];
    e.update_proxy_puppet_warp(pins, "normal".into(), "normal".into(), 2.0).expect("proxy puppet");

    let (bg_corners_intact, green_moved_right) = {
        let g = e.core.lock();
        let pdoc = g.proxy_preview.as_ref().expect("proxy").session.active().expect("pdoc").doc();
        let flat = photocraft_compose::flatten(pdoc);
        let px = |x: usize, y: usize| flat.px[y * 64 + x];
        // All 4 outer corners of Background must remain opaque solid red (not warped/transparent!)
        let corners = [px(1, 1), px(62, 1), px(1, 62), px(62, 62)];
        let bg_ok = corners.iter().all(|c| c[0] > 0.8 && c[1] < 0.2 && c[3] > 0.95);
        // Green pixels should now appear to the right of the original x=44 boundary (e.g. x=48..54, y=30)
        let moved = (46..56).any(|x| px(x, 30)[1] > 0.5);
        (bg_ok, moved)
    };
    assert!(bg_corners_intact, "Background corners must remain untouched red when warping Smart Object");
    assert!(green_moved_right, "Selected Smart Object green pixels must shift right under Puppet Warp");
}

#[test]
fn test_v2989_all_layers_puppet_warp_has_no_ghost_underneath() {
    let e = test_engine();
    e.new_document("v2989_no_ghost".into(), 64, 64).expect("new_doc");
    // Fill Background solid red #FF0000
    {
        let mut g = e.core.lock();
        let bg_id = g.session.active().expect("doc").doc().layers[0].id;
        g.session.edit("fill red bg", |doc, _| {
            if let Some(l) = doc.layer_mut(bg_id) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for c in px.chunks_exact_mut(4) {
                    c[0] = 255; c[1] = 0; c[2] = 0; c[3] = 255;
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).expect("fill red bg");
    }
    // Add Layer 2 with green square
    e.add_layer("GreenTop".into()).expect("add layer");
    {
        let mut g = e.core.lock();
        let tid = g.session.active().expect("doc").active_layer().expect("active");
        g.session.edit("fill green square", |doc, _| {
            if let Some(l) = doc.layer_mut(tid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 16..48 {
                    for x in 16..48 {
                        let o = (y * 64 + x) * 4;
                        px[o] = 0; px[o + 1] = 255; px[o + 2] = 0; px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).expect("fill green square");
    }
    e.set_effect_target_all_layers(true).expect("all layers mode");

    // Shift entire composite downward by +28px using 2 puppet pins
    let pins = vec![
        PuppetPinPoint { src_x: 16.0, src_y: 16.0, dst_x: 16.0, dst_y: 44.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 48.0, src_y: 16.0, dst_x: 48.0, dst_y: 44.0, rotate_deg: None, depth: 0 },
    ];
    e.update_proxy_puppet_warp(pins, "normal".into(), "normal".into(), 2.0).expect("proxy puppet all");

    let top_alpha = {
        let g = e.core.lock();
        let pdoc = g.proxy_preview.as_ref().expect("proxy").session.active().expect("pdoc").doc();
        let flat = photocraft_compose::flatten(pdoc);
        let p = flat.px[2 * 64 + 32];
        (p[3].clamp(0.0, 1.0) * 255.0).round() as u8
    };
    assert!(
        top_alpha < 15,
        "Top pixel (32, 2) must be transparent after downward all-layers Puppet Warp (no red background ghost underneath), got alpha={}",
        top_alpha
    );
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
fn test_v2999_cast_shadow_and_portrait_support_u16_and_gray8() {
    for (mode_cmd, expected_mode, expected_sample) in [
        ("image.mode.bits16", photocraft_color::ColorMode::Rgb, photocraft_color::SampleType::U16),
        ("image.mode.grayscale", photocraft_color::ColorMode::Grayscale, photocraft_color::SampleType::U8),
    ] {
        let eng = test_engine();
        eng.new_document("FmtTest.png".into(), 96, 96).unwrap();
        {
            let mut g = eng.core.lock();
            // Paint an opaque center subject so cast shadow + portrait have content
            g.session
                .edit("Paint Subject", |doc, _| {
                    let Some(LayerContent::Raster(surf)) = doc.layers.last_mut().map(|l| &mut l.content) else {
                        return Ok(());
                    };
                    let rect = Rect::new(20, 20, 76, 76);
                    let pixels = vec![180u8; (rect.width() * rect.height() * 4) as usize];
                    let patch = Surface::from_interleaved(PixelFormat::RGBA8, rect, &pixels);
                    *surf = patch;
                    Ok(())
                })
                .unwrap();
            g.session.execute(mode_cmd, json!({})).unwrap();
            apply_cast_shadow_on_session(&mut g.session, 35.0, 60.0, 4.0, 0.65, 2.0, "Zemin Gölgesi").unwrap();
            let doc = g.session.active().unwrap().doc();
            let sh_layer = doc
                .layers
                .iter()
                .find(|l| l.name == "Zemin Gölgesi")
                .expect("cast shadow layer must be created");
            let sh_fmt = sh_layer.surface().expect("shadow must be raster").format();
            assert_eq!(sh_fmt.mode, expected_mode, "cast shadow mode mismatch for {mode_cmd}");
            assert_eq!(sh_fmt.sample, expected_sample, "cast shadow sample mismatch for {mode_cmd}");
        }

        eng.apply_face_portrait_pro(
            vec![24.0, 24.0, 48.0, 48.0],
            vec![36.0, 40.0, 60.0, 40.0, 48.0, 50.0, 40.0, 60.0, 56.0, 60.0],
            50.0,
            30.0,
            25.0,
            40.0,
        )
        .unwrap();

        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        let retouch = doc
            .layers
            .iter()
            .find(|l| l.name == "Yüz Portre Rötuşu")
            .expect("portrait retouch layer must be created");
        let r_fmt = retouch.surface().expect("retouch must be raster").format();
        assert_eq!(r_fmt.mode, expected_mode, "portrait mode mismatch for {mode_cmd}");
        assert_eq!(r_fmt.sample, expected_sample, "portrait sample mismatch for {mode_cmd}");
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
fn test_v300_mirror_respects_transparency_lock() {
    let eng = test_engine();
    eng.new_document("MirrorTransLock.png".into(), 64, 64).unwrap();
    let lid = {
        let mut g = eng.core.lock();
        let mut target_id = LayerId(0);
        g.session
            .edit("Setup Transparent Locked Layer", |doc, active| {
                doc.layers.clear();
                let mut buf = vec![0u8; 64 * 64 * 4];
                for y in 0..64 {
                    for x in 0..64 {
                        let i = (y * 64 + x) * 4;
                        if x < 32 {
                            // Left half: opaque RED (alpha=255)
                            buf[i] = 255;
                            buf[i + 3] = 255;
                        } else if y < 32 {
                            // Right-top: semi-transparent BLUE (alpha=128)
                            buf[i + 2] = 255;
                            buf[i + 3] = 128;
                        } else {
                            // Right-bottom: fully transparent (alpha=0)
                            buf[i] = 0;
                            buf[i + 1] = 0;
                            buf[i + 2] = 0;
                            buf[i + 3] = 0;
                        }
                    }
                }
                let mut layer = Layer::new(
                    "Şeffaflık Kilitli",
                    LayerContent::Raster(Surface::from_interleaved(
                        PixelFormat::RGBA8,
                        Rect::new(0, 0, 64, 64),
                        &buf,
                    )),
                );
                layer.locks.transparency = true;
                target_id = layer.id;
                doc.layers.push(layer);
                *active = Some(target_id);
                Ok(())
            })
            .unwrap();
        target_id
    };

    eng.apply_photo_mirror("enine_auto".into(), 0.5).unwrap();

    let g = eng.core.lock();
    let doc = g.session.active().unwrap().doc();
    let surf = doc.layer(lid).unwrap().surface().unwrap();

    // Right-top (x=48, y=16): color mirrored to RED, but original alpha (~128/255) preserved!
    assert!(
        surf.sample_channel(48, 16, 0) > 0.95,
        "semi-transparent pixel RGB should be mirrored to RED"
    );
    assert!(
        (surf.sample_channel(48, 16, 3) - (128.0 / 255.0)).abs() < 0.02,
        "original alpha 128/255 must be preserved, got {}",
        surf.sample_channel(48, 16, 3)
    );
    // Right-bottom (x=48, y=48): fully transparent pixel must remain alpha=0.0 and RGB=0.0
    assert!(
        surf.sample_channel(48, 48, 3) <= 0.001 && surf.sample_channel(48, 48, 0) <= 0.001,
        "fully transparent pixel must remain untouched under transparency lock"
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
fn test_v302_all_layers_puppet_warp_preserves_separate_layers() {
    let eng = test_engine();
    eng.new_document("v302_puppet_layers".into(), 64, 64).unwrap();
    {
        let mut g = eng.core.lock();
        let bg_id = g.session.active().unwrap().doc().layers[0].id;
        g.session.edit("fill bg", |doc, _| {
            if let Some(l) = doc.layer_mut(bg_id) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 10..30 {
                    for x in 10..30 {
                        let o = (y * 64 + x) * 4;
                        px[o] = 255; px[o + 1] = 0; px[o + 2] = 0; px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
    }
    eng.create_shape_layer("rect".into(), 20.0, 20.0, 44.0, 44.0, "#00FF00".into(), "".into(), 0.0, 0.0, 4, 0.0).unwrap();
    eng.add_or_edit_text_layer(
        None, "AB".into(), 32.0, 32.0, 18.0, "#0000FF".into(), "left".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0, 0.0, 1.2, false, "none".into(), 0.0, 0.0, 0.0
    ).unwrap();

    assert_eq!(eng.get_layers().unwrap().len(), 3);
    let before_hashes: Vec<Vec<u8>> = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        doc.layers.iter().map(|l| {
            let mut tmp = Document::new("tmp", doc.size, ColorMode::Rgb, SampleType::U8);
            tmp.layers.push(l.clone());
            let fl = photocraft_compose::flatten(&tmp);
            fl.px.iter().flat_map(|p| [(p[0]*255.0) as u8, (p[1]*255.0) as u8, (p[2]*255.0) as u8, (p[3]*255.0) as u8]).collect()
        }).collect()
    };

    eng.set_effect_target_all_layers(true).unwrap();
    let pins = vec![
        PuppetPinPoint { src_x: 16.0, src_y: 16.0, dst_x: 16.0, dst_y: 16.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 32.0, src_y: 32.0, dst_x: 42.0, dst_y: 36.0, rotate_deg: None, depth: 0 },
    ];
    let info = eng.apply_puppet_warp(pins, "normal".into(), "normal".into(), 2.0).unwrap();
    assert!(info.can_undo);

    let layers_after = eng.get_layers().unwrap();
    assert_eq!(layers_after.len(), 3, "must preserve 3 separate layers (no Layer 1 stamp)");
    assert!(layers_after.iter().all(|l| l.visible), "all 3 layers must remain visible");

    let after_hashes: Vec<Vec<u8>> = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        doc.layers.iter().map(|l| {
            let mut tmp = Document::new("tmp", doc.size, ColorMode::Rgb, SampleType::U8);
            tmp.layers.push(l.clone());
            let fl = photocraft_compose::flatten(&tmp);
            fl.px.iter().flat_map(|p| [(p[0]*255.0) as u8, (p[1]*255.0) as u8, (p[2]*255.0) as u8, (p[3]*255.0) as u8]).collect()
        }).collect()
    };
    for i in 0..3 {
        assert_ne!(before_hashes[i], after_hashes[i], "layer {i} must be warped");
    }

    eng.undo().unwrap();
    let layers_undone = eng.get_layers().unwrap();
    assert_eq!(layers_undone.len(), 3);
    let undone_hashes: Vec<Vec<u8>> = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        doc.layers.iter().map(|l| {
            let mut tmp = Document::new("tmp", doc.size, ColorMode::Rgb, SampleType::U8);
            tmp.layers.push(l.clone());
            let fl = photocraft_compose::flatten(&tmp);
            fl.px.iter().flat_map(|p| [(p[0]*255.0) as u8, (p[1]*255.0) as u8, (p[2]*255.0) as u8, (p[3]*255.0) as u8]).collect()
        }).collect()
    };
    assert_eq!(before_hashes, undone_hashes, "single undo must restore all 3 layers");
}

#[test]
fn test_v302_liquify_respects_hidden_layer_and_all_layers() {
    let eng = test_engine();
    eng.new_document("v302_liquify".into(), 64, 64).unwrap();
    {
        let mut g = eng.core.lock();
        let bg_id = g.session.active().unwrap().doc().layers[0].id;
        g.session.edit("fill bg", |doc, _| {
            if let Some(l) = doc.layer_mut(bg_id) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 16..48 {
                    for x in 16..48 {
                        let o = (y * 64 + x) * 4;
                        px[o] = 255; px[o + 1] = 0; px[o + 2] = 0; px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
    }
    eng.add_or_edit_text_layer(
        None, "Hi".into(), 32.0, 32.0, 20.0, "#00FF00".into(), "left".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0, 0.0, 1.2, false, "none".into(), 0.0, 0.0, 0.0
    ).unwrap();
    let text_id = eng.get_layers().unwrap().last().unwrap().id;
    eng.set_layer_visibility(text_id, false).unwrap();
    eng.select_layer(text_id).unwrap();

    eng.set_effect_target_all_layers(false).unwrap();
    let hidden_res = eng.begin_liquify_session();
    assert!(hidden_res.is_err(), "begin_liquify_session on hidden layer must fail instead of hijacking Background");

    // Now test all_layers == true with 2 visible raster layers
    eng.delete_layer_by_id(text_id).unwrap();
    eng.add_layer("TopGreen".into()).unwrap();
    {
        let mut g = eng.core.lock();
        let top_id = g.session.active().unwrap().active_layer().unwrap();
        g.session.edit("fill top", |doc, _| {
            if let Some(l) = doc.layer_mut(top_id) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 20..44 {
                    for x in 20..44 {
                        let o = (y * 64 + x) * 4;
                        px[o] = 0; px[o + 1] = 255; px[o + 2] = 0; px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
    }
    let before_layers: Vec<Vec<f32>> = {
        let g = eng.core.lock();
        g.session.active().unwrap().doc().layers.iter().map(|l| {
            l.surface().unwrap().read_region(Rect::new(0, 0, 64, 64))
        }).collect()
    };

    eng.set_effect_target_all_layers(true).unwrap();
    eng.begin_liquify_session().unwrap();
    eng.liquify_stroke_begin("forwardWarp".into(), 24.0, 90.0, 90.0, 24.0, 32.0).unwrap();
    eng.liquify_stroke_move(44.0, 32.0).unwrap();
    eng.liquify_stroke_end();
    eng.commit_liquify_session().unwrap();

    let layers_after = eng.get_layers().unwrap();
    assert_eq!(layers_after.len(), 2, "must remain 2 layers");
    assert!(layers_after.iter().all(|l| l.visible), "all layers must stay visible");
    let after_layers: Vec<Vec<f32>> = {
        let g = eng.core.lock();
        g.session.active().unwrap().doc().layers.iter().map(|l| {
            l.surface().unwrap().read_region(Rect::new(0, 0, 64, 64))
        }).collect()
    };
    assert_ne!(before_layers[0], after_layers[0], "bottom layer must be liquified");
    assert_ne!(before_layers[1], after_layers[1], "top layer must be liquified");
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
fn test_v303_all_layers_proxy_blur_and_hsl_affect_bottom_layer() {
    let eng = test_engine();
    eng.new_document("v303_proxy_all".into(), 64, 64).unwrap();
    // Bottom layer: sharp red-left / white-right split
    let bg_id = {
        let mut g = eng.core.lock();
        let bid = g.session.active().unwrap().doc().layers[0].id;
        g.session.edit("fill split bg", |doc, _| {
            if let Some(l) = doc.layer_mut(bid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 0..64 {
                    for x in 0..64 {
                        let o = (y * 64 + x) * 4;
                        if x < 32 {
                            px[o] = 255; px[o + 1] = 0; px[o + 2] = 0; px[o + 3] = 255;
                        } else {
                            px[o] = 255; px[o + 1] = 255; px[o + 2] = 255; px[o + 3] = 255;
                        }
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
        bid
    };
    // Top layer: blue only in bottom-right corner
    eng.add_layer("TopHalfBlue".into()).unwrap();
    {
        let mut g = eng.core.lock();
        let tid = g.session.active().unwrap().active_layer().unwrap();
        g.session.edit("fill top corner", |doc, _| {
            if let Some(l) = doc.layer_mut(tid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 40..64 {
                    for x in 40..64 {
                        let o = (y * 64 + x) * 4;
                        px[o] = 0; px[o + 1] = 0; px[o + 2] = 255; px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
    }

    eng.set_effect_target_all_layers(true).unwrap();

    // 1. Proxy Blur: bottom layer edge at x=31, y=10 must soften (green channel > 0.05)
    eng.update_proxy_blur(8.0).unwrap();
    let bg_blurred_px = {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        let bg = pdoc.layer(bg_id).unwrap();
        bg.surface().unwrap().rgba(31, 10)
    };
    assert!(
        bg_blurred_px[1] > 0.05,
        "bottom layer must be blurred in all_layers proxy blur, got {:?}",
        bg_blurred_px
    );

    // 2. Proxy HSL Mixer: shift Red hue strongly (+100) and desaturate (-100) -> bottom red at (10, 10) must change
    eng.update_proxy_hsl_mixer(
        vec![100.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        vec![-100.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        vec![0.0; 8],
    ).unwrap();
    let bg_hsl_px = {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        let bg = pdoc.layer(bg_id).unwrap();
        bg.surface().unwrap().rgba(10, 10)
    };
    assert!(
        bg_hsl_px[1] > 0.25 || (bg_hsl_px[0] - 1.0).abs() > 0.15,
        "bottom layer red pixel must change in all_layers proxy HSL mixer, got {:?}",
        bg_hsl_px
    );
}

#[test]
fn test_v303_write_proxy_target_surface_no_double_alpha() {
    let eng = test_engine();
    eng.new_document("v303_no_double_alpha".into(), 32, 32).unwrap();
    {
        let mut g = eng.core.lock();
        let bid = g.session.active().unwrap().doc().layers[0].id;
        g.session.edit("fill half alpha", |doc, _| {
            if let Some(l) = doc.layer_mut(bid) {
                let mut px = vec![0u8; 32 * 32 * 4];
                for c in px.chunks_exact_mut(4) {
                    c[0] = 200; c[1] = 100; c[2] = 50; c[3] = 128;
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 32, 32), &px));
            }
            Ok(())
        }).unwrap();
    }
    eng.set_effect_target_all_layers(true).unwrap();
    let mut g = eng.core.lock();
    let active_id = g.session.active().unwrap().active_layer();
    ensure_proxy_preview_locked(&mut g).unwrap();
    let proxy = g.proxy_preview.as_mut().unwrap();
    let px = vec![128u8; 32 * 32 * 4];
    let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
    let surf = Surface::from_interleaved(fmt, Rect::new(0, 0, 32, 32), &px);
    write_proxy_target_surface(proxy, active_id, true, surf, "Composite Preview");
    let pdoc = proxy.session.active().unwrap().doc();
    assert_eq!(pdoc.layers.len(), 1, "write_proxy_target_surface(all_layers=true) must replace layers with 1 composite layer to prevent double-alpha");
}

#[test]
fn test_v303_liquify_grouped_text_layer_and_mesh_hidden_layer_reject() {
    let eng = test_engine();
    eng.new_document("v303_group_liq_mesh".into(), 128, 128).unwrap();
    eng.add_or_edit_text_layer(
        None, "Grup".into(), 64.0, 64.0, 24.0, "#FFFFFF".into(), "center".into(), "".into(),
        false, false, false, false, "normal".into(), 100.0, 100.0, 0.0, 1.2, false, "none".into(), 0.0, 0.0, 0.0
    ).unwrap();
    let text_id = {
        let mut g = eng.core.lock();
        let tid = g.session.active().unwrap().active_layer().unwrap();
        g.session.execute("layer.new.groupFromLayers", json!({ "name": "MetinGrubu" })).unwrap();
        g.session.set_active_layer(Some(tid));
        tid.0
    };

    // 1. Grouped text layer must succeed in begin_liquify_session (recursive visibility keeps parent group visible)
    eng.set_effect_target_all_layers(false).unwrap();
    let liq_res = eng.begin_liquify_session();
    assert!(liq_res.is_ok(), "begin_liquify_session on grouped text layer must succeed: {liq_res:?}");
    eng.cancel_liquify_session();

    // 2. Hidden layer must be rejected by apply_mesh_warp_pro & apply_free_distort_pro when all_layers == false
    eng.set_layer_visibility(text_id, false).unwrap();
    eng.select_layer(text_id).unwrap();
    let warp_json = json!({
        "style": "arc",
        "bend": 20.0
    }).to_string();
    let fd_json = json!({
        "dx": 4.0,
        "dy": 4.0,
        "scaleX": 100.0,
        "scaleY": 100.0,
        "rotate": 0.0
    }).to_string();
    assert!(eng.apply_mesh_warp_pro(warp_json).is_err(), "apply_mesh_warp_pro on hidden layer must return Err");
    assert!(eng.apply_free_distort_pro(fd_json).is_err(), "apply_free_distort_pro on hidden layer must return Err");
}

#[test]
fn test_v304_proxy_commit_parity_cast_shadow_light_wrap_and_cas() {
    let eng = test_engine();
    eng.new_document("v304_parity".into(), 64, 64).unwrap();
    let bg_id = {
        let mut g = eng.core.lock();
        let bid = g.session.active().unwrap().doc().layers[0].id;
        g.session.edit("fill bg", |doc, _| {
            if let Some(l) = doc.layer_mut(bid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 0..64 {
                    for x in 0..64 {
                        let o = (y * 64 + x) * 4;
                        if x < 32 {
                            px[o] = 0; px[o + 1] = 0; px[o + 2] = 255; px[o + 3] = 255;
                        } else {
                            px[o] = 255; px[o + 1] = 220; px[o + 2] = 40; px[o + 3] = 255;
                        }
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
        bid
    };
    eng.add_layer("Top".into()).unwrap();
    let top_id = {
        let mut g = eng.core.lock();
        let tid = g.session.active().unwrap().active_layer().unwrap();
        g.session.edit("fill top cutout", |doc, _| {
            if let Some(l) = doc.layer_mut(tid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 16..40 {
                    for x in 18..46 {
                        let o = (y * 64 + x) * 4;
                        if x < 32 {
                            px[o] = 180; px[o + 1] = 40; px[o + 2] = 40; px[o + 3] = 255;
                        } else {
                            px[o] = 40; px[o + 1] = 180; px[o + 2] = 40; px[o + 3] = 255;
                        }
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
        tid
    };

    eng.set_effect_target_all_layers(true).unwrap();

    // 1. Cast Shadow: proxy & commit must BOTH affect only the single active layer (1 shadow layer created)
    eng.update_proxy_cast_shadow_pro(20.0, 60.0, 2.0, 0.7, 0.0).unwrap();
    let proxy_shadow_count = {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        pdoc.layers.iter().filter(|l| l.name == "Zemin Gölgesi").count()
    };
    assert_eq!(proxy_shadow_count, 1, "cast_shadow proxy must create exactly 1 shadow layer even when all_layers=true");
    eng.apply_cast_shadow_pro(20.0, 60.0, 2.0, 0.7, 0.0).unwrap();
    let commit_shadow_count = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        doc.layers.iter().filter(|l| l.name == "Zemin Gölgesi").count()
    };
    assert_eq!(commit_shadow_count, 1, "cast_shadow commit must create exactly 1 shadow layer");
    eng.undo().unwrap();

    // 2. Light Wrap: proxy & commit must BOTH leave bottom layer untouched
    eng.update_proxy_light_wrap_pro(4.0, 0.8).unwrap();
    let proxy_bg_px = {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        pdoc.layer(bg_id).unwrap().surface().unwrap().rgba(4, 4)
    };
    assert!((proxy_bg_px[2] - 1.0).abs() < 0.02 && proxy_bg_px[0] < 0.02, "light_wrap proxy must not modify bottom layer, got {:?}", proxy_bg_px);
    eng.apply_light_wrap_pro(4.0, 0.8).unwrap();
    let commit_bg_px = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        doc.layer(bg_id).unwrap().surface().unwrap().rgba(4, 4)
    };
    assert!((commit_bg_px[2] - 1.0).abs() < 0.02 && commit_bg_px[0] < 0.02, "light_wrap commit must not modify bottom layer, got {:?}", commit_bg_px);
    eng.undo().unwrap();

    // 3. Content-Aware Scale: proxy & commit must BOTH modify BOTH visible layers, and 1 undo reverts both
    let read_layer_rgba = |doc: &Document, lid: LayerId| -> Vec<[f32; 4]> {
        let mut buf = vec![[0.0f32; 4]; 64 * 64];
        doc.layer(lid).unwrap().surface().unwrap().read_rgba_into(Rect::new(0, 0, 64, 64), &mut buf);
        buf
    };
    let (orig_bg, orig_top) = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        (read_layer_rgba(doc, bg_id), read_layer_rgba(doc, top_id))
    };

    eng.update_proxy_content_aware_scale(70.0, 100.0, 100.0, false).unwrap();
    {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        let p_bg = read_layer_rgba(pdoc, bg_id);
        let p_top = read_layer_rgba(pdoc, top_id);
        assert_ne!(p_bg, orig_bg, "CAS proxy with all_layers=true must modify bottom layer");
        assert_ne!(p_top, orig_top, "CAS proxy with all_layers=true must modify top layer");
    }

    eng.apply_content_aware_scale(70.0, 100.0, 100.0, false).unwrap();
    {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        assert_ne!(read_layer_rgba(doc, bg_id), orig_bg, "CAS commit with all_layers=true must modify bottom layer");
        assert_ne!(read_layer_rgba(doc, top_id), orig_top, "CAS commit with all_layers=true must modify top layer");
    }

    eng.undo().unwrap();
    {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        assert_eq!(read_layer_rgba(doc, bg_id), orig_bg, "single undo after all_layers CAS must restore bottom layer");
        assert_eq!(read_layer_rgba(doc, top_id), orig_top, "single undo after all_layers CAS must restore top layer");
    }
}

#[test]
fn test_v304_cast_shadow_and_light_wrap_inside_group() {
    let eng = test_engine();
    eng.new_document("v304_group_cs_lw".into(), 64, 64).unwrap();
    {
        let mut g = eng.core.lock();
        let bid = g.session.active().unwrap().doc().layers[0].id;
        g.session.edit("fill bright bg", |doc, _| {
            if let Some(l) = doc.layer_mut(bid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for c in px.chunks_exact_mut(4) {
                    c[0] = 255; c[1] = 220; c[2] = 100; c[3] = 255;
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
    }
    eng.add_layer("Konu".into()).unwrap();
    let subj_id = {
        let mut g = eng.core.lock();
        let sid = g.session.active().unwrap().active_layer().unwrap();
        g.session.edit("fill dark cutout", |doc, _| {
            if let Some(l) = doc.layer_mut(sid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 16..40 {
                    for x in 20..44 {
                        let o = (y * 64 + x) * 4;
                        px[o] = 40; px[o + 1] = 40; px[o + 2] = 40; px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
        g.session.execute("layer.new.groupFromLayers", json!({ "name": "KonuGrubu" })).unwrap();
        g.session.set_active_layer(Some(sid));
        sid
    };

    let cs_res = eng.apply_cast_shadow_pro(15.0, 50.0, 2.0, 0.6, 0.0);
    assert!(cs_res.is_ok(), "apply_cast_shadow_pro inside group must succeed: {cs_res:?}");
    {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        let grp = doc.layers.iter().find_map(|l| match &l.content {
            LayerContent::Group(gr) if l.name == "KonuGrubu" => Some(gr),
            _ => None,
        }).expect("KonuGrubu group must exist");
        let subj_pos = grp.children.iter().position(|l| l.id == subj_id).expect("subject must be in group");
        assert!(subj_pos > 0, "Zemin Gölgesi must be inserted below subject inside group");
        assert_eq!(grp.children[subj_pos - 1].name, "Zemin Gölgesi");
    }

    let lw_res = eng.apply_light_wrap_pro(4.0, 0.9);
    assert!(lw_res.is_ok(), "apply_light_wrap_pro inside group must succeed: {lw_res:?}");
    {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        let edge_px = doc.layer(subj_id).unwrap().surface().unwrap().rgba(20, 16);
        assert!(edge_px[0] > (40.0 / 255.0) + 0.05, "grouped subject edge must receive light wrap from below, got {:?}", edge_px);
    }
}

#[test]
fn test_v305_layer_visibility_syncs_live_inside_proxy_preview() {
    let eng = test_engine();
    eng.new_document("v305_proxy_vis".into(), 64, 64).unwrap();
    eng.add_layer("Top".into()).unwrap();
    let top_id = {
        let g = eng.core.lock();
        g.session.active().unwrap().active_layer().unwrap()
    };

    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_blur(4.0).unwrap();
    eng.set_layer_visibility(top_id.0, false).unwrap();

    {
        let g = eng.core.lock();
        let (disp_doc, _) = g.active_document_and_display_size().unwrap();
        assert!(!disp_doc.layer(top_id).unwrap().visible, "active_document_and_display_size must reflect top_id.visible == false");
        let pbase = &g.proxy_preview.as_ref().unwrap().base_doc;
        assert!(!pbase.layer(top_id).unwrap().visible, "proxy.base_doc must reflect top_id.visible == false");
    }

    // Subsequent slider move must NOT resurrect hidden layer
    eng.update_proxy_blur(8.0).unwrap();
    {
        let g = eng.core.lock();
        let (disp_doc, _) = g.active_document_and_display_size().unwrap();
        assert!(!disp_doc.layer(top_id).unwrap().visible, "top_id must stay hidden after subsequent update_proxy_blur");
    }
}

#[test]
fn test_v305_layer_visibility_syncs_live_inside_liquify_single_and_all_layers() {
    let eng = test_engine();
    eng.new_document("v305_liq_vis".into(), 64, 64).unwrap();
    {
        let mut g = eng.core.lock();
        let bid = g.session.active().unwrap().doc().layers[0].id;
        g.session.edit("fill blue bg", |doc, _| {
            if let Some(l) = doc.layer_mut(bid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for c in px.chunks_exact_mut(4) {
                    c[0] = 0; c[1] = 0; c[2] = 255; c[3] = 255;
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
    }
    eng.add_layer("TopRed".into()).unwrap();
    let top_id = {
        let mut g = eng.core.lock();
        let tid = g.session.active().unwrap().active_layer().unwrap();
        g.session.edit("fill red top", |doc, _| {
            if let Some(l) = doc.layer_mut(tid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for c in px.chunks_exact_mut(4) {
                    c[0] = 255; c[1] = 0; c[2] = 0; c[3] = 255;
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
        tid
    };

    // a) Single-layer mode (all_layers = false)
    eng.set_effect_target_all_layers(false).unwrap();
    eng.begin_liquify_session().unwrap();
    eng.liquify_stroke_begin("forward_warp".into(), 24.0, 80.0, 50.0, 20.0, 20.0).unwrap();
    eng.liquify_stroke_move(36.0, 20.0).unwrap();
    eng.liquify_stroke_end();

    eng.set_layer_visibility(top_id.0, false).unwrap();
    let undo_len_before = {
        let g = eng.core.lock();
        let (disp_doc, _) = g.active_document_and_display_size().unwrap();
        assert!(!disp_doc.layer(top_id).unwrap().visible, "single-layer liquify preview must reflect top_id.visible == false");
        g.live_liquify.as_ref().unwrap().undo_stack.len()
    };
    // Stroke while hidden must be a no-op (must not push undo or deform hidden layer)
    eng.liquify_stroke_begin("forward_warp".into(), 24.0, 80.0, 50.0, 30.0, 30.0).unwrap();
    eng.liquify_stroke_move(45.0, 30.0).unwrap();
    eng.liquify_stroke_end();
    {
        let g = eng.core.lock();
        assert_eq!(g.live_liquify.as_ref().unwrap().undo_stack.len(), undo_len_before, "liquify stroke on hidden layer must be ignored");
    }
    eng.cancel_liquify_session();

    // Restore visibility for part b
    eng.set_layer_visibility(top_id.0, true).unwrap();

    // b) All-layers mode (all_layers = true)
    eng.set_effect_target_all_layers(true).unwrap();
    eng.begin_liquify_session().unwrap();
    eng.liquify_stroke_begin("forward_warp".into(), 24.0, 80.0, 50.0, 20.0, 20.0).unwrap();
    eng.liquify_stroke_move(36.0, 20.0).unwrap();
    eng.liquify_stroke_end();

    eng.set_layer_visibility(top_id.0, false).unwrap();
    {
        let g = eng.core.lock();
        let liq = g.live_liquify.as_ref().unwrap();
        assert!(!liq.field.is_identity(), "all_layers liquify field displacement must be preserved after layer visibility change");
        let (disp_doc, _) = g.active_document_and_display_size().unwrap();
        let flat = flatten_to_surface(&disp_doc);
        let px = flat.rgba(10, 10);
        assert!(px[2] > 0.9 && px[0] < 0.1, "all_layers liquify preview must show blue bg after hiding red top, got {:?}", px);
    }
    eng.cancel_liquify_session();
}

#[test]
fn test_v305_content_aware_proxy_targets_primary_raster_when_adjustment_active() {
    let eng = test_engine();
    eng.new_document("v305_cas_adj".into(), 64, 64).unwrap();
    let bg_id = {
        let mut g = eng.core.lock();
        let bid = g.session.active().unwrap().doc().layers[0].id;
        g.session.edit("fill pattern bg", |doc, _| {
            if let Some(l) = doc.layer_mut(bid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 0..64 {
                    for x in 0..64 {
                        let o = (y * 64 + x) * 4;
                        if x < 32 {
                            px[o] = 220; px[o + 1] = 40; px[o + 2] = 40; px[o + 3] = 255;
                        } else {
                            px[o] = 40; px[o + 1] = 180; px[o + 2] = 220; px[o + 3] = 255;
                        }
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
        bid
    };

    // Add an Adjustment layer on top so it becomes active
    test_exec(
        &eng,
        "layer.newAdjustmentLayer.brightnessContrast", r#"{"brightness":20,"contrast":0}"#,
    ).unwrap();
    eng.set_effect_target_all_layers(false).unwrap();

    let read_rgba = |doc: &Document, lid: LayerId| -> Vec<[f32; 4]> {
        let mut buf = vec![[0.0f32; 4]; 64 * 64];
        doc.layer(lid).unwrap().surface().unwrap().read_rgba_into(Rect::new(0, 0, 64, 64), &mut buf);
        buf
    };
    let orig_bg = {
        let g = eng.core.lock();
        read_rgba(g.session.active().unwrap().doc(), bg_id)
    };

    // 1) With an Adjustment layer active, neither proxy nor commit may hijack bg_id
    eng.update_proxy_content_aware_scale(70.0, 100.0, 100.0, false).unwrap();
    let proxy_bg_adj = {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        read_rgba(pdoc, bg_id)
    };
    assert_eq!(proxy_bg_adj, orig_bg, "CAS proxy must not hijack bg_id when an adjustment layer is active");
    assert!(
        eng.apply_content_aware_scale(70.0, 100.0, 100.0, false).is_err(),
        "CAS commit must reject non-raster adjustment layer instead of hijacking bg_id"
    );

    // 2) With active_layer == None, find_primary_photo_raster_layer resolves bg_id in BOTH proxy and commit
    {
        let mut g = eng.core.lock();
        g.session.set_active_layer(None);
    }
    eng.update_proxy_content_aware_scale(70.0, 100.0, 100.0, false).unwrap();
    let proxy_bg = {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        read_rgba(pdoc, bg_id)
    };
    assert_ne!(proxy_bg, orig_bg, "CAS proxy must target primary raster layer when no active layer is set");

    eng.apply_content_aware_scale(70.0, 100.0, 100.0, false).unwrap();
    let commit_bg = {
        let g = eng.core.lock();
        read_rgba(g.session.active().unwrap().doc(), bg_id)
    };
    assert_ne!(commit_bg, orig_bg, "CAS commit must target the same primary raster layer");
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
fn test_v306_liquify_blocks_hidden_or_locked_layer_and_parent_group_on_stroke_and_commit() {
    let eng = test_engine();
    eng.new_document("v306_liq_parent_guard".into(), 64, 64).unwrap();
    eng.add_layer("Leaf".into()).unwrap();
    let (leaf_id, group_id) = {
        let mut g = eng.core.lock();
        let lid = g.session.active().unwrap().active_layer().unwrap();
        g.session.edit("fill leaf pattern", |doc, _| {
            if let Some(l) = doc.layer_mut(lid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 0..64 {
                    for x in 0..64 {
                        let o = (y * 64 + x) * 4;
                        if x < 32 {
                            px[o] = 240; px[o + 1] = 30; px[o + 2] = 30; px[o + 3] = 255;
                        } else {
                            px[o] = 30; px[o + 1] = 30; px[o + 2] = 240; px[o + 3] = 255;
                        }
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
            }
            Ok(())
        }).unwrap();
        g.session.execute("layer.new.groupFromLayers", json!({ "name": "ParentGroup" })).unwrap();
        let gid = g.session.active().unwrap().doc().layers.iter()
            .find(|l| matches!(l.content, LayerContent::Group(_)))
            .unwrap().id;
        g.session.set_active_layer(Some(lid));
        (lid, gid)
    };

    let read_leaf = || -> Vec<[f32; 4]> {
        let g = eng.core.lock();
        let mut buf = vec![[0.0f32; 4]; 64 * 64];
        g.session.active().unwrap().doc().layer(leaf_id).unwrap().surface().unwrap()
            .read_rgba_into(Rect::new(0, 0, 64, 64), &mut buf);
        buf
    };
    let orig_leaf = read_leaf();

    // 1) Start liquify on grouped leaf and make 1 stroke
    eng.set_effect_target_all_layers(false).unwrap();
    eng.begin_liquify_session().unwrap();
    eng.liquify_stroke_begin("forwardWarp".into(), 24.0, 80.0, 60.0, 20.0, 32.0).unwrap();
    eng.liquify_stroke_move(44.0, 32.0).unwrap();
    eng.liquify_stroke_end();
    {
        let g = eng.core.lock();
        assert_eq!(g.live_liquify.as_ref().unwrap().undo_stack.len(), 1);
    }

    // 2) Hide parent group -> subsequent strokes must be ignored and commit must Err without modifying leaf
    eng.set_layer_visibility(group_id.0, false).unwrap();
    eng.liquify_stroke_begin("forwardWarp".into(), 24.0, 80.0, 60.0, 32.0, 20.0).unwrap();
    eng.liquify_stroke_move(32.0, 44.0).unwrap();
    eng.liquify_stroke_begin_pro("bloat".into(), 24.0, 80.0, 60.0, 80.0, 32.0, 32.0).unwrap();
    {
        let g = eng.core.lock();
        assert_eq!(
            g.live_liquify.as_ref().unwrap().undo_stack.len(),
            1,
            "Strokes must be ignored while parent group is hidden"
        );
    }
    assert!(
        eng.commit_liquify_session().is_err(),
        "commit_liquify_session must fail when parent group is hidden"
    );
    assert_eq!(read_leaf(), orig_leaf, "Leaf pixels must remain untouched after blocked commit");
    {
        let g = eng.core.lock();
        assert!(g.live_liquify.is_some(), "Active liquify session must be preserved after blocked commit");
    }

    // 3) Unhide parent group, lock leaf layer -> strokes ignored & commit must Err
    eng.set_layer_visibility(group_id.0, true).unwrap();
    eng.set_layer_locked(leaf_id.0, true).unwrap();
    eng.liquify_stroke_begin("forwardWarp".into(), 24.0, 80.0, 60.0, 16.0, 16.0).unwrap();
    eng.liquify_stroke_move(48.0, 48.0).unwrap();
    eng.liquify_stroke_begin_pro("pucker".into(), 24.0, 80.0, 60.0, 80.0, 32.0, 32.0).unwrap();
    {
        let g = eng.core.lock();
        assert_eq!(
            g.live_liquify.as_ref().unwrap().undo_stack.len(),
            1,
            "Strokes must be ignored while leaf layer is locked"
        );
    }
    assert!(
        eng.commit_liquify_session().is_err(),
        "commit_liquify_session must fail when leaf layer is locked"
    );
    assert_eq!(read_leaf(), orig_leaf, "Leaf pixels must remain untouched when leaf is locked");
    eng.cancel_liquify_session();
}

#[test]
fn test_v306_content_aware_move_proxy_and_commit_reject_non_bg_pixel_locked_layer() {
    let eng = test_engine();
    eng.new_document("v306_cam_pixel_lock".into(), 64, 64).unwrap();
    eng.add_layer("NonBgLayer".into()).unwrap();
    let target_id = {
        let mut g = eng.core.lock();
        let tid = g.session.active().unwrap().active_layer().unwrap();
        g.session.edit("fill non-bg raster", |doc, _| {
            if let Some(l) = doc.layer_mut(tid) {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 0..64 {
                    for x in 0..64 {
                        let o = (y * 64 + x) * 4;
                        px[o] = if x < 32 { 200 } else { 50 };
                        px[o + 1] = 100;
                        px[o + 2] = 150;
                        px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 64, 64), &px));
                l.locks.all = false;
                l.locks.pixels = true;
            }
            Ok(())
        }).unwrap();
        tid
    };

    // Add a rectangular selection so content-aware move reaches the layer lock check
    eng.select_rect(8, 8, 24, 24, false, "replace".into()).unwrap();

    let read_target = || -> Vec<[f32; 4]> {
        let g = eng.core.lock();
        let mut buf = vec![[0.0f32; 4]; 64 * 64];
        g.session.active().unwrap().doc().layer(target_id).unwrap().surface().unwrap()
            .read_rgba_into(Rect::new(0, 0, 64, 64), &mut buf);
        buf
    };
    let orig = read_target();

    assert!(
        eng.update_proxy_content_aware_move(10.0, 0.0, "move".into(), 4, 4, 100.0, 100.0, 0.0, false).is_err(),
        "update_proxy_content_aware_move must reject non-bg pixel-locked layer"
    );
    assert!(
        eng.apply_content_aware_move(10.0, 0.0, "move".into(), 4, 4, 100.0, 100.0, 0.0, false).is_err(),
        "apply_content_aware_move must reject non-bg pixel-locked layer"
    );
    assert_eq!(read_target(), orig, "Non-bg pixel-locked layer pixels must remain unmodified");
}

#[test]
fn test_v306_face_portrait_parallel_and_proxy_preview() {
    let eng = test_engine();
    eng.new_document("v306_face_portrait".into(), 128, 128).unwrap();
    eng.add_layer("PortraitLeaf".into()).unwrap();
    let leaf_id = {
        let mut g = eng.core.lock();
        let lid = g.session.active().unwrap().active_layer().unwrap();
        g.session.edit("fill portrait skin", |doc, _| {
            if let Some(l) = doc.layer_mut(lid) {
                let mut px = vec![0u8; 128 * 128 * 4];
                for y in 0..128 {
                    for x in 0..128 {
                        let o = (y * 128 + x) * 4;
                        let grain = ((x * 7 + y * 13) % 24) as u8;
                        px[o] = 190u8.saturating_add(grain);
                        px[o + 1] = 140u8.saturating_add(grain / 2);
                        px[o + 2] = 110u8.saturating_add(grain / 2);
                        px[o + 3] = 255;
                    }
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 128, 128), &px));
            }
            Ok(())
        }).unwrap();
        // Put PortraitLeaf inside a group so we also verify group-safe insertion
        g.session.execute("layer.new.groupFromLayers", json!({ "name": "PortraitGroup" })).unwrap();
        g.session.set_active_layer(Some(lid));
        lid
    };

    let face_rect = vec![32.0f32, 24.0, 64.0, 80.0];
    let landmarks = vec![
        48.0f32, 50.0, // right eye
        80.0, 50.0,    // left eye
        64.0, 66.0,    // nose
        52.0, 82.0,    // mouth right
        76.0, 82.0,    // mouth left
    ];

    // 1) Live proxy preview creates "Yüz Portre Rötuşu" inside proxy.session
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_face_portrait_pro(
        face_rect.clone(),
        landmarks.clone(),
        65.0,
        40.0,
        35.0,
        30.0,
    ).unwrap();
    {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        assert_eq!(
            pdoc.layers.last().map(|l| l.name.as_str()),
            Some("Yüz Portre Rötuşu"),
            "Proxy face portrait must push 'Yüz Portre Rötuşu' to top of stack"
        );
    }

    // 2) Resetting all 4 sliders to 0 clears the retouch layer from proxy.session
    eng.update_proxy_face_portrait_pro(
        face_rect.clone(),
        landmarks.clone(),
        0.0,
        0.0,
        0.0,
        0.0,
    ).unwrap();
    {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        let any_retouch = pdoc.layers.iter().any(|l| {
            l.name == "Yüz Portre Rötuşu"
                || matches!(&l.content, LayerContent::Group(grp) if grp.children.iter().any(|c| c.name == "Yüz Portre Rötuşu"))
        });
        assert!(!any_retouch, "Zeroing all portrait sliders must clean 'Yüz Portre Rötuşu' from proxy");
    }

    // 3) Commit apply_face_portrait_pro on grouped active layer succeeds and pushes to top of stack
    {
        let mut g = eng.core.lock();
        g.session.set_active_layer(Some(leaf_id));
    }
    eng.apply_face_portrait_pro(face_rect, landmarks, 65.0, 40.0, 35.0, 30.0).unwrap();
    {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        assert_eq!(
            doc.layers.last().map(|l| l.name.as_str()),
            Some("Yüz Portre Rötuşu"),
            "'Yüz Portre Rötuşu' must be pushed to top of document stack"
        );
    }
}

#[test]
fn test_v307_face_portrait_places_layer_above_adjustments_no_double_grading() {
    let eng = test_engine();
    eng.new_document("v307_portrait_no_double_grade".into(), 128, 128).unwrap();
    let photo_id = {
        let mut g = eng.core.lock();
        let bid = g.session.active().unwrap().doc().layers[0].id;
        g.session.edit("fill skin", |doc, _| {
            if let Some(l) = doc.layer_mut(bid) {
                let mut px = vec![0u8; 128 * 128 * 4];
                for i in 0..(128 * 128) {
                    px[i * 4] = 180; px[i * 4 + 1] = 135; px[i * 4 + 2] = 105; px[i * 4 + 3] = 255;
                }
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                l.content = LayerContent::Raster(Surface::from_interleaved(fmt, Rect::new(0, 0, 128, 128), &px));
            }
            Ok(())
        }).unwrap();
        bid
    };

    // Add a Brightness/Contrast adjustment layer on top, then re-select the bottom photo layer
    test_exec(
        &eng,
        "layer.newAdjustmentLayer.brightnessContrast", r#"{"brightness":35,"contrast":10}"#,
    ).unwrap();
    let adj_id = {
        let mut g = eng.core.lock();
        let aid = g.session.active().unwrap().active_layer().unwrap();
        g.session.set_active_layer(Some(photo_id));
        aid
    };

    let face_rect = vec![32.0f32, 24.0, 64.0, 80.0];
    let landmarks = vec![48.0f32, 50.0, 80.0, 50.0, 64.0, 66.0, 52.0, 82.0, 76.0, 82.0];
    eng.apply_face_portrait_pro(face_rect, landmarks, 60.0, 30.0, 20.0, 25.0).unwrap();

    let g = eng.core.lock();
    let doc = g.session.active().unwrap().doc();
    let adj_pos = doc.layers.iter().position(|l| l.id == adj_id).expect("adjustment layer present");
    let retouch_pos = doc.layers.iter().position(|l| l.name == "Yüz Portre Rötuşu").expect("retouch layer present");
    assert!(
        retouch_pos > adj_pos && retouch_pos == doc.layers.len() - 1,
        "Face portrait layer must be placed at top of stack above adjustment layers to avoid double-grading"
    );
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
    for r in 0..4 {
        for c in 0..4 {
            let x = 20.0 + (c as f64) * 80.0 / 3.0;
            let y = 20.0 + (r as f64) * 80.0 / 3.0 + if r == 1 && c == 1 { 6.0 } else { 0.0 };
            pts.push(json!([x, y]));
        }
    }
    let warp_json = json!({
        "style": "custom",
        "rect": [20.0, 20.0, 100.0, 100.0],
        "mesh": { "us": [0.0, 1.0], "vs": [0.0, 1.0], "points": pts },
        "interpolation": "bicubic"
    }).to_string();
    eng.update_proxy_mesh_warp_pro(warp_json.clone()).unwrap();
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
fn test_v312_mirror_auto_flips_direction_across_half_axis() {
    let eng = test_engine();
    let w = 64usize;
    let h = 32usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for _y in 0..h {
        for x in 0..w {
            if x < w / 2 {
                rgba.extend_from_slice(&[240, 20, 20, 255]); // red left half
            } else {
                rgba.extend_from_slice(&[20, 20, 240, 255]); // blue right half
            }
        }
    }
    // ratio = 0.49 (< 0.5): enine_auto automatically mirrors RightToLeft (large right blue -> small left)
    eng.open_rgba_bytes("mirror_auto_49.png".into(), w as u32, h as u32, rgba.clone()).unwrap();
    eng.apply_photo_mirror("enine_auto".into(), 0.49).unwrap();
    let flat_49 = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let px_49_left = flat_49.px[16 * w + 8];
    let px_49_right = flat_49.px[16 * w + 56];
    assert!(px_49_left[2] > 0.7 && px_49_left[0] < 0.25, "at ratio=0.49 left pixel must flip to blue, got {:?}", px_49_left);
    assert!(px_49_right[2] > 0.7 && px_49_right[0] < 0.25, "at ratio=0.49 right pixel must remain blue, got {:?}", px_49_right);

    // ratio = 0.51 (>= 0.5): enine_auto automatically mirrors LeftToRight (large left red -> small right)
    eng.open_rgba_bytes("mirror_auto_51.png".into(), w as u32, h as u32, rgba).unwrap();
    eng.apply_photo_mirror("enine_auto".into(), 0.51).unwrap();
    let flat_51 = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let px_51_left = flat_51.px[16 * w + 8];
    let px_51_right = flat_51.px[16 * w + 56];
    assert!(px_51_left[0] > 0.7 && px_51_left[2] < 0.25, "at ratio=0.51 left pixel must remain red, got {:?}", px_51_left);
    assert!(px_51_right[0] > 0.7 && px_51_right[2] < 0.25, "at ratio=0.51 right pixel must flip to red, got {:?}", px_51_right);

    // ratio = 0.25 on linear gradient: enine_auto must produce exact 1:1 reflection (src_x = 2*ax_f - x, zero stretch)
    let gw = 100usize;
    let gh = 16usize;
    let mut grad = Vec::with_capacity(gw * gh * 4);
    for _y in 0..gh {
        for x in 0..gw {
            let v = ((x as f32 / (gw - 1) as f32) * 255.0).round().clamp(0.0, 255.0) as u8;
            grad.extend_from_slice(&[v, v, v, 255]);
        }
    }
    eng.open_rgba_bytes("mirror_auto_1to1.png".into(), gw as u32, gh as u32, grad).unwrap();
    eng.apply_photo_mirror("enine_auto".into(), 0.25).unwrap();
    let flat_grad = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let ax_f = 0.25 * (gw - 1) as f32;
    let ax = ax_f.round() as usize;
    let row = 8 * gw;
    for x in 0..ax {
        let expected_src = (2.0 * ax_f - x as f32).clamp(0.0, (gw - 1) as f32);
        let expected = expected_src / (gw - 1) as f32;
        let actual = flat_grad.px[row + x][0];
        assert!(
            (actual - expected).abs() < 0.015,
            "enine_auto at ratio=0.25 must be exact 1:1 reflection at x={x}: expected={expected}, actual={actual}"
        );
    }
}

#[test]
fn test_v310_mirror_inverse_proportion_no_ping_pong_fold() {
    let eng = test_engine();
    let w = 100usize;
    let h = 16usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for _y in 0..h {
        for x in 0..w {
            let v = ((x as f32 / (w - 1) as f32) * 255.0).round().clamp(0.0, 255.0) as u8;
            rgba.extend_from_slice(&[v, v, v, 255]);
        }
    }
    eng.open_rgba_bytes("mirror_grad.png".into(), w as u32, h as u32, rgba).unwrap();
    eng.apply_photo_mirror("enine_flip".into(), 0.25).unwrap();
    let flat = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let ax = (0.25 * (w - 1) as f32).round() as usize;
    let row = 8 * w;
    let mut prev = flat.px[row + ax][0];
    for x in (ax + 1)..w {
        let cur = flat.px[row + x][0];
        assert!(
            cur <= prev + 0.015,
            "right side must decrease monotonically without ping-pong fold: x={x}, prev={prev}, cur={cur}"
        );
        prev = cur;
    }
    let end_val = flat.px[row + w - 1][0];
    assert!(end_val < 0.03, "at x=w-1 brightness must reach ~0.0, got {end_val}");
}

#[test]
fn test_v310_mirror_respects_single_vs_all_layers_in_proxy_and_commit() {
    let eng = test_engine();
    let w = 64usize;
    let h = 32usize;
    // Background: left blue, right yellow
    let mut bg_rgba = Vec::with_capacity(w * h * 4);
    for _y in 0..h {
        for x in 0..w {
            if x < w / 2 {
                bg_rgba.extend_from_slice(&[20, 40, 230, 255]);
            } else {
                bg_rgba.extend_from_slice(&[230, 220, 20, 255]);
            }
        }
    }
    eng.open_rgba_bytes("mirror_layers.png".into(), w as u32, h as u32, bg_rgba).unwrap();
    let bg_id = eng.get_layers().unwrap()[0].id;

    // Top layer: left red, right transparent (only top half of canvas y < 16)
    eng.add_layer("Top".into()).unwrap();
    let top_id = eng.get_layers().unwrap().into_iter().find(|l| l.id != bg_id).unwrap().id;
    {
        let mut g = eng.core.lock();
        g.session.edit("fill top", |doc, _| {
            if let Some(l) = doc.layer_mut(LayerId(top_id)) {
                if let LayerContent::Raster(surf) = &mut l.content {
                    let rect = Rect::new(0, 0, w as i32, h as i32);
                    let mut buf = vec![0.0f32; w * h * 4];
                    for y in 0..(h / 2) {
                        for x in 0..(w / 2) {
                            let idx = (y * w + x) * 4;
                            buf[idx] = 0.95;
                            buf[idx + 1] = 0.1;
                            buf[idx + 2] = 0.1;
                            buf[idx + 3] = 1.0;
                        }
                    }
                    surf.write_region_par(rect, &buf);
                }
            }
            Ok(())
        }).unwrap();
    }
    eng.select_layer(top_id).unwrap();

    // (a) Single layer mode: proxy & commit must mirror ONLY top layer, leaving bg untouched
    eng.set_effect_target_all_layers(false).unwrap();
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_photo_mirror("enine_auto".into(), 0.5).unwrap();
    {
        let g = eng.core.lock();
        let proxy_doc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        let p_flat = photocraft_compose::flatten(proxy_doc.as_ref());
        let pw = proxy_doc.size.width as usize;
        let ph = proxy_doc.size.height as usize;
        // Bottom-right of proxy (where top layer is transparent) must still be yellow background (not mirrored blue)
        let br = p_flat.px[(ph * 3 / 4) * pw + (pw * 3 / 4)];
        assert!(br[0] > 0.7 && br[2] < 0.3, "proxy single-layer must NOT mirror background, got {:?}", br);
        // Top-right of proxy must now be red (mirrored from top-left of top layer)
        let tr = p_flat.px[(ph / 4) * pw + (pw * 3 / 4)];
        assert!(tr[0] > 0.7 && tr[1] < 0.3, "proxy single-layer must mirror top layer, got {:?}", tr);
    }
    eng.end_proxy_preview();

    eng.apply_photo_mirror("enine_auto".into(), 0.5).unwrap();
    let flat_single = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let br_single = flat_single.px[24 * w + 48];
    let tr_single = flat_single.px[8 * w + 48];
    assert!(br_single[0] > 0.7 && br_single[2] < 0.3, "commit single-layer must leave background yellow, got {:?}", br_single);
    assert!(tr_single[0] > 0.7 && tr_single[1] < 0.3, "commit single-layer must mirror top layer red, got {:?}", tr_single);

    // (b) All layers mode: background must also be mirrored (bottom-right turns blue)
    eng.set_effect_target_all_layers(true).unwrap();
    eng.apply_photo_mirror("enine_auto".into(), 0.5).unwrap();
    let flat_all = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let br_all = flat_all.px[24 * w + 48];
    assert!(br_all[2] > 0.7 && br_all[0] < 0.3, "all-layers commit must mirror background to blue, got {:?}", br_all);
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
fn test_v313_mirror_explicit_direction_modes_ignore_half_axis_flip() {
    let w = 64usize;
    let h = 32usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            if x < w / 2 {
                rgba[idx..idx + 4].copy_from_slice(&[240, 20, 20, 255]); // red left half
            } else {
                rgba[idx..idx + 4].copy_from_slice(&[20, 20, 240, 255]); // blue right half
            }
        }
    }

    // Explicit left_to_right must mirror left -> right even when ratio < 0.5
    let eng_lr = test_engine();
    eng_lr
        .open_rgba_bytes("mirror_lr.png".into(), w as u32, h as u32, rgba.clone())
        .unwrap();
    eng_lr.apply_photo_mirror("left_to_right".into(), 0.25).unwrap();
    let flat_lr = {
        let g = eng_lr.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let px_lr = flat_lr.px[16 * w + 56];
    assert!(
        px_lr[0] > 0.7 && px_lr[2] < 0.25,
        "left_to_right at ratio=0.25 must mirror red into x=56, got {:?}",
        px_lr
    );

    // Explicit right_to_left must mirror right -> left even when ratio >= 0.5
    let eng_rl = test_engine();
    eng_rl
        .open_rgba_bytes("mirror_rl.png".into(), w as u32, h as u32, rgba)
        .unwrap();
    eng_rl.apply_photo_mirror("right_to_left".into(), 0.75).unwrap();
    let flat_rl = {
        let g = eng_rl.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let px_rl = flat_rl.px[16 * w + 8];
    assert!(
        px_rl[2] > 0.7 && px_rl[0] < 0.25,
        "right_to_left at ratio=0.75 must mirror blue into x=8, got {:?}",
        px_rl
    );
}
