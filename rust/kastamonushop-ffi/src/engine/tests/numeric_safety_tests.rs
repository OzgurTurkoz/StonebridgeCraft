use super::super::helpers::{
    history_past_len, safe_clamp_f32, safe_clamp_f64, safe_div_f32, safe_f32, safe_f64,
};
use super::super::types::StrokeSample;
use super::super::KastamonuEngine;
use super::test_engine;

fn flatten_px(eng: &KastamonuEngine) -> Vec<[f32; 4]> {
    let g = eng.core.lock();
    photocraft_compose::flatten(g.active_document().expect("active doc").as_ref())
        .px
        .clone()
}

fn assert_all_finite(px: &[[f32; 4]], label: &str) {
    assert!(
        px.iter().all(|p| p.iter().all(|c| c.is_finite())),
        "{label}: non-finite pixel detected"
    );
}

fn count_diff_pixels(a: &[[f32; 4]], b: &[[f32; 4]]) -> usize {
    assert_eq!(a.len(), b.len(), "pixel buffer length mismatch");
    a.iter()
        .zip(b.iter())
        .filter(|(p, q)| {
            (p[0] - q[0]).abs() > 1e-3
                || (p[1] - q[1]).abs() > 1e-3
                || (p[2] - q[2]).abs() > 1e-3
                || (p[3] - q[3]).abs() > 1e-3
        })
        .count()
}

fn make_two_tone_doc(w: u32, h: u32) -> KastamonuEngine {
    let eng = test_engine();
    eng.new_document("num_safety".into(), w, h).expect("new_doc");
    eng.add_layer("ToneBase".into()).expect("add_layer");
    eng.select_rect(0, 0, w / 2, h, false, "replace".into())
        .expect("select left");
    eng.fill_selection_pixels("#223344".into())
        .expect("fill left");
    eng.select_rect((w / 2) as i32, 0, w / 2, h, false, "replace".into())
        .expect("select right");
    eng.fill_selection_pixels("#E0B060".into())
        .expect("fill right");
    eng.select_deselect().expect("deselect");
    eng
}

#[test]
fn test_helpers_safe_numeric_bounds() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let v = safe_f32(bad, 42.0);
        assert!(v.is_finite() && (v - 42.0).abs() < 1e-6);
        let c = safe_clamp_f32(bad, 1.0, 100.0, 50.0);
        assert!(c.is_finite() && (1.0..=100.0).contains(&c) && (c - 50.0).abs() < 1e-6);
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let v = safe_f64(bad, 12.5);
        assert!(v.is_finite() && (v - 12.5).abs() < 1e-9);
        let c = safe_clamp_f64(bad, -20.0, 60.0, 0.0);
        assert!(c.is_finite() && (-20.0..=60.0).contains(&c) && c.abs() < 1e-9);
    }
    for tiny in [0.0_f32, -0.0_f32, 1e-9_f32, -1e-9_f32, f32::NAN, f32::INFINITY] {
        let d = safe_div_f32(10.0, tiny, 1.0);
        assert!(d.is_finite() && (d - 1.0).abs() < 1e-6);
    }
    let ok = safe_div_f32(10.0, 2.0, 1.0);
    assert!(ok.is_finite() && (ok - 5.0).abs() < 1e-6);
}

#[test]
fn test_adjustments_and_filters_nan_safe_and_single_undo() {
    let eng = make_two_tone_doc(96, 96);

    // 1. apply_shadows_highlights: NaN/Inf safe -> valid pixel mutation -> single undo
    let before_sh = flatten_px(&eng);
    let past_sh = history_past_len(&eng.core.lock().session);
    eng.apply_shadows_highlights(
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        f32::INFINITY,
        f32::NAN,
        f32::NAN,
        f32::INFINITY,
        f32::NAN,
        f32::NEG_INFINITY,
    )
    .expect("shadows_highlights nan");
    assert_all_finite(&flatten_px(&eng), "shadows_highlights nan");
    if history_past_len(&eng.core.lock().session) > past_sh {
        eng.undo().expect("undo shadows_highlights nan");
    }
    assert_eq!(count_diff_pixels(&before_sh, &flatten_px(&eng)), 0);

    eng.apply_shadows_highlights(65.0, 50.0, 20.0, 45.0, 50.0, 20.0, 15.0, 10.0, 0.0, 0.0)
        .expect("shadows_highlights valid");
    let after_sh = flatten_px(&eng);
    assert_all_finite(&after_sh, "shadows_highlights valid");
    assert!(count_diff_pixels(&before_sh, &after_sh) > 100);
    eng.undo().expect("undo shadows_highlights valid");
    assert_eq!(count_diff_pixels(&before_sh, &flatten_px(&eng)), 0);

    // 2. apply_tilt_iris_pro: NaN/Inf safe -> valid pixel mutation -> single undo
    let before_ti = flatten_px(&eng);
    let past_ti = history_past_len(&eng.core.lock().session);
    eng.apply_tilt_iris_pro(
        "tilt".into(),
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        f32::INFINITY,
        f32::NAN,
        f32::NEG_INFINITY,
    )
    .expect("tilt_iris nan");
    assert_all_finite(&flatten_px(&eng), "tilt_iris nan");
    if history_past_len(&eng.core.lock().session) > past_ti {
        eng.undo().expect("undo tilt_iris nan");
    }
    assert_eq!(count_diff_pixels(&before_ti, &flatten_px(&eng)), 0);

    eng.apply_tilt_iris_pro("tilt".into(), 0.5, 0.5, 0.25, 0.25, 0.0, 14.0, 0.3)
        .expect("tilt_iris valid");
    let after_ti = flatten_px(&eng);
    assert_all_finite(&after_ti, "tilt_iris valid");
    assert!(count_diff_pixels(&before_ti, &after_ti) > 50);
    eng.undo().expect("undo tilt_iris valid");
    assert_eq!(count_diff_pixels(&before_ti, &flatten_px(&eng)), 0);

    // 3. apply_camera_light: NaN/Inf safe -> valid pixel mutation -> single undo
    let before_cl = flatten_px(&eng);
    let past_cl = history_past_len(&eng.core.lock().session);
    eng.apply_camera_light(
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        f32::INFINITY,
    )
    .expect("camera_light nan");
    assert_all_finite(&flatten_px(&eng), "camera_light nan");
    if history_past_len(&eng.core.lock().session) > past_cl {
        eng.undo().expect("undo camera_light nan");
    }
    assert_eq!(count_diff_pixels(&before_cl, &flatten_px(&eng)), 0);

    eng.apply_camera_light(1.2, 35.0, -25.0, 30.0, 20.0, 0.0, 25.0, 15.0)
        .expect("camera_light valid");
    let after_cl = flatten_px(&eng);
    assert_all_finite(&after_cl, "camera_light valid");
    assert!(count_diff_pixels(&before_cl, &after_cl) > 100);
    eng.undo().expect("undo camera_light valid");
    assert_eq!(count_diff_pixels(&before_cl, &flatten_px(&eng)), 0);
}

#[test]
fn test_layer_transform_nan_safe_and_locked_reject() {
    let eng = test_engine();
    eng.new_document("xform_nan".into(), 120, 120).expect("new_doc");
    eng.add_layer("Box".into()).expect("add_layer");
    eng.select_rect(30, 30, 50, 50, false, "replace".into())
        .expect("select_rect");
    eng.fill_selection_pixels("#3399FF".into()).expect("fill");
    eng.select_deselect().expect("deselect");

    let before_px = flatten_px(&eng);
    eng.transform_active_layer_xy(
        f32::NAN,
        f32::INFINITY,
        f32::NAN,
        f32::NEG_INFINITY,
        f32::INFINITY,
    )
    .expect("transform nan");
    let after_px = flatten_px(&eng);
    assert_all_finite(&after_px, "transform nan");
    assert_eq!(
        count_diff_pixels(&before_px, &after_px),
        0,
        "NaN/Inf transform must preserve layer without vanishing"
    );

    let active_id = eng
        .get_layers()
        .expect("get_layers")
        .into_iter()
        .find(|l| l.is_active)
        .expect("active layer")
        .id;
    eng.set_layer_lock(active_id, "all".into(), true)
        .expect("lock layer");
    let locked_res = eng.transform_active_layer_xy(10.0, 10.0, 100.0, 100.0, 0.0);
    assert!(locked_res.is_err(), "locked layer transform must return Err");
}

#[test]
fn test_brush_and_stroke_nan_safe_and_single_undo() {
    let eng = test_engine();
    eng.new_document("brush_nan".into(), 120, 120).expect("new_doc");
    eng.add_layer("Paint".into()).expect("add_layer");
    let before = flatten_px(&eng);

    eng.set_brush(
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        "#FF2222".into(),
    )
    .expect("set_brush nan");

    let stroke_pts = vec![
        StrokeSample { x: 20.0, y: 60.0, pressure: f32::NAN, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 60.0, y: 60.0, pressure: f32::INFINITY, tilt_x: 0.0, tilt_y: 0.0 },
        StrokeSample { x: 100.0, y: 60.0, pressure: 1.0, tilt_x: 0.0, tilt_y: 0.0 },
    ];
    eng.apply_pencil_stroke(stroke_pts, f32::NAN, f32::INFINITY, "#FF2222".into())
        .expect("apply_pencil_stroke nan");

    let after = flatten_px(&eng);
    assert_all_finite(&after, "pencil_stroke nan");
    assert!(
        count_diff_pixels(&before, &after) > 30,
        "pencil stroke must mutate pixels even with NaN/Inf brush settings"
    );

    eng.undo().expect("single undo pencil stroke");
    assert_eq!(count_diff_pixels(&before, &flatten_px(&eng)), 0);
}

#[test]
fn test_text_and_vector_mask_nan_safe_and_single_undo() {
    let eng = make_two_tone_doc(160, 160);
    let before_layers = eng.get_layers().expect("layers before").len();
    let before_px = flatten_px(&eng);

    eng.add_or_edit_text_layer(
        None,
        "TEST".into(),
        f32::NAN,
        f32::INFINITY,
        f32::NAN,
        "#FFFFFF".into(),
        "center".into(),
        "Sans".into(),
        true,
        false,
        false,
        false,
        "normal".into(),
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        f32::NAN,
        false,
        "none".into(),
        f32::INFINITY,
        f32::NAN,
        f32::NEG_INFINITY,
    )
    .expect("add_or_edit_text_layer nan");

    let after_text_layers = eng.get_layers().expect("layers after text").len();
    assert_eq!(after_text_layers, before_layers + 1);
    assert_all_finite(&flatten_px(&eng), "text nan");

    eng.undo().expect("undo text nan");
    assert_eq!(eng.get_layers().expect("layers undone").len(), before_layers);
    assert_eq!(count_diff_pixels(&before_px, &flatten_px(&eng)), 0);

    eng.apply_vector_mask_shape_pro(
        "star".into(),
        f32::NAN,
        f32::INFINITY,
        f32::NAN,
        f32::NEG_INFINITY,
        false,
    )
    .expect("vector_mask nan");
    let vm_info = eng.get_vector_mask_info_json().expect("vector mask info");
    assert!(!vm_info.is_empty());
    assert_all_finite(&flatten_px(&eng), "vector_mask nan");

    eng.undo().expect("undo vector_mask nan");
    assert_eq!(count_diff_pixels(&before_px, &flatten_px(&eng)), 0);
}

#[test]
fn test_selection_and_warp_nan_safe() {
    let eng = make_two_tone_doc(100, 100);

    eng.select_color_range(
        "sampledColors".into(),
        "#E0B060".into(),
        f32::NAN,
        false,
        "replace".into(),
        true,
    )
    .expect("select_color_range nan");
    assert_all_finite(&flatten_px(&eng), "select_color_range nan");
    eng.select_deselect().expect("deselect");

    eng.apply_content_aware_scale(f32::NAN, f32::INFINITY, f32::NAN, false)
        .expect("content_aware_scale nan");
    assert_all_finite(&flatten_px(&eng), "content_aware_scale nan");
}
