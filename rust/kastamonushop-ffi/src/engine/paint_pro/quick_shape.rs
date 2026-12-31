//! QuickShape — 350ms hold geometric recognition & snapping (line, circle, ellipse, arc).
//! Inspired by Graphite's `drag_smoothing.rs` flatness & curvature geometry (pure Rust f64).

use crate::engine::types::StrokeSample;

/// Classification and snapped sample path returned by `detect_and_snap_quick_shape`.
#[derive(Clone, Debug, uniffi::Record)]
pub struct QuickShapeResult {
    /// `"none" | "line" | "circle" | "ellipse" | "arc"`
    pub kind: String,
    pub snapped_points: Vec<StrokeSample>,
}

fn avg_pressure(samples: &[StrokeSample]) -> f32 {
    if samples.is_empty() {
        return 1.0;
    }
    let sum: f32 = samples.iter().map(|s| s.pressure.clamp(0.05, 1.0)).sum();
    (sum / samples.len() as f32).clamp(0.05, 1.0)
}

fn mk_sample(x: f64, y: f64, pressure: f32, time_ms: f64) -> StrokeSample {
    StrokeSample {
        x: x as f32,
        y: y as f32,
        pressure,
        tilt_x: 0.0,
        tilt_y: 0.0,
        twist: 0.0,
        time_ms,
    }
}

/// Classifies a drawn stroke into `"line"`, `"circle"`, `"ellipse"`, `"arc"`, or `"none"`.
pub fn detect_and_snap_quick_shape(samples: &[StrokeSample]) -> QuickShapeResult {
    let none = QuickShapeResult {
        kind: "none".to_string(),
        snapped_points: Vec::new(),
    };
    if samples.len() < 5 {
        return none;
    }

    let pts: Vec<(f64, f64)> = samples.iter().map(|s| (s.x as f64, s.y as f64)).collect();
    let mut cum = Vec::with_capacity(pts.len());
    cum.push(0.0_f64);
    for i in 1..pts.len() {
        let d = (pts[i].0 - pts[i - 1].0).hypot(pts[i].1 - pts[i - 1].1);
        cum.push(cum[i - 1] + d);
    }
    let total_len = cum[pts.len() - 1];
    if !total_len.is_finite() || total_len < 18.0 {
        return none;
    }

    let pressure = avg_pressure(samples);
    let t0 = samples.first().map(|s| s.time_ms).unwrap_or(0.0);
    let t1 = samples.last().map(|s| s.time_ms).unwrap_or(t0 + 100.0).max(t0 + 10.0);
    let p0 = pts[0];
    let pn = pts[pts.len() - 1];
    let chord_dx = pn.0 - p0.0;
    let chord_dy = pn.1 - p0.1;
    let chord_len = chord_dx.hypot(chord_dy);

    // 1. Line test: max perpendicular deviation / total_len < 0.045
    if chord_len >= 0.70 * total_len && chord_len > 1e-4 {
        let inv_c = 1.0 / chord_len;
        let mut max_dev = 0.0_f64;
        for &(x, y) in &pts {
            let cross = ((x - p0.0) * chord_dy - (y - p0.1) * chord_dx).abs();
            let dev = cross * inv_c;
            if dev > max_dev {
                max_dev = dev;
            }
        }
        if max_dev / total_len < 0.045 {
            let steps = 32usize;
            let mut out = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let u = i as f64 / steps as f64;
                out.push(mk_sample(
                    p0.0 + chord_dx * u,
                    p0.1 + chord_dy * u,
                    pressure,
                    t0 + (t1 - t0) * u,
                ));
            }
            return QuickShapeResult {
                kind: "line".to_string(),
                snapped_points: out,
            };
        }
    }

    // 2. Closed curve test (circle / ellipse): endpoint gap < 0.22 * perimeter
    let closed_gap = chord_len;
    if closed_gap < 0.22 * total_len && total_len >= 30.0 {
        let n_f = pts.len() as f64;
        let cx = pts.iter().map(|p| p.0).sum::<f64>() / n_f;
        let cy = pts.iter().map(|p| p.1).sum::<f64>() / n_f;
        let (mut cxx, mut cxy, mut cyy) = (0.0_f64, 0.0_f64, 0.0_f64);
        for &(x, y) in &pts {
            let dx = x - cx;
            let dy = y - cy;
            cxx += dx * dx;
            cxy += dx * dy;
            cyy += dy * dy;
        }
        cxx /= n_f;
        cxy /= n_f;
        cyy /= n_f;

        let trace = cxx + cyy;
        let diff = cxx - cyy;
        let disc = (diff * diff + 4.0 * cxy * cxy).sqrt();
        let lam1 = (0.5 * (trace + disc)).max(1e-6);
        let lam2 = (0.5 * (trace - disc)).max(1e-6);
        let theta = 0.5 * (2.0 * cxy).atan2(diff);
        let (ct, st) = (theta.cos(), theta.sin());

        let a = (2.0 * lam1).sqrt();
        let b = (2.0 * lam2).sqrt();
        if a >= 6.0 && b >= 6.0 {
            let mut rad_err_sum = 0.0_f64;
            for &(x, y) in &pts {
                let dx = x - cx;
                let dy = y - cy;
                let u = dx * ct + dy * st;
                let v = -dx * st + dy * ct;
                let r_norm = ((u / a).powi(2) + (v / b).powi(2)).sqrt();
                rad_err_sum += (r_norm - 1.0).abs();
            }
            let mean_err = rad_err_sum / n_f;
            if mean_err < 0.09 {
                let is_circle = (a - b).abs() / a.max(b) < 0.14;
                let (rx, ry, kind) = if is_circle {
                    let r = 0.5 * (a + b);
                    (r, r, "circle")
                } else {
                    (a, b, "ellipse")
                };
                let steps = 64usize;
                let mut out = Vec::with_capacity(steps + 1);
                for i in 0..=steps {
                    let frac = i as f64 / steps as f64;
                    let ang = frac * std::f64::consts::TAU;
                    let lx = rx * ang.cos();
                    let ly = ry * ang.sin();
                    let wx = cx + lx * ct - ly * st;
                    let wy = cy + lx * st + ly * ct;
                    out.push(mk_sample(wx, wy, pressure, t0 + (t1 - t0) * frac));
                }
                return QuickShapeResult {
                    kind: kind.to_string(),
                    snapped_points: out,
                };
            }
        }
    }

    // 3. Open arc test: 3-point circumcircle fit + radial error < 0.06
    let half_len = 0.5 * total_len;
    let mid_idx = cum
        .iter()
        .position(|&c| c >= half_len)
        .unwrap_or(pts.len() / 2)
        .clamp(1, pts.len() - 2);
    let pm = pts[mid_idx];
    if let Some((cx, cy, r)) = circumcircle_3pt(p0, pm, pn) {
        if r.is_finite() && r >= 8.0 && r <= total_len * 4.0 {
            let mean_rad_err = pts
                .iter()
                .map(|&(x, y)| ((x - cx).hypot(y - cy) - r).abs())
                .sum::<f64>()
                / (pts.len() as f64 * r);
            if mean_rad_err < 0.06 {
                let a0 = (p0.1 - cy).atan2(p0.0 - cx);
                let am = (pm.1 - cy).atan2(pm.0 - cx);
                let a1 = (pn.1 - cy).atan2(pn.0 - cx);
                let sweep = signed_arc_sweep(a0, am, a1);
                let abs_deg = sweep.abs().to_degrees();
                if (25.0..=335.0).contains(&abs_deg) {
                    let steps = 40usize;
                    let mut out = Vec::with_capacity(steps + 1);
                    for i in 0..=steps {
                        let u = i as f64 / steps as f64;
                        let ang = a0 + sweep * u;
                        out.push(mk_sample(
                            cx + r * ang.cos(),
                            cy + r * ang.sin(),
                            pressure,
                            t0 + (t1 - t0) * u,
                        ));
                    }
                    return QuickShapeResult {
                        kind: "arc".to_string(),
                        snapped_points: out,
                    };
                }
            }
        }
    }

    none
}

fn circumcircle_3pt(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Option<(f64, f64, f64)> {
    let d = 2.0 * (a.0 * (b.1 - c.1) + b.0 * (c.1 - a.1) + c.0 * (a.1 - b.1));
    if d.abs() < 1e-6 {
        return None;
    }
    let a2 = a.0 * a.0 + a.1 * a.1;
    let b2 = b.0 * b.0 + b.1 * b.1;
    let c2 = c.0 * c.0 + c.1 * c.1;
    let ux = (a2 * (b.1 - c.1) + b2 * (c.1 - a.1) + c2 * (a.1 - b.1)) / d;
    let uy = (a2 * (c.0 - b.0) + b2 * (a.0 - c.0) + c2 * (b.0 - a.0)) / d;
    let r = (a.0 - ux).hypot(a.1 - uy);
    Some((ux, uy, r))
}

fn wrap_pos(a: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    ((a % tau) + tau) % tau
}

fn signed_arc_sweep(a0: f64, am: f64, a1: f64) -> f64 {
    let ccw_m = wrap_pos(am - a0);
    let ccw_1 = wrap_pos(a1 - a0);
    if ccw_m <= ccw_1 {
        ccw_1
    } else {
        ccw_1 - std::f64::consts::TAU
    }
}

#[cfg(test)]
mod tests {
    use super::detect_and_snap_quick_shape;
    use crate::engine::types::StrokeSample;

    fn mk(x: f32, y: f32, i: usize) -> StrokeSample {
        StrokeSample { x, y, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0, twist: 0.0, time_ms: i as f64 * 5.0 }
    }

    #[test]
    fn detects_line_circle_ellipse_and_arc() {
        // 1. Line with slight hand wobble
        let line: Vec<StrokeSample> = (0..=24)
            .map(|i| mk(10.0 + i as f32 * 8.0, 20.0 + ((i % 2) as f32 - 0.5) * 1.5, i))
            .collect();
        let r_line = detect_and_snap_quick_shape(&line);
        assert_eq!(r_line.kind, "line");
        assert!(r_line.snapped_points.len() >= 10);

        // 2. Circle (radius 60)
        let circle: Vec<StrokeSample> = (0..=48)
            .map(|i| {
                let a = (i as f64 / 48.0) * std::f64::consts::TAU * 0.97;
                mk((100.0 + 60.0 * a.cos()) as f32, (100.0 + 60.0 * a.sin()) as f32, i)
            })
            .collect();
        let r_circle = detect_and_snap_quick_shape(&circle);
        assert_eq!(r_circle.kind, "circle");
        assert!(r_circle.snapped_points.len() >= 32);

        // 3. Ellipse (a=90, b=42)
        let ellipse: Vec<StrokeSample> = (0..=48)
            .map(|i| {
                let a = (i as f64 / 48.0) * std::f64::consts::TAU * 0.97;
                mk((150.0 + 90.0 * a.cos()) as f32, (120.0 + 42.0 * a.sin()) as f32, i)
            })
            .collect();
        let r_ellipse = detect_and_snap_quick_shape(&ellipse);
        assert_eq!(r_ellipse.kind, "ellipse");
        assert!(r_ellipse.snapped_points.len() >= 32);

        // 4. Open arc (120 degrees, radius 80)
        let arc: Vec<StrokeSample> = (0..=28)
            .map(|i| {
                let a = (i as f64 / 28.0) * (120.0_f64.to_radians());
                mk((200.0 + 80.0 * a.cos()) as f32, (200.0 + 80.0 * a.sin()) as f32, i)
            })
            .collect();
        let r_arc = detect_and_snap_quick_shape(&arc);
        assert_eq!(r_arc.kind, "arc");
        assert!(r_arc.snapped_points.len() >= 20);
    }
}
