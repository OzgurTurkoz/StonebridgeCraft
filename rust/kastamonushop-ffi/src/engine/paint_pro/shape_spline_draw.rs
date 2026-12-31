//! Geometric Shapes (7 types), Centripetal Catmull-Rom Spline (Graphite `spline_tool` reference),
//! and Lasso Fill engine bridges with single-step undo history.

use photocraft_color::PixelFormat;
use photocraft_doc::LayerContent;
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::json;

use super::reference_fill::{composite_masked_color_rgba8, parse_hex_rgb_u8};
use crate::engine::helpers::{collapse_history_since, history_past_len};
use crate::engine::types::{EngineError, StrokeSample};

/// Samples outline vertices `(pts, is_closed)` for 7 geometric paint shapes.
pub fn sample_shape_outline(
    kind: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    sides: u32,
    inner_ratio: f32,
    stroke_w: f32,
) -> (Vec<[f32; 2]>, bool) {
    if (x1 - x0).hypot(y1 - y0) < 2.0 {
        return (Vec::new(), false);
    }
    let min_x = x0.min(x1);
    let max_x = x0.max(x1);
    let min_y = y0.min(y1);
    let max_y = y0.max(y1);
    let cx = 0.5 * (min_x + max_x);
    let cy = 0.5 * (min_y + max_y);
    let rx = (0.5 * (max_x - min_x)).max(1.0);
    let ry = (0.5 * (max_y - min_y)).max(1.0);

    match kind.trim().to_ascii_lowercase().as_str() {
        "line" => (vec![[x0, y0], [x1, y1]], false),
        "arrow" => {
            let dx = x1 - x0;
            let dy = y1 - y0;
            let len = dx.hypot(dy).max(1.0);
            let ux = dx / len;
            let uy = dy / len;
            let head = (len * 0.24).clamp((stroke_w * 2.8).max(14.0), 72.0);
            let wing = head * 0.58;
            let bx = x1 - ux * head;
            let by = y1 - uy * head;
            let px = -uy * wing;
            let py = ux * wing;
            (
                vec![
                    [x0, y0],
                    [x1, y1],
                    [bx + px, by + py],
                    [x1, y1],
                    [bx - px, by - py],
                ],
                false,
            )
        }
        "rounded_rect" => {
            let r = rx.min(ry) * 0.28;
            let mut pts = Vec::with_capacity(36);
            let corners = [
                (max_x - r, min_y + r, -std::f32::consts::FRAC_PI_2, 0.0_f32),
                (max_x - r, max_y - r, 0.0_f32, std::f32::consts::FRAC_PI_2),
                (min_x + r, max_y - r, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
                (min_x + r, min_y + r, std::f32::consts::PI, 1.5 * std::f32::consts::PI),
            ];
            for (ccx, ccy, a0, a1) in corners {
                for step in 0..=8 {
                    let t = step as f32 / 8.0;
                    let a = a0 + (a1 - a0) * t;
                    pts.push([ccx + r * a.cos(), ccy + r * a.sin()]);
                }
            }
            if let Some(&first) = pts.first() {
                pts.push(first);
            }
            (pts, true)
        }
        "ellipse" => {
            let n = 64usize;
            let mut pts = Vec::with_capacity(n + 1);
            for i in 0..=n {
                let a = (i as f32 / n as f32) * std::f32::consts::TAU;
                pts.push([cx + rx * a.cos(), cy + ry * a.sin()]);
            }
            (pts, true)
        }
        "polygon" => {
            let n = sides.clamp(3, 12) as usize;
            let mut pts = Vec::with_capacity(n + 1);
            for i in 0..=n {
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / n as f32) * std::f32::consts::TAU;
                pts.push([cx + rx * a.cos(), cy + ry * a.sin()]);
            }
            (pts, true)
        }
        "star" => {
            let n = sides.clamp(4, 12) as usize;
            let ir = inner_ratio.clamp(0.2, 0.8);
            let total = n * 2;
            let mut pts = Vec::with_capacity(total + 1);
            for i in 0..=total {
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / total as f32) * std::f32::consts::TAU;
                let scale = if i % 2 == 0 { 1.0 } else { ir };
                pts.push([cx + rx * scale * a.cos(), cy + ry * scale * a.sin()]);
            }
            (pts, true)
        }
        _ => (
            vec![
                [min_x, min_y],
                [max_x, min_y],
                [max_x, max_y],
                [min_x, max_y],
                [min_x, min_y],
            ],
            true,
        ),
    }
}

/// Evaluates a centripetal Catmull-Rom spline (`alpha = 0.5`, cusp-free) through `control_pts`.
pub fn sample_centripetal_catmull_rom(
    control_pts: &[[f32; 2]],
    closed: bool,
    samples_per_seg: usize,
) -> Vec<[f32; 2]> {
    let n = control_pts.len();
    if n < 2 {
        return control_pts.to_vec();
    }
    if n == 2 {
        let steps = samples_per_seg.max(4);
        let mut out = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            out.push([
                control_pts[0][0] + (control_pts[1][0] - control_pts[0][0]) * t,
                control_pts[0][1] + (control_pts[1][1] - control_pts[0][1]) * t,
            ]);
        }
        return out;
    }

    let seg_count = if closed { n } else { n - 1 };
    let steps = samples_per_seg.clamp(4, 32);
    let mut out = Vec::with_capacity(seg_count * steps + 1);

    let get_pt = |idx: isize| -> [f32; 2] {
        if closed {
            let m = ((idx % n as isize) + n as isize) as usize % n;
            control_pts[m]
        } else if idx < 0 {
            [
                2.0 * control_pts[0][0] - control_pts[1][0],
                2.0 * control_pts[0][1] - control_pts[1][1],
            ]
        } else if idx >= n as isize {
            [
                2.0 * control_pts[n - 1][0] - control_pts[n - 2][0],
                2.0 * control_pts[n - 1][1] - control_pts[n - 2][1],
            ]
        } else {
            control_pts[idx as usize]
        }
    };

    for seg in 0..seg_count {
        let p0 = get_pt(seg as isize - 1);
        let p1 = get_pt(seg as isize);
        let p2 = get_pt(seg as isize + 1);
        let p3 = get_pt(seg as isize + 2);

        let dt = |a: [f32; 2], b: [f32; 2]| -> f32 {
            ((b[0] - a[0]).hypot(b[1] - a[1])).max(1e-3).sqrt()
        };
        let t0 = 0.0_f32;
        let t1 = t0 + dt(p0, p1);
        let t2 = t1 + dt(p1, p2);
        let t3 = t2 + dt(p2, p3);

        let lerp2 = |a: [f32; 2], b: [f32; 2], w: f32| -> [f32; 2] {
            [a[0] + (b[0] - a[0]) * w, a[1] + (b[1] - a[1]) * w]
        };

        let start_k = if seg == 0 { 0 } else { 1 };
        for k in start_k..=steps {
            let t = t1 + (t2 - t1) * (k as f32 / steps as f32);
            let a1 = lerp2(p0, p1, (t - t0) / (t1 - t0));
            let a2 = lerp2(p1, p2, (t - t1) / (t2 - t1));
            let a3 = lerp2(p2, p3, (t - t2) / (t3 - t2));
            let b1 = lerp2(a1, a2, (t - t0) / (t2 - t0));
            let b2 = lerp2(a2, a3, (t - t1) / (t3 - t1));
            let c = lerp2(b1, b2, (t - t1) / (t2 - t1));
            out.push(c);
        }
    }
    out
}

/// 2x2 supersampled anti-aliased scanline polygon rasterizer returning an alpha mask (`0..=255`).
pub fn rasterize_polygon_mask(pts: &[[f32; 2]], w: usize, h: usize) -> Vec<u8> {
    let mut mask = vec![0u8; w.saturating_mul(h)];
    if pts.len() < 3 || w == 0 || h == 0 {
        return mask;
    }
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for p in pts {
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
    }
    let y_start = (min_y.floor() as isize).clamp(0, h as isize - 1) as usize;
    let y_end = (max_y.ceil() as isize).clamp(0, h as isize - 1) as usize;

    let mut xs = Vec::with_capacity(32);
    let sub_offsets = [0.25_f32, 0.75_f32];

    for y in y_start..=y_end {
        for &sy_off in &sub_offsets {
            let py = y as f32 + sy_off;
            xs.clear();
            let n = pts.len();
            for i in 0..n {
                let a = pts[i];
                let b = pts[(i + 1) % n];
                if (a[1] <= py && b[1] > py) || (b[1] <= py && a[1] > py) {
                    let t = (py - a[1]) / (b[1] - a[1]);
                    xs.push(a[0] + t * (b[0] - a[0]));
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks_exact(2) {
                let x0 = (pair[0].floor() as isize).clamp(0, w as isize) as usize;
                let x1 = (pair[1].ceil() as isize).clamp(0, w as isize) as usize;
                for x in x0..x1 {
                    let mut hits = 0u8;
                    for &sx_off in &sub_offsets {
                        let px = x as f32 + sx_off;
                        if px >= pair[0] && px <= pair[1] {
                            hits += 1;
                        }
                    }
                    if hits > 0 {
                        let idx = y * w + x;
                        mask[idx] = mask[idx].saturating_add(hits * 64);
                    }
                }
            }
        }
    }
    for v in &mut mask {
        if *v >= 252 {
            *v = 255;
        }
    }
    mask
}

/// Ensures active layer is a raster layer (creating one if needed) and fills a polygon mask in 1 undo step.
pub(crate) fn read_surface_rgba8(surf: &Surface, rect: Rect) -> Vec<u8> {
    let n = (rect.width().max(0) as usize) * (rect.height().max(0) as usize);
    let mut px = vec![[0.0f32; 4]; n];
    surf.read_rgba_into(rect, &mut px);
    let mut out = vec![0u8; n * 4];
    for (i, c) in px.iter().enumerate() {
        let base = i * 4;
        out[base] = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        out[base + 1] = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        out[base + 2] = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        out[base + 3] = (c[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out
}

pub fn commit_polygon_fill(
    session: &mut Session,
    pts: &[[f32; 2]],
    color_hex: &str,
    opacity: f32,
    label: &str,
) -> Result<(), EngineError> {
    if pts.len() < 3 {
        return Err(EngineError::InvalidParams {
            detail: "Dolgu için en az 3 nokta gerekli".into(),
        });
    }
    let before_past = history_past_len(session);
    ensure_active_raster_layer(session)?;

    let (w, h, active_id) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
            detail: "Aktif katman seçili değil".into(),
        })?;
        (doc.size.width as usize, doc.size.height as usize, aid)
    };

    let mask = rasterize_polygon_mask(pts, w, h);
    let rgb = parse_hex_rgb_u8(color_hex);
    let rect = Rect::new(0, 0, w as i32, h as i32);

    session
        .edit(label, |doc, _active| {
            let mut rgba = doc
                .layer(active_id)
                .and_then(|layer| layer.surface())
                .map(|surf| read_surface_rgba8(surf, rect))
                .unwrap_or_else(|| vec![0u8; w * h * 4]);
            composite_masked_color_rgba8(&mut rgba, &mask, rgb, opacity);
            let new_surf = Surface::from_interleaved(PixelFormat::RGBA8, rect, &rgba);
            if let Some(layer) = doc.layer_mut(active_id) {
                layer.content = LayerContent::Raster(new_surf);
            }
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

    collapse_history_since(session, before_past, Some(label));
    Ok(())
}

/// Strokes a sampled polyline with the active brush (or a clean hard round brush) in 1 undo step.
fn subdivide_polyline(pts: &[[f32; 2]], max_seg_len: f32) -> Vec<[f32; 2]> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let step_max = max_seg_len.max(1.0);
    let mut out = Vec::with_capacity(pts.len() * 4);
    out.push(pts[0]);
    for w in pts.windows(2) {
        let a = w[0];
        let b = w[1];
        let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
        let steps = (dist / step_max).ceil().clamp(1.0, 256.0) as usize;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

pub fn commit_polyline_stroke(
    session: &mut Session,
    pts: &[[f32; 2]],
    color_hex: &str,
    use_active_brush: bool,
    stroke_width_px: Option<f32>,
    label: &str,
) -> Result<(), EngineError> {
    if pts.len() < 2 {
        return Err(EngineError::InvalidParams {
            detail: "Çizim için en az 2 nokta gerekli".into(),
        });
    }
    let before_past = history_past_len(session);
    ensure_active_raster_layer(session)?;

    let orig_brush = (*session.tools.brush).clone();
    if let Some(w) = stroke_width_px {
        session.tools.brush.size = w.clamp(1.0, 120.0);
    }
    if !use_active_brush {
        *session.tools.brush.tip = photocraft_paint::TipShape::Round;
        session.tools.brush.hardness = 0.96;
        session.tools.brush.spacing = 0.08;
        session.tools.brush.spacing_enabled = true;
        session.tools.brush.scattering.enabled = false;
        session.tools.brush.texture.enabled = false;
        session.tools.brush.dual_brush.enabled = false;
        session.tools.brush.wet_edges = false;
    }
    session.tools.brush_changed();

    let dense_pts = subdivide_polyline(pts, 4.0);
    let pts_json: Vec<serde_json::Value> = dense_pts
        .iter()
        .enumerate()
        .map(|(i, p)| json!({ "x": p[0], "y": p[1], "pressure": 1.0, "time": i as f64 * 4.0 }))
        .collect();

    let mut stroke_params = json!({
        "points": pts_json,
        "color": color_hex,
        "seed": 17u64
    });
    if let Some(w) = stroke_width_px {
        stroke_params["size"] = json!(w.clamp(1.0, 120.0));
    }
    if !use_active_brush {
        stroke_params["hardness"] = json!(0.96);
    }

    let res = session.execute("paint.stroke", stroke_params);

    *session.tools.brush = orig_brush;
    session.tools.brush_changed();

    res.map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    collapse_history_since(session, before_past, Some(label));
    Ok(())
}

pub fn ensure_active_raster_layer(session: &mut Session) -> Result<(), EngineError> {
    let needs_raster = session.active().is_some_and(|ds| {
        ds.active_layer()
            .and_then(|aid| ds.doc().layer(aid))
            .is_some_and(|l| !matches!(l.content, LayerContent::Raster(_)))
    });
    if needs_raster {
        session
            .execute("layer.new.layer", json!({ "name": "Çizim Katmanı" }))
            .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;
    }
    Ok(())
}

pub fn samples_to_xy(samples: &[StrokeSample]) -> Vec<[f32; 2]> {
    samples.iter().map(|s| [s.x, s.y]).collect()
}

#[cfg(test)]
mod tests {
    use super::{
        commit_polygon_fill, commit_polyline_stroke, sample_centripetal_catmull_rom,
        sample_shape_outline,
    };
    use photocraft_engine::Session;
    use photocraft_geom::Rect;
    use serde_json::json;

    #[test]
    fn shape_and_spline_and_lasso_fill_commit_pixels() {
        let mut session = Session::new();
        let _ = session.execute(
            "file.new",
            json!({ "name": "ShapeSplineTest", "width": 128, "height": 128, "resolution": 72.0, "background": "transparent" }),
        );
        session.tools.brush.size = 6.0;
        session.tools.brush.opacity = 1.0;
        session.tools.brush.flow = 1.0;

        // 1. Star shape stroke + fill
        let (star_pts, closed) = sample_shape_outline("star", 16.0, 16.0, 64.0, 64.0, 5, 0.45, 4.0);
        assert!(closed && star_pts.len() >= 10);
        assert!(commit_polygon_fill(&mut session, &star_pts, "#E53935", 1.0, "Şekil Dolgu").is_ok());
        assert!(commit_polyline_stroke(&mut session, &star_pts, "#FFFFFF", true, Some(4.0), "Şekil Kontur").is_ok());

        // 2. Centripetal Catmull-Rom spline stroke
        let ctrl = [[10.0, 90.0], [40.0, 75.0], [80.0, 110.0], [115.0, 88.0]];
        let spline = sample_centripetal_catmull_rom(&ctrl, false, 12);
        assert!(spline.len() >= 30);
        assert!(commit_polyline_stroke(&mut session, &spline, "#10B981", true, None, "Eğri Çiz").is_ok());

        // 3. Lasso fill
        let lasso = [[75.0, 15.0], [115.0, 20.0], [110.0, 55.0], [72.0, 50.0]];
        assert!(commit_polygon_fill(&mut session, &lasso, "#2563EB", 0.9, "Kement Dolgu").is_ok());

        // Verify pixels were committed in all 3 regions
        let ds = match session.active() {
            Some(d) => d,
            None => {
                assert!(false, "active document missing");
                return;
            }
        };
        let aid = match ds.active_layer() {
            Some(id) => id,
            None => {
                assert!(false, "active layer missing");
                return;
            }
        };
        let surf = match ds.doc().layer(aid).and_then(|l| l.surface()) {
            Some(s) => s,
            None => {
                assert!(false, "raster surface missing");
                return;
            }
        };
        let rgba = super::read_surface_rgba8(surf, Rect::new(0, 0, 128, 128));
        // Star center (40, 40) -> red
        let p_star = (40 * 128 + 40) * 4;
        assert!(rgba[p_star + 3] > 200 && rgba[p_star] > 180, "star center not painted");
        // Lasso center (92, 35) -> blue
        let p_lasso = (35 * 128 + 92) * 4;
        assert!(rgba[p_lasso + 3] > 180 && rgba[p_lasso + 2] > 180, "lasso interior not painted");
    }

    #[test]
    fn shape_uses_independent_stroke_width_not_giant_brush() {
        let mut session = Session::new();
        let _ = session.execute(
            "file.new",
            json!({ "name": "IndependentStrokeWidth", "width": 128, "height": 128, "resolution": 72.0, "background": "transparent" }),
        );
        session.tools.brush.size = 108.0;
        session.tools.brush.opacity = 1.0;
        session.tools.brush.flow = 1.0;
        session.tools.brush_changed();

        let (rect_pts, closed) = sample_shape_outline("rect", 20.0, 20.0, 108.0, 108.0, 4, 0.45, 4.0);
        assert!(closed && rect_pts.len() >= 4);
        assert!(
            commit_polyline_stroke(&mut session, &rect_pts, "#E53935", false, Some(4.0), "Şekil Çiz").is_ok()
        );
        assert!(
            (session.tools.brush.size - 108.0).abs() < 1e-3,
            "brush size must be restored to 108.0 after shape stroke"
        );

        let ds = match session.active() {
            Some(d) => d,
            None => {
                assert!(false, "active document missing");
                return;
            }
        };
        let aid = match ds.active_layer() {
            Some(id) => id,
            None => {
                assert!(false, "active layer missing");
                return;
            }
        };
        let surf = match ds.doc().layer(aid).and_then(|l| l.surface()) {
            Some(s) => s,
            None => {
                assert!(false, "raster surface missing");
                return;
            }
        };
        let rgba = super::read_surface_rgba8(surf, Rect::new(0, 0, 128, 128));
        let center_idx = (64 * 128 + 64) * 4;
        assert_eq!(rgba[center_idx + 3], 0, "rectangle interior must remain transparent");
        let edge_idx = (20 * 128 + 64) * 4;
        assert!(rgba[edge_idx + 3] > 150, "rectangle top edge must be painted");
    }
}
