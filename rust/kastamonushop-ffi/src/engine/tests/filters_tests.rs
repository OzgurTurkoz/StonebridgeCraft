use super::test_engine;
use std::sync::Arc;
use parking_lot::Mutex;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Document, LayerContent, LayerId};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};
use super::super::{EngineCore, KastamonuEngine};
use super::super::types::EngineError;
use super::super::proxy::{ensure_proxy_preview_locked, proxy_heavy_cap, proxy_standard_cap, warp_surface_fast_triangles, write_proxy_target_surface};
use super::super::filters::apply_cast_shadow_on_session;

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
fn test_v110_live_cinema_look_thumbs_returns_7_previews() {
    let eng = test_engine();
    eng.new_document("thumbs".into(), 120, 90).expect("new_document");
    let thumbs = eng.render_cinema_look_thumbs(64).expect("cinema thumbs");
    assert_eq!(thumbs.len(), 7, "must return all 7 live cinema look preview thumbnails");
    assert!(thumbs[0].width <= 64 && thumbs[0].height <= 64 && !thumbs[0].rgba.is_empty());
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
        "FILTER_GALLERY_PRO_EDIT",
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
fn test_v2952_art_filter_gallery_catalog_and_params() {
    let eng = test_engine();
    eng.new_document("art_gallery_params".into(), 96, 96).expect("new_doc");
    // Paint a colorful gradient/stroke so filters have rich pixel content to transform
    let pts_json = json!([[8.0, 16.0], [48.0, 48.0], [88.0, 80.0]]).to_string();
    eng.apply_bezier_path_pro(pts_json, false, "stroke".into(), 22.0, "#E11D48".into())
        .expect("seed stroke");

    // 1. Verify upstream catalogue exposes all 6 categories and all 47 filters with non-empty params
    let filters = eng.get_filter_gallery_catalog();
    let mut cats: Vec<String> = filters.iter().map(|f| f.category.clone()).collect();
    cats.sort();
    cats.dedup();
    assert_eq!(cats.len(), 6, "must expose all 6 gallery categories");
    assert_eq!(filters.len(), 47, "must expose all 47 gallery filters");
    for f in &filters {
        assert!(!f.key.is_empty());
        assert!(f.command_id.starts_with("filter.gallery."));
        assert!(!f.params.is_empty());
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

// =========================================================================
// Phase 6 (v3.1.0) Unit Tests: Shadows/Highlights, Replace/Match Color,
// Equalize, Desaturate, Direct Color Lookup & 3D LUT (.cube) Export
// =========================================================================

#[test]
fn shadows_highlights_lifts_dark_pixels_and_proxy_matches_commit() {
    let w = 32usize;
    let h = 32usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            if x < w / 2 {
                rgba[idx..idx + 4].copy_from_slice(&[28, 32, 36, 255]); // dark shadow half
            } else {
                rgba[idx..idx + 4].copy_from_slice(&[220, 224, 228, 255]); // bright highlight half
            }
        }
    }
    let eng = test_engine();
    eng.open_rgba_bytes("sh.png".into(), w as u32, h as u32, rgba).unwrap();

    // Verify live proxy updates without error
    eng.update_proxy_shadows_highlights(75.0, 50.0, 20.0, 40.0, 50.0, 20.0, 10.0, 0.0, 0.01, 0.01)
        .unwrap();
    let proxy_dark_r = {
        let g = eng.core.lock();
        let pdoc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc().clone();
        let flat = photocraft_compose::flatten(&pdoc);
        let fw = flat.rect.width() as usize;
        let fh = flat.rect.height() as usize;
        flat.px[(fh / 2) * fw + 2][0]
    };
    assert!(proxy_dark_r > 0.16, "proxy shadows/highlights must lift dark pixels, got {proxy_dark_r}");

    // Commit full-res and verify dark pixels lifted similarly
    eng.apply_shadows_highlights(75.0, 50.0, 20.0, 40.0, 50.0, 20.0, 10.0, 0.0, 0.01, 0.01)
        .unwrap();
    let flat = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let dark_r = flat.px[16 * w + 4][0];
    assert!(dark_r > 0.16, "commit shadows/highlights must lift dark pixels, got {dark_r}");
    assert!(
        (dark_r - proxy_dark_r).abs() < 0.15,
        "proxy ({proxy_dark_r}) and commit ({dark_r}) should agree closely"
    );
}

#[test]
fn replace_color_shifts_target_hue_and_respects_localized_radius() {
    let w = 64usize;
    let h = 32usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            // Pure red across entire canvas
            rgba[idx..idx + 4].copy_from_slice(&[230, 30, 30, 255]);
        }
    }
    let eng = test_engine();
    eng.open_rgba_bytes("rc.png".into(), w as u32, h as u32, rgba).unwrap();
    eng.update_proxy_replace_color(
        "#e61e1e".into(), 60.0, 120.0, 0.0, 0.0, true, 20.0, 8.0, 16.0,
        Vec::new(), Vec::new(), Vec::new(),
    )
        .unwrap();
    eng.apply_replace_color(
        "#e61e1e".into(), 60.0, 120.0, 0.0, 0.0, true, 20.0, 8.0, 16.0,
        Vec::new(), Vec::new(), Vec::new(),
    )
        .unwrap();

    let flat = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let near = flat.px[16 * w + 8];
    let far = flat.px[16 * w + 60];
    assert!(
        near[1] > near[0],
        "near sample point red shifted +120deg should become greenish, got {:?}",
        near
    );
    assert!(
        far[0] > far[1],
        "far pixel outside localized cluster radius must remain reddish, got {:?}",
        far
    );
}

#[test]
fn match_color_neutralizes_cast_and_transfers_from_source_layer() {
    let w = 32usize;
    let h = 32usize;
    let mut red_rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        red_rgba[i * 4..i * 4 + 4].copy_from_slice(&[210, 80, 60, 255]);
    }
    let eng = test_engine();
    eng.open_rgba_bytes("mc.png".into(), w as u32, h as u32, red_rgba).unwrap();
    let layers_before = eng.get_layers().unwrap();
    let base_layer_id = layers_before[0].id;
    // Add second solid blue raster layer as source, then select base (red) layer as target
    eng.add_solid_color_layer("#325ADC".into()).unwrap();
    let layers_after = eng.get_layers().unwrap();
    let blue_layer_id = layers_after.iter().find(|l| l.id != base_layer_id).unwrap().id;
    // Select target base layer while source blue layer stays visible for Lab stats
    eng.select_layer(base_layer_id).unwrap();

    eng.update_proxy_match_color(blue_layer_id as i64, 100.0, 100.0, 0.0, false, false, false).unwrap();
    eng.apply_match_color(blue_layer_id as i64, 100.0, 100.0, 0.0, false, false, false).unwrap();
    // Hide source layer so flatten reflects the modified target layer
    eng.set_layer_visibility(blue_layer_id, false).unwrap();

    let flat = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let px = flat.px[16 * w + 16];
    assert!(
        px[2] > px[0],
        "target red layer matched to blue source layer should shift blue > red, got {:?}",
        px
    );
}

#[test]
fn equalize_expands_narrow_histogram_range_and_undo_restores() {
    let w = 32usize;
    let h = 32usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let v = (110 + (x * 30 / w)) as u8; // narrow 110..140 range
            let idx = (y * w + x) * 4;
            rgba[idx..idx + 4].copy_from_slice(&[v, v, v, 255]);
        }
    }
    let eng = test_engine();
    eng.open_rgba_bytes("eq.png".into(), w as u32, h as u32, rgba).unwrap();
    let before_left = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[16 * w][0]
    };

    eng.apply_equalize(false).unwrap();
    let (after_left, after_right) = {
        let g = eng.core.lock();
        let flat = photocraft_compose::flatten(g.active_document().unwrap().as_ref());
        (flat.px[16 * w][0], flat.px[16 * w + w - 1][0])
    };
    assert!(
        (after_right - after_left) > 0.5,
        "equalize must expand narrow range dramatically: left={after_left}, right={after_right}"
    );

    eng.undo().unwrap();
    let undone_left = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[16 * w][0]
    };
    assert!(
        (undone_left - before_left).abs() < 0.02,
        "undo must restore original pixel: before={before_left}, undone={undone_left}"
    );
}

#[test]
fn desaturate_produces_hsl_neutral_gray() {
    let w = 16usize;
    let h = 16usize;
    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4..i * 4 + 4].copy_from_slice(&[240, 80, 40, 255]);
    }
    let eng = test_engine();
    eng.open_rgba_bytes("desat.png".into(), w as u32, h as u32, rgba).unwrap();
    eng.apply_desaturate().unwrap();
    let flat = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let px = flat.px[8 * w + 8];
    assert!(
        (px[0] - px[1]).abs() < 0.015 && (px[1] - px[2]).abs() < 0.015,
        "desaturate must produce neutral gray (R==G==B), got {:?}",
        px
    );
}

#[test]
fn direct_color_lookup_applies_builtin_lut_with_single_undo() {
    let w = 16usize;
    let h = 16usize;
    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4..i * 4 + 4].copy_from_slice(&[180, 120, 70, 255]);
    }
    let eng = test_engine();
    eng.open_rgba_bytes("dlut.png".into(), w as u32, h as u32, rgba).unwrap();
    let list_json = eng.list_builtin_color_lookups_json().unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&list_json).unwrap();
    let look_id = parsed
        .get("luts")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|item| item.get("id").or_else(|| item.get("name")).and_then(|s| s.as_str()).or_else(|| item.as_str()))
        .unwrap_or("tealOrange")
        .to_string();

    let layers_before = eng.get_layers().unwrap().len();
    let before_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[8 * w + 8]
    };
    eng.apply_direct_color_lookup(look_id, String::new(), String::new(), 100.0).unwrap();
    let layers_after = eng.get_layers().unwrap().len();
    assert_eq!(layers_before, layers_after, "direct colorLookup must not add an adjustment layer");

    eng.undo().unwrap();
    let undone_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[8 * w + 8]
    };
    assert!(
        (undone_px[0] - before_px[0]).abs() < 0.01
            && (undone_px[1] - before_px[1]).abs() < 0.01
            && (undone_px[2] - before_px[2]).abs() < 0.01,
        "single undo must restore direct colorLookup"
    );
}

#[test]
fn export_color_lookup_table_cube_generates_valid_grid_header_and_entries() {
    let w = 16usize;
    let h = 16usize;
    let rgba = vec![128u8; w * h * 4];
    let eng = test_engine();
    eng.open_rgba_bytes("cube.png".into(), w as u32, h as u32, rgba).unwrap();
    // Add an adjustment layer so the LUT captures a non-identity color transform
    let _ = eng.create_adjustment_layer_pro("brightnessContrast".into(), r#"{"brightness":15,"contrast":10}"#.into());
    let cube = eng
        .export_color_lookup_table_cube(17, "Phase6 Test LUT".into(), "all".into(), Vec::new())
        .unwrap();
    assert!(cube.contains("LUT_3D_SIZE 17"), "cube must contain LUT_3D_SIZE 17 header");
    let data_lines = cube
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty()
                && !t.starts_with('#')
                && !t.starts_with("TITLE")
                && !t.starts_with("LUT_3D_SIZE")
                && !t.starts_with("DOMAIN_")
        })
        .count();
    assert_eq!(data_lines, 17 * 17 * 17, "expected 4913 RGB entries for size 17 cube");
}


#[test]
fn direct_color_lookup_respects_opacity_pct_parity() {
    let w = 16usize;
    let h = 16usize;
    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4..i * 4 + 4].copy_from_slice(&[180, 120, 70, 255]);
    }
    let eng_full = test_engine();
    eng_full.open_rgba_bytes("lut_full.png".into(), w as u32, h as u32, rgba.clone()).unwrap();
    let orig = {
        let g = eng_full.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[8 * w + 8]
    };
    eng_full.apply_direct_color_lookup("tealOrange".into(), String::new(), String::new(), 100.0).unwrap();
    let full = {
        let g = eng_full.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[8 * w + 8]
    };

    let eng_half = test_engine();
    eng_half.open_rgba_bytes("lut_half.png".into(), w as u32, h as u32, rgba).unwrap();
    eng_half.apply_direct_color_lookup("tealOrange".into(), String::new(), String::new(), 50.0).unwrap();
    let half = {
        let g = eng_half.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[8 * w + 8]
    };

    let tol = 2.0 / 255.0;
    for ch in 0..3 {
        let expected = 0.5 * (orig[ch] + full[ch]);
        assert!(
            (half[ch] - expected).abs() <= tol,
            "channel {ch}: expected midpoint {expected:.4}, got {:.4} (orig={:.4}, full={:.4})",
            half[ch],
            orig[ch],
            full[ch]
        );
    }
    eng_half.undo().unwrap();
    let undone = {
        let g = eng_half.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[8 * w + 8]
    };
    for ch in 0..3 {
        assert!((undone[ch] - orig[ch]).abs() <= tol, "single undo must restore direct LUT with opacity");
    }
}

#[test]
fn match_color_all_layers_preserves_source_layer_across_loop() {
    let w = 24usize;
    let h = 24usize;
    let mut blue_rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        blue_rgba[i * 4..i * 4 + 4].copy_from_slice(&[40, 90, 220, 255]);
    }
    let eng = test_engine();
    eng.open_rgba_bytes("mc_all.png".into(), w as u32, h as u32, blue_rgba).unwrap();
    let layer1_blue = eng.get_layers().unwrap()[0].id;

    eng.add_layer("Red".into()).unwrap();
    eng.core.lock().session.execute("edit.fill", json!({"contents": "color", "color": "#DC4038"})).unwrap();
    let layer2_red = eng.get_layers().unwrap().into_iter().find(|l| l.id != layer1_blue).unwrap().id;
    eng.add_layer("Green".into()).unwrap();
    eng.core.lock().session.execute("edit.fill", json!({"contents": "color", "color": "#38C850"})).unwrap();
    let layer3_green = eng
        .get_layers()
        .unwrap()
        .into_iter()
        .find(|l| l.id != layer1_blue && l.id != layer2_red)
        .unwrap()
        .id;

    eng.set_effect_target_all_layers(true).unwrap();
    eng.apply_match_color(layer1_blue as i64, 100.0, 100.0, 0.0, false, false, false).unwrap();

    eng.set_layer_visibility(layer1_blue, false).unwrap();
    eng.set_layer_visibility(layer3_green, false).unwrap();
    let px2 = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[12 * w + 12]
    };
    assert!(
        px2[2] > px2[0],
        "layer 2 (red) matched to isolated blue source layer should have B > R, got {:?}",
        px2
    );

    eng.set_layer_visibility(layer2_red, false).unwrap();
    eng.set_layer_visibility(layer3_green, true).unwrap();
    let px3 = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px[12 * w + 12]
    };
    assert!(
        px3[2] > px3[1],
        "layer 3 (green) matched to isolated blue source layer should have B > G, got {:?}",
        px3
    );
}

#[test]
fn export_color_lookup_table_cube_supports_explicit_layer_ids() {
    let w = 16usize;
    let h = 16usize;
    let rgba = vec![128u8; w * h * 4];
    let eng = test_engine();
    eng.open_rgba_bytes("cube_explicit.png".into(), w as u32, h as u32, rgba).unwrap();
    eng.create_adjustment_layer_pro("brightnessContrast".into(), r#"{"brightness":20,"contrast":10}"#.into())
        .unwrap();
    eng.create_adjustment_layer_pro("hueSaturation".into(), r#"{"hue":15,"saturation":20,"lightness":0}"#.into())
        .unwrap();
    let adj_ids: Vec<u64> = eng
        .get_layers()
        .unwrap()
        .into_iter()
        .filter(|l| l.visible && l.is_adjustment && !l.is_group && l.depth == 0)
        .map(|l| l.id)
        .collect();
    assert!(adj_ids.len() >= 2, "expected 2 visible top-level adjustment layers, got {:?}", adj_ids);
    let cube = eng
        .export_color_lookup_table_cube(17, "SingleAdj".into(), "selected".into(), vec![adj_ids[0]])
        .unwrap();
    assert!(cube.contains("LUT_3D_SIZE 17"), "cube must contain LUT_3D_SIZE 17 header");
    let data_lines = cube
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty()
                && !t.starts_with('#')
                && !t.starts_with("TITLE")
                && !t.starts_with("LUT_3D_SIZE")
                && !t.starts_with("DOMAIN_")
        })
        .count();
    assert_eq!(data_lines, 17 * 17 * 17, "expected 4913 RGB entries for size 17 cube");
}

#[test]
fn replace_color_multi_sample_add_and_subtract_points() {
    // Follows upstream LabRange::subtract semantics (adjust_cmds/tests.rs):
    // Adding dark grey (0.25) and light grey (0.75) spans the Lab box across both;
    // subtracting mid grey (0.65) inside the box pulls the light edge onto 0.65,
    // so dark grey is replaced while light grey (beyond the new edge) and blue are preserved.
    let w = 48usize;
    let h = 16usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let px = if x < 12 {
                [64, 64, 64, 255] // dark grey (~0.25)
            } else if x < 24 {
                [166, 166, 166, 255] // mid grey (~0.65, subtracted)
            } else if x < 36 {
                [192, 192, 192, 255] // light grey (~0.75, excluded by subtract)
            } else {
                [30, 60, 230, 255] // blue (never sampled)
            };
            rgba[idx..idx + 4].copy_from_slice(&px);
        }
    }
    let eng = test_engine();
    eng.open_rgba_bytes("rc_multi.png".into(), w as u32, h as u32, rgba).unwrap();
    let before = {
        let g = eng.core.lock();
        let flat = photocraft_compose::flatten(g.active_document().unwrap().as_ref());
        (flat.px[8 * w + 6], flat.px[8 * w + 30], flat.px[8 * w + 42])
    };
    let add_xy = vec![6.0f32, 8.0, 30.0, 8.0];
    let sub_xy = vec![18.0f32, 8.0];
    let order = vec!["+".to_string(), "+".to_string(), "-".to_string()];
    eng.update_proxy_replace_color(
        "#404040".into(),
        20.0,
        0.0,
        0.0,
        -50.0,
        false,
        100.0,
        -1.0,
        -1.0,
        add_xy.clone(),
        sub_xy.clone(),
        order.clone(),
    )
    .unwrap();
    eng.apply_replace_color(
        "#404040".into(),
        20.0,
        0.0,
        0.0,
        -50.0,
        false,
        100.0,
        -1.0,
        -1.0,
        add_xy,
        sub_xy,
        order,
    )
    .unwrap();
    let flat = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let dark_after = flat.px[8 * w + 6];
    let light_after = flat.px[8 * w + 30];
    let blue_after = flat.px[8 * w + 42];
    assert!(
        (dark_after[0] - before.0[0]).abs() > 0.08,
        "dark grey band should be darkened by lightness -50, before {:?} after {:?}",
        before.0,
        dark_after
    );
    assert!(
        (light_after[0] - before.1[0]).abs() < 0.02,
        "light grey band excluded by subtractPoints must be preserved, before {:?} after {:?}",
        before.1,
        light_after
    );
    assert!(
        (blue_after[2] - before.2[2]).abs() < 0.02 && (blue_after[0] - before.2[0]).abs() < 0.02,
        "blue band must be preserved, before {:?} after {:?}",
        before.2,
        blue_after
    );
}


// =========================================================================
// Phase 7 (v3.2.0) Unit Tests (8 tests)
// =========================================================================

#[test]
fn convert_for_smart_filters_turns_raster_into_smart_object() {
    let eng = test_engine();
    eng.new_document("smart_conv.png".into(), 64, 64).unwrap();
    let before = eng.get_layers().unwrap();
    assert!(!before.last().unwrap().is_smart_object);
    eng.convert_for_smart_filters().unwrap();
    let after = eng.get_layers().unwrap();
    assert!(
        after.iter().any(|l| l.is_smart_object),
        "convert_for_smart_filters must turn active raster layer into a Smart Object"
    );
    eng.undo().unwrap();
    let undone = eng.get_layers().unwrap();
    assert!(
        undone.iter().all(|l| !l.is_smart_object),
        "single undo must restore raster layer"
    );
}

#[test]
fn quick_filters_v2_average_facet_fragment_despeckle_ntsc_apply_and_undo() {
    let eng = test_engine();
    let w = 64usize;
    let h = 64usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (mut r, mut g, mut b) = if x < w / 2 && y < h / 2 {
                (255u8, 255u8, 0u8)
            } else if x >= w / 2 && y < h / 2 {
                (20u8, 230u8, 40u8)
            } else {
                // Smooth region with mild 1px speckle noise so despeckle smooths it cleanly
                let base = 110u8;
                let speck = if (x % 5 == 2) && (y % 5 == 2) { 28u8 } else { 0u8 };
                (base + speck, base + speck / 2, base)
            };
            if x == 16 && y == 16 {
                r = 250; g = 250; b = 250;
            }
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    eng.open_rgba_bytes("quick_v2.png".into(), w as u32, h as u32, rgba).unwrap();
    let orig = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };

    for cmd in [
        "filter.blur.average",
        "filter.blur.blur",
        "filter.blur.blurMore",
        "filter.sharpen.sharpen",
        "filter.sharpen.sharpenMore",
        "filter.sharpen.sharpenEdges",
        "filter.pixelate.facet",
        "filter.pixelate.fragment",
        "filter.noise.despeckle",
        "filter.video.ntscColors",
    ] {
        eng.apply_quick_filter_v2(cmd.to_string())
            .unwrap_or_else(|e| panic!("{cmd} failed: {e:?}"));
        let after = {
            let g = eng.core.lock();
            photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
        };
        assert_ne!(after, orig, "{cmd} must modify pixels");
        eng.undo().unwrap();
        let restored = {
            let g = eng.core.lock();
            photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
        };
        assert_eq!(restored, orig, "{cmd} must undo cleanly in 1 step");
    }

    assert!(eng.apply_quick_filter_v2("filter.unknown.nope".into()).is_err());
}

#[test]
fn smart_blur_preserves_strong_edge_and_smooths_flat_region() {
    let eng = test_engine();
    let w = 64usize;
    let h = 64usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            if x < 32 {
                // Slight noise around 40 in flat dark region
                let v = if (x + y) % 2 == 0 { 34u8 } else { 46u8 };
                rgba.extend_from_slice(&[v, v, v, 255]);
            } else {
                // Bright right half creating a strong vertical edge at x = 32
                rgba.extend_from_slice(&[235, 235, 235, 255]);
            }
        }
    }
    eng.open_rgba_bytes("smart_blur.png".into(), w as u32, h as u32, rgba).unwrap();
    eng.update_proxy_smart_blur(4.0, 25.0, "medium".into(), "normal".into()).unwrap();
    eng.apply_smart_blur(4.0, 25.0, "high".into(), "normal".into()).unwrap();

    let flat = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref())
    };
    let left_a = flat.px[32 * w + 10][0];
    let left_b = flat.px[32 * w + 11][0];
    let edge_l = flat.px[32 * w + 31][0];
    let edge_r = flat.px[32 * w + 32][0];
    assert!((left_a - left_b).abs() < 0.02, "flat noisy region must be smoothed: {left_a} vs {left_b}");
    assert!(edge_r - edge_l > 0.5, "strong edge at x=32 must be preserved: {edge_l} -> {edge_r}");
}

#[test]
fn morph_minimum_and_maximum_erode_and_dilate_bright_square() {
    let eng = test_engine();
    let w = 64usize;
    let h = 64usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            if (20..44).contains(&x) && (20..44).contains(&y) {
                rgba.extend_from_slice(&[255, 255, 255, 255]);
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 255]);
            }
        }
    }
    eng.open_rgba_bytes("morph.png".into(), w as u32, h as u32, rgba).unwrap();
    let count_bright = |e: &KastamonuEngine| -> usize {
        let g = e.core.lock();
        let flat = photocraft_compose::flatten(g.active_document().unwrap().as_ref());
        flat.px.iter().filter(|p| p[0] > 0.5).count()
    };
    let orig_count = count_bright(&eng);

    eng.update_proxy_morph_filter("minimum".into(), 3.0, "roundness".into()).unwrap();
    eng.apply_morph_filter("minimum".into(), 3.0, "roundness".into()).unwrap();
    let min_count = count_bright(&eng);
    assert!(min_count < orig_count, "Minimum must erode bright square: {min_count} < {orig_count}");

    eng.undo().unwrap();
    eng.update_proxy_morph_filter("maximum".into(), 3.0, "squareness".into()).unwrap();
    eng.apply_morph_filter("maximum".into(), 3.0, "squareness".into()).unwrap();
    let max_count = count_bright(&eng);
    assert!(max_count > orig_count, "Maximum must dilate bright square: {max_count} > {orig_count}");
}

#[test]
fn custom_5x5_kernel_applies_identity_and_blur_with_scale_offset() {
    let eng = test_engine();
    let w = 32usize;
    let h = 32usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let v = if x == 16 && y == 16 { 240u8 } else { 40u8 };
            rgba.extend_from_slice(&[v, v, v, 255]);
        }
    }
    eng.open_rgba_bytes("custom5x5.png".into(), w as u32, h as u32, rgba).unwrap();
    let orig = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };

    // Identity (all zeros -> normalized center=1.0)
    eng.apply_custom_kernel(vec![0.0; 25], 1.0, 0.0).unwrap();
    let after_id = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    assert!((after_id[16 * w + 16][0] - orig[16 * w + 16][0]).abs() < 0.01);

    // 3x3 box blur inside 5x5 kernel with scale=9, offset=10
    let mut blur_k = vec![0.0f32; 25];
    for r in 1..=3 {
        for c in 1..=3 {
            blur_k[r * 5 + c] = 1.0;
        }
    }
    eng.update_proxy_custom_kernel(blur_k.clone(), 9.0, 10.0).unwrap();
    eng.apply_custom_kernel(blur_k, 9.0, 10.0).unwrap();
    let after_blur = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    assert!(
        after_blur[16 * w + 16][0] < orig[16 * w + 16][0] - 0.3,
        "box blur kernel must attenuate bright center impulse"
    );
    assert!(
        after_blur[4 * w + 4][0] > orig[4 * w + 4][0] + 0.02,
        "positive offset (+10) must brighten flat background"
    );
}

#[test]
fn displace_shifts_pixels_and_all_layers_preserves_map_layer() {
    let eng = test_engine();
    let w = 64usize;
    let h = 64usize;
    let mut bg = Vec::with_capacity(w * h * 4);
    for _y in 0..h {
        for x in 0..w {
            if x < 32 {
                bg.extend_from_slice(&[240, 30, 30, 255]);
            } else {
                bg.extend_from_slice(&[30, 30, 240, 255]);
            }
        }
    }
    eng.open_rgba_bytes("displace_base.png".into(), w as u32, h as u32, bg).unwrap();
    eng.add_layer("DispMap".into()).unwrap();
    let map_id = {
        let mut g = eng.core.lock();
        let lid = g.session.active().unwrap().active_layer().unwrap();
        g.session.edit("fill white displacement map", |doc, _| {
            if let Some(l) = doc.layer_mut(lid) {
                let mut px = vec![0u8; w * h * 4];
                for c in px.chunks_exact_mut(4) {
                    c[0] = 255; c[1] = 255; c[2] = 255; c[3] = 255;
                }
                l.content = LayerContent::Raster(Surface::from_interleaved(
                    PixelFormat::new(ColorMode::Rgb, SampleType::U8, true),
                    Rect::new(0, 0, w as i32, h as i32),
                    &px,
                ));
            }
            Ok(())
        }).unwrap();
        lid
    };

    // Enable all_layers so Displace clones a temporary read-only map document and cleans it up
    eng.set_effect_target_all_layers(true).unwrap();
    let docs_before = eng.core.lock().session.documents().len();
    eng.update_proxy_displace(20.0, 0.0, "stretch".into(), "repeat".into(), map_id.0 as i64).unwrap();
    eng.apply_displace(20.0, 0.0, "stretch".into(), "repeat".into(), map_id.0 as i64).unwrap();
    let docs_after = eng.core.lock().session.documents().len();
    assert_eq!(docs_after, docs_before, "temp read-only map document must be closed after all_layers displace");

    // Verify bottom layer shifted across x=32 boundary
    let bg_id = eng.get_layers().unwrap()[0].id;
    let px_shifted = {
        let g = eng.core.lock();
        g.session.active().unwrap().doc().layer(LayerId(bg_id)).unwrap().surface().unwrap().rgba(26, 32)
    };
    assert!(
        px_shifted[2] > 0.6 || px_shifted[0] < 0.5,
        "white map (1.0) with horizontal=20 must shift blue pixels into x=26, got {:?}",
        px_shifted
    );
}

#[test]
fn adaptive_wide_angle_straightens_with_fisheye_and_constraint() {
    let eng = test_engine();
    let w = 64usize;
    let h = 64usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let grid = (x % 8 == 0) || (y % 8 == 0);
            if grid {
                rgba.extend_from_slice(&[240, 240, 240, 255]);
            } else {
                rgba.extend_from_slice(&[20, 30, 45, 255]);
            }
        }
    }
    eng.open_rgba_bytes("wide_angle.png".into(), w as u32, h as u32, rgba).unwrap();
    let before = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    let constraints = vec![8.0f32, 12.0, 56.0, 12.0];
    eng.update_proxy_adaptive_wide_angle(
        "fisheye".into(),
        16.0,
        1.0,
        100.0,
        constraints.clone(),
        vec!["horizontal".into()],
    ).unwrap();
    eng.apply_adaptive_wide_angle(
        "fisheye".into(),
        16.0,
        1.0,
        100.0,
        constraints,
        vec!["horizontal".into()],
    ).unwrap();
    let after = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    assert_ne!(after, before, "adaptive wide angle must transform pixels");
    eng.undo().unwrap();
    let undone = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    assert_eq!(undone, before, "single undo must restore pre-wide-angle image");
}

#[test]
fn mezzotint_hsb_hsl_and_deinterlace_execute_cleanly() {
    let eng = test_engine();
    let w = 64usize;
    let h = 64usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let r = ((x * 4) % 256) as u8;
            let g = ((y * 4) % 256) as u8;
            let b = if y % 2 == 0 { 220u8 } else { 20u8 };
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    eng.open_rgba_bytes("mezzo_hsb_deint.png".into(), w as u32, h as u32, rgba).unwrap();
    let orig = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };

    // 1. Mezzotint proxy + commit + undo
    eng.update_proxy_mezzotint("grainyDots".into(), 42).unwrap();
    eng.apply_mezzotint("grainyDots".into(), 42).unwrap();
    let after_mezzo = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    assert_ne!(after_mezzo, orig, "mezzotint must modify pixels");
    eng.undo().unwrap();

    // 2. HSB/HSL conversion (rgb -> hsl) proxy + commit + undo
    eng.update_proxy_hsb_hsl("rgb".into(), "hsl".into()).unwrap();
    eng.apply_hsb_hsl("rgb".into(), "hsl".into()).unwrap();
    let after_hsl = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    assert_ne!(after_hsl, orig, "hsb/hsl rgb->hsl must modify pixels");
    eng.undo().unwrap();

    // 3. Video De-Interlace (evenFields + interpolation) proxy + commit + undo
    eng.update_proxy_deinterlace("evenFields".into(), "interpolation".into()).unwrap();
    eng.apply_deinterlace("evenFields".into(), "interpolation".into()).unwrap();
    let after_deint = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    assert_ne!(after_deint, orig, "deinterlace must smooth alternating scanlines");
    eng.undo().unwrap();
}


#[test]
fn displace_all_fit_and_undefined_combinations_succeed() {
    let eng = test_engine();
    let w = 48usize;
    let h = 48usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let r = ((x * 5) % 256) as u8;
            let g = ((y * 5) % 256) as u8;
            rgba.extend_from_slice(&[r, g, 128, 255]);
        }
    }
    eng.open_rgba_bytes("displace_combos.png".into(), w as u32, h as u32, rgba).unwrap();

    for (fit, undef) in [
        ("stretch", "repeat"),
        ("stretch", "wrap"),
        ("tile", "repeat"),
        ("tile", "wrap"),
        ("stretch", "transparent"), // invalid upstream choice must safely fall back to "repeat"
    ] {
        eng.update_proxy_displace(12.0, -8.0, fit.into(), undef.into(), -1)
            .unwrap_or_else(|e| panic!("proxy displace ({fit},{undef}) failed: {e:?}"));
        eng.apply_displace(12.0, -8.0, fit.into(), undef.into(), -1)
            .unwrap_or_else(|e| panic!("apply displace ({fit},{undef}) failed: {e:?}"));
        eng.undo().unwrap();
    }
}

#[test]
fn adaptive_wide_angle_mixed_horizontal_and_vertical_constraints() {
    let eng = test_engine();
    let w = 64usize;
    let h = 64usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let grid = (x % 8 == 0) || (y % 8 == 0);
            if grid {
                rgba.extend_from_slice(&[240, 240, 240, 255]);
            } else {
                rgba.extend_from_slice(&[20, 30, 45, 255]);
            }
        }
    }
    eng.open_rgba_bytes("wide_angle_mixed.png".into(), w as u32, h as u32, rgba).unwrap();
    let before = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    let constraints = vec![
        8.0f32, 12.0, 56.0, 12.0, // horizontal near top
        12.0f32, 8.0, 12.0, 56.0, // vertical near left
    ];
    let orients = vec!["horizontal".into(), "vertical".into()];
    eng.update_proxy_adaptive_wide_angle(
        "fisheye".into(),
        16.0,
        1.0,
        100.0,
        constraints.clone(),
        orients.clone(),
    ).unwrap();
    eng.apply_adaptive_wide_angle(
        "fisheye".into(),
        16.0,
        1.0,
        100.0,
        constraints,
        orients,
    ).unwrap();
    let after = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };
    assert_ne!(after, before, "mixed horizontal+vertical constraints must warp pixels cleanly");
}

#[test]
fn quick_filter_v2_proxy_preview_and_original_reset() {
    let eng = test_engine();
    let w = 64usize;
    let h = 64usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let r = (((x * 13 + y * 7) % 256) as u8).saturating_add(if (x ^ y) % 5 == 0 { 40 } else { 0 });
            let g = ((y * 11 + (x % 9) * 19) % 256) as u8;
            let b = ((x * 3 + y * 17) % 256) as u8;
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    eng.open_rgba_bytes("quick_proxy.png".into(), w as u32, h as u32, rgba).unwrap();
    eng.begin_proxy_preview().unwrap();
    let proxy_before = {
        let g = eng.core.lock();
        let doc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        photocraft_compose::flatten(doc.as_ref()).px.clone()
    };

    eng.update_proxy_quick_filter_v2("filter.pixelate.facet".into()).unwrap();
    let proxy_facet = {
        let g = eng.core.lock();
        let doc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        photocraft_compose::flatten(doc.as_ref()).px.clone()
    };
    assert_ne!(proxy_facet, proxy_before, "facet proxy preview must alter pixels");

    eng.update_proxy_quick_filter_v2("original".into()).unwrap();
    let proxy_reset = {
        let g = eng.core.lock();
        let doc = g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc();
        photocraft_compose::flatten(doc.as_ref()).px.clone()
    };
    assert_eq!(proxy_reset, proxy_before, "original reset must restore untouched proxy pixels");

    let err = eng.update_proxy_quick_filter_v2("filter.unknown.nope".into());
    assert!(matches!(err, Err(EngineError::InvalidParams { .. })), "invalid id must return InvalidParams");
    eng.end_proxy_preview();
}

#[test]
fn test_v330_filter_gallery_catalog_complete_and_color_flags() {
    let eng = test_engine();
    let catalog = eng.get_filter_gallery_catalog();
    assert_eq!(catalog.len(), 47, "Filter Gallery catalog must expose all 47 upstream filters");

    let mut categories: Vec<String> = catalog.iter().map(|f| f.category.clone()).collect();
    categories.sort();
    categories.dedup();
    assert_eq!(categories.len(), 6, "Expected 6 Filter Gallery categories, got {categories:?}");

    let neon = catalog.iter().find(|f| f.key == "neonGlow").expect("neonGlow in catalog");
    assert!(neon.uses_glow_color, "neonGlow must use glowColor");
    assert!(!neon.uses_foreground, "neonGlow should not declare foreground");
    assert!(!neon.uses_background, "neonGlow should not declare background");

    let charcoal = catalog.iter().find(|f| f.key == "charcoal").expect("charcoal in catalog");
    assert!(charcoal.uses_foreground, "charcoal must use foreground");
    assert!(charcoal.uses_background, "charcoal must use background");
    assert!(!charcoal.uses_glow_color, "charcoal should not declare glowColor");

    let diffuse = catalog.iter().find(|f| f.key == "diffuseGlow").expect("diffuseGlow in catalog");
    assert!(!diffuse.uses_foreground, "diffuseGlow should not declare foreground");
    assert!(diffuse.uses_background, "diffuseGlow must use background");
    assert!(!diffuse.uses_glow_color, "diffuseGlow should not declare glowColor");
}

#[test]
fn test_v330_filter_gallery_all_47_batch_thumbs_zero_bad_params() {
    let eng = test_engine();
    let w = 64u32;
    let h = 64u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let checker = ((x / 8) + (y / 8)) % 2 == 0;
            rgba[i] = if checker { (40 + x * 3).min(255) as u8 } else { 220 };
            rgba[i + 1] = if checker { 90 } else { (50 + y * 3).min(255) as u8 };
            rgba[i + 2] = ((x * 2 + y * 2) % 255) as u8;
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("gallery_batch.png".into(), w, h, rgba).expect("open");

    let keys: Vec<String> = eng
        .get_filter_gallery_catalog()
        .into_iter()
        .map(|f| f.key)
        .collect();
    assert_eq!(keys.len(), 47);

    let mut rendered = 0usize;
    for chunk in keys.chunks(16) {
        let entries = eng
            .render_gallery_thumbnails_batch(chunk.to_vec(), 64)
            .expect("batch thumbnails must succeed with zero BadParams");
        assert_eq!(entries.len(), chunk.len());
        for entry in &entries {
            assert!(entry.width > 0 && entry.height > 0, "thumb dims > 0 for {}", entry.key);
            assert_eq!(
                entry.rgba.len(),
                (entry.width as usize) * (entry.height as usize) * 4,
                "rgba len mismatch for {}",
                entry.key
            );
            rendered += 1;
        }
    }
    assert_eq!(rendered, 47);
}

#[test]
fn test_v330_filter_gallery_proxy_and_apply_mutates_and_undoes() {
    let eng = test_engine();
    let w = 96u32;
    let h = 96u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = ((x * 255) / w) as u8;
            rgba[i + 1] = ((y * 255) / h) as u8;
            rgba[i + 2] = (((x + y) * 127) / w) as u8;
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("gallery_apply.png".into(), w, h, rgba).expect("open");

    let sample_pixels = |e: &KastamonuEngine| -> Vec<f32> {
        let guard = e.core.lock();
        let doc = guard.active_document().unwrap();
        let LayerContent::Raster(surf) = &doc.layers[0].content else {
            panic!("expected raster layer");
        };
        surf.read_region(Rect::new(0, 0, w as i32, h as i32))
    };

    let before = sample_pixels(&eng);

    eng.begin_proxy_preview().expect("begin_proxy_preview");
    eng.update_proxy_filter_gallery(
        "neonGlow".into(),
        r##"{"glowSize":-12,"glowBrightness":20,"glowColor":"#009EFF"}"##.into(),
    )
    .expect("proxy neonGlow");
    eng.update_proxy_filter_gallery("original".into(), "{}".into())
        .expect("proxy original reset");

    let info = eng
        .apply_filter_gallery(
            "stainedGlass".into(),
            r#"{"cellSize":10,"borderThickness":4,"lightIntensity":3}"#.into(),
        )
        .expect("apply stainedGlass");
    assert_eq!((info.width, info.height), (w, h));
    assert!(info.can_undo);

    let after = sample_pixels(&eng);
    let diff: f32 = before.iter().zip(after.iter()).map(|(a, b)| (a - b).abs()).sum();
    assert!(diff > 50.0, "stainedGlass must visibly mutate pixels (diff={diff})");

    eng.undo().expect("single undo");
    let undone = sample_pixels(&eng);
    let undo_diff: f32 = before.iter().zip(undone.iter()).map(|(a, b)| (a - b).abs()).sum();
    assert!(undo_diff < 1e-2, "single undo must restore original pixels (diff={undo_diff})");
}


#[test]
fn test_v429_wide_angle_proxy_cache_and_non_exhaustive_builder() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 96 * 96 * 4];
    for y in 0..96usize {
        for x in 0..96usize {
            let i = (y * 96 + x) * 4;
            let checker = ((x / 8) + (y / 8)) % 2 == 0;
            rgba[i] = if checker { 220 } else { 40 };
            rgba[i + 1] = if checker { 180 } else { 60 };
            rgba[i + 2] = if checker { 90 } else { 200 };
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("wa_v429.png".into(), 96, 96, rgba).expect("open");
    let c_xy = vec![12.0, 24.0, 84.0, 24.0];
    let c_or = vec!["horizontal".into()];

    eng.update_proxy_adaptive_wide_angle("fisheye".into(), 10.0, 1.0, 100.0, c_xy.clone(), c_or.clone())
        .expect("wa proxy 1");
    let h1 = eng.core.lock().cached_wide_angle.as_ref().expect("wa cache populated").key_hash;

    eng.update_proxy_adaptive_wide_angle("fisheye".into(), 10.0, 1.0, 100.0, c_xy.clone(), c_or.clone())
        .expect("wa proxy 2");
    let h2 = eng.core.lock().cached_wide_angle.as_ref().expect("wa cache hit").key_hash;
    assert_eq!(h1, h2, "identical wide-angle proxy call must hit cache");

    eng.apply_adaptive_wide_angle("fisheye".into(), 10.0, 1.0, 100.0, c_xy, c_or).expect("wa commit");
    assert!(eng.core.lock().cached_wide_angle.is_none(), "commit must clear cached_wide_angle");
}

#[test]
fn test_v429_tilt_iris_pixel_vs_norm_wysiwyg() {
    let eng = test_engine();
    // High-frequency checkerboard: blur flattens local contrast; sharp center retains contrast
    let w = 96usize;
    let h = 96usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let v = if (x + y) % 2 == 0 { 255u8 } else { 0u8 };
            rgba[i] = v;
            rgba[i + 1] = v;
            rgba[i + 2] = v;
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("ti_v429.png".into(), w as u32, h as u32, rgba).expect("open");

    // Pixel coordinates (48, 48, 24, 24) on 96x96 -> center (0.5, 0.5) sharp, corner (4, 4) blurred
    eng.update_proxy_tilt_iris_pro("irisBlur".into(), 48.0, 48.0, 24.0, 24.0, 0.0, 12.0, 0.4)
        .expect("proxy iris");
    eng.apply_tilt_iris_pro("irisBlur".into(), 48.0, 48.0, 24.0, 24.0, 0.0, 12.0, 0.4)
        .expect("commit iris");

    let doc = eng.core.lock().active_document().expect("doc");
    let flat = photocraft_compose::flatten(doc.as_ref());
    let center_diff = (flat.px[48 * w + 48][0] - flat.px[48 * w + 49][0]).abs();
    let corner_diff = (flat.px[4 * w + 4][0] - flat.px[4 * w + 5][0]).abs();
    assert!(
        center_diff > 0.7 && corner_diff < 0.25,
        "center must stay sharp ({center_diff:.3}) while corner blurs ({corner_diff:.3}); center must not clamp to (1.0, 1.0)"
    );
}

#[test]
fn test_v429_dominant_palette_perceptual_and_empty_fallback() {
    let eng = test_engine();
    // 3 distinct color bands: red, green, blue
    let mut rgba = vec![0u8; 60 * 60 * 4];
    for y in 0..60usize {
        for x in 0..60usize {
            let i = (y * 60 + x) * 4;
            let c = if x < 20 { [230u8, 30, 30, 255] } else if x < 40 { [30, 210, 40, 255] } else { [30, 60, 230, 255] };
            rgba[i..i + 4].copy_from_slice(&c);
        }
    }
    eng.open_rgba_bytes("pal3.png".into(), 60, 60, rgba).expect("open");
    let pal = eng.extract_dominant_palette(3).expect("palette");
    assert_eq!(pal.len(), 3, "must return 3 dominant colors: {pal:?}");
    for hex in &pal {
        assert!(hex.starts_with('#') && hex.len() == 7, "invalid hex: {hex}");
    }

    // Fully transparent document -> fallback palette
    let empty_rgba = vec![0u8; 32 * 32 * 4];
    eng.open_rgba_bytes("empty_pal.png".into(), 32, 32, empty_rgba).expect("open empty");
    let fb = eng.extract_dominant_palette(5).expect("fallback palette");
    assert_eq!(fb, vec!["#181A20", "#F59E0B", "#F3F4F6"], "transparent doc must return fallback palette");
}

#[test]
fn test_v429_frequency_separation_blur_cache_mode_switch() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for y in 0..64usize {
        for x in 0..64usize {
            let i = (y * 64 + x) * 4;
            let hi = if (x + y) % 2 == 0 { 220u8 } else { 80u8 };
            rgba[i] = hi;
            rgba[i + 1] = 140;
            rgba[i + 2] = 90;
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("fs_v429.png".into(), 64, 64, rgba).expect("open");

    eng.update_proxy_frequency_separation_pro(4.0, "combined".into()).expect("fs combined");
    let rad_key_1 = eng.core.lock().fs_blur_cache.as_ref().expect("fs cache populated").0;
    let combined_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc()).into_px()
    };

    eng.update_proxy_frequency_separation_pro(4.0, "low".into()).expect("fs low");
    let rad_key_2 = eng.core.lock().fs_blur_cache.as_ref().expect("fs cache kept").0;
    let low_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc()).into_px()
    };

    eng.update_proxy_frequency_separation_pro(4.0, "high".into()).expect("fs high");
    let rad_key_3 = eng.core.lock().fs_blur_cache.as_ref().expect("fs cache kept 2").0;
    let high_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc()).into_px()
    };

    assert_eq!(rad_key_1, rad_key_2);
    assert_eq!(rad_key_2, rad_key_3);
    assert_ne!(combined_px, low_px);
    assert_ne!(low_px, high_px);

    eng.end_proxy_preview();
    assert!(eng.core.lock().fs_blur_cache.is_none(), "end_proxy_preview must clear fs_blur_cache");
}

#[test]
fn test_v429_cast_shadow_and_light_wrap_native_blur_with_mask() {
    let eng = test_engine();
    eng.new_document("cs_lw_v429".into(), 80, 80).expect("new_doc");
    eng.add_layer("Subject".into()).expect("add layer");
    // Draw opaque subject in center of Subject layer
    {
        let mut g = eng.core.lock();
        let aid = g.session.active().unwrap().active_layer().unwrap();
        let mut u8_px = vec![0u8; 80 * 80 * 4];
        for y in 20..56usize {
            for x in 24..56usize {
                let i = (y * 80 + x) * 4;
                u8_px[i] = 40;
                u8_px[i + 1] = 80;
                u8_px[i + 2] = 160;
                u8_px[i + 3] = 255;
            }
        }
        let surf = Surface::from_interleaved(PixelFormat::RGBA8, Rect::new(0, 0, 80, 80), &u8_px);
        g.session.edit("seed", |doc, _| {
            if let Some(l) = doc.layer_mut(aid) {
                l.content = LayerContent::Raster(surf.clone());
            }
            Ok(())
        }).unwrap();
    }
    eng.add_layer_mask("revealAll".into()).expect("add mask");
    eng.apply_cast_shadow_pro(20.0, 60.0, 4.0, 0.7, 2.0).expect("cast shadow");
    eng.apply_light_wrap_pro(4.0, 0.8).expect("light wrap");

    let doc = eng.core.lock().active_document().expect("doc");
    let flat = photocraft_compose::flatten(doc.as_ref());
    assert!(flat.px.iter().all(|p| p.iter().all(|c| c.is_finite())), "all pixels must remain finite");
    assert!(doc.layers.iter().any(|l| l.name == "Zemin Gölgesi"), "cast shadow layer must be inserted");
}

#[test]
fn test_v4210_apply_tilt_iris_pro_rejects_pixel_locked_layer() {
    let eng = test_engine();
    eng.new_document("v4210_tilt_lock".into(), 64, 64).expect("new_doc");
    eng.add_layer("LockedTop".into()).expect("add layer");
    let top_id = {
        let mut g = eng.core.lock();
        let tid = g.session.active().unwrap().active_layer().unwrap();
        let mut px = vec![0u8; 64 * 64 * 4];
        for y in 16..48usize {
            for x in 16..48usize {
                let i = (y * 64 + x) * 4;
                px[i] = 220;
                px[i + 1] = 60;
                px[i + 2] = 40;
                px[i + 3] = 255;
            }
        }
        let surf = Surface::from_interleaved(PixelFormat::RGBA8, Rect::new(0, 0, 64, 64), &px);
        g.session.edit("seed locked layer", |doc, _| {
            if let Some(l) = doc.layer_mut(tid) {
                l.content = LayerContent::Raster(surf.clone());
                l.locks.pixels = true;
            }
            Ok(())
        }).expect("seed");
        tid
    };

    let before_px = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        doc.layer(top_id).unwrap().surface().unwrap().read_region(Rect::new(0, 0, 64, 64))
    };

    eng.set_effect_target_all_layers(false).expect("single layer mode");
    let res = eng.apply_tilt_iris_pro("tilt".into(), 0.5, 0.5, 0.25, 0.2, 0.0, 12.0, 0.3);
    assert!(
        matches!(res, Err(EngineError::CommandFailed { .. })),
        "apply_tilt_iris_pro must reject pixel-locked non-background layer, got: {res:?}"
    );

    let after_px = {
        let g = eng.core.lock();
        let doc = g.session.active().unwrap().doc();
        doc.layer(top_id).unwrap().surface().unwrap().read_region(Rect::new(0, 0, 64, 64))
    };
    assert_eq!(before_px, after_px, "pixel-locked layer pixels must remain untouched");
}

#[test]
fn test_v430_live_proxy_adjustment_inplace_update_and_cache_reset() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for c in rgba.chunks_exact_mut(4) {
        c[0] = 120; c[1] = 120; c[2] = 120; c[3] = 255;
    }
    eng.open_rgba_bytes("adj_v430.png".into(), 64, 64, rgba).expect("open");

    eng.update_proxy_adjustment("exposure".into(), r#"{"exposure": 0.5, "offset": 0.0, "gamma": 1.0}"#.into())
        .expect("adj 1");
    let cached_1 = eng.core.lock().proxy_adj_cache.clone().expect("proxy_adj_cache populated");
    let px_1 = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc()).into_px()
    };

    // Second update with same kind -> must reuse cached LayerId in place and change output
    eng.update_proxy_adjustment("exposure".into(), r#"{"exposure": 1.5, "offset": 0.0, "gamma": 1.0}"#.into())
        .expect("adj 2");
    let cached_2 = eng.core.lock().proxy_adj_cache.clone().expect("proxy_adj_cache kept");
    let px_2 = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc()).into_px()
    };
    assert_eq!(cached_1.3, cached_2.3, "same-kind adjustment must update existing layer in place");
    assert_ne!(px_1, px_2, "in-place update must change preview pixels");

    // v4.3.1: 20+ consecutive 60 FPS slider updates must not bloat proxy.session.history
    for i in 0..24 {
        let exp = -1.0 + (i as f64) * 0.1;
        eng.update_proxy_adjustment(
            "exposure".into(),
            format!(r#"{{"exposure": {exp:.2}, "offset": 0.0, "gamma": 1.0}}"#),
        )
        .expect("rapid in-place adj update");
    }
    {
        let g = eng.core.lock();
        let proxy_past = g
            .proxy_preview
            .as_ref()
            .unwrap()
            .session
            .active()
            .unwrap()
            .history
            .past_len();
        assert!(
            proxy_past <= 1,
            "proxy.session.history must stay bounded (<= 1) during 60 FPS slider drag, got {proxy_past}"
        );
    }

    // Changing kind must refresh cache
    eng.update_proxy_adjustment("vibrance".into(), r#"{"vibrance": 40.0, "saturation": 0.0}"#.into())
        .expect("adj vibrance");
    let cached_3 = eng.core.lock().proxy_adj_cache.clone().expect("proxy_adj_cache refreshed");
    assert_eq!(cached_3.0, "vibrance");

    eng.end_proxy_preview();
    assert!(eng.core.lock().proxy_adj_cache.is_none(), "end_proxy_preview must clear proxy_adj_cache");
}

#[test]
fn test_v430_local_light_mask_rayon_and_portrait_blur_rollback() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for y in 0..64usize {
        for x in 0..64usize {
            let i = (y * 64 + x) * 4;
            rgba[i] = ((x * 4) % 256) as u8;
            rgba[i + 1] = 110;
            rgba[i + 2] = 90;
            rgba[i + 3] = 255;
        }
    }
    eng.open_rgba_bytes("llm_v430.png".into(), 64, 64, rgba).expect("open");

    eng.update_proxy_local_light_mask_pro(
        "radial".into(), 0.5, 0.5, 0.85, 0.5, 0.4, false, 0.8, 0.3, 0.2, 0.2, 0.5
    ).expect("proxy local light");
    {
        let g = eng.core.lock();
        assert!(g.proxy_preview.as_ref().unwrap().clarity_blur_cache.is_some(), "clarity blur cache must populate");
    }
    let info = eng.apply_local_light_mask_pro(
        "radial".into(), 0.5, 0.5, 0.85, 0.5, 0.4, false, 0.8, 0.3, 0.2, 0.2, 0.5
    ).expect("apply local light");
    assert!(info.can_undo);

    // Flat single-color doc: smart_portrait_blur must cleanly rollback history if subject not found
    let eng_flat = test_engine();
    eng_flat.new_document("flat_portrait".into(), 64, 64).expect("new_doc");
    let before_past = super::super::helpers::history_past_len(&eng_flat.core.lock().session);
    let _ = eng_flat.smart_portrait_blur(8.0);
    let after_past = super::super::helpers::history_past_len(&eng_flat.core.lock().session);
    assert!(after_past <= before_past + 1, "smart_portrait_blur must never leak partial history steps");
}


#[test]
fn test_v432_camera_raw_gpu_fallback_on_headless_and_selection() {
    let eng = test_engine();
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for c in rgba.chunks_exact_mut(4) {
        c[0] = 110; c[1] = 120; c[2] = 130; c[3] = 255;
    }
    eng.open_rgba_bytes("v432_camraw.png".into(), 64, 64, rgba).expect("open");

    let base_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.session.active().unwrap().doc()).into_px()
    };

    // 1) Headless CI (renderer == None): update_proxy_camera_light & update_proxy_cinema_look fall back cleanly to CPU
    eng.update_proxy_camera_light(1.2, 20.0, -15.0, 15.0, 10.0, 0.0, 10.0, 5.0)
        .expect("camera_light headless fallback");
    let cam_px = {
        let g = eng.core.lock();
        let p = g.proxy_preview.as_ref().expect("proxy active");
        assert!(p.camera_raw_base_px.is_some(), "camera_raw_base_px cache must populate");
        photocraft_compose::flatten(p.session.active().unwrap().doc()).into_px()
    };
    assert_ne!(base_px, cam_px, "camera_light must alter preview pixels via CPU fallback");

    eng.update_proxy_cinema_look("golden".into(), 80.0, -20.0, 15.0)
        .expect("cinema_look headless fallback");
    let cin_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.proxy_preview.as_ref().unwrap().session.active().unwrap().doc()).into_px()
    };
    assert_ne!(base_px, cin_px, "cinema_look must alter preview pixels via CPU fallback");

    // 2) Active selection: pixels outside selection must stay untouched (DUVAR-1C)
    eng.end_proxy_preview();
    eng.select_rect(16, 16, 32, 32, false, "replace".into()).expect("select_rect");
    eng.update_proxy_camera_light(2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        .expect("camera_light with selection");
    {
        let g = eng.core.lock();
        let p = g.proxy_preview.as_ref().expect("proxy with selection");
        let flat = photocraft_compose::flatten(p.session.active().unwrap().doc());
        let outside = flat.px[2 * 64 + 2];
        let inside = flat.px[32 * 64 + 32];
        assert!(
            (outside[0] - base_px[2 * 64 + 2][0]).abs() < 0.02,
            "pixel outside selection must remain untouched, got {outside:?} vs {:?}",
            base_px[2 * 64 + 2]
        );
        assert!(
            inside[0] > outside[0] + 0.15,
            "pixel inside selection must be brightened by +2.0 EV, got inside={inside:?}, outside={outside:?}"
        );
    }

    // 3) end_proxy_preview clears proxy_preview (including camera_raw_base_px)
    eng.end_proxy_preview();
    assert!(eng.core.lock().proxy_preview.is_none());
}

#[test]
fn test_v432_camera_raw_per_pixel_detail_stays_on_cpu() {
    let mut cr_detail = photocraft_algo::camera_raw::CameraRaw::default();
    cr_detail.exposure = 0.5;
    cr_detail.sharpen_amount = 45.0;
    let inputs = photocraft_algo::camera_raw::DevelopInputs::default();
    assert!(
        photocraft_algo::camera_raw::per_pixel(&cr_detail, &inputs, 64, 64, false, None).is_none(),
        "Detail/sharpening active must return None from per_pixel (CPU fallback)"
    );

    let eng = test_engine();
    eng.new_document("v432_detail.png".into(), 64, 64).expect("new_doc");
    eng.core.lock().session.execute("edit.fill", json!({"contents": "color", "color": "#778899"})).expect("fill");
    eng.update_proxy_camera_light(0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        .expect("camera_light must succeed on CPU fallback");
}

#[test]
fn test_v432_clear_proxy_preview_resets_camera_raw_cache() {
    let eng = test_engine();
    eng.new_document("v432_clear_cache.png".into(), 64, 64).expect("new_doc");
    eng.core.lock().session.execute("edit.fill", json!({"contents": "color", "color": "#667788"})).expect("fill");

    eng.begin_proxy_preview().expect("begin_proxy_preview");
    eng.update_proxy_camera_light(0.8, 10.0, -10.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        .expect("update_proxy_camera_light");
    assert!(
        eng.core.lock().proxy_preview.as_ref().and_then(|p| p.camera_raw_base_px.as_ref()).is_some(),
        "camera_raw_base_px must be populated after update_proxy_camera_light"
    );

    eng.end_proxy_preview();
    assert!(eng.core.lock().proxy_preview.is_none(), "end_proxy_preview must drop proxy & camera_raw_base_px");

    eng.begin_proxy_preview().expect("begin_proxy_preview 2");
    eng.update_proxy_camera_light(0.4, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        .expect("update_proxy_camera_light 2");
    eng.core.lock().clear_all_live_sessions();
    assert!(eng.core.lock().proxy_preview.is_none(), "clear_all_live_sessions must drop proxy & camera_raw_base_px");
}


#[test]
fn test_v433_camera_raw_non_raster_layer_skips_gpu_path() {
    let eng = test_engine();
    eng.new_document("v433_non_raster.png".into(), 96, 96).expect("new_doc");
    eng.set_effect_target_all_layers(false).expect("single layer mode");
    eng.create_shape_layer(
        "rectangle".into(),
        16.0,
        16.0,
        64.0,
        64.0,
        "#3366CC".into(),
        "#FFFFFF".into(),
        0.0,
        0.0,
        4,
        0.0,
    )
    .expect("create_shape_layer");

    eng.begin_proxy_preview().expect("begin_proxy_preview");
    eng.update_proxy_camera_light(1.0, 15.0, -10.0, 10.0, 5.0, 0.0, 0.0, 0.0)
        .expect("update_proxy_camera_light on shape layer must succeed on CPU path");
    {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        assert!(
            proxy.camera_raw_base_px.is_none(),
            "non-raster single layer must skip GPU path (camera_raw_base_px must stay None)"
        );
    }
    eng.end_proxy_preview();
}

#[test]
fn test_v433_camera_raw_source_key_changes_across_render_generation() {
    let eng = test_engine();
    eng.new_document("v434_cache_and_aba_key.png".into(), 64, 64).expect("new_doc");
    eng.core.lock().session.execute("edit.fill", json!({"contents": "color", "color": "#556677"})).expect("fill 1");

    // 1. 60 FPS cache hit: consecutive slider ticks inside the same ProxyPreviewSession
    // must preserve the exact same source_key despite render_generation incrementing per frame.
    eng.begin_proxy_preview().expect("begin_proxy_preview 1");
    eng.update_proxy_camera_light(0.6, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        .expect("update_proxy_camera_light tick 1");
    let key1_tick1 = eng
        .core
        .lock()
        .proxy_preview
        .as_ref()
        .and_then(|p| p.camera_raw_base_px.as_ref().map(|(k, _, _, _)| *k))
        .expect("key1_tick1 must be populated");

    eng.update_proxy_camera_light(1.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        .expect("update_proxy_camera_light tick 2");
    let key1_tick2 = eng
        .core
        .lock()
        .proxy_preview
        .as_ref()
        .and_then(|p| p.camera_raw_base_px.as_ref().map(|(k, _, _, _)| *k))
        .expect("key1_tick2 must be populated");

    assert_eq!(
        key1_tick1, key1_tick2,
        "consecutive slider ticks within the same ProxyPreviewSession must hit the same Camera Raw source_key (60 FPS cache)"
    );

    // 2. ABA protection: closing proxy, editing document, and starting a new ProxyPreviewSession
    // must yield a strictly different source_key via monotonic session_uid.
    eng.end_proxy_preview();
    eng.select_rect(8, 8, 32, 32, false, "replace".into()).expect("select_rect");
    eng.fill_selection_pixels("#CC4422".into()).expect("fill_selection_pixels");
    eng.select_deselect().expect("deselect");

    eng.begin_proxy_preview().expect("begin_proxy_preview 2");
    eng.update_proxy_camera_light(0.6, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        .expect("update_proxy_camera_light session 2");
    let key2 = eng
        .core
        .lock()
        .proxy_preview
        .as_ref()
        .and_then(|p| p.camera_raw_base_px.as_ref().map(|(k, _, _, _)| *k))
        .expect("key2 must be populated");

    assert_ne!(
        key1_tick1, key2,
        "monotonic session_uid must produce distinct Camera Raw source_key across proxy sessions (ABA fix)"
    );
    eng.end_proxy_preview();
}

#[test]
fn test_v437_proxy_updates_preserve_cached_proxy_base() {
    let eng = test_engine();
    eng.new_document("v437_proxy_cache_preserve.png".into(), 128, 128).expect("new_doc");
    eng.core
        .lock()
        .session
        .execute("edit.fill", json!({"contents": "color", "color": "#446688"}))
        .expect("fill");

    eng.begin_proxy_preview().expect("begin_proxy_preview 1");
    let first_base_doc = {
        let g = eng.core.lock();
        std::sync::Arc::clone(&g.cached_proxy_base.as_ref().expect("cached_proxy_base 1").base_doc)
    };
    eng.update_proxy_adjustment("hueSaturation".into(), r#"{"hue":15,"saturation":20,"lightness":0}"#.into())
        .expect("update_proxy_adjustment hueSaturation");
    eng.end_proxy_preview();

    {
        let g = eng.core.lock();
        assert!(
            g.cached_proxy_base.is_some(),
            "pure proxy updates must preserve cached_proxy_base across end_proxy_preview"
        );
    }

    eng.begin_proxy_preview().expect("begin_proxy_preview 2");
    eng.update_proxy_adjustment("curves".into(), r#"{"master":[[0,0],[128,150],[255,255]]}"#.into())
        .expect("update_proxy_adjustment curves");
    {
        let g = eng.core.lock();
        let second_base_doc = &g.proxy_preview.as_ref().expect("proxy_preview 2").base_doc;
        assert!(
            std::sync::Arc::ptr_eq(&first_base_doc, second_base_doc),
            "second effect session must reuse the exact cached_proxy_base Arc without rebuilding"
        );
    }
    eng.end_proxy_preview();
}

#[test]
fn test_v4310_update_proxy_warp_pro_smart_object_512_and_identity() {
    let eng = test_engine();
    eng.new_document("v4310_warp_proxy".into(), 1200, 900).expect("new_doc");
    eng.add_layer("SmartWarp".into()).expect("add layer");
    eng.fill_selection_pixels("#3388FF".into()).expect("fill raster");
    eng.smart_object_action("convert".into()).expect("convert to smart");

    eng.update_proxy_warp_pro("arc".into(), 50.0, 0.0, 0.0, false, "bicubic".into())
        .expect("update_proxy_warp_pro arc");

    {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy_preview populated");
        let expected_cap = proxy_standard_cap(g.proxy_max_dim);
        let max_dim = proxy.base_doc.size.width.max(proxy.base_doc.size.height);
        assert!(
            max_dim <= expected_cap && max_dim > 512,
            "v4.3.12 warp proxy must preserve full proxy_standard_cap ({expected_cap}), got {max_dim}"
        );

        let real_ds = g.session.active().expect("real active doc");
        let real_aid = real_ds.active_layer().expect("real active id");
        let real_layer = real_ds.doc().layer(real_aid).expect("real active layer");
        assert!(
            matches!(real_layer.content, LayerContent::Smart(_)),
            "real document active layer must remain Smart Object during warp proxy preview"
        );
    }

    // Identity short-circuit (bend=0, h_distort=0, v_distort=0) must succeed cleanly
    eng.update_proxy_warp_pro("arc".into(), 0.0, 0.0, 0.0, false, "bicubic".into())
        .expect("update_proxy_warp_pro identity");
    eng.end_proxy_preview();
}

#[test]
fn test_v4312_warp_pro_full_proxy_cap_smart_object_and_identity() {
    let eng = test_engine();
    eng.new_document("v4312_warp_pro".into(), 1200, 900).expect("new_doc");
    eng.add_layer("SmartWarp4312".into()).expect("add layer");
    eng.fill_selection_pixels("#22AA66".into()).expect("fill raster");
    eng.smart_object_action("convert".into()).expect("convert to smart");

    eng.update_proxy_warp_pro("arc".into(), 45.0, 10.0, -5.0, false, "bilinear".into())
        .expect("warp pro arc");
    {
        let g = eng.core.lock();
        let expected_cap = proxy_standard_cap(g.proxy_max_dim);
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        let max_dim = proxy.base_doc.size.width.max(proxy.base_doc.size.height);
        assert!(
            max_dim <= expected_cap && max_dim > 512,
            "warp pro must keep full proxy cap ({expected_cap}), got {max_dim}"
        );
        assert!(proxy.mesh_warp_base_cache.is_some(), "warp pro must populate mesh_warp_base_cache");
        let real_ds = g.session.active().expect("real active");
        let real_aid = real_ds.active_layer().expect("real aid");
        let real_layer = real_ds.doc().layer(real_aid).expect("real layer");
        assert!(matches!(real_layer.content, LayerContent::Smart(_)));
    }
    eng.update_proxy_warp_pro("arc".into(), 0.0, 0.0, 0.0, false, "bilinear".into())
        .expect("warp pro identity");
    eng.end_proxy_preview();
}

#[test]
fn test_v4312_mesh_warp_fast_interpolations_and_full_proxy_cap() {
    let eng = test_engine();
    eng.new_document("v4312_mesh_warp".into(), 1200, 900).expect("new_doc");
    eng.fill_selection_pixels("#CC4422".into()).expect("fill");
    let mut pts = Vec::with_capacity(18);
    for r in 0..3 {
        for c in 0..3 {
            let x = c as f32 * 600.0 + if r == 1 && c == 1 { 40.0 } else { 0.0 };
            let y = r as f32 * 450.0 + if r == 1 && c == 1 { -30.0 } else { 0.0 };
            pts.push(x);
            pts.push(y);
        }
    }
    for interp in ["nearest", "bilinear", "bicubic"] {
        eng.update_proxy_mesh_warp_fast(
            vec![0.0, 0.0, 1200.0, 900.0],
            3,
            3,
            pts.clone(),
            interp.into(),
        )
        .expect("mesh warp interp");
    }
    {
        let g = eng.core.lock();
        let expected_cap = proxy_standard_cap(g.proxy_max_dim);
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        let max_dim = proxy.base_doc.size.width.max(proxy.base_doc.size.height);
        assert!(
            max_dim <= expected_cap && max_dim > 512,
            "mesh warp must keep full proxy cap ({expected_cap}), got {max_dim}"
        );
        assert!(proxy.mesh_warp_base_cache.is_some());
    }
    eng.end_proxy_preview();
}

#[test]
fn test_v4312_cas_proxy_base_cache_reuse_and_full_proxy_cap() {
    let eng = test_engine();
    eng.new_document("v4312_cas".into(), 1200, 900).expect("new_doc");
    eng.fill_selection_pixels("#4466AA".into()).expect("fill");

    eng.update_proxy_content_aware_scale_pro(90.0, 100.0, 80.0, true, vec![])
        .expect("cas frame 1");
    let (uid_1, work_w_1) = {
        let g = eng.core.lock();
        let expected_cap = proxy_standard_cap(g.proxy_max_dim);
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        let max_dim = proxy.base_doc.size.width.max(proxy.base_doc.size.height);
        assert!(
            max_dim <= expected_cap && max_dim > 512,
            "CAS proxy must keep full proxy cap ({expected_cap}), got {max_dim}"
        );
        let cache = proxy.cas_base_cache.as_ref().expect("cas_base_cache populated");
        assert!(cache.work_w <= 360 && cache.work_h <= 360);
        (proxy.session_uid, cache.work_w)
    };

    eng.update_proxy_content_aware_scale_pro(85.0, 100.0, 60.0, true, vec![])
        .expect("cas frame 2");
    {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        assert_eq!(proxy.session_uid, uid_1, "CAS must reuse proxy session");
        let cache = proxy.cas_base_cache.as_ref().expect("cas_base_cache reused");
        assert_eq!(cache.work_w, work_w_1);
        let real_doc = g.session.active().expect("real active").doc();
        assert_eq!(real_doc.size.width, 1200);
        assert_eq!(real_doc.size.height, 900);
    }
    eng.end_proxy_preview();
}

#[test]
fn test_v4313_warp_surface_fast_triangles_and_warp_pro_direction_match() {
    fn alpha_centroid(surf: &Surface) -> (f64, f64) {
        let cb = surf.content_bounds();
        assert!(!cb.is_empty(), "surface must have non-empty content bounds");
        let w = cb.width() as usize;
        let h = cb.height() as usize;
        let mut px = vec![[0.0f32; 4]; w * h];
        surf.read_rgba_into(cb, &mut px);
        let (mut sum_a, mut sum_x, mut sum_y) = (0.0f64, 0.0f64, 0.0f64);
        for y in 0..h {
            for x in 0..w {
                let a = px[y * w + x][3] as f64;
                if a > 0.01 {
                    sum_a += a;
                    sum_x += a * (cb.x0 as f64 + x as f64 + 0.5);
                    sum_y += a * (cb.y0 as f64 + y as f64 + 0.5);
                }
            }
        }
        assert!(sum_a > 0.0, "surface must contain visible alpha");
        (sum_x / sum_a, sum_y / sum_a)
    }

    // 1) Direct translation check: map(x, y) = (x + 12.0, y) must shift content RIGHT (+12 px), never LEFT
    let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
    let block_rect = Rect::new(16, 24, 32, 40);
    let block_bytes = vec![255u8; 16 * 16 * 4];
    let src_surf = Surface::from_interleaved(fmt, block_rect, &block_bytes);
    let (cx_before, cy_before) = alpha_centroid(&src_surf);
    let shifted = warp_surface_fast_triangles(
        &src_surf,
        Rect::new(0, 0, 64, 64),
        |x, y| (x + 12.0, y),
        20,
        photocraft_algo::transform::Interp::Bilinear,
    );
    let (cx_after, cy_after) = alpha_centroid(&shifted);
    assert!(
        (cx_after - (cx_before + 12.0)).abs() < 2.0,
        "warp_surface_fast_triangles must shift RIGHT by +12px: before={cx_before}, after={cx_after}"
    );
    assert!(
        (cy_after - cy_before).abs() < 1.5,
        "y centroid should remain unchanged: before={cy_before}, after={cy_after}"
    );

    // 2) update_proxy_warp_pro vs apply_warp_pro direction match on ("arc", -50, -80, 0, false)
    let eng = test_engine();
    eng.new_document("v4313_dir_match".into(), 200, 200).expect("new_doc");
    eng.add_layer("WarpTarget".into()).expect("add layer");
    eng.fill_selection_pixels("#3399FF".into()).expect("fill raster");

    let (base_cx, base_cy) = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let aid = ds.active_layer().expect("active layer");
        let layer = ds.doc().layer(aid).expect("layer");
        let LayerContent::Raster(ref s) = layer.content else {
            panic!("expected raster layer");
        };
        alpha_centroid(s)
    };

    eng.update_proxy_warp_pro("arc".into(), -50.0, -80.0, 0.0, false, "bicubic".into())
        .expect("update_proxy_warp_pro");
    let (proxy_cx, proxy_cy, proxy_scale) = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy active");
        let ds = proxy.session.active().expect("proxy doc");
        let aid = ds.active_layer().expect("proxy active layer");
        let layer = ds.doc().layer(aid).expect("proxy layer");
        let LayerContent::Raster(ref s) = layer.content else {
            panic!("expected raster proxy layer");
        };
        let (cx, cy) = alpha_centroid(s);
        (cx, cy, proxy.scale as f64)
    };
    eng.end_proxy_preview();

    eng.apply_warp_pro("arc".into(), -50.0, -80.0, 0.0, false, "bicubic".into())
        .expect("apply_warp_pro");
    let (apply_cx, apply_cy) = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let aid = ds.active_layer().expect("active layer");
        let layer = ds.doc().layer(aid).expect("layer");
        let LayerContent::Raster(ref s) = layer.content else {
            panic!("expected raster layer after apply");
        };
        alpha_centroid(s)
    };

    let proxy_dx = (proxy_cx / proxy_scale) - base_cx;
    let proxy_dy = (proxy_cy / proxy_scale) - base_cy;
    let apply_dx = apply_cx - base_cx;
    let apply_dy = apply_cy - base_cy;
    assert!(
        proxy_dx * apply_dx > 0.0,
        "proxy and apply X shift must have same sign: proxy_dx={proxy_dx}, apply_dx={apply_dx}"
    );
    assert!(
        proxy_dy * apply_dy > 0.0,
        "proxy and apply Y shift must have same sign: proxy_dy={proxy_dy}, apply_dy={apply_dy}"
    );
}

#[test]
fn test_v4314_proxy_quality_high_2048_tier() {
    let eng = test_engine();
    eng.set_proxy_quality(2048);
    let g = eng.core.lock();
    assert_eq!(g.proxy_max_dim, 2048);
    assert_eq!(proxy_standard_cap(g.proxy_max_dim), 2048);
    assert_eq!(proxy_heavy_cap(g.proxy_max_dim), 1280);
}

#[test]
fn test_v4314_proxy_quality_ultra_4096_tier_and_clamp() {
    let eng = test_engine();
    eng.set_proxy_quality(4096);
    {
        let g = eng.core.lock();
        assert_eq!(g.proxy_max_dim, 4096);
        assert_eq!(proxy_standard_cap(g.proxy_max_dim), 4096);
        assert_eq!(proxy_heavy_cap(g.proxy_max_dim), 2048);
    }
    eng.set_proxy_quality(9999);
    {
        let g = eng.core.lock();
        assert_eq!(g.proxy_max_dim, 4096);
    }
}

#[test]
fn test_v4314_proxy_quality_medium_low_potato_tiers() {
    let eng = test_engine();
    // Default EngineCore::new() matches Medium (1280px)
    {
        let g = eng.core.lock();
        assert_eq!(g.proxy_max_dim, 1280);
        assert_eq!(proxy_standard_cap(1280), 1280);
        assert_eq!(proxy_heavy_cap(1280), 960);
    }
    eng.set_proxy_quality(768);
    {
        let g = eng.core.lock();
        assert_eq!(g.proxy_max_dim, 768);
        assert_eq!(proxy_standard_cap(768), 768);
        assert_eq!(proxy_heavy_cap(768), 576);
    }
    eng.set_proxy_quality(512);
    {
        let g = eng.core.lock();
        assert_eq!(g.proxy_max_dim, 512);
        assert_eq!(proxy_standard_cap(512), 512);
        assert_eq!(proxy_heavy_cap(512), 384);
    }
}
