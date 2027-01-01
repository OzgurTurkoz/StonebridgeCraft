//! Analytical SDF Geometric Shape Strokes (7 types, zero gaps, razor-sharp 90° corners),
//! Centripetal Catmull-Rom Splines, and Dirty-Rect Linear-Premultiplied Polygon/Lasso Fills.

use photocraft_doc::LayerContent;
use photocraft_engine::Session;
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::json;

use super::reference_fill::{
    composite_linear_premul_region, write_rgba_f32_region, parse_hex_rgb_f32,
};
use crate::engine::helpers::{collapse_history_since, history_past_len};
use crate::engine::types::{EngineError, StrokeSample};

/// Computes the 3 arrow segments: shaft `[x0,y0]->[x1,y1]`, left wing, and right wing.
pub fn arrow_segments(x0: f32, y0: f32, x1: f32, y1: f32, stroke_w: f32) -> [([f32; 2], [f32; 2]); 3] {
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
    [
        ([x0, y0], [x1, y1]),
        ([x1, y1], [bx + px, by + py]),
        ([x1, y1], [bx - px, by - py]),
    ]
}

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
            let segs = arrow_segments(x0, y0, x1, y1, stroke_w);
            (
                vec![segs[0].0, segs[0].1, segs[1].1, segs[0].1, segs[2].1],
                false,
            )
        }
        "rounded_rect" => {
            let r = rx.min(ry) * 0.28;
            let mut pts = Vec::with_capacity(37);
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
            let n = 128usize;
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

/// Exact Euclidean distance from point `(px, py)` to segment `(ax, ay) -> (bx, by)`.
#[inline]
pub fn point_segment_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let apx = px - ax;
    let apy = py - ay;
    let denom = abx * abx + aby * aby;
    let t = if denom > 1e-8 {
        ((apx * abx + apy * aby) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = ax + abx * t;
    let cy = ay + aby * t;
    (px - cx).hypot(py - cy)
}

/// Signed distance to an axis-aligned box `(cx, cy)` with half-extents `(hx, hy)` and corner radius `r`.
/// `r = 0.0` yields razor-sharp 90° corners.
#[inline]
pub fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - hx + r;
    let qy = (py - cy).abs() - hy + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

#[inline]
fn smoothstep_aa(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Analytical SDF stroke rasterizer restricted strictly to `region`, returning sub-pixel AA alpha `[0..1]`.
pub fn rasterize_shape_stroke_region(
    kind: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    sides: u32,
    inner_ratio: f32,
    stroke_width_px: f32,
    region: Rect,
) -> Vec<f32> {
    let rw = region.width().max(0) as usize;
    let rh = region.height().max(0) as usize;
    if rw == 0 || rh == 0 {
        return Vec::new();
    }
    let half_w = (stroke_width_px.clamp(1.0, 120.0) * 0.5).max(0.5);
    let min_x = x0.min(x1);
    let max_x = x0.max(x1);
    let min_y = y0.min(y1);
    let max_y = y0.max(y1);
    let cx = 0.5 * (min_x + max_x);
    let cy = 0.5 * (min_y + max_y);
    let hx = (0.5 * (max_x - min_x)).max(1.0);
    let hy = (0.5 * (max_y - min_y)).max(1.0);
    let k = kind.trim().to_ascii_lowercase();

    let mut mask = vec![0.0f32; rw * rh];
    match k.as_str() {
        "rect" | "rounded_rect" => {
            let r = if k == "rounded_rect" { hx.min(hy) * 0.28 } else { 0.0 };
            for ly in 0..rh {
                let py = (region.y0 + ly as i32) as f32 + 0.5;
                let row = ly * rw;
                for lx in 0..rw {
                    let px = (region.x0 + lx as i32) as f32 + 0.5;
                    let d = sd_rounded_box(px, py, cx, cy, hx, hy, r).abs() - half_w;
                    mask[row + lx] = smoothstep_aa(0.65, -0.65, d);
                }
            }
        }
        "line" => {
            for ly in 0..rh {
                let py = (region.y0 + ly as i32) as f32 + 0.5;
                let row = ly * rw;
                for lx in 0..rw {
                    let px = (region.x0 + lx as i32) as f32 + 0.5;
                    let d = point_segment_dist(px, py, x0, y0, x1, y1) - half_w;
                    mask[row + lx] = smoothstep_aa(0.65, -0.65, d);
                }
            }
        }
        "arrow" => {
            let segs = arrow_segments(x0, y0, x1, y1, stroke_width_px);
            for ly in 0..rh {
                let py = (region.y0 + ly as i32) as f32 + 0.5;
                let row = ly * rw;
                for lx in 0..rw {
                    let px = (region.x0 + lx as i32) as f32 + 0.5;
                    let d0 = point_segment_dist(px, py, segs[0].0[0], segs[0].0[1], segs[0].1[0], segs[0].1[1]);
                    let d1 = point_segment_dist(px, py, segs[1].0[0], segs[1].0[1], segs[1].1[0], segs[1].1[1]);
                    let d2 = point_segment_dist(px, py, segs[2].0[0], segs[2].0[1], segs[2].1[0], segs[2].1[1]);
                    let d = d0.min(d1).min(d2) - half_w;
                    mask[row + lx] = smoothstep_aa(0.65, -0.65, d);
                }
            }
        }
        _ => {
            // Closed polygon ("ellipse" 128-seg, "polygon", "star"): every edge i -> (i+1)%n guaranteed closed
            let (raw_pts, _) = sample_shape_outline(&k, x0, y0, x1, y1, sides, inner_ratio, stroke_width_px);
            let verts: &[[f32; 2]] = if raw_pts.len() >= 2
                && (raw_pts[0][0] - raw_pts[raw_pts.len() - 1][0]).abs() < 1e-4
                && (raw_pts[0][1] - raw_pts[raw_pts.len() - 1][1]).abs() < 1e-4
            {
                &raw_pts[..raw_pts.len() - 1]
            } else {
                &raw_pts
            };
            let n = verts.len();
            if n < 2 {
                return mask;
            }
            for ly in 0..rh {
                let py = (region.y0 + ly as i32) as f32 + 0.5;
                let row = ly * rw;
                for lx in 0..rw {
                    let px = (region.x0 + lx as i32) as f32 + 0.5;
                    let mut min_d = f32::MAX;
                    for i in 0..n {
                        let a = verts[i];
                        let b = verts[(i + 1) % n];
                        let d = point_segment_dist(px, py, a[0], a[1], b[0], b[1]);
                        if d < min_d {
                            min_d = d;
                        }
                    }
                    mask[row + lx] = smoothstep_aa(0.65, -0.65, min_d - half_w);
                }
            }
        }
    }
    mask
}

/// Computes the tight pixel bounding box for a shape stroke, clamped to `canvas`.
fn shape_stroke_region(
    kind: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    stroke_width_px: f32,
    canvas: Rect,
) -> Rect {
    let half_w = (stroke_width_px.clamp(1.0, 120.0) * 0.5).max(0.5);
    let pad = half_w.ceil() as i32 + 3;
    let mut min_x = x0.min(x1);
    let mut max_x = x0.max(x1);
    let mut min_y = y0.min(y1);
    let mut max_y = y0.max(y1);
    if kind.trim().eq_ignore_ascii_case("arrow") {
        for (a, b) in arrow_segments(x0, y0, x1, y1, stroke_width_px) {
            min_x = min_x.min(a[0]).min(b[0]);
            max_x = max_x.max(a[0]).max(b[0]);
            min_y = min_y.min(a[1]).min(b[1]);
            max_y = max_y.max(a[1]).max(b[1]);
        }
    }
    Rect::new(
        min_x.floor() as i32 - pad,
        min_y.floor() as i32 - pad,
        max_x.ceil() as i32 + pad,
        max_y.ceil() as i32 + pad,
    )
    .intersect(&canvas)
}

/// Commits an analytical SDF vector shape stroke directly to the active raster layer's dirty tiles
/// using linear premultiplied Porter-Duff Over (zero full-canvas copy, zero gaps, razor-sharp corners).
pub fn commit_analytical_shape_stroke(
    session: &mut Session,
    kind: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    sides: u32,
    inner_ratio: f32,
    stroke_width_px: f32,
    color_hex: &str,
    opacity: f32,
    label: &str,
) -> Result<Rect, EngineError> {
    if (x1 - x0).hypot(y1 - y0) < 2.0 {
        return Ok(Rect::new(0, 0, 0, 0));
    }
    let before_past = history_past_len(session);
    ensure_active_raster_layer(session)?;

    let (w, h, active_id) = {
        let ds = session.active().ok_or(EngineError::NoActiveDocument)?;
        let doc = ds.doc();
        let aid = ds.active_layer().ok_or_else(|| EngineError::CommandFailed {
            detail: "Aktif katman seçili değil".into(),
        })?;
        (doc.size.width as i32, doc.size.height as i32, aid)
    };

    let canvas = Rect::new(0, 0, w, h);
    let region = shape_stroke_region(kind, x0, y0, x1, y1, stroke_width_px, canvas);
    let rw = region.width().max(0) as usize;
    let rh = region.height().max(0) as usize;
    if rw == 0 || rh == 0 {
        return Ok(Rect::new(0, 0, 0, 0));
    }

    let mask = rasterize_shape_stroke_region(kind, x0, y0, x1, y1, sides, inner_ratio, stroke_width_px, region);
    let src_rgb = parse_hex_rgb_f32(color_hex);

    session
        .edit(label, |doc, _active| {
            if let Some(layer) = doc.layer_mut(active_id) {
                if let LayerContent::Raster(surf) = &mut layer.content {
                    let mut dst_px = vec![[0.0f32; 4]; rw * rh];
                    surf.read_rgba_into(region, &mut dst_px);
                    composite_linear_premul_region(&mut dst_px, &mask, src_rgb, opacity);
                    write_rgba_f32_region(surf, region, &dst_px);
                }
            }
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

    collapse_history_since(session, before_past, Some(label));
    Ok(region)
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

/// 2x2 supersampled anti-aliased scanline polygon rasterizer returning an alpha mask (`0.0..=1.0`)
/// scoped strictly to `region`.
pub fn rasterize_polygon_mask_region(pts: &[[f32; 2]], region: Rect) -> Vec<f32> {
    let rw = region.width().max(0) as usize;
    let rh = region.height().max(0) as usize;
    let mut mask = vec![0.0f32; rw.saturating_mul(rh)];
    if pts.len() < 3 || rw == 0 || rh == 0 {
        return mask;
    }

    let ox = region.x0 as f32;
    let oy = region.y0 as f32;
    let mut xs = Vec::with_capacity(32);
    let sub_offsets = [0.25_f32, 0.75_f32];

    for ly in 0..rh {
        for &sy_off in &sub_offsets {
            let py = oy + ly as f32 + sy_off;
            xs.clear();
            let n = pts.len();
            for i in 0..n {
                let a = pts[i];
                let b = pts[(i + 1) % n];
                if (a[1] <= py && b[1] > py) || (b[1] <= py && a[1] > py) {
                    let t = (py - a[1]) / (b[1] - a[1]);
                    xs.push(a[0] + t * (b[0] - a[0]) - ox);
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks_exact(2) {
                let x0 = (pair[0].floor() as isize).clamp(0, rw as isize) as usize;
                let x1 = (pair[1].ceil() as isize).clamp(0, rw as isize) as usize;
                for lx in x0..x1 {
                    let mut hits = 0u8;
                    for &sx_off in &sub_offsets {
                        let px = lx as f32 + sx_off;
                        if px >= pair[0] && px <= pair[1] {
                            hits += 1;
                        }
                    }
                    if hits > 0 {
                        let idx = ly * rw + lx;
                        mask[idx] = (mask[idx] + hits as f32 * 0.25).min(1.0);
                    }
                }
            }
        }
    }
    mask
}

/// Reads an RGBA8 byte buffer from a `Surface` over `rect`.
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

/// Fills a polygon using tight dirty-rect tile writes + linear premultiplied compositing in 1 undo step.
pub fn commit_polygon_fill(
    session: &mut Session,
    pts: &[[f32; 2]],
    color_hex: &str,
    opacity: f32,
    label: &str,
) -> Result<Rect, EngineError> {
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
        (doc.size.width as i32, doc.size.height as i32, aid)
    };

    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for p in pts {
        min_x = min_x.min(p[0]);
        max_x = max_x.max(p[0]);
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
    }
    let canvas = Rect::new(0, 0, w, h);
    let region = Rect::new(
        min_x.floor() as i32 - 2,
        min_y.floor() as i32 - 2,
        max_x.ceil() as i32 + 2,
        max_y.ceil() as i32 + 2,
    )
    .intersect(&canvas);

    let rw = region.width().max(0) as usize;
    let rh = region.height().max(0) as usize;
    if rw == 0 || rh == 0 {
        return Ok(Rect::new(0, 0, 0, 0));
    }

    let mask = rasterize_polygon_mask_region(pts, region);
    let src_rgb = parse_hex_rgb_f32(color_hex);

    session
        .edit(label, |doc, _active| {
            if let Some(layer) = doc.layer_mut(active_id) {
                if let LayerContent::Raster(surf) = &mut layer.content {
                    let mut dst_px = vec![[0.0f32; 4]; rw * rh];
                    surf.read_rgba_into(region, &mut dst_px);
                    composite_linear_premul_region(&mut dst_px, &mask, src_rgb, opacity);
                    write_rgba_f32_region(surf, region, &dst_px);
                }
            }
            Ok(())
        })
        .map_err(|e| EngineError::CommandFailed { detail: e.to_string() })?;

    collapse_history_since(session, before_past, Some(label));
    Ok(region)
}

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

/// Strokes a sampled polyline with the active brush (or crisp round brush), explicitly disabling
/// brush smoothing/jitter so shapes close with zero gap, and restoring the brush afterward.
pub fn commit_polyline_stroke(
    session: &mut Session,
    pts: &[[f32; 2]],
    color_hex: &str,
    use_active_brush: bool,
    stroke_width_px: Option<f32>,
    opacity: f32,
    closed_overlap: bool,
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
    session.tools.brush.smoothing.enabled = false;
    session.tools.brush.smoothing.amount = 0.0;
    session.tools.brush.smoothing.pulled_string = false;
    session.tools.brush.smoothing.catch_up = false;
    session.tools.brush.smoothing.catch_up_on_end = true;
    session.tools.brush.shape_dynamics.enabled = false;
    session.tools.brush.transfer.enabled = false;
    session.tools.brush.noise = false;
    session.tools.brush.color_dynamics.enabled = false;
    session.tools.brush.spacing = 0.06;
    session.tools.brush.spacing_enabled = true;
    session.tools.brush.opacity = opacity.clamp(0.05, 1.0);
    session.tools.brush.flow = 1.0;

    if !use_active_brush {
        *session.tools.brush.tip = photocraft_paint::TipShape::Round;
        session.tools.brush.hardness = 0.96;
        session.tools.brush.scattering.enabled = false;
        session.tools.brush.texture.enabled = false;
        session.tools.brush.dual_brush.enabled = false;
        session.tools.brush.wet_edges = false;
    }
    session.tools.brush_changed();

    let mut dense_pts = subdivide_polyline(pts, 4.0);
    if closed_overlap && dense_pts.len() >= 3 {
        let p0 = dense_pts[0];
        let p1 = dense_pts[1];
        dense_pts.push([p0[0] + (p1[0] - p0[0]) * 0.5, p0[1] + (p1[1] - p0[1]) * 0.5]);
    }
    let pts_json: Vec<serde_json::Value> = dense_pts
        .iter()
        .enumerate()
        .map(|(i, p)| json!({ "x": p[0], "y": p[1], "pressure": 1.0, "time": i as f64 * 4.0 }))
        .collect();

    let mut stroke_params = json!({
        "points": pts_json,
        "color": color_hex,
        "smoothing": 0.0,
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

/// Strokes an arrow using the active brush as 3 separate clean segments (shaft + 2 wings) in 1 undo step.
pub fn commit_arrow_active_brush_stroke(
    session: &mut Session,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    stroke_width_px: f32,
    color_hex: &str,
    opacity: f32,
    label: &str,
) -> Result<(), EngineError> {
    let before_past = history_past_len(session);
    let segs = arrow_segments(x0, y0, x1, y1, stroke_width_px);
    for (a, b) in segs {
        commit_polyline_stroke(
            session,
            &[a, b],
            color_hex,
            true,
            Some(stroke_width_px),
            opacity,
            false,
            label,
        )?;
    }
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
        arrow_segments, commit_analytical_shape_stroke, commit_polygon_fill,
        commit_polyline_stroke, sample_centripetal_catmull_rom, sample_shape_outline,
    };
    use photocraft_engine::Session;
    use photocraft_geom::Rect;
    use serde_json::json;

    fn read_px_alpha(session: &Session, x: i32, y: i32) -> f32 {
        let ds = match session.active() {
            Some(d) => d,
            None => return 0.0,
        };
        let aid = match ds.active_layer() {
            Some(id) => id,
            None => return 0.0,
        };
        let surf = match ds.doc().layer(aid).and_then(|l| l.surface()) {
            Some(s) => s,
            None => return 0.0,
        };
        let mut px = vec![[0.0f32; 4]; 1];
        surf.read_rgba_into(Rect::new(x, y, x + 1, y + 1), &mut px);
        px[0][3]
    }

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

        let (star_pts, closed) = sample_shape_outline("star", 16.0, 16.0, 64.0, 64.0, 5, 0.45, 4.0);
        assert!(closed && star_pts.len() >= 10);
        assert!(commit_polygon_fill(&mut session, &star_pts, "#E53935", 1.0, "Şekil Dolgu").is_ok());
        assert!(commit_polyline_stroke(&mut session, &star_pts, "#FFFFFF", true, Some(4.0), 1.0, true, "Şekil Kontur").is_ok());

        let ctrl = [[10.0, 90.0], [40.0, 75.0], [80.0, 110.0], [115.0, 88.0]];
        let spline = sample_centripetal_catmull_rom(&ctrl, false, 12);
        assert!(spline.len() >= 30);
        assert!(commit_polyline_stroke(&mut session, &spline, "#10B981", true, None, 1.0, false, "Eğri Çiz").is_ok());

        let lasso = [[75.0, 15.0], [115.0, 20.0], [110.0, 55.0], [72.0, 50.0]];
        assert!(commit_polygon_fill(&mut session, &lasso, "#2563EB", 0.9, "Kement Dolgu").is_ok());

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
        let p_star = (40 * 128 + 40) * 4;
        assert!(rgba[p_star + 3] > 200 && rgba[p_star] > 180, "star center not painted");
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

        assert!(
            commit_analytical_shape_stroke(
                &mut session,
                "rect",
                20.0,
                20.0,
                108.0,
                108.0,
                4,
                0.45,
                4.0,
                "#E53935",
                1.0,
                "Şekil Çiz"
            )
            .is_ok()
        );
        assert!(
            (session.tools.brush.size - 108.0).abs() < 1e-3,
            "brush size must stay 108.0 after analytical shape stroke"
        );
        assert_eq!(read_px_alpha(&session, 64, 64), 0.0, "rectangle interior must remain transparent");
        assert!(read_px_alpha(&session, 64, 20) > 0.8, "rectangle top edge must be painted");
    }

    #[test]
    fn analytical_rect_has_zero_gaps_and_sharp_corners() {
        let mut session = Session::new();
        let _ = session.execute(
            "file.new",
            json!({ "name": "AnalyticalRect", "width": 220, "height": 160, "resolution": 72.0, "background": "transparent" }),
        );
        assert!(
            commit_analytical_shape_stroke(
                &mut session,
                "rect",
                20.0,
                20.0,
                180.0,
                120.0,
                4,
                0.45,
                4.0,
                "#E8A85A",
                1.0,
                "Şekil Çiz"
            )
            .is_ok()
        );
        // 4 edge midpoints
        for (x, y) in [(100, 20), (100, 120), (20, 70), (180, 70)] {
            assert!(
                read_px_alpha(&session, x, y) > 0.8,
                "edge midpoint ({x},{y}) must be filled"
            );
        }
        // 4 sharp 90-degree corners
        for (x, y) in [(20, 20), (180, 20), (180, 120), (20, 120)] {
            assert!(
                read_px_alpha(&session, x, y) > 0.8,
                "corner ({x},{y}) must be sharp and filled"
            );
        }
        // Interior must remain transparent
        assert_eq!(read_px_alpha(&session, 100, 70), 0.0, "interior (100,70) must be transparent");
    }

    #[test]
    fn analytical_ellipse_and_arrow_have_zero_start_gap() {
        let mut session = Session::new();
        let _ = session.execute(
            "file.new",
            json!({ "name": "EllipseArrow", "width": 240, "height": 200, "resolution": 72.0, "background": "transparent" }),
        );
        // Ellipse in [20..120, 20..100] -> center (70, 60), rx=50, ry=40
        assert!(
            commit_analytical_shape_stroke(
                &mut session,
                "ellipse",
                20.0,
                20.0,
                120.0,
                100.0,
                4,
                0.45,
                4.0,
                "#38BDF8",
                1.0,
                "Elips"
            )
            .is_ok()
        );
        for (x, y) in [(70, 20), (70, 100), (20, 60), (120, 60)] {
            assert!(
                read_px_alpha(&session, x, y) > 0.7,
                "ellipse quadrant ({x},{y}) must be painted with zero gap"
            );
        }

        // Arrow from (30, 150) -> (200, 150)
        assert!(
            commit_analytical_shape_stroke(
                &mut session,
                "arrow",
                30.0,
                150.0,
                200.0,
                150.0,
                4,
                0.45,
                4.0,
                "#F59E0B",
                1.0,
                "Ok"
            )
            .is_ok()
        );
        let segs = arrow_segments(30.0, 150.0, 200.0, 150.0, 4.0);
        let w1_mid = (
            ((segs[1].0[0] + segs[1].1[0]) * 0.5).round() as i32,
            ((segs[1].0[1] + segs[1].1[1]) * 0.5).round() as i32,
        );
        let w2_mid = (
            ((segs[2].0[0] + segs[2].1[0]) * 0.5).round() as i32,
            ((segs[2].0[1] + segs[2].1[1]) * 0.5).round() as i32,
        );
        assert!(read_px_alpha(&session, w1_mid.0, w1_mid.1) > 0.7, "arrow wing 1 must be painted");
        assert!(read_px_alpha(&session, w2_mid.0, w2_mid.1) > 0.7, "arrow wing 2 must be painted");
    }

    #[test]
    fn active_brush_shape_disables_smoothing_no_gap() {
        let mut session = Session::new();
        let _ = session.execute(
            "file.new",
            json!({ "name": "ActiveBrushNoGap", "width": 220, "height": 160, "resolution": 72.0, "background": "transparent" }),
        );
        session.tools.brush.smoothing.enabled = true;
        session.tools.brush.smoothing.amount = 0.5;
        session.tools.brush.smoothing.catch_up_on_end = false;
        session.tools.brush_changed();

        let (pts, closed) = sample_shape_outline("rect", 20.0, 20.0, 180.0, 120.0, 4, 0.45, 6.0);
        assert!(closed);
        assert!(
            commit_polyline_stroke(&mut session, &pts, "#FFFFFF", true, Some(6.0), 1.0, true, "Şekil Çiz").is_ok()
        );

        // Verify last edge near closing corner (20, 35) has no smoothing gap
        assert!(
            read_px_alpha(&session, 20, 35) > 0.5,
            "final edge near closing corner must have no smoothing gap"
        );
        // Verify original smoothing settings are restored
        assert!(session.tools.brush.smoothing.enabled, "smoothing.enabled must be restored");
        assert!(
            (session.tools.brush.smoothing.amount - 0.5).abs() < 1e-4,
            "smoothing.amount must be restored to 0.5"
        );
    }
}
