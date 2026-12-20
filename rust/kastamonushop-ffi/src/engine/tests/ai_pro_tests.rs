use photocraft_color::PixelFormat;
use photocraft_doc::LayerContent;
use photocraft_geom::Rect;
use photocraft_raster::Surface;

use super::super::helpers::history_past_len;
use super::super::types::EngineError;
use super::test_engine;

fn make_two_tone_doc(w: u32, h: u32) -> super::super::KastamonuEngine {
    let eng = test_engine();
    eng.new_document("ai_test".into(), w, h).expect("new_doc");
    // Paint left half bright white (255,255,255,255), right half dark blue (16,24,48,255)
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            if x < w / 2 {
                rgba[idx] = 245;
                rgba[idx + 1] = 245;
                rgba[idx + 2] = 245;
                rgba[idx + 3] = 255;
            } else {
                rgba[idx] = 16;
                rgba[idx + 1] = 24;
                rgba[idx + 2] = 48;
                rgba[idx + 3] = 255;
            }
        }
    }
    let mut g = eng.core.lock();
    let aid = g.session.active().expect("active").active_layer().expect("active layer");
    let surf = Surface::from_interleaved(PixelFormat::RGBA8, Rect::new(0, 0, w as i32, h as i32), &rgba);
    g.session
        .edit("Seed AI Layer", |doc, _| {
            if let Some(l) = doc.layer_mut(aid) {
                l.content = LayerContent::Raster(surf.clone());
            }
            Ok(())
        })
        .expect("seed raster");
    drop(g);
    eng
}

fn make_center_mask(mw: u32, mh: u32) -> Vec<u8> {
    let mut mask = vec![0u8; (mw * mh) as usize];
    for y in (mh / 4)..(mh * 3 / 4) {
        for x in (mw / 4)..(mw * 3 / 4) {
            mask[(y * mw + x) as usize] = 255;
        }
    }
    mask
}

#[test]
fn test_v400_render_active_layer_rgba_for_ai_dimensions_and_channels() {
    let eng = make_two_tone_doc(200, 100);
    let out = eng.render_active_layer_rgba_for_ai(100, false).expect("render for ai");
    assert_eq!(out.width, 100);
    assert_eq!(out.height, 50);
    assert_eq!(out.rgba.len(), 100 * 50 * 4);
    // Left side should be bright white, right side dark
    let left_r = out.rgba[(25 * 100 + 10) * 4];
    let right_r = out.rgba[(25 * 100 + 90) * 4];
    assert!(left_r > 220, "expected bright left pixel, got {left_r}");
    assert!(right_r < 40, "expected dark right pixel, got {right_r}");
}

#[test]
fn test_v400_preview_repreview_commit_and_single_undo_all_three_modes() {
    for mode in ["mask", "selection", "cutout_layer"] {
        let eng = make_two_tone_doc(64, 64);
        let before_px = {
            let g = eng.core.lock();
            photocraft_compose::flatten(g.active_document().expect("doc").as_ref())
                .px
                .clone()
        };
        let before_layers = eng.get_layers().expect("layers").len();
        let before_past = {
            let g = eng.core.lock();
            history_past_len(&g.session)
        };

        let mask = make_center_mask(32, 32);
        // First preview
        eng.preview_ai_matte_pro(mask.clone(), 32, 32, mode.into(), true, 0.0, 1.0, 0.0, false)
            .expect("first preview");
        // Second preview with adjusted sliders (must roll back first preview cleanly)
        eng.preview_ai_matte_pro(mask, 32, 32, mode.into(), true, -1.0, 1.4, 2.0, false)
            .expect("second preview");
        // Commit collapses into exactly 1 Undo step
        eng.commit_ai_matte_pro().expect("commit");

        let after_past = {
            let g = eng.core.lock();
            history_past_len(&g.session)
        };
        assert_eq!(
            after_past,
            before_past + 1,
            "mode={mode} commit must collapse into exactly +1 Undo step"
        );

        match mode {
            "mask" => {
                let after_px = {
                    let g = eng.core.lock();
                    photocraft_compose::flatten(g.active_document().expect("doc").as_ref())
                        .px
                        .clone()
                };
                assert_ne!(after_px, before_px, "mask mode must change flattened pixels");
            }
            "selection" => {
                let has_sel = {
                    let g = eng.core.lock();
                    g.active_document()
                        .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
                        .unwrap_or(false)
                };
                assert!(has_sel, "selection mode must populate document selection");
            }
            "cutout_layer" => {
                let after_layers = eng.get_layers().expect("layers").len();
                assert_eq!(after_layers, before_layers + 1, "cutout_layer mode must add 1 layer");
            }
            _ => unreachable!(),
        }

        // Single undo restores original document completely
        eng.undo().expect("single undo");
        let undone_past = {
            let g = eng.core.lock();
            history_past_len(&g.session)
        };
        assert_eq!(undone_past, before_past, "mode={mode} undo must restore history depth");
        assert_eq!(eng.get_layers().expect("layers").len(), before_layers);
        let undone_px = {
            let g = eng.core.lock();
            photocraft_compose::flatten(g.active_document().expect("doc").as_ref())
                .px
                .clone()
        };
        assert_eq!(undone_px, before_px, "mode={mode} single undo must restore original pixels");
        if mode == "selection" {
            let has_sel = {
                let g = eng.core.lock();
                g.active_document()
                    .and_then(|d| d.selection.as_ref().map(|s| !s.content_bounds().is_empty()))
                    .unwrap_or(false)
            };
            assert!(!has_sel, "selection mode undo must clear selection");
        }
    }
}

#[test]
fn test_v400_cancel_ai_matte_pro_restores_document_cleanly() {
    let eng = make_two_tone_doc(64, 64);
    let before_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().expect("doc").as_ref())
            .px
            .clone()
    };
    let before_past = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    let mask = make_center_mask(32, 32);
    eng.preview_ai_matte_pro(mask, 32, 32, "mask".into(), false, 0.0, 1.0, 0.0, false)
        .expect("preview");
    eng.cancel_ai_matte_pro().expect("cancel");

    let after_past = {
        let g = eng.core.lock();
        history_past_len(&g.session)
    };
    assert_eq!(after_past, before_past, "cancel must leave zero Undo residue");
    let after_px = {
        let g = eng.core.lock();
        photocraft_compose::flatten(g.active_document().expect("doc").as_ref())
            .px
            .clone()
    };
    assert_eq!(after_px, before_px, "cancel must restore original pixels verbatim");
}

#[test]
fn test_v400_guided_filter_sharpens_edge_and_guards_locked_bad_len_and_nan() {
    let eng = make_two_tone_doc(64, 64);
    // Soft ramp mask across the sharp x=32 luminance boundary
    let mut soft_mask = vec![0u8; 64 * 64];
    for y in 0..64 {
        for x in 0..64 {
            let v = if x < 20 {
                255
            } else if x > 44 {
                0
            } else {
                ((44 - x) * 255 / 24) as u8
            };
            soft_mask[y * 64 + x] = v;
        }
    }
    eng.preview_ai_matte_pro(soft_mask.clone(), 64, 64, "mask".into(), true, 0.0, 1.0, 0.0, false)
        .expect("guided preview");
    let (left_val, right_val) = {
        let g = eng.core.lock();
        let ds = g.session.active().expect("active");
        let aid = ds.active_layer().expect("layer");
        let layer = ds.doc().layer(aid).expect("layer ref");
        let mask = layer.mask.as_ref().expect("mask attached");
        let raw = mask.surface.read_region(Rect::new(0, 0, 64, 64));
        let stride = mask.surface.channels().max(1) as usize;
        // Just left vs just right of the sharp luminance edge at x=32
        (raw[(32 * 64 + 28) * stride], raw[(32 * 64 + 36) * stride])
    };
    assert!(
        left_val - right_val > 0.35,
        "guided filter must align mask sharply to luminance edge (left={left_val}, right={right_val})"
    );
    eng.cancel_ai_matte_pro().expect("cancel guided");

    // Bad mask length guard
    let err_len = eng.preview_ai_matte_pro(vec![128u8; 10], 32, 32, "mask".into(), false, 0.0, 1.0, 0.0, false);
    assert!(matches!(err_len, Err(EngineError::InvalidParams { .. })));

    // NaN float guard
    let err_nan = eng.preview_ai_matte_pro(vec![128u8; 16], 4, 4, "mask".into(), false, f32::NAN, 1.0, 0.0, false);
    assert!(matches!(err_nan, Err(EngineError::InvalidParams { .. })));

    // Locked layer guard
    {
        let mut g = eng.core.lock();
        let aid = g.session.active().expect("active").active_layer().expect("layer");
        g.session
            .edit("Lock layer", |doc, _| {
                if let Some(l) = doc.layer_mut(aid) {
                    l.locks.pixels = true;
                }
                Ok(())
            })
            .expect("lock layer");
    }
    let err_render = eng.render_active_layer_rgba_for_ai(256, false);
    assert!(matches!(err_render, Err(EngineError::CommandFailed { .. })));
    let err_preview = eng.preview_ai_matte_pro(vec![128u8; 16], 4, 4, "mask".into(), false, 0.0, 1.0, 0.0, false);
    assert!(matches!(err_preview, Err(EngineError::CommandFailed { .. })));
}

#[test]
fn test_v418_render_active_layer_rgba_for_ai_sample_all_layers() {
    let eng = make_two_tone_doc(120, 80);
    // Add top layer L2 with a solid red square in the right half (x: 70..110, y: 20..60)
    eng.add_layer("RedOverlay".into()).expect("add layer");
    let layers = eng.get_layers().expect("layers");
    let l2_id = layers.iter().find(|l| l.is_active).expect("active l2").id;
    {
        let mut g = eng.core.lock();
        let mut rgba = vec![0u8; 120 * 80 * 4];
        for y in 20..60 {
            for x in 70..110 {
                let idx = (y * 120 + x) * 4;
                rgba[idx] = 240;
                rgba[idx + 1] = 20;
                rgba[idx + 2] = 20;
                rgba[idx + 3] = 255;
            }
        }
        let surf = Surface::from_interleaved(PixelFormat::RGBA8, Rect::new(0, 0, 120, 80), &rgba);
        g.session
            .edit("Seed L2", |doc, _| {
                if let Some(l) = doc.layer_mut(photocraft_doc::LayerId(l2_id)) {
                    l.content = LayerContent::Raster(surf.clone());
                }
                Ok(())
            })
            .expect("seed l2");
    }

    // Active layer is L2: sample_all_layers = false has transparent left half (alpha == 0)
    let single = eng.render_active_layer_rgba_for_ai(90, false).expect("single");
    assert_eq!(single.width, 90);
    assert_eq!(single.height, 60);
    let left_idx = (30 * 90 + 15) * 4;
    let right_idx = (30 * 90 + 67) * 4;
    assert_eq!(single.rgba[left_idx + 3], 0, "single layer left half must be transparent");
    assert!(single.rgba[right_idx] > 200, "single layer right half must be red");

    // sample_all_layers = true includes L1 white left half + L2 red right half
    let all = eng.render_active_layer_rgba_for_ai(90, true).expect("all");
    assert_eq!(all.width, 90);
    assert_eq!(all.height, 60);
    assert!(all.rgba[left_idx] > 220 && all.rgba[left_idx + 3] > 240, "composite left must show L1 white");
    assert!(all.rgba[right_idx] > 200 && all.rgba[right_idx + 1] < 50, "composite right must show L2 red");
}

#[test]
fn test_v419_render_generation_advances_on_pixel_edit_and_undo() {
    let eng = test_engine();
    eng.new_document("v419_gen.png".into(), 64, 64).expect("new doc");
    let g0 = eng.get_render_generation();

    eng.select_rect(8, 8, 24, 24, false, "replace".into()).expect("select_rect");
    eng.fill_selection_pixels("#FF3366".into()).expect("fill_selection_pixels");
    let g1 = eng.get_render_generation();
    assert!(g1 > g0, "render_generation must advance after pixel edit: g0={g0}, g1={g1}");

    eng.undo().expect("undo");
    let g2 = eng.get_render_generation();
    assert!(g2 > g1, "render_generation must advance after undo: g1={g1}, g2={g2}");
}


#[test]
fn test_v432_detect_faces_offline_empty_and_bounds() {
    let eng = test_engine();
    eng.new_document("v432_faces_flat.png".into(), 64, 64).expect("new_doc");

    let faces = eng.detect_faces_offline(true, 0.5).expect("detect_faces_offline flat");
    assert!(faces.is_empty(), "flat white canvas must detect 0 faces");

    // NaN / Inf / negative min_score must be safely clamped without panic
    let faces_nan = eng.detect_faces_offline(true, f32::NAN).expect("detect_faces_offline NaN");
    assert!(faces_nan.is_empty());
    let faces_neg = eng.detect_faces_offline(false, -5.0).expect("detect_faces_offline neg");
    assert!(faces_neg.is_empty());
    let faces_inf = eng.detect_faces_offline(true, f32::INFINITY).expect("detect_faces_offline inf");
    assert!(faces_inf.is_empty());
}
