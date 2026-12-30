use super::{test_engine, test_exec};
use std::sync::Arc;
use parking_lot::Mutex;
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_doc::{Layer, LayerContent, LayerId};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::json;
use super::super::{EngineCore, KastamonuEngine};
use super::super::types::StrokeSample;
use super::super::helpers::history_past_len;
use super::super::proxy::{ensure_proxy_preview_heavy_locked, ensure_proxy_preview_locked};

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

    // Potato tier: 320px (standard & heavy both 320x240)
    eng.set_proxy_quality(320);
    {
        let mut guard = eng.core.lock();
        ensure_proxy_preview_locked(&mut guard).expect("potato standard proxy");
        let p = guard.proxy_preview.as_ref().expect("proxy exists");
        assert_eq!(p.base_doc.size.width, 320);
        assert_eq!(p.base_doc.size.height, 240);
        ensure_proxy_preview_heavy_locked(&mut guard).expect("potato heavy proxy");
        let p_h = guard.proxy_preview.as_ref().expect("heavy proxy exists");
        assert_eq!(p_h.base_doc.size.width, 320);
        assert_eq!(p_h.base_doc.size.height, 240);
    }

    // Medium tier: 768px -> heavy target=576; v4.3.1 div_ceil(1600, 576) = 3 -> 534x400 <= 576x432
    eng.set_proxy_quality(768);
    {
        let mut guard = eng.core.lock();
        ensure_proxy_preview_heavy_locked(&mut guard).expect("medium heavy proxy");
        let p_h = guard.proxy_preview.as_ref().expect("medium heavy proxy exists");
        assert!(
            p_h.base_doc.size.width <= 576 && p_h.base_doc.size.height <= 432,
            "medium heavy proxy must never exceed 576x432 budget, got {}x{}",
            p_h.base_doc.size.width,
            p_h.base_doc.size.height
        );
        assert_eq!(p_h.base_doc.size.width, 534);
        assert_eq!(p_h.base_doc.size.height, 400);
    }

    // Populate prewarm cache, then switch to High tier (1280px) -> must clear cached_proxy_base
    eng.prewarm_proxy_cache();
    eng.set_proxy_quality(1280);
    {
        let mut guard = eng.core.lock();
        assert!(
            guard.cached_proxy_base.is_none(),
            "set_proxy_quality must invalidate cached_proxy_base"
        );
        ensure_proxy_preview_locked(&mut guard).expect("high standard proxy");
        let p = guard.proxy_preview.as_ref().expect("high proxy exists");
        assert!(
            p.base_doc.size.width <= 1280 && p.base_doc.size.height <= 960,
            "high standard proxy must stay within 1280x960 budget, got {}x{}",
            p.base_doc.size.width,
            p.base_doc.size.height
        );
        assert_eq!(p.base_doc.size.width, 800);
        assert_eq!(p.base_doc.size.height, 600);

        ensure_proxy_preview_heavy_locked(&mut guard).expect("high heavy proxy");
        let p_h = guard.proxy_preview.as_ref().expect("high heavy proxy exists");
        assert!(
            p_h.base_doc.size.width <= 960 && p_h.base_doc.size.height <= 720,
            "high heavy proxy must stay within 960x720 budget, got {}x{}",
            p_h.base_doc.size.width,
            p_h.base_doc.size.height
        );
        assert_eq!(p_h.base_doc.size.width, 800);
        assert_eq!(p_h.base_doc.size.height, 600);
    }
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
    let mut flat_pts = Vec::with_capacity(32);
    for r in 0..4 {
        for c in 0..4 {
            let x = 20.0 + (c as f64) * 80.0 / 3.0;
            let y = 20.0 + (r as f64) * 80.0 / 3.0 + if r == 1 && c == 1 { 8.0 } else { 0.0 };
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
    let info2 = eng.apply_mesh_warp_pro(warp_json).unwrap();
    assert!(info2.can_undo);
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
fn test_v2911_mesh_warp_and_free_distort_auto_unlock_background() {
    let eng = test_engine();
    eng.new_document("bg_test.png".into(), 128, 128).unwrap();
    let _ = test_exec(&eng, "layer.new.backgroundFromLayer", "{}");

    let mut pts = Vec::new();
    let mut flat_pts = Vec::with_capacity(32);
    for r in 0..4 {
        for c in 0..4 {
            let x = 10.0 + (c as f64) * 108.0 / 3.0;
            let y = 10.0 + (r as f64) * 108.0 / 3.0 + if r == 1 && c == 1 { 6.0 } else { 0.0 };
            pts.push(json!([x, y]));
            flat_pts.push(x as f32);
            flat_pts.push(y as f32);
        }
    }
    let warp_params = json!({
        "style": "custom",
        "rect": [10.0, 10.0, 118.0, 118.0],
        "mesh": { "us": [0.0, 1.0], "vs": [0.0, 1.0], "points": pts },
        "interpolation": "bicubic"
    }).to_string();
    eng.update_proxy_mesh_warp_fast(vec![10.0, 10.0, 118.0, 118.0], 4, 4, flat_pts, "bilinear".into()).expect("proxy mesh warp on bg");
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
        StrokeSample { x: 25.0, y: 25.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
        StrokeSample { x: 40.0, y: 40.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 , twist: 0.0, time_ms: 0.0 },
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
fn test_v2976_smart_object_oriented_bounds_and_rot_deg() {
    let eng = test_engine();
    eng.new_document("obb_smart_test".into(), 300, 300).expect("new_doc");
    eng.add_layer("Obj".into()).expect("add layer");
    eng.fill_selection_pixels("#3399FF".into()).expect("fill raster");

    // Explicitly convert to Smart Object, then scale to 50% and rotate +30 deg
    eng.smart_object_action("convert".into()).expect("convert to smart");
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
    eng.smart_object_action("convert".into()).expect("convert to smart");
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
fn test_v324_merge_down_adjustment_chain_preserves_exact_pixels_and_single_undo() {
    let eng = test_engine();
    eng.new_document("adj_chain".into(), 64, 64).expect("new_document");
    let w = 64usize;
    let h = 64usize;
    let bg_id = eng.get_layers().expect("layers")[0].id;
    {
        let mut g = eng.core.lock();
        g.session.edit("fill_pattern", |doc, _| {
            if let Some(l) = doc.layer_mut(LayerId(bg_id)) {
                if let LayerContent::Raster(surf) = &mut l.content {
                    let rect = Rect::new(0, 0, w as i32, h as i32);
                    let mut buf = vec![0.0f32; w * h * 4];
                    for y in 0..h {
                        for x in 0..w {
                            let idx = (y * w + x) * 4;
                            buf[idx] = x as f32 / (w - 1) as f32;
                            buf[idx + 1] = y as f32 / (h - 1) as f32;
                            buf[idx + 2] = 0.25 + 0.5 * (((x + y) % 16) as f32 / 15.0);
                            buf[idx + 3] = 1.0;
                        }
                    }
                    surf.write_region_par(rect, &buf);
                }
            }
            Ok(())
        }).expect("fill_pattern");
    }
    let raw_bg = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().expect("doc").as_ref()).px.clone()
    };

    eng.apply_adjustment_once(
        "curves".into(),
        r#"{"points":[[0,0],[64,32],[128,168],[192,224],[255,255]]}"#.into(),
    )
    .expect("curves adjustment");
    eng.apply_adjustment_once(
        "levels".into(),
        r#"{"inBlack":18,"gamma":1.25,"inWhite":225,"outBlack":12,"outWhite":242}"#.into(),
    )
    .expect("levels adjustment");

    assert_eq!(eng.get_layers().expect("layers").len(), 3);
    let before = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().expect("doc").as_ref()).px.clone()
    };
    let max_adj_delta = before
        .iter()
        .zip(raw_bg.iter())
        .flat_map(|(a, b)| (0..3).map(move |c| (a[c] - b[c]).abs()))
        .fold(0.0f32, f32::max);
    assert!(
        max_adj_delta > 0.05,
        "adjustments must visibly modify pixels before merge, delta={}",
        max_adj_delta
    );

    let merged = eng.merge_layer_down().expect("chain-to-base merge_layer_down");
    assert_eq!(merged.len(), 1, "all adjustments must bake cleanly into base layer");

    let after = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().expect("doc").as_ref()).px.clone()
    };
    assert_eq!(after.len(), before.len());
    let max_diff = after
        .iter()
        .zip(before.iter())
        .flat_map(|(a, b)| (0..4).map(move |c| (a[c] - b[c]).abs()))
        .fold(0.0f32, f32::max);
    assert!(
        max_diff <= (1.0 / 255.0) + 1e-4,
        "merged pixels must match pre-merge composite (max_diff={})",
        max_diff
    );

    eng.undo().expect("single undo");
    assert_eq!(
        eng.get_layers().expect("layers after undo").len(),
        3,
        "single undo must restore all 3 layers"
    );
}

#[test]
fn test_v324_merge_down_only_adjustments_without_pixel_base_fails_safely() {
    let eng = test_engine();
    eng.new_document("only_adj".into(), 64, 64).expect("new_document");
    eng.apply_adjustment_once(
        "curves".into(),
        r#"{"points":[[0,0],[128,160],[255,255]]}"#.into(),
    )
    .expect("curves");
    eng.apply_adjustment_once(
        "levels".into(),
        r#"{"inBlack":10,"gamma":1.1,"inWhite":240,"outBlack":0,"outWhite":255}"#.into(),
    )
    .expect("levels");
    {
        let mut g = eng.core.lock();
        g.session.edit("remove_bg", |doc, _| {
            doc.layers.remove(0);
            Ok(())
        })
        .expect("remove bg");
    }
    assert_eq!(eng.get_layers().expect("layers").len(), 2);
    let err = eng.merge_layer_down().expect_err("must reject adjustment-only stack");
    let msg = format!("{:?}", err);
    assert!(
        msg.contains("adjustment_requires_pixel_base_below"),
        "unexpected error: {}",
        msg
    );
    assert_eq!(
        eng.get_layers().expect("layers unchanged").len(),
        2,
        "no layer may be deleted on error"
    );
}

#[test]
fn test_v324_merge_down_bottom_layer_returns_no_layer_below() {
    let eng = test_engine();
    eng.new_document("bottom_only".into(), 64, 64).expect("new_document");
    assert_eq!(eng.get_layers().expect("layers").len(), 1);
    let err = eng.merge_layer_down().expect_err("must fail on bottom layer");
    let msg = format!("{:?}", err);
    assert!(
        msg.contains("no layer below"),
        "expected 'no layer below', got: {}",
        msg
    );
    assert_eq!(eng.get_layers().expect("layers unchanged").len(), 1);
}


#[test]
fn test_v340_merge_visible_and_delete_hidden_layers() {
    let eng = test_engine();
    eng.new_document("v340_merge_vis".into(), 64, 64).expect("new_document");
    eng.add_layer("VisibleTop".into()).expect("add VisibleTop");
    eng.add_layer("HiddenLayer".into()).expect("add HiddenLayer");
    let layers = eng.get_layers().expect("layers");
    assert_eq!(layers.len(), 3);
    let hidden_id = layers
        .iter()
        .find(|l| l.name == "HiddenLayer")
        .expect("HiddenLayer")
        .id;
    eng.set_layer_visibility(hidden_id, false).expect("hide layer");

    eng.merge_visible_layers_pro().expect("merge_visible_layers_pro");
    let after_merge = eng.get_layers().expect("after_merge");
    assert_eq!(after_merge.len(), 2, "2 visible layers should merge to 1 while hidden layer remains");
    assert!(
        after_merge.iter().any(|l| l.id == hidden_id && !l.visible),
        "hidden layer must be preserved by merge_visible_layers_pro"
    );

    eng.delete_hidden_layers_pro().expect("delete_hidden_layers_pro");
    let after_del = eng.get_layers().expect("after_del");
    assert_eq!(after_del.len(), 1, "only the visible merged layer should remain");
    assert!(after_del[0].visible);
}

#[test]
fn test_v340_smart_filter_blending_and_params_roundtrip() {
    let eng = test_engine();
    eng.new_document("v340_sf_edit".into(), 64, 64).expect("new_document");
    eng.smart_object_action("convert".into()).expect("convert SO");
    eng.apply_filter_pro(
        "filter.blur.gaussianBlur".into(),
        r#"{"radius":2.0}"#.into(),
    )
    .expect("apply gaussian smart filter");

    eng.set_smart_filter_blending_pro(0, "Multiply".into(), 65.0)
        .expect("set_smart_filter_blending_pro");
    eng.set_smart_filter_params_pro(0, r#"{"radius":6.0}"#.into(), false)
        .expect("set_smart_filter_params_pro");

    let filters = eng.get_active_smart_filters().expect("get_active_smart_filters");
    assert_eq!(filters.len(), 1);
    assert!(
        filters[0].blend_mode.eq_ignore_ascii_case("Multiply"),
        "expected Multiply, got {}",
        filters[0].blend_mode
    );
    assert!(
        (filters[0].opacity - 0.65).abs() < 0.01,
        "expected opacity ~0.65, got {}",
        filters[0].opacity
    );
    assert!(
        filters[0].params_json.contains("6"),
        "expected updated radius 6 in params_json, got {}",
        filters[0].params_json
    );
}

#[test]
fn test_v340_smart_object_stack_mode_median_removes_outlier() {
    let eng = test_engine();
    eng.new_document("v340_stack_median".into(), 32, 32).expect("new_document");
    eng.add_layer("Frame1".into()).expect("Frame1");
    eng.add_layer("Frame2".into()).expect("Frame2");
    eng.add_layer("Frame3".into()).expect("Frame3");
    let layers = eng.get_layers().expect("layers");
    let frame_ids: Vec<u64> = layers
        .iter()
        .filter(|l| l.name.starts_with("Frame"))
        .map(|l| l.id)
        .collect();
    assert_eq!(frame_ids.len(), 3);
    {
        let mut g = eng.core.lock();
        g.session
            .edit("fill frames", |doc, _| {
                let vals = [100u8, 100u8, 250u8];
                for (i, &fid) in frame_ids.iter().enumerate() {
                    if let Some(l) = doc.layer_mut(LayerId(fid)) {
                        let v = vals[i];
                        let px = vec![v, v, v, 255u8].repeat(32 * 32);
                        let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
                        l.content = LayerContent::Raster(Surface::from_interleaved(
                            fmt,
                            Rect::new(0, 0, 32, 32),
                            &px,
                        ));
                    }
                }
                Ok(())
            })
            .expect("fill frames");
        g.session
            .execute("layer.select", json!({ "layer": frame_ids[0], "mode": "replace" }))
            .expect("select 0");
        for &fid in &frame_ids[1..] {
            g.session
                .execute("layer.select", json!({ "layer": fid, "mode": "add" }))
                .expect("select add");
        }
        g.session
            .execute("layer.smartObjects.convertToSmartObject", json!({}))
            .expect("convert multi-layer SO");
    }
    let flatten_center_r = || -> f32 {
        let g = eng.core.lock();
        let flat = photocraft_compose::flatten(g.active_document().unwrap().as_ref());
        flat.px[16 * 32 + 16][0]
    };
    let before_r = flatten_center_r();

    eng.set_smart_object_stack_mode_pro("median".into())
        .expect("set_smart_object_stack_mode_pro median");
    let median_r = flatten_center_r();
    let expected_100 = 100.0 / 255.0;
    assert!(
        (median_r - expected_100).abs() < 0.04,
        "median stack mode must remove 250 outlier -> ~{expected_100:.3}, got {median_r:.3} (before={before_r:.3})"
    );

    eng.undo().expect("undo stack mode");
    let undone_r = flatten_center_r();
    assert!(
        (undone_r - before_r).abs() < 0.01,
        "undo must restore pre-stack-mode pixel {before_r:.3}, got {undone_r:.3}"
    );

    assert!(
        eng.set_smart_object_stack_mode_pro("invalidMode".into()).is_err(),
        "unknown stack mode must be rejected"
    );
}

#[test]
fn test_v340_auto_align_and_blend_two_pixel_layers() {
    let eng = test_engine();
    eng.new_document("v340_align_blend".into(), 64, 64).expect("new_document");
    let err = eng
        .auto_align_layers_pro(vec![], "reposition".into())
        .expect_err("single layer must fail");
    assert!(format!("{:?}", err).contains("auto_align_needs_two_pixel_layers"));

    eng.add_layer("Shot2".into()).expect("add Shot2");
    {
        let mut g = eng.core.lock();
        let ids: Vec<photocraft_doc::LayerId> = g
            .session
            .active()
            .unwrap()
            .doc()
            .layers
            .iter()
            .map(|l| l.id)
            .collect();
        g.session
            .edit("paint patterned shots", |doc, _| {
                for (idx, &lid) in ids.iter().enumerate() {
                    if let Some(l) = doc.layer_mut(lid) {
                        let shift = if idx == 1 { 2usize } else { 0usize };
                        let mut px = vec![0u8; 64 * 64 * 4];
                        for y in 0..64 {
                            for x in 0..64 {
                                let sx = (x + shift) % 64;
                                let o = (y * 64 + x) * 4;
                                let checker = ((sx / 8) + (y / 8)) % 2 == 0;
                                // 93.75% shared shifted texture for reliable auto_align;
                                // localized top-left 16x16 sharpness delta for focus-stack auto_blend.
                                if idx == 0 && x < 16 && y < 16 {
                                    let fine = ((x / 2) + (y / 2)) % 2 == 0;
                                    px[o] = if fine { 245 } else { 15 };
                                    px[o + 1] = ((sx * 3) % 255) as u8;
                                    px[o + 2] = ((y * 3) % 255) as u8;
                                } else {
                                    px[o] = if checker { 210 } else { 40 };
                                    px[o + 1] = ((sx * 3) % 255) as u8;
                                    px[o + 2] = ((y * 3) % 255) as u8;
                                }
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
                }
                Ok(())
            })
            .expect("fill patterned shots");
    }

    let flatten_px = || -> Vec<[f32; 4]> {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().unwrap().as_ref()).px.clone()
    };

    let before_align = flatten_px();
    eng.auto_align_layers_pro(vec![], "reposition".into())
        .expect("auto_align_layers_pro");
    let after_align = flatten_px();
    assert_ne!(
        after_align, before_align,
        "auto_align must mutate flattened pixels"
    );

    eng.undo().expect("undo auto_align");
    assert_eq!(
        flatten_px(), before_align,
        "undo after auto_align must restore pre-align pixels"
    );
    eng.redo().expect("redo auto_align");
    assert_eq!(
        flatten_px(), after_align,
        "redo after auto_align must restore aligned pixels"
    );

    eng.auto_blend_layers_pro(vec![], "stack".into(), true, 0.2)
        .expect("auto_blend_layers_pro");
    let after_blend = flatten_px();
    let has_blend_masks = eng.get_layers().expect("layers").iter().any(|l| l.has_mask);
    assert!(
        after_blend != after_align || has_blend_masks,
        "auto_blend must mutate pixels or generate layer masks"
    );

    eng.undo().expect("undo auto_blend");
    assert_eq!(
        flatten_px(), after_align,
        "undo after auto_blend must restore post-align pixels"
    );
}

#[test]
fn test_v341_update_smart_filter_pro_single_atomic_undo() {
    let eng = test_engine();
    eng.new_document("v341_sf_atomic".into(), 64, 64).expect("new_document");
    eng.smart_object_action("convert".into()).expect("convert SO");
    eng.apply_filter_pro(
        "filter.blur.gaussianBlur".into(),
        r#"{"radius":2.0}"#.into(),
    )
    .expect("apply gaussian smart filter");

    let initial = eng.get_active_smart_filters().expect("initial sf");
    assert_eq!(initial.len(), 1);
    let orig_blend = initial[0].blend_mode.clone();
    let orig_opacity = initial[0].opacity;

    assert!(
        eng.update_smart_filter_pro(0, "Screen".into(), 50.0, "{bad json".into(), false).is_err(),
        "invalid JSON must fail before mutating"
    );
    let after_err = eng.get_active_smart_filters().expect("after err sf");
    assert_eq!(after_err[0].blend_mode, orig_blend);
    assert!((after_err[0].opacity - orig_opacity).abs() < 0.01);

    eng.update_smart_filter_pro(0, "Multiply".into(), 60.0, r#"{"radius":8.0}"#.into(), false)
        .expect("update_smart_filter_pro");
    let updated = eng.get_active_smart_filters().expect("updated sf");
    assert!(updated[0].blend_mode.eq_ignore_ascii_case("Multiply"));
    assert!((updated[0].opacity - 0.60).abs() < 0.01);
    assert!(updated[0].params_json.contains("8"));

    eng.undo().expect("single atomic undo");
    let undone = eng.get_active_smart_filters().expect("undone sf");
    assert_eq!(undone.len(), 1);
    assert_eq!(undone[0].blend_mode, orig_blend);
    assert!((undone[0].opacity - orig_opacity).abs() < 0.01);
    assert!(undone[0].params_json.contains("2"));
}

#[test]
fn test_v423_gradient_pro_clips_to_active_non_empty_layer_only() {
    let eng = test_engine();
    eng.new_document("v423_grad_clip".into(), 64, 64).expect("new_document");
    // Fill Background solid white
    {
        let mut g = eng.core.lock();
        let ds = g.session.active_mut().expect("active doc");
        let bg_id = ds.doc().layers[0].id;
        let bg = Arc::make_mut(ds.doc_mut()).layer_mut(bg_id).expect("bg mut");
        if let LayerContent::Raster(surf) = &mut bg.content {
            let white = vec![1.0f32; 64 * 64 * 4];
            surf.write_region(Rect::new(0, 0, 64, 64), &white);
        }
    }
    // Add Layer 1 with small opaque green square only in center [24..40, 24..40]
    eng.add_layer("Layer 1".into()).expect("add layer");
    {
        let mut g = eng.core.lock();
        let ds = g.session.active_mut().expect("active doc");
        let lid = ds.active_layer().expect("active layer");
        let layer = Arc::make_mut(ds.doc_mut()).layer_mut(lid).expect("layer mut");
        if let LayerContent::Raster(surf) = &mut layer.content {
            let mut patch = vec![0.0f32; 16 * 16 * 4];
            for px in patch.chunks_exact_mut(4) {
                px[0] = 0.1;
                px[1] = 0.8;
                px[2] = 0.2;
                px[3] = 1.0;
            }
            surf.write_region(Rect::new(24, 24, 40, 40), &patch);
        }
    }

    // Single-layer target mode: gradient must clip to Layer 1
    eng.set_effect_target_all_layers(false).expect("single layer mode");
    eng.apply_gradient_pro(
        0.0,
        0.0,
        64.0,
        64.0,
        "linear".into(),
        vec!["#FF0000".into(), "#0000FF".into()],
        false,
        false,
        100.0,
    )
    .expect("apply single-layer gradient");

    let (grad_clipped, corner_px, center_px) = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let grad_layer = ds.doc().layers.last().expect("grad layer");
        let comp = photocraft_compose::flatten(ds.doc());
        (
            grad_layer.clipped,
            comp.px[4 * 64 + 4],
            comp.px[32 * 64 + 32],
        )
    };
    assert!(grad_clipped, "single-layer gradient over non-empty Layer 1 must be clipped");
    assert!(
        corner_px[0] > 0.92 && corner_px[1] > 0.92 && corner_px[2] > 0.92,
        "transparent outside area must preserve white Background, got {:?}",
        corner_px
    );
    assert!(
        center_px[1] < 0.25 && (center_px[0] > 0.3 || center_px[2] > 0.3),
        "center opaque area must receive gradient color, got {:?}",
        center_px
    );

    // Undo and re-apply with all_layers = true: corner must now be painted by gradient
    eng.undo().expect("undo clipped gradient");
    eng.set_effect_target_all_layers(true).expect("all layers mode");
    eng.apply_gradient_pro(
        0.0,
        0.0,
        64.0,
        64.0,
        "linear".into(),
        vec!["#FF0000".into(), "#0000FF".into()],
        false,
        false,
        100.0,
    )
    .expect("apply all-layers gradient");

    let (all_clipped, all_corner) = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active doc");
        let grad_layer = ds.doc().layers.last().expect("grad layer");
        let comp = photocraft_compose::flatten(ds.doc());
        (
            grad_layer.clipped,
            comp.px[4 * 64 + 4],
        )
    };
    assert!(!all_clipped, "all-layers gradient must not be clipped");
    assert!(
        all_corner[0] > 0.75 && all_corner[1] < 0.25,
        "all-layers gradient must paint corner red, got {:?}",
        all_corner
    );
}

#[test]
fn test_v425_curves_proxy_single_and_all_layers_real_pixel_diff() {
    let eng = test_engine();
    eng.new_document("v425_curves_proxy".into(), 64, 64).expect("new_document");
    {
        let mut g = eng.core.lock();
        let ds = g.session.active_mut().expect("active doc");
        let bg_id = ds.doc().layers[0].id;
        let bg = Arc::make_mut(ds.doc_mut()).layer_mut(bg_id).expect("bg mut");
        if let LayerContent::Raster(surf) = &mut bg.content {
            let mut mid = vec![0.0f32; 64 * 64 * 4];
            for px in mid.chunks_exact_mut(4) {
                px[0] = 0.5;
                px[1] = 0.5;
                px[2] = 0.5;
                px[3] = 1.0;
            }
            surf.write_region(Rect::new(0, 0, 64, 64), &mid);
        }
    }
    eng.add_layer("Layer 2".into()).expect("add layer");
    {
        let mut g = eng.core.lock();
        let ds = g.session.active_mut().expect("active doc");
        let lid = ds.active_layer().expect("active layer");
        let layer = Arc::make_mut(ds.doc_mut()).layer_mut(lid).expect("layer mut");
        if let LayerContent::Raster(surf) = &mut layer.content {
            let mut patch = vec![0.0f32; 16 * 16 * 4];
            for px in patch.chunks_exact_mut(4) {
                px[0] = 0.5;
                px[1] = 0.5;
                px[2] = 0.5;
                px[3] = 1.0;
            }
            surf.write_region(Rect::new(24, 24, 40, 40), &patch);
        }
    }

    eng.begin_proxy_preview().expect("begin_proxy_preview");
    let curves_json = r#"{"points":[[0,0],[128,235],[255,255]]}"#.to_string();

    // 1) Single-layer mode: center (Layer 2) brightens, corner (Background) stays unchanged
    eng.set_effect_target_all_layers(false).expect("single layer mode");
    eng.update_proxy_adjustment("curves".into(), curves_json.clone())
        .expect("update_proxy_adjustment single layer");
    let (single_corner, single_center) = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy_preview");
        let ds = proxy.session.active().expect("proxy active doc");
        let comp = photocraft_compose::flatten(ds.doc());
        let w = comp.rect.width().max(1) as usize;
        let h = comp.rect.height().max(1) as usize;
        (comp.px[2 * w + 2], comp.px[(h / 2) * w + (w / 2)])
    };
    assert!(
        (single_corner[0] - 0.5).abs() < 0.05,
        "single-layer curves proxy must leave Background corner ~0.5, got {:?}",
        single_corner
    );
    assert!(
        single_center[0] > 0.75,
        "single-layer curves proxy must brighten Layer 2 center >0.75, got {:?}",
        single_center
    );

    // 2) All-layers mode: both corner and center brighten
    eng.set_effect_target_all_layers(true).expect("all layers mode");
    eng.update_proxy_adjustment("curves".into(), curves_json)
        .expect("update_proxy_adjustment all layers");
    let (all_corner, all_center) = {
        let g = eng.core.lock();
        let proxy = g.proxy_preview.as_ref().expect("proxy_preview");
        let ds = proxy.session.active().expect("proxy active doc");
        let comp = photocraft_compose::flatten(ds.doc());
        let w = comp.rect.width().max(1) as usize;
        let h = comp.rect.height().max(1) as usize;
        (comp.px[2 * w + 2], comp.px[(h / 2) * w + (w / 2)])
    };
    assert!(
        all_corner[0] > 0.75 && all_center[0] > 0.75,
        "all-layers curves proxy must brighten both corner ({:?}) and center ({:?})",
        all_corner,
        all_center
    );

    // 3) Invalid JSON and unknown command must return Err (never silently swallowed)
    assert!(
        eng.update_proxy_adjustment("curves".into(), "{invalid_json".into()).is_err(),
        "invalid JSON must return Err"
    );
    assert!(
        eng.update_proxy_adjustment("nonexistent_adjustment_kind".into(), "{}".into()).is_err(),
        "unknown adjustment command must return Err"
    );
}

#[test]
fn test_v4310_transform_active_layer_keeps_raster_layer() {
    let eng = test_engine();
    eng.new_document("v4310_raster_tx".into(), 200, 200).expect("new_doc");
    eng.add_layer("Photo".into()).expect("add layer");
    eng.fill_selection_pixels("#22AA66".into()).expect("fill raster");

    eng.transform_active_layer_xy(10.0, 5.0, 80.0, 80.0, 15.0)
        .expect("transform raster layer");

    let active = eng
        .get_layers()
        .expect("get_layers")
        .into_iter()
        .find(|l| l.is_active)
        .expect("active layer");
    assert!(!active.is_smart_object, "normal raster layer must remain raster after transform_active_layer_xy");
    let g = eng.core.lock();
    let ds = g.session.active().expect("active doc");
    let aid = ds.active_layer().expect("active id");
    let layer = ds.doc().layer(aid).expect("layer");
    assert!(matches!(layer.content, LayerContent::Raster(_)), "layer content must stay LayerContent::Raster");
}

#[test]
fn test_v4310_smart_object_action_rasterize_layer() {
    let eng = test_engine();
    eng.new_document("v4310_rasterize_layer".into(), 200, 200).expect("new_doc");
    eng.add_layer("SmartPhoto".into()).expect("add layer");
    eng.fill_selection_pixels("#FF6633".into()).expect("fill raster");
    eng.smart_object_action("convert".into()).expect("convert to smart");

    let before = eng
        .get_layers()
        .expect("layers before")
        .into_iter()
        .find(|l| l.is_active)
        .expect("active before");
    assert!(before.is_smart_object, "layer must be Smart Object before rasterizeLayer");

    eng.smart_object_action("rasterizeLayer".into()).expect("rasterizeLayer");

    let after = eng
        .get_layers()
        .expect("layers after")
        .into_iter()
        .find(|l| l.is_active)
        .expect("active after");
    assert!(!after.is_smart_object, "layer must not be Smart Object after rasterizeLayer");
    assert!(!after.is_text, "layer must not be Text after rasterizeLayer");
    let g = eng.core.lock();
    let ds = g.session.active().expect("active doc");
    let aid = ds.active_layer().expect("active id");
    let layer = ds.doc().layer(aid).expect("layer");
    assert!(matches!(layer.content, LayerContent::Raster(_)), "layer content must be LayerContent::Raster");
}
