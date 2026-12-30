use super::test_engine;
use std::sync::Arc;
use parking_lot::Mutex;
use photocraft_color::PixelFormat;
use photocraft_doc::{Layer, LayerContent, LayerId};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::json;
use super::super::{EngineCore, KastamonuEngine};
use super::super::types::{EngineError, StrokeSample};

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
fn test_v100_manual_selection_increments_selection_generation_and_undo() {
    let eng = test_engine();
    eng.new_document("v100_sel".into(), 128, 128).expect("new_document");
    let gen_before = eng.core.lock().selection_generation;
    let pts = vec![
        StrokeSample { x: 30.0, y: 30.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 70.0, y: 70.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
        StrokeSample { x: 16.0, y: 16.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 48.0, y: 16.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 16.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
    // Explicitly test 512px proxy downscale path on a 1024x1024 document (v4.3.14 default is 1280px)
    eng.set_proxy_quality(512);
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
fn test_v406_proxy_base_cache_reused_and_invalidated_on_edit() {
    let eng = test_engine();
    eng.new_document("ProxyCache.png".into(), 2000, 1500).unwrap();
    eng.prewarm_proxy_cache();
    let ptr1 = {
        let g = eng.core.lock();
        assert!(g.proxy_preview.is_none(), "prewarm must not leave proxy_preview active");
        let cache = g.cached_proxy_base.as_ref().expect("cached_proxy_base must be populated");
        std::sync::Arc::as_ptr(&cache.base_doc) as usize
    };
    eng.begin_proxy_preview().unwrap();
    {
        let g = eng.core.lock();
        let p = g.proxy_preview.as_ref().expect("proxy_preview active");
        assert_eq!(
            std::sync::Arc::as_ptr(&p.base_doc) as usize,
            ptr1,
            "begin_proxy_preview must reuse prewarmed Arc<Document> without re-downscaling"
        );
    }
    eng.end_proxy_preview();
    {
        let g = eng.core.lock();
        assert!(g.cached_proxy_base.is_some(), "end_proxy_preview must preserve cached_proxy_base");
    }
    eng.begin_proxy_preview().unwrap();
    {
        let g = eng.core.lock();
        let p = g.proxy_preview.as_ref().expect("proxy_preview active again");
        assert_eq!(
            std::sync::Arc::as_ptr(&p.base_doc) as usize,
            ptr1,
            "second begin_proxy_preview must hit cached_proxy_base"
        );
    }
    eng.end_proxy_preview();
    // Real edit must invalidate cached_proxy_base
    eng.add_layer("EditLayer".into()).unwrap();
    {
        let g = eng.core.lock();
        assert!(g.cached_proxy_base.is_none(), "real document edit must invalidate cached_proxy_base");
    }
}

#[test]
fn test_v406_quick_select_highres_downscale_and_progress_reset() {
    let eng = test_engine();
    eng.new_document("QuickHiRes.png".into(), 1600, 1200).unwrap();
    eng.select_rect(300, 300, 500, 500, false, "replace".into()).unwrap();
    eng.fill_selection_pixels("#FF2222".into()).unwrap();
    eng.select_deselect().unwrap();

    let samples = vec![
        StrokeSample { x: 450.0, y: 450.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 520.0, y: 520.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let bounds = eng.select_quick_stroke_pro(samples, 40.0, false, true).unwrap();
    assert!(bounds.is_some(), "high-res quick select must produce selection bounds");
    let b = bounds.unwrap();
    assert!(b.x0 >= 0 && b.y0 >= 0 && b.x1 <= 1600 && b.y1 <= 1200, "bounds must be in full document coordinates");
    assert_eq!(eng.get_progress_permille(), 0, "progress_permille must reset to 0 after completion");

    // v4.0.7: Single-step undo must revert the high-res quick selection cleanly
    eng.undo().expect("undo quick select");
    assert!(eng.get_selection_bounds().is_none(), "single undo must clear quick selection");

    // v4.0.7: NaN/Inf coordinates must return InvalidParams without panicking and reset progress to 0
    let invalid_samples = vec![
        StrokeSample { x: f32::NAN, y: f32::INFINITY, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let err = eng.select_quick_stroke_pro(invalid_samples, 40.0, false, true);
    assert!(
        matches!(err, Err(EngineError::InvalidParams { .. })),
        "NaN/Inf quick select coordinates must return EngineError::InvalidParams, got {err:?}"
    );
    assert_eq!(eng.get_progress_permille(), 0, "progress_permille must reset to 0 on error");
}

#[test]
fn test_v406_selection_persists_until_explicit_deselect() {
    let eng = test_engine();
    eng.new_document("SelPersist.png".into(), 256, 256).unwrap();
    eng.select_rect(30, 30, 100, 100, false, "replace".into()).unwrap();
    eng.fill_selection_pixels("#3399FF".into()).unwrap();

    let before_copy = eng.get_layers().unwrap().len();
    eng.layer_via_copy().unwrap();
    assert!(eng.get_selection_bounds().is_some(), "selection must persist after layer_via_copy");
    assert_eq!(eng.get_layers().unwrap().len(), before_copy + 1, "layer_via_copy must add 1 layer");
    eng.undo().expect("single-step undo layer_via_copy");
    assert_eq!(eng.get_layers().unwrap().len(), before_copy, "single undo must revert layer_via_copy");

    let before_merged = eng.get_layers().unwrap().len();
    eng.copy_merged_to_new_layer_pro().unwrap();
    assert!(eng.get_selection_bounds().is_some(), "selection must persist after copy_merged_to_new_layer_pro");
    assert_eq!(eng.get_layers().unwrap().len(), before_merged + 1, "copy_merged_to_new_layer_pro must add 1 layer");
    eng.undo().expect("single-step undo copy_merged_to_new_layer_pro");
    assert_eq!(eng.get_layers().unwrap().len(), before_merged, "single undo must revert copy_merged_to_new_layer_pro");

    let before_cut = eng.get_layers().unwrap().len();
    eng.layer_via_cut_pro().unwrap();
    assert!(eng.get_selection_bounds().is_some(), "selection must persist after layer_via_cut_pro");
    assert_eq!(eng.get_layers().unwrap().len(), before_cut + 1, "layer_via_cut_pro must add 1 layer");
    eng.undo().expect("single-step undo layer_via_cut_pro");
    assert_eq!(eng.get_layers().unwrap().len(), before_cut, "single undo must revert layer_via_cut_pro");

    eng.select_deselect().unwrap();
    assert!(eng.get_selection_bounds().is_none(), "selection must clear only on explicit select_deselect");
}

#[test]
fn test_v408_prewarm_proxy_cache_lock_split_and_stale_invalidation() {
    let eng = test_engine();
    eng.new_document("PrewarmLockSplit.png".into(), 1600, 1200).unwrap();

    eng.prewarm_proxy_cache();
    let gen_before = {
        let g = eng.core.lock();
        assert!(g.cached_proxy_base.is_some(), "prewarm_proxy_cache must populate cached_proxy_base");
        assert!(g.proxy_preview.is_none(), "prewarm_proxy_cache must keep proxy_preview None");
        g.render_generation
    };

    // Mutate document (increments render_generation) and verify stale cache is cleared
    eng.add_layer("MutationLayer".into()).unwrap();
    {
        let g = eng.core.lock();
        assert_ne!(g.render_generation, gen_before, "mutation must advance render_generation");
        assert!(g.cached_proxy_base.is_none(), "mutation must invalidate cached_proxy_base");
    }
}

#[test]
fn test_v409_prewarm_proxy_cache_rejects_stale_snapshot_commit() {
    use super::super::proxy::{
        CachedProxyBase, build_downscaled_proxy_session, commit_prewarm_cache_if_fresh_locked,
    };

    let eng = test_engine();
    eng.new_document("StaleSnapshot.png".into(), 1600, 1200).unwrap();

    // Capture stale v1 snapshot & build its downscaled base_doc
    let (doc_v1, active_v1, gen_v1, sel_gen_v1) = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        (Arc::clone(ds.doc()), ds.active_layer(), g.render_generation, g.selection_generation)
    };
    let (_, stale_base_doc, stale_scale, stale_target) =
        build_downscaled_proxy_session(&doc_v1, active_v1, 1024).expect("build v1 proxy");

    // Mutate document to v2 and prewarm fresh v2 cache
    eng.add_layer("FreshV2Layer".into()).unwrap();
    eng.prewarm_proxy_cache();

    let (gen_v2, fresh_ptr) = {
        let g = eng.core.lock();
        let c = g.cached_proxy_base.as_ref().expect("fresh v2 cache must exist");
        assert_ne!(c.render_generation, gen_v1, "v2 generation must differ from v1");
        (c.render_generation, Arc::as_ptr(&c.base_doc) as usize)
    };

    // Attempt to commit stale v1 snapshot: must be rejected and fresh v2 cache must remain intact
    let committed = {
        let mut g = eng.core.lock();
        commit_prewarm_cache_if_fresh_locked(
            &mut g,
            CachedProxyBase {
                render_generation: gen_v1,
                selection_generation: sel_gen_v1,
                active_layer: active_v1,
                target_max: stale_target,
                real_size: (1600, 1200),
                scale: stale_scale,
                base_doc: stale_base_doc,
            },
        )
    };
    assert!(!committed, "stale snapshot commit must be rejected");

    let g = eng.core.lock();
    let c = g.cached_proxy_base.as_ref().expect("fresh v2 cache must remain present");
    assert_eq!(c.render_generation, gen_v2, "fresh render_generation must be preserved");
    assert_eq!(Arc::as_ptr(&c.base_doc) as usize, fresh_ptr, "fresh base_doc Arc must not be overwritten");
}

#[test]
fn test_v410_clear_and_fill_selection_preserve_selection_and_single_undo() {
    let eng = test_engine();
    eng.new_document("V410SelOps.png".into(), 128, 128).unwrap();
    eng.select_rect(20, 20, 40, 40, false, "replace".into()).unwrap();
    assert!(eng.get_selection_bounds().is_some(), "initial selection must exist");

    let sample_rgba = |eng: &KastamonuEngine, x: usize, y: usize| -> [f32; 4] {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let flat = photocraft_compose::flatten(ds.doc().as_ref());
        let w = flat.rect.width() as usize;
        flat.px[y * w + x]
    };

    let before_px = sample_rgba(&eng, 40, 40);
    assert!(before_px[3] > 0.9, "initial pixel must be opaque");

    // 1. Fill selection with #FF0000 -> selection preserved, inside red, single undo reverts
    eng.fill_selection_pixels("#FF0000".into()).unwrap();
    assert!(
        eng.get_selection_bounds().is_some(),
        "selection must be preserved after fill_selection_pixels"
    );
    let filled_in = sample_rgba(&eng, 40, 40);
    let filled_out = sample_rgba(&eng, 5, 5);
    assert!(
        filled_in[0] > 0.9 && filled_in[1] < 0.1 && filled_in[2] < 0.1 && filled_in[3] > 0.9,
        "selected pixel must be filled red, got {:?}",
        filled_in
    );
    assert!(
        (filled_out[0] - before_px[0]).abs() < 0.05 && (filled_out[1] - before_px[1]).abs() < 0.05,
        "unselected pixel must remain unchanged, got {:?}",
        filled_out
    );

    eng.undo().unwrap();
    let after_fill_undo = sample_rgba(&eng, 40, 40);
    assert!(
        (after_fill_undo[0] - before_px[0]).abs() < 0.05
            && (after_fill_undo[1] - before_px[1]).abs() < 0.05
            && (after_fill_undo[2] - before_px[2]).abs() < 0.05
            && (after_fill_undo[3] - before_px[3]).abs() < 0.05,
        "single undo must revert fill_selection_pixels, got {:?}",
        after_fill_undo
    );
    assert!(
        eng.get_selection_bounds().is_some(),
        "selection must still be active after undoing fill_selection_pixels"
    );

    // 2. Clear selection pixels -> selection preserved, inside alpha=0, single undo reverts
    eng.clear_selection_pixels().unwrap();
    assert!(
        eng.get_selection_bounds().is_some(),
        "selection must be preserved after clear_selection_pixels"
    );
    let cleared_in = sample_rgba(&eng, 40, 40);
    let cleared_out = sample_rgba(&eng, 5, 5);
    assert!(
        cleared_in[3] < 0.01,
        "cleared selected pixel must have alpha=0, got {:?}",
        cleared_in
    );
    assert!(
        cleared_out[3] > 0.9,
        "unselected pixel must remain opaque after clear, got {:?}",
        cleared_out
    );

    eng.undo().unwrap();
    let after_clear_undo = sample_rgba(&eng, 40, 40);
    assert!(
        after_clear_undo[3] > 0.9 && (after_clear_undo[0] - before_px[0]).abs() < 0.05,
        "single undo must revert clear_selection_pixels, got {:?}",
        after_clear_undo
    );
}

#[test]
fn test_v412_pure_translation_uses_lossless_translate_and_single_undo() {
    let eng = test_engine();
    let sample_rgba = |eng: &KastamonuEngine, x: usize, y: usize| -> [f32; 4] {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let flat = photocraft_compose::flatten(ds.doc().as_ref());
        let w = flat.rect.width() as usize;
        flat.px[y * w + x]
    };
    eng.new_document("V412Translate".into(), 128, 128).unwrap();
    eng.add_layer("Patch".into()).unwrap();
    eng.select_rect(20, 20, 20, 20, false, "replace".into())
        .unwrap();
    eng.fill_selection_pixels("#FF0000".into()).unwrap();
    eng.select_deselect().unwrap();

    let before_bounds = eng.get_active_layer_bounds().unwrap();
    assert_eq!(
        (before_bounds.x0, before_bounds.y0, before_bounds.x1, before_bounds.y1),
        (20, 20, 40, 40)
    );
    let before_px = sample_rgba(&eng, 30, 30);
    assert!(before_px[0] > 0.9 && before_px[1] < 0.1 && before_px[2] < 0.1);

    // Pure translation without selection must use lossless layer.translate (stay Raster, 1 undo step)
    eng.transform_active_layer_xy(30.0, 20.0, 100.0, 100.0, 0.0)
        .unwrap();

    let after_bounds = eng.get_active_layer_bounds().unwrap();
    assert_eq!(
        (after_bounds.x0, after_bounds.y0, after_bounds.x1, after_bounds.y1),
        (50, 40, 70, 60)
    );
    let moved_px = sample_rgba(&eng, 60, 50);
    let old_spot_px = sample_rgba(&eng, 30, 30);
    assert!(
        moved_px[0] > 0.9 && moved_px[1] < 0.1 && moved_px[2] < 0.1,
        "translated pixel must be red at (60, 50), got {:?}",
        moved_px
    );
    assert!(
        old_spot_px[0] > 0.9 && old_spot_px[1] > 0.9 && old_spot_px[2] > 0.9,
        "old position (30, 30) must show white background after translate, got {:?}",
        old_spot_px
    );

    // Verify layer remained Raster (not converted to SmartObject)
    {
        let guard = eng.core.lock();
        let ds = guard.session.active().unwrap();
        let active_id = ds.active_layer().unwrap();
        let layer = ds.doc().layers.iter().find(|l| l.id == active_id).unwrap();
        assert!(
            matches!(layer.content, photocraft_doc::LayerContent::Raster(_)),
            "pure translation must keep raster layer lossless without SmartObject conversion"
        );
    }

    // Single undo must restore exact original position
    eng.undo().unwrap();
    let undone_bounds = eng.get_active_layer_bounds().unwrap();
    assert_eq!(
        (undone_bounds.x0, undone_bounds.y0, undone_bounds.x1, undone_bounds.y1),
        (20, 20, 40, 40)
    );
    let restored_px = sample_rgba(&eng, 30, 30);
    assert!(
        restored_px[0] > 0.9 && restored_px[1] < 0.1 && restored_px[2] < 0.1,
        "single undo must restore red patch at (30, 30), got {:?}",
        restored_px
    );
}

#[test]
fn test_v414_linked_layer_pure_translate_marks_full_dirty_and_single_undo() {
    let eng = test_engine();
    let sample_rgba = |eng: &KastamonuEngine, x: usize, y: usize| -> [f32; 4] {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let flat = photocraft_compose::flatten(ds.doc().as_ref());
        let w = flat.rect.width() as usize;
        flat.px[y * w + x]
    };

    eng.new_document("V414LinkedTranslate".into(), 128, 128)
        .unwrap();

    // L1: top-left (0..16, 0..16) red
    let layers1 = eng.add_layer("L1".into()).unwrap();
    let l1_id = layers1.iter().find(|l| l.name == "L1").expect("L1").id;
    eng.select_rect(0, 0, 16, 16, false, "replace".into())
        .unwrap();
    eng.fill_selection_pixels("#FF0000".into()).unwrap();

    // L2: bottom-right (96..112, 96..112) blue
    let layers2 = eng.add_layer("L2".into()).unwrap();
    let l2_id = layers2.iter().find(|l| l.name == "L2").expect("L2").id;
    eng.select_rect(96, 96, 16, 16, false, "replace".into())
        .unwrap();
    eng.fill_selection_pixels("#0000FF".into()).unwrap();
    eng.select_deselect().unwrap();

    // Link L1 and L2 in the same link_group and make L1 active
    {
        let mut guard = eng.core.lock();
        guard
            .session
            .edit("link L1+L2", |doc, _| {
                doc.layer_mut(photocraft_doc::LayerId(l1_id))
                    .expect("L1")
                    .link_group = Some(1);
                doc.layer_mut(photocraft_doc::LayerId(l2_id))
                    .expect("L2")
                    .link_group = Some(1);
                Ok(())
            })
            .unwrap();
    }
    eng.select_layer(l1_id).unwrap();

    let before_gen = {
        let mut guard = eng.core.lock();
        guard.force_full_redraw = false;
        guard.pending_dirty = None;
        guard.render_generation
    };

    eng.transform_active_layer_xy(10.0, 0.0, 100.0, 100.0, 0.0)
        .unwrap();

    {
        let guard = eng.core.lock();
        assert!(
            guard.force_full_redraw,
            "linked/multi-selected pure translate must mark full dirty"
        );
        assert!(
            guard.render_generation > before_gen,
            "render_generation must advance after linked translate"
        );
    }

    // Both linked layers must have moved +10 px in X
    let l1_moved = sample_rgba(&eng, 18, 8);
    let l1_old = sample_rgba(&eng, 4, 8);
    assert!(
        l1_moved[0] > 0.9 && l1_moved[1] < 0.1 && l1_moved[2] < 0.1,
        "L1 red pixel must move to (18, 8), got {:?}",
        l1_moved
    );
    assert!(
        l1_old[0] > 0.9 && l1_old[1] > 0.9 && l1_old[2] > 0.9,
        "L1 old spot (4, 8) must be white background, got {:?}",
        l1_old
    );

    let l2_moved = sample_rgba(&eng, 114, 104);
    let l2_old = sample_rgba(&eng, 100, 104);
    assert!(
        l2_moved[0] < 0.1 && l2_moved[1] < 0.1 && l2_moved[2] > 0.9,
        "L2 blue pixel must move to (114, 104), got {:?}",
        l2_moved
    );
    assert!(
        l2_old[0] > 0.9 && l2_old[1] > 0.9 && l2_old[2] > 0.9,
        "L2 old spot (100, 104) must be white background, got {:?}",
        l2_old
    );

    // Single undo restores both linked layers
    eng.undo().unwrap();
    let l1_restored = sample_rgba(&eng, 8, 8);
    let l2_restored = sample_rgba(&eng, 104, 104);
    assert!(
        l1_restored[0] > 0.9 && l1_restored[1] < 0.1 && l1_restored[2] < 0.1,
        "single undo must restore L1 red pixel at (8, 8), got {:?}",
        l1_restored
    );
    assert!(
        l2_restored[0] < 0.1 && l2_restored[1] < 0.1 && l2_restored[2] > 0.9,
        "single undo must restore L2 blue pixel at (104, 104), got {:?}",
        l2_restored
    );
}

#[test]
fn test_v414_transform_error_restores_hidden_layer_dirty_state() {
    let eng = test_engine();
    eng.new_document("V414HiddenRestore".into(), 64, 64)
        .unwrap();

    let layers1 = eng.add_layer("L1".into()).unwrap();
    let l1_id = layers1.iter().find(|l| l.name == "L1").expect("L1").id;
    eng.select_rect(8, 8, 16, 16, false, "replace".into())
        .unwrap();
    eng.fill_selection_pixels("#FF0000".into()).unwrap();
    eng.select_deselect().unwrap();

    let layers2 = eng.add_layer("L2".into()).unwrap();
    let l2_id = layers2.iter().find(|l| l.name == "L2").expect("L2").id;
    eng.select_layer(l1_id).unwrap();

    // Scenario A: prev_hidden == Some(active_id) when transform fails (locked layer)
    eng.set_layer_locked(l1_id, true).unwrap();
    eng.set_transform_hidden_layer(Some(l1_id));
    let before_gen_a = {
        let mut guard = eng.core.lock();
        guard.force_full_redraw = false;
        guard.pending_dirty = None;
        guard.render_generation
    };
    let res_a = eng.transform_active_layer_xy(12.0, 0.0, 100.0, 100.0, 0.0);
    assert!(res_a.is_err(), "locked layer transform must return Err");
    {
        let guard = eng.core.lock();
        assert!(
            guard.transform_hidden_layer.is_none(),
            "transform_hidden_layer must be cleared on error"
        );
        assert!(
            guard.render_generation > before_gen_a,
            "render_generation must advance on error restore (Scenario A)"
        );
        assert!(
            guard.force_full_redraw || guard.pending_dirty.is_some(),
            "dirty state must be marked on error restore (Scenario A)"
        );
    }

    // Scenario B: prev_hidden != Some(active_id) when transform fails -> must mark full dirty
    eng.set_transform_hidden_layer(Some(l2_id));
    let before_gen_b = {
        let mut guard = eng.core.lock();
        guard.force_full_redraw = false;
        guard.pending_dirty = None;
        guard.render_generation
    };
    let res_b = eng.transform_active_layer_xy(12.0, 0.0, 100.0, 100.0, 0.0);
    assert!(res_b.is_err(), "locked layer transform must return Err");
    {
        let guard = eng.core.lock();
        assert!(
            guard.transform_hidden_layer.is_none(),
            "transform_hidden_layer must be cleared on error (Scenario B)"
        );
        assert!(
            guard.render_generation > before_gen_b,
            "render_generation must advance on error restore (Scenario B)"
        );
        assert!(
            guard.force_full_redraw,
            "mismatched prev_hidden error restore must mark force_full_redraw"
        );
    }
}

#[test]
fn test_v415_mesh_warp_fast_all_layers_and_single_layer_cache_invalidation() {
    let eng = test_engine();
    eng.new_document("V415MeshWarpFast".into(), 128, 128)
        .unwrap();

    // L1: top-left (8..48, 8..48) red
    let layers1 = eng.add_layer("L1".into()).unwrap();
    let l1_id = layers1.iter().find(|l| l.name == "L1").expect("L1").id;
    eng.select_rect(8, 8, 40, 40, false, "replace".into())
        .unwrap();
    eng.fill_selection_pixels("#FF0000".into()).unwrap();

    // L2: bottom-right (80..120, 80..120) blue
    let layers2 = eng.add_layer("L2".into()).unwrap();
    let l2_id = layers2.iter().find(|l| l.name == "L2").expect("L2").id;
    eng.select_rect(80, 80, 40, 40, false, "replace".into())
        .unwrap();
    eng.fill_selection_pixels("#0000FF".into()).unwrap();
    eng.select_deselect().unwrap();

    let make_grid = |dx_mid: f32, dy_mid: f32| -> Vec<f32> {
        let mut pts = Vec::with_capacity(3 * 3 * 2);
        for r in 0..3 {
            for c in 0..3 {
                let mut x = (c as f32) * 64.0;
                let mut y = (r as f32) * 64.0;
                if r == 1 && c == 1 {
                    x += dx_mid;
                    y += dy_mid;
                }
                pts.push(x);
                pts.push(y);
            }
        }
        pts
    };

    // 1. all_layers = true -> fast mesh warp populates cache and warps proxy composite
    eng.set_effect_target_all_layers(true).unwrap();
    let base_pts = make_grid(0.0, 0.0);
    eng.update_proxy_mesh_warp_fast(vec![0.0, 0.0, 128.0, 128.0], 3, 3, base_pts, "bilinear".into())
        .unwrap();
    let proxy_before = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        assert!(
            proxy.mesh_warp_base_cache.is_some(),
            "mesh_warp_base_cache must be populated after fast mesh warp"
        );
        let pdoc = proxy.session.active().expect("proxy doc").doc();
        photocraft_compose::flatten(pdoc.as_ref()).px.clone()
    };

    let warped_pts = make_grid(28.0, 24.0);
    eng.update_proxy_mesh_warp_fast(vec![0.0, 0.0, 128.0, 128.0], 3, 3, warped_pts.clone(), "bilinear".into())
        .unwrap();
    let proxy_after = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        assert!(proxy.mesh_warp_base_cache.is_some());
        let pdoc = proxy.session.active().expect("proxy doc").doc();
        photocraft_compose::flatten(pdoc.as_ref()).px.clone()
    };
    assert_ne!(
        proxy_before, proxy_after,
        "all_layers fast mesh warp must visually deform the proxy composite"
    );

    // 2. Layer visibility change invalidates mesh_warp_base_cache
    eng.set_layer_visibility(l1_id, false).unwrap();
    {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        assert!(
            proxy.mesh_warp_base_cache.is_none(),
            "set_layer_visibility must invalidate mesh_warp_base_cache"
        );
    }
    eng.set_layer_visibility(l1_id, true).unwrap();

    // 3. all_layers = false -> only active layer (L2) warps; L1 stays untouched
    eng.set_effect_target_all_layers(false).unwrap();
    eng.select_layer(l2_id).unwrap();
    eng.begin_proxy_preview().unwrap();
    let l1_orig_proxy = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        let pdoc = proxy.base_doc.as_ref();
        let mut buf = vec![[0.0f32; 4]; 128 * 128];
        pdoc.layer(photocraft_doc::LayerId(l1_id))
            .unwrap()
            .surface()
            .unwrap()
            .read_rgba_into(Rect::new(0, 0, 128, 128), &mut buf);
        buf
    };
    eng.update_proxy_mesh_warp_fast(vec![0.0, 0.0, 128.0, 128.0], 3, 3, warped_pts, "bilinear".into())
        .unwrap();
    {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        let pdoc = proxy.session.active().expect("proxy doc").doc();
        let mut l1_after = vec![[0.0f32; 4]; 128 * 128];
        pdoc.layer(photocraft_doc::LayerId(l1_id))
            .unwrap()
            .surface()
            .unwrap()
            .read_rgba_into(Rect::new(0, 0, 128, 128), &mut l1_after);
        assert_eq!(
            l1_after, l1_orig_proxy,
            "single-layer fast mesh warp must leave non-active layer untouched"
        );
    }

    // 4. NaN guard must return Err
    let mut bad_pts = make_grid(0.0, 0.0);
    bad_pts[0] = f32::NAN;
    assert!(
        eng.update_proxy_mesh_warp_fast(vec![0.0, 0.0, 128.0, 128.0], 3, 3, bad_pts, "bilinear".into())
            .is_err(),
        "NaN coordinates must be rejected by update_proxy_mesh_warp_fast"
    );
}

#[test]
fn test_v416_mesh_warp_fast_supports_non_raster_layer() {
    let eng = test_engine();
    eng.new_document("v416_non_raster_mesh.png".into(), 128, 128)
        .unwrap();
    eng.add_or_edit_text_layer(
        None,
        "Warp".into(),
        64.0,
        64.0,
        36.0,
        "#EF4444".into(),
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
    eng.set_effect_target_all_layers(false).unwrap();
    eng.begin_proxy_preview().unwrap();

    let make_grid = |dx_center: f32, dy_center: f32| -> Vec<f32> {
        let mut pts = Vec::with_capacity(3 * 3 * 2);
        for r in 0..3 {
            for c in 0..3 {
                let mut x = (c as f32) * 64.0;
                let mut y = (r as f32) * 64.0;
                if r == 1 && c == 1 {
                    x += dx_center;
                    y += dy_center;
                }
                pts.push(x);
                pts.push(y);
            }
        }
        pts
    };

    let proxy_before = {
        let g = eng.core.lock();
        let pdoc = g
            .proxy_preview
            .as_ref()
            .expect("proxy active")
            .session
            .active()
            .expect("proxy doc")
            .doc();
        photocraft_compose::flatten(pdoc.as_ref()).px.clone()
    };

    eng.update_proxy_mesh_warp_fast(
        vec![0.0, 0.0, 128.0, 128.0],
        3,
        3,
        make_grid(24.0, 20.0),
        "bilinear".into(),
    )
    .unwrap();

    let proxy_after = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        assert!(
            proxy.mesh_warp_base_cache.is_some(),
            "mesh_warp_base_cache must be populated for non-raster active layer"
        );
        let pdoc = proxy.session.active().expect("proxy doc").doc();
        photocraft_compose::flatten(pdoc.as_ref()).px.clone()
    };

    assert_ne!(
        proxy_before, proxy_after,
        "fast mesh warp on non-raster layer must deform proxy pixels"
    );
}

#[test]
fn test_v418_sample_loupe_patch_renders_composite_non_raster_and_transformed_layers() {
    let eng = test_engine();
    eng.new_document("v418_loupe.png".into(), 128, 128).unwrap();
    // Add a non-raster red Shape layer covering center (32..96, 32..96) over white background
    eng.create_shape_layer(
        "rect".into(),
        32.0,
        32.0,
        96.0,
        96.0,
        "#EF4444".into(),
        "#EF4444".into(),
        0.0,
        0.0,
        4,
        0.0,
    )
    .unwrap();

    // NaN/Inf coordinates must return None without panicking
    assert!(eng.sample_loupe_patch(f32::NAN, 64.0, 16.0, 48).is_none());
    assert!(eng.sample_loupe_patch(64.0, f32::INFINITY, 16.0, 48).is_none());
    assert!(eng.sample_loupe_patch(64.0, 64.0, f32::NAN, 48).is_none());

    let patch_no_sel = eng.sample_loupe_patch(64.0, 64.0, 12.0, 48).expect("loupe patch");
    let center = (24 * 48 + 24) * 4;
    let r0 = patch_no_sel.rgba[center];
    let g0 = patch_no_sel.rgba[center + 1];
    let b0 = patch_no_sel.rgba[center + 2];
    assert!(
        r0 > 200 && g0 < 110 && b0 < 110,
        "loupe must render non-raster red shape layer instead of white bg: rgb=({r0},{g0},{b0})"
    );

    // Active selection must apply blue tint inside the loupe
    eng.select_rect(32, 32, 64, 64, false, "replace".into()).unwrap();
    let patch_sel = eng.sample_loupe_patch(64.0, 64.0, 12.0, 48).expect("loupe patch with sel");
    let b1 = patch_sel.rgba[center + 2];
    assert!(
        b1 > b0 + 30,
        "active selection must add visible blue tint in loupe: before={b0}, after={b1}"
    );
}

#[test]
fn test_v418_ai_smart_erase_selection_stroke_removes_spillover_preserves_subject() {
    let eng = test_engine();
    eng.new_document("v418_ai_eraser.png".into(), 64, 64).unwrap();
    {
        let mut g = eng.core.lock();
        let aid = g.session.active().unwrap().active_layer().unwrap();
        let mut rgba = vec![0u8; 64 * 64 * 4];
        for y in 0..64 {
            for x in 0..64 {
                let idx = (y * 64 + x) * 4;
                if x < 32 {
                    // Left half: dark gray background spillover
                    rgba[idx] = 40;
                    rgba[idx + 1] = 44;
                    rgba[idx + 2] = 52;
                    rgba[idx + 3] = 255;
                } else {
                    // Right half: bright warm subject
                    rgba[idx] = 240;
                    rgba[idx + 1] = 210;
                    rgba[idx + 2] = 175;
                    rgba[idx + 3] = 255;
                }
            }
        }
        let surf = Surface::from_interleaved(PixelFormat::RGBA8, Rect::new(0, 0, 64, 64), &rgba);
        g.session
            .edit("Seed AI Eraser Doc", |doc, _| {
                if let Some(l) = doc.layer_mut(aid) {
                    l.content = LayerContent::Raster(surf.clone());
                }
                Ok(())
            })
            .unwrap();
    }

    // Open selection covering both left spillover and right subject
    eng.select_rect(4, 4, 56, 56, false, "replace".into()).unwrap();

    // AI mask: left half = 10 (background), right half = 245 (subject)
    let mut ai_mask = vec![0u8; 64 * 64];
    for y in 0..64 {
        for x in 0..64 {
            ai_mask[y * 64 + x] = if x < 32 { 10 } else { 245 };
        }
    }

    // NaN/Inf guards must reject invalid inputs
    assert!(eng
        .ai_smart_erase_selection_stroke_pro(
            vec![StrokeSample { x: f32::NAN, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 }],
            16.0,
            ai_mask.clone(),
            64,
            64,
        )
        .is_err());
    assert!(eng
        .ai_smart_erase_selection_stroke_pro(
            vec![StrokeSample { x: 16.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 }],
            f32::INFINITY,
            ai_mask.clone(),
            64,
            64,
        )
        .is_err());

    let before_past = {
        let g = eng.core.lock();
        super::super::helpers::history_past_len(&g.session)
    };

    // Brush stroke on left spillover half
    let stroke = vec![
        StrokeSample { x: 14.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 14.0, y: 44.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let bounds = eng
        .ai_smart_erase_selection_stroke_pro(stroke, 18.0, ai_mask, 64, 64)
        .unwrap();
    assert!(bounds.is_some(), "subject selection must remain after spillover erase");

    let (left_alpha, right_alpha, after_past) = {
        let g = eng.core.lock();
        let doc = g.active_document().unwrap();
        let sel = doc.selection.as_ref().unwrap();
        (
            sel.sample_channel(14, 32, 0),
            sel.sample_channel(48, 32, 0),
            super::super::helpers::history_past_len(&g.session),
        )
    };
    assert!(left_alpha < 0.05, "left spillover must be erased, got {left_alpha}");
    assert!(right_alpha > 0.9, "right subject must stay selected, got {right_alpha}");
    assert_eq!(after_past, before_past + 1, "AI smart erase must be a single undo step");

    // Single undo restores the original selection
    eng.undo().unwrap();
    let restored_left = {
        let g = eng.core.lock();
        g.active_document()
            .unwrap()
            .selection
            .as_ref()
            .unwrap()
            .sample_channel(14, 32, 0)
    };
    assert!(restored_left > 0.9, "single undo must restore erased spillover selection");
}

#[test]
fn test_v427_quick_select_fine_brush_highres_uses_1to1_local_roi_no_bleed() {
    let eng = test_engine();
    eng.new_document("QuickFineROI.png".into(), 2048, 2048).expect("new_document");
    {
        let mut g = eng.core.lock();
        let ds = g.session.active_mut().expect("active doc");
        let bg_id = ds.doc().layers[0].id;
        let bg = Arc::make_mut(ds.doc_mut()).layer_mut(bg_id).expect("bg mut");
        if let LayerContent::Raster(surf) = &mut bg.content {
            // Fill dark background #181210
            let mut dark = vec![0.0f32; 2048 * 2048 * 4];
            for px in dark.chunks_exact_mut(4) {
                px[0] = 0x18 as f32 / 255.0;
                px[1] = 0x12 as f32 / 255.0;
                px[2] = 0x10 as f32 / 255.0;
                px[3] = 1.0;
            }
            surf.write_region(Rect::new(0, 0, 2048, 2048), &dark);
            // Draw 6px x 120px bright gold strip #FACC15 at x=1021..1027, y=960..1080
            let mut gold = vec![0.0f32; 6 * 120 * 4];
            for px in gold.chunks_exact_mut(4) {
                px[0] = 0xFA as f32 / 255.0;
                px[1] = 0xCC as f32 / 255.0;
                px[2] = 0x15 as f32 / 255.0;
                px[3] = 1.0;
            }
            surf.write_region(Rect::new(1021, 960, 1027, 1080), &gold);
            // Draw a second distant gold patch at x=200..220, y=200..220
            let mut gold2 = vec![0.0f32; 20 * 20 * 4];
            for px in gold2.chunks_exact_mut(4) {
                px[0] = 0xFA as f32 / 255.0;
                px[1] = 0xCC as f32 / 255.0;
                px[2] = 0x15 as f32 / 255.0;
                px[3] = 1.0;
            }
            surf.write_region(Rect::new(200, 200, 220, 220), &gold2);
        }
    }

    let samples = vec![
        StrokeSample { x: 1024.0, y: 1000.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 1024.0, y: 1040.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let bounds = eng
        .select_quick_stroke_pro(samples, 2.0, false, true)
        .expect("select_quick_stroke_pro fine ROI");
    let b = bounds.expect("fine ROI quick select must return Some(SelectionBounds)");
    assert!(
        b.x0 >= 1018 && b.x1 <= 1030,
        "1:1 local ROI must stay tightly locked to 6px gold strip (1021..1027), got x={}..{}",
        b.x0,
        b.x1
    );

    // Distant background pixel (500, 500) must remain unselected
    let bg_sel = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        ds.doc()
            .selection
            .as_ref()
            .map(|s| s.read_region(Rect::new(500, 500, 501, 501))[0])
            .unwrap_or(0.0)
    };
    assert!(bg_sel < 0.05, "distant background pixel (500,500) must not be selected, got {bg_sel}");

    // Second additive stroke far away (210, 210) must preserve first strip selection outside its ROI
    let samples2 = vec![
        StrokeSample { x: 210.0, y: 210.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let bounds2 = eng
        .select_quick_stroke_pro(samples2, 4.0, false, true)
        .expect("second additive fine ROI stroke");
    assert!(bounds2.is_some());
    let (strip_still_selected, second_selected) = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let sel = ds.doc().selection.as_ref().expect("selection present");
        let p1 = sel.read_region(Rect::new(1024, 1020, 1025, 1021))[0];
        let p2 = sel.read_region(Rect::new(210, 210, 211, 211))[0];
        (p1, p2)
    };
    assert!(
        strip_still_selected > 0.5 && second_selected > 0.5,
        "additive ROI merge must preserve existing selection outside ROI (p1={strip_still_selected}, p2={second_selected})"
    );
}

#[test]
fn test_v427_quick_select_pinhole_closer_fills_enclosed_only() {
    let w = 9usize;
    let h = 9usize;
    let mut mask = vec![0u8; w * h];
    // Solid 5x5 selected square at (2..7, 2..7)
    for y in 2..7 {
        for x in 2..7 {
            mask[y * w + x] = 255;
        }
    }
    // Carve an isolated 1px pinhole at center (4, 4)
    mask[4 * w + 4] = 0;

    super::super::quick_select_roi::close_isolated_pinholes_gray8(w, h, &mut mask);

    assert!(
        mask[4 * w + 4] >= 128,
        "isolated enclosed 1px pinhole at (4,4) must be closed, got {}",
        mask[4 * w + 4]
    );
    // Outer boundary neighbors must NEVER expand
    assert_eq!(mask[1 * w + 4], 0, "top outer neighbor must remain 0");
    assert_eq!(mask[7 * w + 4], 0, "bottom outer neighbor must remain 0");
    assert_eq!(mask[4 * w + 1], 0, "left outer neighbor must remain 0");
    assert_eq!(mask[4 * w + 7], 0, "right outer neighbor must remain 0");
}

#[test]
fn test_v430_proxy_document_faithful_fast_path_and_fx_fallback() {
    let eng = test_engine();
    eng.new_document("v430_proxy".into(), 1024, 1024).expect("new_doc");
    eng.select_rect(128, 128, 512, 512, false, "replace".into()).expect("select rect");

    let (real_doc, active_id) = {
        let g = eng.core.lock();
        let ds = g.session.active().unwrap();
        (Arc::clone(ds.doc()), ds.active_layer())
    };
    assert!(photocraft_compose::proxy::proxy_faithful(&real_doc), "plain raster doc must be proxy_faithful");
    let (_, base_doc, scale, target_max) =
        crate::engine::proxy::build_downscaled_proxy_session(&real_doc, active_id, 512).expect("proxy fast path");
    assert_eq!(base_doc.size.width, 512, "k=2 proxy_document must produce 512px width");
    assert_eq!(target_max, 512);
    assert!((scale - 0.5).abs() < 1e-4, "scale must match real ratio: {scale}");
    assert!(
        base_doc.selection.as_ref().is_some_and(|s| !s.content_bounds().is_empty()),
        "proxy_document fast path must preserve selection"
    );

    // Add DropShadow layer effect -> proxy_faithful must become false and fall back cleanly
    eng.add_layer("WithFx".into()).expect("add layer");
    eng.core.lock().session.execute("edit.fill", json!({"contents": "color", "color": "#3366CC"})).expect("fill");
    eng.apply_layer_effect("dropShadow".into(), "#000000".into(), 12.0, 75.0, 8.0).expect("drop shadow");
    let (fx_doc, fx_aid) = {
        let g = eng.core.lock();
        let ds = g.session.active().unwrap();
        (Arc::clone(ds.doc()), ds.active_layer())
    };
    assert!(!photocraft_compose::proxy::proxy_faithful(&fx_doc), "doc with DropShadow must not be proxy_faithful");
    let (_, fx_base, fx_scale, _) =
        crate::engine::proxy::build_downscaled_proxy_session(&fx_doc, fx_aid, 512).expect("fx fallback");
    assert_eq!(fx_base.size.width, 512);
    assert!((fx_scale - 0.5).abs() < 1e-4);
}

#[test]
fn test_v430_refine_edge_view_mode_cache_hit_and_decontaminate_miss() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 96 * 96 * 4];
    for y in 0..96usize {
        for x in 0..96usize {
            let i = (y * 96 + x) * 4;
            if x >= 24 && x < 72 && y >= 24 && y < 72 {
                rgba[i] = 230; rgba[i + 1] = 60; rgba[i + 2] = 40; rgba[i + 3] = 255;
            } else {
                rgba[i] = 30; rgba[i + 1] = 40; rgba[i + 2] = 60; rgba[i + 3] = 255;
            }
        }
    }
    eng.open_rgba_bytes("refine_v430.png".into(), 96, 96, rgba).expect("open");
    eng.select_rect(20, 20, 56, 56, false, "replace".into()).expect("select");

    eng.update_proxy_refine_edge(4.0, true, 2.0, 1.0, 5.0, 0.0, true, 50.0, "selection".into(), "overlay".into())
        .expect("overlay");
    let (hash_1, ptr_1) = {
        let g = eng.core.lock();
        let c = g.cached_refine_edge.as_ref().expect("cache populated");
        (c.key_hash, Arc::as_ptr(&c.refined_doc))
    };

    // Switch overlay -> matte with identical params: must hit cache without re-running refineEdge
    eng.update_proxy_refine_edge(4.0, true, 2.0, 1.0, 5.0, 0.0, true, 50.0, "selection".into(), "matte".into())
        .expect("matte");
    let (hash_2, ptr_2) = {
        let g = eng.core.lock();
        let c = g.cached_refine_edge.as_ref().expect("cache kept");
        (c.key_hash, Arc::as_ptr(&c.refined_doc))
    };
    assert_eq!(hash_1, hash_2, "overlay -> matte must share key_hash");
    assert_eq!(ptr_1, ptr_2, "overlay -> matte must reuse cached refined_doc Arc");

    // Switch to transparent with decontaminate=true: must miss cache & recompute
    eng.update_proxy_refine_edge(4.0, true, 2.0, 1.0, 5.0, 0.0, true, 50.0, "selection".into(), "transparent".into())
        .expect("transparent");
    let hash_3 = eng.core.lock().cached_refine_edge.as_ref().expect("cache updated").key_hash;
    assert_ne!(hash_2, hash_3, "transparent + decontaminate must miss cache");

    eng.end_proxy_preview();
    assert!(eng.core.lock().cached_refine_edge.is_none(), "end_proxy_preview must clear cached_refine_edge");
}

#[test]
fn test_v4315_ai_smart_erase_fine_3px_does_not_wipe_distant_selection() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 128 * 128 * 4];
    for px in rgba.chunks_exact_mut(4) {
        px[0] = 120;
        px[1] = 124;
        px[2] = 132;
        px[3] = 255;
    }
    eng.open_rgba_bytes("v4315_fine_eraser.png".into(), 128, 128, rgba)
        .expect("open");
    eng.select_rect(4, 4, 120, 120, false, "replace".into())
        .expect("select_rect");

    // 3px fine brush stroke at (20, 64) on uniform color with no AI mask
    let stroke = vec![
        StrokeSample { x: 20.0, y: 62.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 20.0, y: 66.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let bounds = eng
        .ai_smart_erase_selection_stroke_pro(stroke, 3.0, Vec::new(), 0, 0)
        .expect("smart erase 3px");
    assert!(bounds.is_some(), "distant selection must remain intact");

    let (near_alpha, distant_alpha) = {
        let g = eng.core.lock();
        let doc = g.active_document().unwrap();
        let sel = doc.selection.as_ref().unwrap();
        (sel.sample_channel(20, 64, 0), sel.sample_channel(48, 64, 0))
    };
    assert!(near_alpha < 0.05, "stroke center must be erased, got {near_alpha}");
    assert!(
        distant_alpha > 0.95,
        "fine 3px eraser must not wipe distant selection (28px away), got {distant_alpha}"
    );
}

#[test]
fn test_v4315_quick_select_fine_3px_stops_at_crisp_vertical_edge() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 256 * 256 * 4];
    for y in 0..256usize {
        for x in 0..256usize {
            let i = (y * 256 + x) * 4;
            if x < 128 {
                rgba[i] = 28;
                rgba[i + 1] = 42;
                rgba[i + 2] = 74;
                rgba[i + 3] = 255;
            } else {
                rgba[i] = 236;
                rgba[i + 1] = 214;
                rgba[i + 2] = 172;
                rgba[i + 3] = 255;
            }
        }
    }
    eng.open_rgba_bytes("v4315_quick_edge.png".into(), 256, 256, rgba)
        .expect("open");

    let stroke = vec![
        StrokeSample { x: 118.0, y: 120.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 118.0, y: 136.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let bounds = eng
        .select_quick_stroke_pro(stroke, 3.0, false, false)
        .expect("quick select 3px");
    assert!(bounds.is_some(), "quick select must produce a non-empty selection");

    let (inside_alpha, across_edge_alpha) = {
        let g = eng.core.lock();
        let doc = g.active_document().unwrap();
        let sel = doc.selection.as_ref().unwrap();
        (sel.sample_channel(118, 128, 0), sel.sample_channel(136, 128, 0))
    };
    assert!(inside_alpha > 0.5, "painted dark side must be selected, got {inside_alpha}");
    assert!(
        across_edge_alpha < 0.05,
        "fine 3px quick select must stop at crisp vertical edge, got {across_edge_alpha}"
    );
}
