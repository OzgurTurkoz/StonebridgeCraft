use super::{test_engine, test_exec};
use std::sync::Arc;
use parking_lot::Mutex;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, LayerContent, LayerId};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::super::{EngineCore, KastamonuEngine};
use super::super::types::{CafSamplingStrokeInput, PuppetPinPoint, StrokeSample};
use super::super::helpers::{flatten_to_surface, history_past_len};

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
fn test_v07_manual_selection_paint_and_erase() {
    let eng = test_engine();
    eng.new_document("sel".into(), 128, 128).expect("new_document");
    let pts = vec![
        StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 80.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let added = eng.paint_selection_stroke(pts.clone(), 24.0, false).expect("paint add");
    assert!(added.is_some());
    let erased = eng.paint_selection_stroke(pts, 40.0, true).expect("paint erase");
    assert!(erased.is_none(), "full erase clears selection");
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
        StrokeSample { x: 10.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 20.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let sel1px = eng.paint_selection_stroke(pts, 1.0, false).expect("1px selection stroke");
    assert!(sel1px.is_some(), "1px selection stroke should select pixels");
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
fn test_puppet_warp_proxy_and_apply_succeeds() {
    let eng = KastamonuEngine::from_shared(Arc::new(Mutex::new(EngineCore::new())));
    eng.new_document("Test".into(), 128, 128).unwrap();
    let pins = vec![
        PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 32.0, src_y: 32.0, dst_x: 32.0, dst_y: 32.0 },
        PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 96.0, src_y: 32.0, dst_x: 96.0, dst_y: 32.0 },
        PuppetPinPoint { rotate_deg: None, depth: 0, src_x: 64.0, src_y: 96.0, dst_x: 78.0, dst_y: 84.0 },
    ];
    eng.begin_proxy_preview().unwrap();
    eng.update_proxy_puppet_warp_with_mesh(pins.clone(), "normal".into(), "normal".into(), 2.0, false).unwrap();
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
    eng.begin_live_stroke(StrokeSample { x: 24.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 }, "#000000".into(), false).unwrap();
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
fn test_v170_brush_dynamics_and_preset_reset() {
    let eng = test_engine();
    eng.new_document("dyn.png".into(), 64, 64).unwrap();
    eng.set_brush(16.0, 0.8, 0.9, 1.0, "#FF4422".into()).unwrap();
    eng.set_brush_dynamics(0.35, 1.2, 0.5, 0.4, 0.3).unwrap();
    eng.begin_live_stroke(StrokeSample { x: 10.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 }, "#FF4422".into(), false).unwrap();
    eng.push_live_stroke(vec![StrokeSample { x: 50.0, y: 50.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 }]).unwrap();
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
        StrokeSample { x: 16.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        20.0, 0.5, 60.0, 50.0, 50.0, 100.0, "#22CC66".into(), false,
    ).unwrap();
    eng.push_live_mixer(vec![
        StrokeSample { x: 32.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 48.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
        StrokeSample { x: 12.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        18.0, 0.8, "#22AA44".into(), "color".into(), 40.0,
    ).unwrap();
    eng.push_live_dab(vec![StrokeSample { x: 36.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 }]).unwrap();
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
            StrokeSample { x: 16.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
            16.0, 0.5, 50.0,
        ).unwrap();
        eng.push_live_dab(vec![StrokeSample { x: 32.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 }]).unwrap();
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
    eng.update_proxy_puppet_warp_with_mesh(pins.clone(), "rigid".into(), "more".into(), 4.0, false).unwrap();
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
        StrokeSample { x: 24.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 36.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 36.0, y: 36.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 24.0, y: 36.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 24.0, y: 24.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
        StrokeSample { x: 10.0, y: 10.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 40.0, y: 30.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
        StrokeSample { x: 20.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 44.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
        StrokeSample { x: 16.0, y: 16.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
        StrokeSample { x: 12.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 50.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    eng.apply_pencil_stroke(pts.clone(), 10.0, 1.0, "#FF0000".into()).unwrap();
    let info1 = eng.apply_history_brush(pts.clone(), 12.0, 0.8, 1.0).unwrap();
    assert!(info1.can_undo);
    let info2 = eng.apply_art_history_brush(pts, 10.0, 0.8, 1.0, "tightMedium".into(), 40.0, 0.0).unwrap();
    assert!(info2.can_undo);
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
        StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 46.0, y: 42.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ];
    let info = eng.apply_healing_brush(pts, 10.0, 0.7, 16.0, 16.0, false).unwrap();
    assert!(info.can_undo);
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
        StrokeSample { x: 20.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 70.0, y: 20.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 70.0, y: 70.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 20.0, y: 70.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
        StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 52.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
            StrokeSample { x: 8.0, y: 8.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
            StrokeSample { x: 20.0, y: 8.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        ],
    }];
    let info_caf = eng.apply_content_aware_fill_pro("custom".into(), "default".into(), "none".into(), false, false, false, "current".into(), strokes.clone()).unwrap();
    assert!(info_caf.can_undo);
    test_exec(&eng, "select.deselect", "{}").unwrap();
    let info_cas = eng.apply_content_aware_scale_pro(85.0, 100.0, 100.0, true, strokes).unwrap();
    assert!(info_cas.can_undo);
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
fn test_v298_symmetry_pro_radial_mandala_and_off() {
    let eng = test_engine();
    eng.new_document("sym_pro.png".into(), 128, 128).unwrap();
    assert_eq!(eng.set_symmetry_pro("vertical".into(), 64.0, 64.0, 15.0, 6).unwrap(), "vertical");
    assert_eq!(eng.set_symmetry_pro("radial".into(), 64.0, 64.0, 0.0, 6).unwrap(), "radial");
    eng.begin_live_stroke(
        StrokeSample { x: 84.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        "#FF0000".into(), false,
    ).unwrap();
    eng.push_live_stroke(vec![StrokeSample { x: 94.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 }]).unwrap();
    eng.finish_live_stroke().unwrap();

    assert_eq!(eng.set_symmetry_pro("mandala".into(), 64.0, 64.0, 30.0, 4).unwrap(), "mandala");
    eng.begin_live_stroke(
        StrokeSample { x: 80.0, y: 50.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        "#00FF00".into(), false,
    ).unwrap();
    eng.finish_live_stroke().unwrap();

    assert_eq!(eng.set_symmetry_pro("off".into(), 64.0, 64.0, 0.0, 6).unwrap(), "off");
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
        StrokeSample { x: 20.0, y: 20.0, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 80.0, y: 80.0, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
fn test_v2939_paint_eraser_restores_original_without_holes() {
    let eng = test_engine();
    eng.new_document("paint_eraser_test".into(), 120, 120).expect("new_doc");
    // Paint a bright red patch over the white background
    let _ = eng.select_rect(35, 35, 50, 50, false, "replace".into()).expect("sel");
    let _ = eng.fill_selection_pixels("#FF0000".into()).expect("fill red");
    let _ = eng.select_deselect().expect("desel");
    // Erase painted area with Paint Eraser (eraseToHistory: true)
    let stroke = vec![
        StrokeSample { x: 45.0, y: 60.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 75.0, y: 60.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
fn test_v2954_live_paint_eraser_and_flat_jpg_guard() {
    let eng = test_engine();
    eng.new_document("live_pe_test".into(), 96, 96).expect("new_doc");

    // 1. Fresh document with 0 history steps must return clear Turkish flat-JPG warning
    let sample = |x: f32, y: f32| StrokeSample { x, y, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 };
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
        vec![StrokeSample { x: 48.0, y: 48.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 }],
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
            StrokeSample { x: 24.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
            "#FF3300".into(),
            false,
        )
        .expect("begin");
        e.push_live_stroke(vec![
            StrokeSample { x: 64.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
            StrokeSample { x: 104.0, y: 64.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
    e.update_proxy_puppet_warp_with_mesh(pins, "normal".into(), "normal".into(), 2.0, false).expect("proxy puppet");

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
    e.update_proxy_puppet_warp_with_mesh(pins, "normal".into(), "normal".into(), 2.0, false).expect("proxy puppet all");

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
fn test_v340_perspective_warp_valid_quad_and_rejects_bowtie() {
    let eng = test_engine();
    eng.new_document("v340_pwarp".into(), 64, 64).expect("new_document");
    {
        let mut g = eng.core.lock();
        let tid = g.session.active().unwrap().active_layer().unwrap();
        g.session
            .edit("fill pattern", |doc, _| {
                if let Some(l) = doc.layer_mut(tid) {
                    let mut px = vec![0u8; 64 * 64 * 4];
                    for y in 0..64 {
                        for x in 0..64 {
                            let o = (y * 64 + x) * 4;
                            px[o] = if x < 32 { 230 } else { 30 };
                            px[o + 1] = if y < 32 { 200 } else { 50 };
                            px[o + 2] = 120;
                            px[o + 3] = 255;
                        }
                    }
                    let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                    l.content = LayerContent::Raster(Surface::from_interleaved(
                        fmt,
                        Rect::new(0, 0, 64, 64),
                        &px,
                    ));
                }
                Ok(())
            })
            .expect("fill pattern");
    }

    let read_rgba = || -> Vec<[f32; 4]> {
        let g = eng.core.lock();
        let ds = g.session.active().unwrap();
        let lid = ds.active_layer().unwrap();
        let mut buf = vec![[0.0f32; 4]; 64 * 64];
        ds.doc()
            .layer(lid)
            .unwrap()
            .surface()
            .unwrap()
            .read_rgba_into(Rect::new(0, 0, 64, 64), &mut buf);
        buf
    };
    let before = read_rgba();

    let src = vec![8.0, 8.0, 56.0, 8.0, 56.0, 56.0, 8.0, 56.0];
    let dst = vec![14.0, 10.0, 50.0, 12.0, 58.0, 54.0, 6.0, 56.0];
    let bowtie = vec![8.0, 8.0, 56.0, 56.0, 56.0, 8.0, 8.0, 56.0];

    let err_proxy = eng
        .update_proxy_perspective_warp_pro(src.clone(), bowtie.clone(), "none".into())
        .expect_err("bowtie proxy must fail");
    assert!(format!("{:?}", err_proxy).contains("degenerate_perspective_quad"));

    let err_apply = eng
        .apply_perspective_warp_pro(src.clone(), bowtie, "none".into())
        .expect_err("bowtie apply must fail");
    assert!(format!("{:?}", err_apply).contains("degenerate_perspective_quad"));

    eng.update_proxy_perspective_warp_pro(src.clone(), dst.clone(), "none".into())
        .expect("valid proxy perspective warp");
    eng.apply_perspective_warp_pro(src, dst, "none".into())
        .expect("valid apply perspective warp");

    let after = read_rgba();
    assert_ne!(before, after, "perspective warp must modify pixels");

    eng.undo().expect("single undo");
    let undone = read_rgba();
    assert_eq!(before, undone, "single undo must restore original pixels");
}

#[test]
fn test_v341_perspective_warp_all_layers_wysiwyg_and_single_undo() {
    let eng = test_engine();
    eng.new_document("v341_pwarp_all".into(), 64, 64).expect("new_document");
    eng.add_layer("TopOverlay".into()).expect("add TopOverlay");
    let layers = eng.get_layers().expect("layers");
    assert_eq!(layers.len(), 2);
    let lid0 = LayerId(layers[0].id);
    let lid1 = LayerId(layers[1].id);

    {
        let mut g = eng.core.lock();
        g.session
            .edit("fill two layers", |doc, _| {
                let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                for (idx, &lid) in [lid0, lid1].iter().enumerate() {
                    if let Some(l) = doc.layer_mut(lid) {
                        let mut px = vec![0u8; 64 * 64 * 4];
                        for y in 0..64 {
                            for x in 0..64 {
                                let o = (y * 64 + x) * 4;
                                if idx == 0 {
                                    px[o] = if x < 32 { 220 } else { 40 };
                                    px[o + 1] = 80;
                                    px[o + 2] = 180;
                                    px[o + 3] = 255;
                                } else {
                                    px[o] = 50;
                                    px[o + 1] = if y < 32 { 230 } else { 30 };
                                    px[o + 2] = 90;
                                    px[o + 3] = 255;
                                }
                            }
                        }
                        l.content = LayerContent::Raster(Surface::from_interleaved(
                            fmt,
                            Rect::new(0, 0, 64, 64),
                            &px,
                        ));
                    }
                }
                Ok(())
            })
            .expect("fill two layers");
    }

    let read_layer = |lid: LayerId| -> Vec<[f32; 4]> {
        let g = eng.core.lock();
        let ds = g.session.active().unwrap();
        let mut buf = vec![[0.0f32; 4]; 64 * 64];
        ds.doc()
            .layer(lid)
            .unwrap()
            .surface()
            .unwrap()
            .read_rgba_into(Rect::new(0, 0, 64, 64), &mut buf);
        buf
    };
    let orig0 = read_layer(lid0);
    let orig1 = read_layer(lid1);

    eng.set_effect_target_all_layers(true).expect("set all layers");
    let src = vec![8.0, 8.0, 56.0, 8.0, 56.0, 56.0, 8.0, 56.0];
    let dst = vec![14.0, 10.0, 50.0, 12.0, 58.0, 54.0, 6.0, 56.0];

    eng.update_proxy_perspective_warp_pro(src.clone(), dst.clone(), "none".into())
        .expect("proxy all-layers perspective warp");
    eng.apply_perspective_warp_pro(src, dst, "none".into())
        .expect("apply all-layers perspective warp");

    assert_ne!(read_layer(lid0), orig0, "bottom layer must be warped when all-layers is enabled");
    assert_ne!(read_layer(lid1), orig1, "top layer must be warped when all-layers is enabled");

    eng.undo().expect("single atomic undo");
    assert_eq!(read_layer(lid0), orig0, "single undo must restore bottom layer");
    assert_eq!(read_layer(lid1), orig1, "single undo must restore top layer");
}

#[test]
fn test_v415_puppet_warp_with_mesh_single_pass_sync_single_and_all_layers() {
    let eng = test_engine();
    eng.new_document("V415PuppetSync".into(), 128, 128).unwrap();

    let layers1 = eng.add_layer("L1".into()).unwrap();
    let l1_id = layers1.iter().find(|l| l.name == "L1").expect("L1").id;
    eng.select_rect(16, 16, 48, 48, false, "replace".into())
        .unwrap();
    eng.fill_selection_pixels("#FF0000".into()).unwrap();

    let layers2 = eng.add_layer("L2".into()).unwrap();
    let l2_id = layers2.iter().find(|l| l.name == "L2").expect("L2").id;
    eng.select_rect(32, 32, 64, 64, false, "replace".into())
        .unwrap();
    eng.fill_selection_pixels("#00AAFF".into()).unwrap();
    eng.select_deselect().unwrap();
    eng.select_layer(l2_id).unwrap();
    let _ = l1_id;

    let mean_x = |segs: &[f32]| -> f64 {
        let mut sum = 0.0f64;
        let mut cnt = 0usize;
        for chunk in segs.chunks_exact(4) {
            sum += chunk[0] as f64 + chunk[2] as f64;
            cnt += 2;
        }
        sum / (cnt.max(1) as f64)
    };

    for all_layers in [false, true] {
        eng.set_effect_target_all_layers(all_layers).unwrap();
        let rest_pins = vec![
            PuppetPinPoint {
                src_x: 40.0,
                src_y: 48.0,
                dst_x: 40.0,
                dst_y: 48.0,
                rotate_deg: None,
                depth: 0,
            },
            PuppetPinPoint {
                src_x: 80.0,
                src_y: 72.0,
                dst_x: 80.0,
                dst_y: 72.0,
                rotate_deg: None,
                depth: 0,
            },
        ];
        let segs_rest = eng
            .update_proxy_puppet_warp_with_mesh(
                rest_pins,
                "normal".into(),
                "normal".into(),
                2.0,
                true,
            )
            .unwrap();
        assert!(!segs_rest.is_empty(), "rest mesh segments must not be empty (all_layers={all_layers})");
        assert_eq!(segs_rest.len() % 4, 0, "segments length must be multiple of 4");
        assert!(segs_rest.iter().all(|v| v.is_finite()), "all rest mesh values must be finite");
        let proxy_before = {
            let g = eng.core.lock();
            let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
            photocraft_compose::flatten(pdoc.as_ref()).px.clone()
        };

        let moved_pins = vec![
            PuppetPinPoint {
                src_x: 40.0,
                src_y: 48.0,
                dst_x: 40.0,
                dst_y: 48.0,
                rotate_deg: None,
                depth: 0,
            },
            PuppetPinPoint {
                src_x: 80.0,
                src_y: 72.0,
                dst_x: 104.0,
                dst_y: 72.0,
                rotate_deg: None,
                depth: 0,
            },
        ];
        let segs_moved = eng
            .update_proxy_puppet_warp_with_mesh(
                moved_pins,
                "normal".into(),
                "normal".into(),
                2.0,
                true,
            )
            .unwrap();
        assert!(!segs_moved.is_empty(), "deformed mesh segments must not be empty");
        assert_eq!(segs_moved.len() % 4, 0);
        assert!(segs_moved.iter().all(|v| v.is_finite()));
        assert!(
            mean_x(&segs_moved) > mean_x(&segs_rest) + 1.0,
            "dragging pin +24px right must shift mesh mean X positively (all_layers={all_layers}): rest={} moved={}",
            mean_x(&segs_rest),
            mean_x(&segs_moved)
        );
        let proxy_after = {
            let g = eng.core.lock();
            let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
            photocraft_compose::flatten(pdoc.as_ref()).px.clone()
        };
        assert_ne!(
            proxy_before, proxy_after,
            "proxy pixels must deform in the same pass as mesh segments (all_layers={all_layers})"
        );
    }
}

#[test]
fn test_v416_puppet_warp_rejects_non_finite_pin_coords() {
    let eng = test_engine();
    eng.new_document("v416_puppet_nan.png".into(), 64, 64).unwrap();
    eng.begin_proxy_preview().unwrap();

    let cases = [
        vec![PuppetPinPoint {
            src_x: f32::NAN,
            src_y: 32.0,
            dst_x: 32.0,
            dst_y: 32.0,
            rotate_deg: None,
            depth: 0,
        }],
        vec![PuppetPinPoint {
            src_x: 32.0,
            src_y: 32.0,
            dst_x: 32.0,
            dst_y: f32::INFINITY,
            rotate_deg: None,
            depth: 0,
        }],
        vec![PuppetPinPoint {
            src_x: 32.0,
            src_y: 32.0,
            dst_x: 32.0,
            dst_y: 32.0,
            rotate_deg: Some(f32::NAN),
            depth: 0,
        }],
    ];

    for (idx, pins) in cases.into_iter().enumerate() {
        assert!(
            eng.update_proxy_puppet_warp_with_mesh(
                pins.clone(),
                "normal".into(),
                "normal".into(),
                2.0,
                true,
            )
            .is_err(),
            "update_proxy_puppet_warp_with_mesh must reject non-finite pin case #{idx}"
        );
        assert!(
            eng.get_puppet_mesh_segments(pins, "normal".into(), "normal".into(), 2.0)
                .is_err(),
            "get_puppet_mesh_segments must reject non-finite pin case #{idx}"
        );
    }
}

#[test]
fn test_v417_liquify_and_puppet_respect_high_proxy_quality_1280() {
    let eng = test_engine();
    eng.new_document("v417_hi_res.png".into(), 1600, 1200).unwrap();
    eng.set_proxy_quality(1280);

    for all_layers in [false, true] {
        eng.set_effect_target_all_layers(all_layers).unwrap();
        eng.begin_liquify_session().unwrap();
        {
            let g = eng.core.lock();
            let live = g.live_liquify.as_ref().expect("live liquify active");
            assert_eq!(
                live.proxy.w, 1280,
                "liquify proxy width must be 1280 (all_layers={all_layers})"
            );
            assert_eq!(
                live.proxy.h, 960,
                "liquify proxy height must be 960 (all_layers={all_layers})"
            );
        }
        eng.cancel_liquify_session();
    }

    let pins = vec![
        PuppetPinPoint {
            src_x: 400.0,
            src_y: 600.0,
            dst_x: 400.0,
            dst_y: 600.0,
            rotate_deg: None,
            depth: 0,
        },
        PuppetPinPoint {
            src_x: 1200.0,
            src_y: 600.0,
            dst_x: 1240.0,
            dst_y: 600.0,
            rotate_deg: None,
            depth: 0,
        },
    ];
    let segs = eng
        .update_proxy_puppet_warp_with_mesh(pins, "normal".into(), "normal".into(), 2.0, true)
        .unwrap();
    assert!(!segs.is_empty());
    let g = eng.core.lock();
    let proxy = g.proxy_preview.as_ref().expect("puppet proxy active");
    assert!(
        proxy.base_doc.size.width == 800 && proxy.base_doc.size.width <= 1280,
        "puppet warp proxy base_doc width must be 800 (div_ceil k=2 <= 1280) under High quality, got {}",
        proxy.base_doc.size.width
    );
}

#[test]
fn test_v423_perspective_warp_mutates_pixels_when_dst_differs() {
    let eng = test_engine();
    eng.new_document("v423_pw_mutate".into(), 64, 64).expect("new_document");
    {
        let mut g = eng.core.lock();
        let ds = g.session.active_mut().expect("active doc");
        let lid = ds.active_layer().expect("active layer");
        let layer = Arc::make_mut(ds.doc_mut()).layer_mut(lid).expect("layer mut");
        if let LayerContent::Raster(surf) = &mut layer.content {
            let mut buf = vec![0.0f32; 64 * 64 * 4];
            for y in 0..64 {
                for x in 0..64 {
                    let i = (y * 64 + x) * 4;
                    let on = ((x / 8) + (y / 8)) % 2 == 0;
                    buf[i] = if on { 1.0 } else { 0.1 };
                    buf[i + 1] = if on { 0.2 } else { 0.9 };
                    buf[i + 2] = if on { 0.1 } else { 0.3 };
                    buf[i + 3] = 1.0;
                }
            }
            surf.write_region(Rect::new(0, 0, 64, 64), &buf);
        }
    }
    let before = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        photocraft_compose::flatten(ds.doc()).px.clone()
    };
    let src = vec![8.0, 8.0, 56.0, 8.0, 56.0, 56.0, 8.0, 56.0];
    let dst = vec![16.0, 4.0, 48.0, 12.0, 60.0, 54.0, 4.0, 60.0];
    eng.apply_perspective_warp_pro(src, dst, "none".into())
        .expect("apply_perspective_warp_pro");
    let after = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        photocraft_compose::flatten(ds.doc()).px.clone()
    };
    let changed = before
        .iter()
        .zip(after.iter())
        .filter(|(a, b)| (a[0] - b[0]).abs() > 0.05 || (a[1] - b[1]).abs() > 0.05)
        .count();
    assert!(
        changed > 200,
        "perspective warp with dst != src must visibly mutate pixels (changed={changed})"
    );
}


#[test]
fn test_v429_puppet_cache_hit_warmstart_and_non_raster_layer() {
    let eng = test_engine();
    eng.new_document("v429_puppet".into(), 128, 128).expect("new_doc");
    // Non-raster Shape layer (DUVAR-4A)
    eng.create_shape_layer(
        "rectangle".into(),
        24.0,
        24.0,
        80.0,
        80.0,
        "#3B82F6".into(),
        "#1E3A8A".into(),
        2.0,
        0.0,
        4,
        0.0,
    )
    .expect("create shape");

    let pins_a = vec![
        PuppetPinPoint { src_x: 40.0, src_y: 40.0, dst_x: 40.0, dst_y: 40.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 88.0, src_y: 88.0, dst_x: 96.0, dst_y: 84.0, rotate_deg: None, depth: 0 },
    ];
    let segs_a = eng
        .update_proxy_puppet_warp_with_mesh(pins_a, "normal".into(), "normal".into(), 2.0, true)
        .expect("puppet frame 1");
    assert!(!segs_a.is_empty(), "non-raster shape layer must produce puppet mesh segments");
    assert!(segs_a.iter().all(|v| v.is_finite()), "frame 1 segments must be finite");

    let cached_key_1 = {
        let g = eng.core.lock();
        let c = g.cached_puppet.as_ref().expect("cached_puppet must be populated");
        assert!(c.last_deformed.is_some(), "warm-start state must be stored after frame 1");
        c.key.clone()
    };

    // Frame 2 with same pin_src -> cache hit + warm-start
    let pins_b = vec![
        PuppetPinPoint { src_x: 40.0, src_y: 40.0, dst_x: 40.0, dst_y: 40.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 88.0, src_y: 88.0, dst_x: 102.0, dst_y: 80.0, rotate_deg: None, depth: 0 },
    ];
    let segs_b = eng
        .update_proxy_puppet_warp_with_mesh(pins_b, "normal".into(), "normal".into(), 2.0, true)
        .expect("puppet frame 2");
    assert!(segs_b.iter().all(|v| v.is_finite()), "frame 2 segments must be finite");
    {
        let g = eng.core.lock();
        let c = g.cached_puppet.as_ref().expect("cached_puppet must stay populated");
        assert_eq!(c.key, cached_key_1, "frame 2 must hit cached solver key");
    }

    // NaN pin must be rejected before poisoning cache (DUVAR-4C)
    let bad_pins = vec![
        PuppetPinPoint { src_x: f32::NAN, src_y: 40.0, dst_x: 40.0, dst_y: 40.0, rotate_deg: None, depth: 0 },
    ];
    assert!(
        eng.update_proxy_puppet_warp_with_mesh(bad_pins, "normal".into(), "normal".into(), 2.0, false).is_err(),
        "NaN pin must be rejected"
    );

    // all_layers = true must leave single composite layer (no ghost underneath, DUVAR-4B)
    eng.set_effect_target_all_layers(true).expect("all_layers=true");
    let pins_all = vec![
        PuppetPinPoint { src_x: 40.0, src_y: 40.0, dst_x: 40.0, dst_y: 40.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 88.0, src_y: 88.0, dst_x: 94.0, dst_y: 90.0, rotate_deg: None, depth: 0 },
    ];
    eng.update_proxy_puppet_warp_with_mesh(pins_all, "normal".into(), "normal".into(), 2.0, false)
        .expect("all_layers puppet");
    {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        assert_eq!(pdoc.layers.len(), 1, "all_layers proxy must replace layers with 1 composite (no ghost)");
    }

    // Closing proxy must clear cached_puppet (DUVAR-4E)
    eng.end_proxy_preview();
    assert!(eng.core.lock().cached_puppet.is_none(), "end_proxy_preview must clear cached_puppet");
}

#[test]
fn test_v429_live_paint_eraser_active_document_visibility_and_undo() {
    let eng = test_engine();
    eng.new_document("v429_live_pe".into(), 96, 96).expect("new_doc");
    // Paint red stroke
    let pts_json = json!([[16.0, 48.0], [48.0, 48.0], [80.0, 48.0]]).to_string();
    eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 24.0, "#EF4444".into())
        .expect("seed stroke");

    let sample = |x: f32, y: f32| StrokeSample { x, y, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 };
    let before_doc = eng.core.lock().active_document().expect("before doc");
    let before_px = photocraft_compose::flatten(before_doc.as_ref()).into_px();
    let past_before = history_past_len(&eng.core.lock().session);

    // Begin + push live paint eraser -> active_document() must reflect erased pixels IMMEDIATELY (DUVAR-13A)
    eng.begin_live_paint_eraser(sample(36.0, 48.0), 32.0, 1.0, 1.0).expect("begin");
    eng.push_live_paint_eraser(vec![sample(48.0, 48.0), sample(60.0, 48.0)]).expect("push");
    let mid_doc = eng.core.lock().active_document().expect("mid doc");
    let mid_px = photocraft_compose::flatten(mid_doc.as_ref()).into_px();
    assert_ne!(before_px, mid_px, "active_document() must show live erased pixels before finger-up");

    // Cancel must restore original pixels and leave history clean
    eng.cancel_live_paint_eraser();
    let after_cancel_doc = eng.core.lock().active_document().expect("after cancel doc");
    let after_cancel_px = photocraft_compose::flatten(after_cancel_doc.as_ref()).into_px();
    assert_eq!(before_px, after_cancel_px, "cancel must restore pre-eraser pixels");
    assert_eq!(history_past_len(&eng.core.lock().session), past_before, "cancel must not add history step");

    // Now begin + push + finish -> single atomic undo step
    eng.begin_live_paint_eraser(sample(36.0, 48.0), 32.0, 1.0, 1.0).expect("begin 2");
    eng.push_live_paint_eraser(vec![sample(48.0, 48.0), sample(60.0, 48.0)]).expect("push 2");
    eng.finish_live_paint_eraser().expect("finish");
    assert_eq!(history_past_len(&eng.core.lock().session), past_before + 1, "finish must add exactly 1 undo step");
    let after_finish_px = photocraft_compose::flatten(eng.core.lock().active_document().unwrap().as_ref()).into_px();
    assert_ne!(before_px, after_finish_px, "finish must commit erased pixels");
}

#[test]
fn test_v4210_live_paint_eraser_cleared_on_undo_and_new_document() {
    let eng = test_engine();
    eng.new_document("v4210_live_pe_reset".into(), 96, 96).expect("new_doc");
    let pts_json = json!([[16.0, 48.0], [48.0, 48.0], [80.0, 48.0]]).to_string();
    eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 24.0, "#EF4444".into())
        .expect("seed stroke");

    let before_stroke_px = {
        let tmp_eng = test_engine();
        tmp_eng.new_document("ref".into(), 96, 96).expect("ref");
        let d = tmp_eng.core.lock().active_document().expect("ref doc");
        photocraft_compose::flatten(d.as_ref()).into_px()
    };

    let sample = |x: f32, y: f32| StrokeSample { x, y, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 };

    // 1) Start live paint eraser without finish/cancel, then call undo()
    eng.begin_live_paint_eraser(sample(36.0, 48.0), 32.0, 1.0, 1.0).expect("begin 1");
    eng.push_live_paint_eraser(vec![sample(48.0, 48.0), sample(60.0, 48.0)]).expect("push 1");
    assert!(eng.core.lock().live_paint_eraser.is_some(), "live_paint_eraser must be active");

    eng.undo().expect("undo while live_paint_eraser active");
    {
        let g = eng.core.lock();
        assert!(g.live_paint_eraser.is_none(), "undo() must clear live_paint_eraser");
        let active_doc = g.active_document().expect("active doc after undo");
        let after_undo_px = photocraft_compose::flatten(active_doc.as_ref()).into_px();
        assert_eq!(after_undo_px, before_stroke_px, "active_document() must reflect undone doc, not stale live snapshot");
    }

    // 2) Re-apply stroke via redo(), start live paint eraser without finish/cancel, then call new_document()
    eng.redo().expect("redo stroke before begin 2");
    eng.begin_live_paint_eraser(sample(32.0, 32.0), 24.0, 1.0, 1.0).expect("begin 2");
    eng.push_live_paint_eraser(vec![sample(48.0, 48.0)]).expect("push 2");
    assert!(eng.core.lock().live_paint_eraser.is_some(), "live_paint_eraser must be active before new_document");

    eng.new_document("v4210_fresh".into(), 128, 64).expect("new_document");
    {
        let g = eng.core.lock();
        assert!(g.live_paint_eraser.is_none(), "new_document() must clear live_paint_eraser");
        let active_doc = g.active_document().expect("active doc after new_document");
        assert_eq!((active_doc.size.width, active_doc.size.height), (128, 64), "active_document() must return new document dimensions");
    }
}

#[test]
fn test_v430_liquify_arc_document_zero_clone_and_dirty_sync() {
    let eng = test_engine();
    eng.new_document("v430_liq_arc".into(), 64, 64).expect("new_doc");
    eng.core.lock().session.execute("edit.fill", json!({"contents": "color", "color": "#4488CC"})).expect("fill");
    eng.begin_liquify_session().expect("begin liquify");

    let (doc_a, _) = eng.core.lock().active_document_and_display_size().expect("frame 1");
    let (doc_b, _) = eng.core.lock().active_document_and_display_size().expect("frame 2");
    assert!(Arc::ptr_eq(&doc_a, &doc_b), "idle 60 FPS Liquify frames must return identical Arc pointer (zero clone)");

    eng.liquify_stroke_begin("forward_warp".into(), 24.0, 90.0, 80.0, 20.0, 32.0).expect("stroke begin");
    eng.liquify_stroke_move(44.0, 32.0).expect("stroke move");
    eng.liquify_stroke_end();
    let (doc_c, _) = eng.core.lock().active_document_and_display_size().expect("frame 3");
    assert!(!Arc::ptr_eq(&doc_a, &doc_c), "stroke dirty sync must trigger Arc::make_mut CoW");
    eng.cancel_liquify_session();
}

#[test]
fn test_v430_live_retouch_healing_brush_and_spot_heal_guard() {
    let eng = test_engine();
    eng.new_document("v430_retouch".into(), 64, 64).expect("new_doc");
    eng.core.lock().session.execute("edit.fill", json!({"contents": "color", "color": "#8899AA"})).expect("fill");
    let sample = StrokeSample { x: 32.0, y: 32.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 };

    // 1) spotHealing must be rejected by LiveRetouch guard (DUVAR-14A)
    let spot_res = eng.begin_live_retouch_cmd("paint.spotHealing", json!({ "size": 16.0 }), sample.clone());
    assert!(spot_res.is_err(), "LiveRetouch must never accept paint.spotHealing");

    // 2) Mark bottom raster layer as pixel-locked Background, start live healingBrush -> must succeed & restore lock on cancel (DUVAR-14C)
    let bg_id = eng.get_layers().unwrap()[0].id;
    {
        let mut g = eng.core.lock();
        if let Some(ds) = g.session.active_mut() {
            let doc = Arc::make_mut(ds.doc_mut());
            if let Some(bg) = doc.layers.first_mut() {
                bg.locks = Default::default();
                bg.locks.transparency = true;
                bg.locks.position = true;
                bg.locks.pixels = true;
            }
        }
    }
    assert!(eng.core.lock().session.active().unwrap().doc().background().is_some(), "doc must have background layer");
    assert!(eng.core.lock().session.active().unwrap().doc().layer(LayerId(bg_id)).unwrap().locks.pixels, "bg must start pixel-locked");
    eng.begin_live_retouch_cmd(
        "paint.healingBrush",
        json!({ "source": [16.0, 16.0], "size": 16.0, "hardness": 80.0, "aligned": true, "sampleLayer": "current" }),
        sample.clone(),
    ).expect("live healingBrush");
    assert!(eng.core.lock().live_clone.is_some(), "live_clone must hold active LiveRetouch session");
    eng.cancel_live_clone();
    assert!(eng.core.lock().live_clone.is_none());
    let locked_after = eng.core.lock().session.active().unwrap().doc().layer(LayerId(bg_id)).unwrap().locks.pixels;
    assert!(locked_after, "cancel must restore pixel lock");

    // 3) clear_all_live_sessions must clear active live_clone
    eng.begin_live_retouch_cmd(
        "paint.healingBrush",
        json!({ "source": [16.0, 16.0], "size": 16.0, "hardness": 80.0, "aligned": true, "sampleLayer": "current" }),
        sample.clone(),
    ).expect("live healingBrush 2");
    eng.core.lock().clear_all_live_sessions();
    assert!(eng.core.lock().live_clone.is_none(), "clear_all_live_sessions must clear live retouch");

    // 4) v4.3.1 end-to-end: begin_live_retouch_cmd("paint.healingBrush") -> push_live_clone -> finish_live_clone -> undo()
    // Paint a contrasting source patch at (8..24, 8..24) while keeping background pixel-locked
    {
        let mut g = eng.core.lock();
        if let Some(ds) = g.session.active_mut() {
            let doc = Arc::make_mut(ds.doc_mut());
            if let Some(bg) = doc.layers.first_mut() {
                let mut px = vec![0u8; 64 * 64 * 4];
                for y in 0..64usize {
                    for x in 0..64usize {
                        let o = (y * 64 + x) * 4;
                        if (8..24).contains(&x) && (8..24).contains(&y) {
                            px[o] = 240; px[o + 1] = 40; px[o + 2] = 40; px[o + 3] = 255;
                        } else {
                            px[o] = 136; px[o + 1] = 153; px[o + 2] = 170; px[o + 3] = 255;
                        }
                    }
                }
                bg.content = LayerContent::Raster(Surface::from_interleaved(
                    PixelFormat::RGBA8,
                    Rect::new(0, 0, 64, 64),
                    &px,
                ));
                bg.locks.pixels = true;
            }
        }
    }
    let before_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.session.active().unwrap().doc()).into_px()
    };
    eng.begin_live_retouch_cmd(
        "paint.healingBrush",
        json!({ "source": [16.0, 16.0], "size": 16.0, "hardness": 80.0, "aligned": true, "sampleLayer": "current" }),
        StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ).expect("live healingBrush commit start");
    eng.push_live_clone(vec![
        StrokeSample { x: 42.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 46.0, y: 42.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
    ]).expect("push_live_clone");
    let info_after = eng.finish_live_clone().expect("finish_live_clone healingBrush must succeed");
    assert!(info_after.can_undo, "committed healingBrush must be undoable");
    let after_px = {
        let g = eng.core.lock();
        assert!(
            g.session.active().unwrap().doc().layer(LayerId(bg_id)).unwrap().locks.pixels,
            "finish_live_clone must restore pixel lock"
        );
        photocraft_compose::flatten(g.session.active().unwrap().doc()).into_px()
    };
    assert_ne!(before_px, after_px, "finish_live_clone healingBrush must modify target pixels");

    eng.undo().expect("single undo must revert healingBrush cleanly");
    let undone_px = {
        let g = eng.core.lock();
        assert!(
            g.session.active().unwrap().doc().layer(LayerId(bg_id)).unwrap().locks.pixels,
            "undo after healingBrush must preserve pixel lock"
        );
        photocraft_compose::flatten(g.session.active().unwrap().doc()).into_px()
    };
    assert_eq!(before_px, undone_px, "single undo must cleanly restore pre-healingBrush pixels");
}

#[test]
fn test_v435_puppet_cache_hit_inplace_history_bounded_and_preserves_proxy_base() {
    let eng = test_engine();
    eng.new_document("v435_puppet_60fps.png".into(), 128, 128).expect("new_doc");
    eng.core
        .lock()
        .session
        .execute("edit.fill", json!({"contents": "color", "color": "#4477AA"}))
        .expect("fill");
    eng.begin_proxy_preview().expect("begin_proxy_preview");

    let mut first_target_id = None;
    for step in 1..=20 {
        let dx = step as f32 * 0.8;
        let pins = vec![
            PuppetPinPoint { src_x: 32.0, src_y: 32.0, dst_x: 32.0, dst_y: 32.0, rotate_deg: None, depth: 0 },
            PuppetPinPoint { src_x: 96.0, src_y: 96.0, dst_x: 96.0 + dx, dst_y: 96.0 - dx * 0.5, rotate_deg: None, depth: 0 },
        ];
        let segs = eng
            .update_proxy_puppet_warp_with_mesh(pins, "normal".into(), "normal".into(), 2.0, true)
            .expect("update_proxy_puppet_warp_with_mesh");
        assert!(!segs.is_empty(), "frame {step} must return mesh segments");
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        let past_len = proxy.session.active().expect("proxy active doc").history.past_len();
        assert!(
            past_len <= 1,
            "60 FPS puppet cache hit must keep proxy history bounded (past_len={past_len} on frame {step})"
        );
        assert!(
            g.cached_proxy_base.is_some(),
            "mark_proxy_frame_dirty must preserve cached_proxy_base on frame {step}"
        );
        let cached = g.cached_puppet.as_ref().expect("cached_puppet must stay populated");
        assert!(cached.proxy_target_layer_id.is_some(), "proxy_target_layer_id must be cached");
        if step == 1 {
            first_target_id = cached.proxy_target_layer_id;
        } else {
            assert_eq!(
                cached.proxy_target_layer_id, first_target_id,
                "cache hit must reuse the same proxy_target_layer_id in place"
            );
        }
    }
    eng.end_proxy_preview();
}

#[test]
fn test_v435_puppet_reset_to_unchanged_pins_restores_base_pixels() {
    let eng = test_engine();
    eng.new_document("v435_puppet_reset.png".into(), 128, 128).expect("new_doc");
    eng.select_rect(24, 24, 80, 80, false, "replace".into()).expect("select_rect");
    eng.fill_selection_pixels("#E63946".into()).expect("fill_selection_pixels");
    eng.select_deselect().expect("deselect");
    eng.begin_proxy_preview().expect("begin_proxy_preview");

    let base_pins = vec![
        PuppetPinPoint { src_x: 40.0, src_y: 40.0, dst_x: 40.0, dst_y: 40.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 88.0, src_y: 88.0, dst_x: 88.0, dst_y: 88.0, rotate_deg: None, depth: 0 },
    ];
    eng.update_proxy_puppet_warp_with_mesh(base_pins.clone(), "normal".into(), "normal".into(), 2.0, false)
        .expect("identity frame");
    let baseline_px = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        photocraft_compose::flatten(proxy.session.active().expect("proxy doc").doc()).into_px()
    };

    // Drag pin far away so proxy pixels visibly deform
    let moved_pins = vec![
        PuppetPinPoint { src_x: 40.0, src_y: 40.0, dst_x: 40.0, dst_y: 40.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 88.0, src_y: 88.0, dst_x: 112.0, dst_y: 64.0, rotate_deg: None, depth: 0 },
    ];
    eng.update_proxy_puppet_warp_with_mesh(moved_pins, "normal".into(), "normal".into(), 2.0, false)
        .expect("warped frame");
    let warped_px = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        photocraft_compose::flatten(proxy.session.active().expect("proxy doc").doc()).into_px()
    };
    assert_ne!(baseline_px, warped_px, "dragging pin must deform proxy pixels");

    // Drag pin back to exact src position (cache hit + !any_changed) -> must NOT stay frozen
    eng.update_proxy_puppet_warp_with_mesh(base_pins, "normal".into(), "normal".into(), 2.0, false)
        .expect("reset to src frame");
    let restored_px = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        photocraft_compose::flatten(proxy.session.active().expect("proxy doc").doc()).into_px()
    };
    assert_eq!(baseline_px, restored_px, "returning pins to src must restore clean base pixels");

    // Also test deleting all pins (empty vec) after another warp
    let moved_again = vec![
        PuppetPinPoint { src_x: 40.0, src_y: 40.0, dst_x: 40.0, dst_y: 40.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 88.0, src_y: 88.0, dst_x: 108.0, dst_y: 72.0, rotate_deg: None, depth: 0 },
    ];
    eng.update_proxy_puppet_warp_with_mesh(moved_again, "normal".into(), "normal".into(), 2.0, false)
        .expect("warped frame 2");
    eng.update_proxy_puppet_warp_with_mesh(vec![], "normal".into(), "normal".into(), 2.0, false)
        .expect("empty pins frame");
    let restored_empty_px = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        photocraft_compose::flatten(proxy.session.active().expect("proxy doc").doc()).into_px()
    };
    assert_eq!(baseline_px, restored_empty_px, "deleting all pins must restore clean base pixels");
    eng.end_proxy_preview();
}

#[test]
fn test_v435_puppet_apply_single_undo_step_restores_original() {
    let eng = test_engine();
    eng.new_document("v435_puppet_undo.png".into(), 128, 128).expect("new_doc");
    eng.select_rect(24, 24, 80, 80, false, "replace".into()).expect("select_rect");
    eng.fill_selection_pixels("#2A9D8F".into()).expect("fill_selection_pixels");
    eng.select_deselect().expect("deselect");

    let before_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.session.active().expect("doc").doc()).into_px()
    };

    let pins = vec![
        PuppetPinPoint { src_x: 40.0, src_y: 40.0, dst_x: 40.0, dst_y: 40.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 88.0, src_y: 88.0, dst_x: 110.0, dst_y: 66.0, rotate_deg: None, depth: 0 },
    ];
    eng.begin_proxy_preview().expect("begin_proxy_preview");
    eng.update_proxy_puppet_warp_with_mesh(pins.clone(), "normal".into(), "normal".into(), 2.0, true)
        .expect("update_proxy_puppet_warp_with_mesh");

    let info_after = eng
        .apply_puppet_warp(pins, "normal".into(), "normal".into(), 2.0)
        .expect("apply_puppet_warp");
    assert!(info_after.can_undo, "apply_puppet_warp must record an undoable step");
    {
        let g = eng.core.lock();
        assert!(g.proxy_preview.is_none(), "apply_puppet_warp must clear proxy_preview");
    }
    let after_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.session.active().expect("doc").doc()).into_px()
    };
    assert_ne!(before_px, after_px, "apply_puppet_warp must modify document pixels");

    eng.undo().expect("single undo must revert puppet warp");
    let undone_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.session.active().expect("doc").doc()).into_px()
    };
    assert_eq!(before_px, undone_px, "single undo must restore exact original pixels");
}

#[test]
fn test_v436_puppet_warp_bakes_smart_object_survives_transform_and_single_undo() {
    let e = test_engine();
    e.new_document("v436_puppet_bake_so".into(), 64, 64).expect("new_doc");
    e.add_layer("GreenSO".into()).expect("add layer");
    let so_id = {
        let mut g = e.core.lock();
        let tid = g.session.active().expect("doc").active_layer().expect("active");
        g.session
            .edit("fill green square", |doc, _| {
                if let Some(l) = doc.layer_mut(tid) {
                    let mut px = vec![0u8; 64 * 64 * 4];
                    for y in 16..44 {
                        for x in 16..44 {
                            let o = (y * 64 + x) * 4;
                            px[o] = 0;
                            px[o + 1] = 255;
                            px[o + 2] = 0;
                            px[o + 3] = 255;
                        }
                    }
                    let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                    l.content = LayerContent::Raster(Surface::from_interleaved(
                        fmt,
                        Rect::new(0, 0, 64, 64),
                        &px,
                    ));
                }
                Ok(())
            })
            .expect("fill green square");
        g.session
            .execute("layer.smartObjects.convertToSmartObject", json!({}))
            .expect("convert SO");
        g.session.active().expect("doc").active_layer().expect("so active").0
    };
    e.select_layer(so_id).expect("select SO");
    e.set_effect_target_all_layers(false).expect("single mode");

    let pins = vec![
        PuppetPinPoint { src_x: 22.0, src_y: 30.0, dst_x: 22.0, dst_y: 30.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 38.0, src_y: 30.0, dst_x: 52.0, dst_y: 30.0, rotate_deg: None, depth: 0 },
    ];
    e.apply_puppet_warp(pins, "normal".into(), "normal".into(), 2.0)
        .expect("apply_puppet_warp on Smart Object");

    // Assert 1: active layer is now baked Raster (no live SmartFilter::PuppetWarp left behind)
    {
        let g = e.core.lock();
        let ds = g.session.active().expect("doc");
        let aid = ds.active_layer().expect("active layer");
        let layer = ds.doc().layer(aid).expect("layer");
        assert!(
            matches!(layer.content, LayerContent::Raster(_)),
            "apply_puppet_warp must rasterize and bake Smart Object into Raster pixels"
        );
    }

    // Assert 2: follow-up transform (scale + rotate) succeeds and leaves non-empty content
    e.transform_active_layer(2.0, -2.0, 120.0, 15.0)
        .expect("transform_active_layer after baked puppet warp");
    {
        let g = e.core.lock();
        let flat = photocraft_compose::flatten(g.session.active().expect("doc").doc());
        let green_count = flat.px.iter().filter(|p| p[1] > 0.5 && p[3] > 0.5).count();
        assert!(
            green_count > 50,
            "transformed layer after baked puppet warp must not be empty/corrupted (green_count={green_count})"
        );
    }

    // Assert 3: 1st undo reverts transform (still baked Raster); 2nd undo reverts Kukla Bükme in one step back to Smart Object
    e.undo().expect("undo 1 (transform)");
    {
        let g = e.core.lock();
        let ds = g.session.active().expect("doc");
        let aid = ds.active_layer().expect("active layer");
        let layer = ds.doc().layer(aid).expect("layer");
        assert!(
            matches!(layer.content, LayerContent::Raster(_)),
            "after undoing transform, layer should still be the baked Raster from puppet warp"
        );
    }
    e.undo().expect("undo 2 (Kukla Bükme)");
    {
        let g = e.core.lock();
        let ds = g.session.active().expect("doc");
        let aid = ds.active_layer().expect("active layer");
        let layer = ds.doc().layer(aid).expect("layer");
        assert!(
            matches!(layer.content, LayerContent::Smart(_)),
            "single undo of Kukla Bükme must restore the original Smart Object layer"
        );
    }
}

#[test]
fn test_v4315_puppet_warp_works_when_adjustment_layer_is_active() {
    let e = test_engine();
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for y in 16..48usize {
        for x in 16..48usize {
            let i = (y * 64 + x) * 4;
            rgba[i] = 40;
            rgba[i + 1] = 200;
            rgba[i + 2] = 90;
            rgba[i + 3] = 255;
        }
    }
    e.open_rgba_bytes("v4315_adj_puppet.png".into(), 64, 64, rgba)
        .expect("open");
    // Add an Adjustment layer on top so active layer is an Adjustment layer
    test_exec(
        &e,
        "layer.newAdjustmentLayer.brightnessContrast",
        r#"{"brightness":20,"contrast":0}"#,
    )
    .expect("add adjustment layer");
    e.set_effect_target_all_layers(false).expect("single layer mode");

    let adj_id = {
        let g = e.core.lock();
        let ds = g.session.active().expect("doc");
        let aid = ds.active_layer().expect("active layer");
        assert!(
            matches!(ds.doc().layer(aid).expect("layer").content, LayerContent::Adjustment(_)),
            "active layer must be an Adjustment layer before puppet warp"
        );
        aid
    };

    let pins = vec![
        PuppetPinPoint { src_x: 24.0, src_y: 32.0, dst_x: 24.0, dst_y: 32.0, rotate_deg: None, depth: 0 },
        PuppetPinPoint { src_x: 40.0, src_y: 32.0, dst_x: 50.0, dst_y: 32.0, rotate_deg: None, depth: 0 },
    ];
    let segs = e
        .update_proxy_puppet_warp_with_mesh(pins.clone(), "normal".into(), "normal".into(), 2.0, true)
        .expect("proxy puppet warp with active adjustment layer");
    assert!(!segs.is_empty(), "mesh segments must be generated for underlying pixel layer");

    let info = e
        .apply_puppet_warp(pins, "normal".into(), "normal".into(), 2.0)
        .expect("apply_puppet_warp with active adjustment layer");
    assert!(info.can_undo, "apply_puppet_warp must push undo step");
    {
        let g = e.core.lock();
        let ds = g.session.active().expect("doc");
        assert_eq!(ds.active_layer(), Some(adj_id), "active Adjustment layer should remain selected");
        assert!(
            matches!(ds.doc().layer(adj_id).expect("adj").content, LayerContent::Adjustment(_)),
            "Adjustment layer itself must remain intact"
        );
    }
}

#[test]
fn test_live_stroke_json_stroke_point_parity_and_commit() {
    use crate::engine::brush_paint::{sample_to_json, sample_to_stroke_point};
    let s = StrokeSample { x: 42.5, y: 18.25, pressure: 0.72, tilt_x: 0.15, tilt_y: -0.25, twist: 385.0, time_ms: 12.5 };
    let j = sample_to_json(&s);
    let p = sample_to_stroke_point(&s);
    assert!((j["x"].as_f64().unwrap() - p.x).abs() < 1e-5);
    assert!((j["y"].as_f64().unwrap() - p.y).abs() < 1e-5);
    assert!((j["pressure"].as_f64().unwrap() as f32 - p.pressure).abs() < 1e-5);
    assert!((j["tiltX"].as_f64().unwrap() as f32 - p.tilt_x).abs() < 1e-5);
    assert!((j["tiltY"].as_f64().unwrap() as f32 - p.tilt_y).abs() < 1e-5);
    assert!((j["rotation"].as_f64().unwrap() as f32 - p.rotation).abs() < 1e-4);
    assert!((j["time"].as_f64().unwrap() - p.time).abs() < 1e-6);

    let eng = test_engine();
    eng.new_document("LiveParity".into(), 128, 128).unwrap();
    eng.begin_live_stroke(StrokeSample { x: 12.0, y: 64.0, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0, twist: 15.0, time_ms: 0.0 }, "#FF8800".into(), false).unwrap();
    eng.push_live_stroke(vec![
        StrokeSample { x: 40.0, y: 64.0, pressure: 0.85, tilt_x: 0.05, tilt_y: 0.0, twist: 20.0, time_ms: 4.0 },
        StrokeSample { x: 80.0, y: 64.0, pressure: 0.8, tilt_x: 0.05, tilt_y: 0.0, twist: 25.0, time_ms: 8.5 },
    ]).unwrap();
    let info = eng.finish_live_stroke().unwrap();
    assert!(info.can_undo);
}

#[test]
fn gpu_stroke_overlay_lifecycle_and_hybrid_routing() {
    let eng = test_engine();
    eng.set_brush(24.0, 0.7, 0.9, 1.0, "#FF4422".into()).unwrap();
    let s0 = StrokeSample { x: 40.0, y: 40.0, pressure: 0.8, tilt_x: 0.0, tilt_y: 0.0, twist: 0.0, time_ms: 0.0 };
    eng.begin_live_stroke(s0, "#FF4422".into(), false).unwrap();
    {
        let g = eng.core.lock();
        assert!(g.gpu_stroke_overlay.is_some(), "standard round brush should activate GPU overlay");
    }
    let batch = vec![
        StrokeSample { x: 70.0, y: 55.0, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0, twist: 0.0, time_ms: 16.0 },
        StrokeSample { x: 110.0, y: 75.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0, twist: 0.0, time_ms: 32.0 },
    ];
    eng.push_live_stroke(batch).unwrap();
    {
        let g = eng.core.lock();
        let ov = g.gpu_stroke_overlay.as_ref().expect("overlay must remain active during push");
        assert!(ov.segments.len() >= 2, "overlay must accumulate segments: {}", ov.segments.len());
    }
    let info = eng.finish_live_stroke().unwrap();
    assert!(info.can_undo, "finish_live_stroke must commit to Undo history");
    assert!(eng.core.lock().gpu_stroke_overlay.is_none(), "finish must clear GPU overlay");

    // Cancel clears overlay
    let s1 = StrokeSample { x: 50.0, y: 50.0, pressure: 0.7, tilt_x: 0.0, tilt_y: 0.0, twist: 0.0, time_ms: 0.0 };
    eng.begin_live_stroke(s1, "#00AAFF".into(), false).unwrap();
    assert!(eng.core.lock().gpu_stroke_overlay.is_some());
    eng.cancel_live_stroke();
    assert!(eng.core.lock().gpu_stroke_overlay.is_none(), "cancel must clear GPU overlay");

    // Eraser stays on CPU hybrid path
    let s2 = StrokeSample { x: 60.0, y: 60.0, pressure: 0.8, tilt_x: 0.0, tilt_y: 0.0, twist: 0.0, time_ms: 0.0 };
    eng.begin_live_stroke(s2, "#FFFFFF".into(), true).unwrap();
    assert!(eng.core.lock().gpu_stroke_overlay.is_none(), "eraser must not activate analytical GPU overlay");
    eng.cancel_live_stroke();

    // Textured brush stays on CPU hybrid path
    {
        let mut g = eng.core.lock();
        g.session.tools.brush.texture.enabled = true;
    }
    let s3 = StrokeSample { x: 80.0, y: 80.0, pressure: 0.8, tilt_x: 0.0, tilt_y: 0.0, twist: 0.0, time_ms: 0.0 };
    eng.begin_live_stroke(s3, "#FFAA00".into(), false).unwrap();
    assert!(eng.core.lock().gpu_stroke_overlay.is_none(), "textured brush must stay on CPU path");
    eng.cancel_live_stroke();
}
