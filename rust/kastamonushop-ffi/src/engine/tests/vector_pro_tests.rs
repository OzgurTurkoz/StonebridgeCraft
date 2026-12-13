//! Faz 10 (v3.5.0) — Gerçek mutasyon, sayısal kıskaç ve tek-Undo doğrulama testleri.

use photocraft_doc::{LayerContent, LayerId};
use serde_json::{Value, json};

use super::test_engine;

fn flatten_px(eng: &super::KastamonuEngine) -> Vec<[f32; 4]> {
    let g = eng.core.lock();
    photocraft_compose::flatten(g.active_document().unwrap().as_ref())
        .px
        .clone()
}

fn collect_all_numbers(v: &Value, out: &mut Vec<f64>) {
    match v {
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                out.push(f);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_all_numbers(item, out);
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                collect_all_numbers(item, out);
            }
        }
        _ => {}
    }
}

#[test]
fn test_v350_live_shape_edit_info_guides_and_rasterize() {
    let eng = test_engine();
    eng.new_document("v350_shape".into(), 128, 128)
        .expect("new_document");
    eng.create_shape_layer(
        "rect".into(),
        20.0,
        20.0,
        100.0,
        100.0,
        "#FF0000".into(),
        "#FFFFFF".into(),
        2.0,
        0.0,
        4,
        0.0,
    )
    .expect("create_shape_layer");

    let layers = eng.get_layers().expect("layers");
    let shape_id = layers.iter().find(|l| l.is_active).expect("active shape layer").id;

    // 1. shape.info
    let info_json = eng
        .get_shape_info_pro(Some(shape_id))
        .expect("get_shape_info_pro");
    let info_val: Value = serde_json::from_str(&info_json).expect("parse shape.info");
    assert_eq!(
        info_val.get("layer").and_then(Value::as_u64),
        Some(shape_id),
        "shape.info must return matching layer id"
    );

    // 2. shape.edit — change fill + stroke and verify real pixel mutation + single undo
    let before_px = flatten_px(&eng);
    eng.edit_shape_pro(
        Some(shape_id),
        json!({
            "fill": "#00CC44",
            "stroke": { "color": "#0000FF", "width": 6.0 }
        })
        .to_string(),
    )
    .expect("edit_shape_pro");
    let after_edit_px = flatten_px(&eng);
    assert_ne!(
        after_edit_px, before_px,
        "edit_shape_pro must visibly mutate rendered pixels"
    );

    eng.undo().expect("undo edit_shape_pro");
    assert_eq!(
        flatten_px(&eng),
        before_px,
        "single undo must restore pre-edit shape pixels"
    );

    // 3. view.newGuidesFromShape
    let guides_before = {
        let g = eng.core.lock();
        { let gd = &g.active_document().unwrap().guides; gd.horizontal.len() + gd.vertical.len() }
    };
    eng.new_guides_from_shape_pro(Some(shape_id))
        .expect("new_guides_from_shape_pro");
    let guides_after = {
        let g = eng.core.lock();
        { let gd = &g.active_document().unwrap().guides; gd.horizontal.len() + gd.vertical.len() }
    };
    assert!(
        guides_after > guides_before,
        "new_guides_from_shape_pro must add document guides"
    );
    eng.undo().expect("undo new_guides_from_shape_pro");
    let guides_undone = {
        let g = eng.core.lock();
        { let gd = &g.active_document().unwrap().guides; gd.horizontal.len() + gd.vertical.len() }
    };
    assert_eq!(guides_undone, guides_before);

    // 4. shape.rasterize -> layer becomes Raster; single undo restores Shape
    eng.rasterize_shape_layer_pro(Some(shape_id))
        .expect("rasterize_shape_layer_pro");
    let is_raster = {
        let g = eng.core.lock();
        matches!(
            g.active_document()
                .unwrap()
                .layer(LayerId(shape_id))
                .unwrap()
                .content,
            LayerContent::Raster(_)
        )
    };
    assert!(is_raster, "rasterized shape layer must become Raster");

    eng.undo().expect("undo rasterize_shape_layer_pro");
    let is_shape_again = {
        let g = eng.core.lock();
        matches!(
            g.active_document()
                .unwrap()
                .layer(LayerId(shape_id))
                .unwrap()
                .content,
            LayerContent::Shape(_)
        )
    };
    assert!(
        is_shape_again,
        "single undo after rasterize must restore Shape layer"
    );
}

#[test]
fn test_v350_path_bend_delete_transform_fill_stroke_to_shape() {
    let eng = test_engine();
    eng.new_document("v350_path_ops".into(), 128, 128)
        .expect("new_document");
    eng.select_rect(24, 24, 80, 64, false, "replace".into())
        .expect("select_rect");
    eng.selection_to_work_path_pro(1.0)
        .expect("selection_to_work_path_pro");

    let initial_path = eng
        .get_path_info_pro("work".into())
        .expect("get_path_info_pro");

    // 1. bend_path_segment_pro + undo
    eng.bend_path_segment_pro("work".into(), 0, 0, 0.5, 12.0, -14.0)
        .expect("bend_path_segment_pro");
    let bent_path = eng.get_path_info_pro("work".into()).expect("bent info");
    assert_ne!(
        bent_path, initial_path,
        "bend_path_segment_pro must mutate path geometry"
    );
    eng.undo().expect("undo bend");
    assert_eq!(
        eng.get_path_info_pro("work".into()).expect("undone bend"),
        initial_path,
        "undo must restore pre-bend path"
    );

    // 2. transform_path_pro: invalid scaleX=0.0 rejected, valid transform mutates + undo
    assert!(
        eng.transform_path_pro("work".into(), 0.0, 0.0, 0.0, 1.0, 0.0)
            .is_err(),
        "scaleX=0.0 must be rejected"
    );
    eng.transform_path_pro("work".into(), 10.0, -6.0, 1.25, 0.85, 15.0)
        .expect("transform_path_pro");
    let transformed_path = eng
        .get_path_info_pro("work".into())
        .expect("transformed info");
    assert_ne!(
        transformed_path, initial_path,
        "transform_path_pro must mutate path coordinates"
    );
    eng.undo().expect("undo transform");
    assert_eq!(
        eng.get_path_info_pro("work".into())
            .expect("undone transform"),
        initial_path
    );

    // 3. fill_path_pro + undo
    let before_fill = flatten_px(&eng);
    eng.fill_path_pro(
        "work".into(),
        "#E11D48".into(),
        100.0,
        "Normal".into(),
        0.0,
        true,
    )
    .expect("fill_path_pro");
    assert_ne!(
        flatten_px(&eng),
        before_fill,
        "fill_path_pro must paint pixels onto active layer"
    );
    eng.undo().expect("undo fill_path_pro");
    assert_eq!(flatten_px(&eng), before_fill);

    // 4. stroke_path_pro + undo
    let before_stroke = flatten_px(&eng);
    eng.stroke_path_pro(
        "work".into(),
        "brush".into(),
        6.0,
        1.0,
        100.0,
        "#1D4ED8".into(),
        false,
    )
    .expect("stroke_path_pro");
    assert_ne!(
        flatten_px(&eng),
        before_stroke,
        "stroke_path_pro must paint stroke pixels"
    );
    eng.undo().expect("undo stroke_path_pro");
    assert_eq!(flatten_px(&eng), before_stroke);

    // 5. path_to_shape_pro + undo
    let layers_before = eng.get_layers().expect("layers before").len();
    eng.path_to_shape_pro(
        "work".into(),
        "#10B981".into(),
        Some("#111827".into()),
        2.0,
        Some("Yoldan Sekil".into()),
    )
    .expect("path_to_shape_pro");
    assert_eq!(
        eng.get_layers().expect("layers after").len(),
        layers_before + 1,
        "path_to_shape_pro must create a new shape layer"
    );
    eng.undo().expect("undo path_to_shape_pro");
    assert_eq!(eng.get_layers().expect("layers undone").len(), layers_before);

    // 6. delete_path_segment_pro + undo
    eng.delete_path_segment_pro("work".into(), 0, 0)
        .expect("delete_path_segment_pro");
    let after_del = eng.get_path_info_pro("work".into()).expect("after del");
    assert_ne!(after_del, initial_path);
    eng.undo().expect("undo delete_path_segment_pro");
    assert_eq!(
        eng.get_path_info_pro("work".into()).expect("undone del"),
        initial_path
    );
}

#[test]
fn test_v350_path_rename_clipping_and_style_copy_paste() {
    let eng = test_engine();
    eng.new_document("v350_clip_style".into(), 128, 128)
        .expect("new_document");

    // Create and rename work path -> saved path -> set/clear clipping path
    eng.select_rect(16, 16, 96, 96, false, "replace".into())
        .expect("select_rect");
    eng.selection_to_work_path_pro(1.0)
        .expect("selection_to_work_path_pro");
    eng.rename_path_pro("work".into(), "KirpmaYolum".into())
        .expect("rename_path_pro");
    let saved_info = eng
        .get_path_info_pro("KirpmaYolum".into())
        .expect("saved path info");
    assert!(saved_info.contains("KirpmaYolum"));

    eng.set_clipping_path_pro("KirpmaYolum".into(), 1.5)
        .expect("set_clipping_path_pro");
    eng.clear_clipping_path_pro()
        .expect("clear_clipping_path_pro");

    // 2 differently colored shapes -> copyFill from shape1 -> pasteFill onto shape2 + undo
    eng.create_shape_layer(
        "rect".into(),
        10.0,
        10.0,
        55.0,
        55.0,
        "#FF0000".into(),
        "#000000".into(),
        2.0,
        0.0,
        4,
        0.0,
    )
    .expect("shape1");
    let id1 = eng.get_layers().expect("layers1").iter().find(|l| l.is_active).expect("shape1 active").id;

    eng.create_shape_layer(
        "rect".into(),
        60.0,
        60.0,
        118.0,
        118.0,
        "#0000FF".into(),
        "#FFFFFF".into(),
        2.0,
        0.0,
        4,
        0.0,
    )
    .expect("shape2");
    let id2 = eng.get_layers().expect("layers2").iter().find(|l| l.is_active).expect("shape2 active").id;

    eng.select_layer(id1).expect("select shape1");
    eng.path_style_clipboard_pro("copyFill".into(), None)
        .expect("copyFill");

    eng.select_layer(id2).expect("select shape2");
    let before_paste = flatten_px(&eng);
    eng.path_style_clipboard_pro("pasteFill".into(), Some(id2))
        .expect("pasteFill");
    assert_ne!(
        flatten_px(&eng),
        before_paste,
        "pasteFill must recolor second shape"
    );
    eng.undo().expect("undo pasteFill");
    assert_eq!(
        flatten_px(&eng),
        before_paste,
        "single undo must restore second shape original fill"
    );

    assert!(
        eng.path_style_clipboard_pro("invalidAction".into(), None)
            .is_err()
    );
}

#[test]
fn test_v350_export_paths_to_illustrator_and_smart_svg() {
    let eng = test_engine();
    eng.new_document("v350_ai_svg".into(), 128, 128)
        .expect("new_document");
    eng.select_rect(16, 16, 80, 80, false, "replace".into())
        .expect("select_rect");
    eng.selection_to_work_path_pro(1.0)
        .expect("selection_to_work_path_pro");

    let ai_json = eng
        .export_paths_to_illustrator_pro("all".into())
        .expect("export_paths_to_illustrator_pro");
    let ai_val: Value = serde_json::from_str(&ai_json).expect("parse ai json");
    let ai_text = ai_val.get("ai").and_then(Value::as_str).unwrap_or("");
    let path_count = ai_val.get("paths").and_then(Value::as_u64).unwrap_or(0);
    assert!(
        ai_text.contains("%!PS-Adobe"),
        "Illustrator export must contain %!PS-Adobe header"
    );
    assert!(path_count >= 1, "Illustrator export must report paths >= 1");

    // Non-SVG raster layer must return clean error
    assert!(
        eng.export_smart_object_svg_pro(None).is_err(),
        "export_smart_object_svg_pro must fail cleanly on non-SVG layer"
    );
}

#[test]
fn test_v350_find_and_replace_text_and_style_ops_and_opentype() {
    let eng = test_engine();
    eng.new_document("v350_text_find".into(), 256, 256)
        .expect("new_document");

    eng.add_or_edit_text_layer(
        None,
        "Kastamonu Tasarim".into(),
        128.0,
        70.0,
        32.0,
        "#111111".into(),
        "center".into(),
        "".into(),
        true,
        false,
        false,
        false,
        "none".into(),
        0.0,
        100.0,
        220.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("text1");
    eng.add_or_edit_text_layer(
        None,
        "Kastamonu Studyo".into(),
        128.0,
        170.0,
        32.0,
        "#111111".into(),
        "center".into(),
        "".into(),
        true,
        false,
        false,
        false,
        "none".into(),
        0.0,
        100.0,
        220.0,
        1.2,
        false,
        "none".into(),
        0.0,
        0.0,
        0.0,
    )
    .expect("text2");

    let before_replace = flatten_px(&eng);
    let rep_json = eng
        .find_and_replace_text_pro(
            "Kastamonu".into(),
            "Stonebridge".into(),
            "changeAll".into(),
            true,
            false,
            true,
            true,
        )
        .expect("find_and_replace_text_pro changeAll");
    let rep_val: Value = serde_json::from_str(&rep_json).expect("parse find/replace json");
    let count = rep_val.get("count").and_then(Value::as_u64).unwrap_or(0);
    assert!(
        count >= 2,
        "changeAll across 2 text layers must replace >= 2 occurrences (got {count})"
    );
    assert_ne!(
        flatten_px(&eng),
        before_replace,
        "changeAll must visibly update rendered text pixels"
    );

    eng.undo().expect("single undo changeAll");
    assert_eq!(
        flatten_px(&eng),
        before_replace,
        "single undo must restore both text layers"
    );

    // Character & Paragraph style ops: duplicate, rename, redefine, set
    for is_para in [false, true] {
        let created_json = eng
            .create_text_style_pro(is_para, "AnaStil".into())
            .expect("create_text_style_pro");
        let created_val: Value = serde_json::from_str(&created_json).expect("parse created style");
        let sid = created_val
            .get("id")
            .and_then(Value::as_u64)
            .expect("style id") as u32;

        let dup_json = eng
            .manage_text_style_pro(is_para, "duplicate".into(), Some(sid), None, None, false)
            .expect("duplicate style");
        let dup_val: Value = serde_json::from_str(&dup_json).expect("parse dup");
        let dup_id = dup_val
            .get("id")
            .and_then(Value::as_u64)
            .unwrap_or(sid as u64) as u32;

        eng.manage_text_style_pro(
            is_para,
            "rename".into(),
            Some(dup_id),
            Some("KopyaStil".into()),
            None,
            false,
        )
        .expect("rename style");

        eng.manage_text_style_pro(is_para, "redefine".into(), Some(dup_id), None, None, false)
            .expect("redefine style");

        let attrs = if is_para {
            r#"{"spaceAfter": 8.0}"#
        } else {
            r#"{"tracking": 25.0}"#
        };
        eng.manage_text_style_pro(
            is_para,
            "set".into(),
            Some(dup_id),
            None,
            Some(attrs.into()),
            false,
        )
        .expect("set style attrs");
    }

    // OpenType Stylistic Sets: valid 1, out-of-range 0 & 21 rejected
    assert!(eng.toggle_opentype_stylistic_set_pro(0).is_err());
    assert!(eng.toggle_opentype_stylistic_set_pro(21).is_err());
    eng.toggle_opentype_stylistic_set_pro(1)
        .expect("toggle_opentype_stylistic_set_pro(1)");
}

#[test]
fn test_v350_numerical_clamps_wang_bezier_and_affine() {
    let eng = test_engine();
    eng.new_document("v350_clamps".into(), 128, 128)
        .expect("new_document");

    // Create a work path with 2 overlapping cubic Bezier subpaths via path.set
    let two_subpaths = json!({
        "subpaths": [
            {
                "closed": true,
                "op": "combine",
                "knots": [
                    { "anchor": [20.0, 20.0], "in": [20.0, 35.0], "out": [35.0, 20.0] },
                    { "anchor": [70.0, 20.0], "in": [55.0, 20.0], "out": [70.0, 35.0] },
                    { "anchor": [70.0, 70.0], "in": [70.0, 55.0], "out": [55.0, 70.0] },
                    { "anchor": [20.0, 70.0], "in": [35.0, 70.0], "out": [20.0, 55.0] }
                ]
            },
            {
                "closed": true,
                "op": "combine",
                "knots": [
                    { "anchor": [45.0, 45.0], "in": [45.0, 60.0], "out": [60.0, 45.0] },
                    { "anchor": [95.0, 45.0], "in": [80.0, 45.0], "out": [95.0, 60.0] },
                    { "anchor": [95.0, 95.0], "in": [95.0, 80.0], "out": [80.0, 95.0] },
                    { "anchor": [45.0, 95.0], "in": [60.0, 95.0], "out": [45.0, 80.0] }
                ]
            }
        ]
    });
    eng.set_path_json_pro("work".into(), two_subpaths.to_string(), None)
        .expect("set_path_json_pro two overlapping subpaths");
    let before_json = eng.get_path_info_pro("work".into()).expect("before_json");

    // 1. Wang Clamp: NaN & Inf rejected; 0.0001 clamped to 0.05; 999.0 clamped to 10.0 + single undo
    assert!(
        eng.merge_path_shape_components_pro("work".into(), f64::NAN)
            .is_err()
    );
    assert!(
        eng.merge_path_shape_components_pro("work".into(), f64::INFINITY)
            .is_err()
    );

    eng.merge_path_shape_components_pro("work".into(), 0.0001)
        .expect("merge with sub-floor tolerance must clamp to 0.05 and succeed");
    let merged_low = eng.get_path_info_pro("work".into()).expect("merged_low");
    assert!(!merged_low.is_empty());
    assert_ne!(
        merged_low, before_json,
        "mergeShapeComponents must mutate overlapping subpaths"
    );
    eng.undo().expect("undo merge low");
    assert_eq!(
        eng.get_path_info_pro("work".into())
            .expect("undone merge low"),
        before_json
    );

    eng.merge_path_shape_components_pro("work".into(), 999.0)
        .expect("merge with over-ceil tolerance must clamp to 10.0 and succeed");
    let merged_high = eng.get_path_info_pro("work".into()).expect("merged_high");
    assert_ne!(merged_high, before_json);
    eng.undo().expect("undo merge high");
    assert_eq!(
        eng.get_path_info_pro("work".into())
            .expect("undone merge high"),
        before_json
    );

    // 2. Moore-Penrose Bezier Singularity Clamp: t=0.0001 / 0.9999 clamped to [0.05, 0.95], NaN dx rejected
    assert!(
        eng.bend_path_segment_pro("work".into(), 0, 0, 0.5, f64::NAN, 0.0)
            .is_err()
    );
    for extreme_t in [0.0001, 0.9999] {
        eng.bend_path_segment_pro("work".into(), 0, 0, extreme_t, 8.0, -8.0)
            .expect("extreme t must clamp to [0.05, 0.95]");
        let bent_json = eng.get_path_info_pro("work".into()).expect("bent_json");
        let parsed: Value = serde_json::from_str(&bent_json).expect("parse bent_json");
        let mut nums = Vec::new();
        collect_all_numbers(&parsed, &mut nums);
        assert!(
            nums.iter().all(|v| v.is_finite() && v.abs() <= 1e6),
            "all coordinates after extreme-t bend must remain finite and <= 1e6"
        );
        eng.undo().expect("undo extreme-t bend");
        assert_eq!(
            eng.get_path_info_pro("work".into())
                .expect("undone extreme-t"),
            before_json
        );
    }

    // 3. Affine Determinant Guard: scaleX=0.0 and scaleY=0.001 rejected without mutating path
    assert!(
        eng.transform_path_pro("work".into(), 0.0, 0.0, 0.0, 1.0, 0.0)
            .is_err()
    );
    assert!(
        eng.transform_path_pro("work".into(), 0.0, 0.0, 1.0, 0.001, 0.0)
            .is_err()
    );
    assert_eq!(
        eng.get_path_info_pro("work".into())
            .expect("path unchanged after rejected transforms"),
        before_json
    );
}
