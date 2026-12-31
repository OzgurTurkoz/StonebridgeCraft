//! Graphite-inspired corner-preserving ink stabilizer (`drag_smoothing.rs` adaptation).
//! Pure Rust `f64` math with zero external geometry dependencies.

use crate::engine::types::StrokeSample;

const SPACING: f64 = 2.0;
const CORNER_REACH: f64 = 10.0;
const CORNER_TURN_DEG: f64 = 50.0;
const CORNER_JITTER_RADIUS: f64 = 2.0;
const JITTER_RADIUS: f64 = 4.0;
const STRAIGHTNESS: f64 = 2.0;

#[derive(Clone, Copy)]
struct Sample64 {
    x: f64, y: f64, pressure: f64, tilt_x: f64, tilt_y: f64, twist: f64, time_ms: f64,
}

fn finite_or(v: f64, fallback: f64) -> f64 { if v.is_finite() { v } else { fallback } }
fn dist(a: (f64, f64), b: (f64, f64)) -> f64 { (b.0 - a.0).hypot(b.1 - a.1) }

fn sanitize(s: &StrokeSample) -> Sample64 {
    Sample64 {
        x: finite_or(s.x as f64, 0.0), y: finite_or(s.y as f64, 0.0),
        pressure: finite_or(s.pressure as f64, 1.0).clamp(0.01, 1.0),
        tilt_x: finite_or(s.tilt_x as f64, 0.0).clamp(-1.0, 1.0),
        tilt_y: finite_or(s.tilt_y as f64, 0.0).clamp(-1.0, 1.0),
        twist: finite_or(s.twist as f64, 0.0).rem_euclid(360.0),
        time_ms: finite_or(s.time_ms, 0.0).max(0.0),
    }
}

fn to_ffi(s: Sample64) -> StrokeSample {
    StrokeSample {
        x: s.x as f32, y: s.y as f32,
        pressure: s.pressure.clamp(0.01, 1.0) as f32,
        tilt_x: s.tilt_x.clamp(-1.0, 1.0) as f32,
        tilt_y: s.tilt_y.clamp(-1.0, 1.0) as f32,
        twist: s.twist.rem_euclid(360.0) as f32,
        time_ms: s.time_ms.max(0.0),
    }
}

fn lerp_angle_deg(a: f64, b: f64, t: f64) -> f64 {
    let diff = (b - a + 540.0).rem_euclid(360.0) - 180.0;
    (a + diff * t).rem_euclid(360.0)
}

fn lerp_sample(a: Sample64, b: Sample64, t: f64) -> Sample64 {
    let t = t.clamp(0.0, 1.0);
    Sample64 {
        x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t,
        pressure: a.pressure + (b.pressure - a.pressure) * t,
        tilt_x: a.tilt_x + (b.tilt_x - a.tilt_x) * t,
        tilt_y: a.tilt_y + (b.tilt_y - a.tilt_y) * t,
        twist: lerp_angle_deg(a.twist, b.twist, t),
        time_ms: a.time_ms + (b.time_ms - a.time_ms) * t,
    }
}

fn evenly_spaced(raw: &[Sample64], step_doc: f64) -> Vec<Sample64> {
    let (Some(&first), Some(&last)) = (raw.first(), raw.last()) else { return Vec::new(); };
    let mut thinned: Vec<Sample64> = Vec::with_capacity(raw.len());
    for &pt in raw {
        if thinned.last().is_none_or(|p| dist((p.x, p.y), (pt.x, pt.y)) >= step_doc) {
            thinned.push(pt);
        }
    }
    if thinned.last().is_some_and(|p| dist((p.x, p.y), (last.x, last.y)) > 1e-6) {
        thinned.push(last);
    }
    if thinned.len() <= 2 { return thinned; }

    let total_len: f64 = thinned.windows(2).map(|w| dist((w[0].x, w[0].y), (w[1].x, w[1].y))).sum();
    if total_len <= 1e-6 { return vec![first, last]; }
    let step = total_len / (total_len / step_doc).round().max(1.0);
    let mut spaced = vec![first];
    let mut travelled = 0.0;
    for seg in thinned.windows(2) {
        let seg_len = dist((seg[0].x, seg[0].y), (seg[1].x, seg[1].y));
        while seg_len > 1e-9 && (spaced.len() as f64) * step <= travelled + seg_len {
            let along = ((spaced.len() as f64) * step - travelled) / seg_len;
            spaced.push(lerp_sample(seg[0], seg[1], along));
        }
        travelled += seg_len;
    }
    if spaced.len() > 1 && dist((spaced[spaced.len() - 1].x, spaced[spaced.len() - 1].y), (last.x, last.y)) < step * 0.5 {
        spaced.pop();
    }
    spaced.push(last);
    spaced
}

fn evened_out_xy(pts: &[(f64, f64)], radius_px: f64) -> Vec<(f64, f64)> {
    let deviation = radius_px / SPACING;
    if deviation <= 1e-4 || pts.len() <= 2 { return pts.to_vec(); }
    let reach = (deviation * 3.0).ceil() as isize;
    let weight = |off: isize| (-0.5 * (off as f64 / deviation).powi(2)).exp();
    let total: f64 = (-reach..=reach).map(weight).sum();
    let last = pts.len() as isize - 1;
    let sample_at = |idx: isize| -> (f64, f64) {
        if idx < 0 {
            let m = pts[(-idx).min(last) as usize];
            (2.0 * pts[0].0 - m.0, 2.0 * pts[0].1 - m.1)
        } else if idx > last {
            let m = pts[(2 * last - idx).max(0) as usize];
            let end = pts[last as usize];
            (2.0 * end.0 - m.0, 2.0 * end.1 - m.1)
        } else {
            pts[idx as usize]
        }
    };
    let mut out: Vec<(f64, f64)> = (0..=last)
        .map(|i| {
            let (mut sx, mut sy) = (0.0, 0.0);
            for off in -reach..=reach {
                let (w, p) = (weight(off), sample_at(i + off));
                sx += p.0 * w;
                sy += p.1 * w;
            }
            (sx / total, sy / total)
        })
        .collect();
    if let (Some(&first), Some(&end)) = (pts.first(), pts.last()) {
        out[0] = first;
        if let Some(o_last) = out.last_mut() { *o_last = end; }
    }
    out
}

fn angle_between(a: (f64, f64), b: (f64, f64)) -> f64 {
    if a.0.hypot(a.1) <= 1e-9 || b.0.hypot(b.1) <= 1e-9 { return 0.0; }
    (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1).abs()
}

fn find_corners(pts: &[(f64, f64)]) -> Vec<usize> {
    let last = pts.len().saturating_sub(1);
    if last < 2 { return vec![0, last]; }
    let reach = (CORNER_REACH / SPACING) as usize;
    let turns: Vec<f64> = (0..=last).map(|i| {
        if i < reach / 2 || i + reach / 2 > last { return 0.0; }
        let (prev, cur, next) = (pts[i.saturating_sub(reach)], pts[i], pts[(i + reach).min(last)]);
        angle_between((cur.0 - prev.0, cur.1 - prev.1), (next.0 - cur.0, next.1 - cur.1))
    }).collect();

    let threshold = CORNER_TURN_DEG.to_radians();
    let mut corners = vec![0usize];
    for i in 1..last {
        if turns[i] > threshold {
            let (lo, hi) = (i.saturating_sub(reach), (i + reach).min(last));
            if (lo..=hi).all(|o| turns[o] < turns[i] || (turns[o] == turns[i] && o >= i)) {
                corners.push(i);
            }
        }
    }
    corners.push(last);
    corners
}

fn off_chord_dist(p: (f64, f64), start: (f64, f64), end: (f64, f64)) -> f64 {
    let (cx, cy) = (end.0 - start.0, end.1 - start.1);
    let len_sq = cx * cx + cy * cy;
    let t = if len_sq > 1e-12 { (((p.0 - start.0) * cx + (p.1 - start.1) * cy) / len_sq).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, (start.0 + cx * t, start.1 + cy * t))
}

/// Smooths raw stylus/finger stroke samples while preserving sharp corners and stylus channels.
pub fn smooth_stroke_samples(samples: &[StrokeSample], zoom: f32, strength: f32) -> Vec<StrokeSample> {
    if samples.is_empty() { return Vec::new(); }
    let clean: Vec<Sample64> = samples.iter().map(sanitize).collect();
    let safe_strength = finite_or(strength as f64, 0.0).clamp(0.0, 1.0);
    if clean.len() <= 2 || safe_strength <= 1e-4 {
        return clean.into_iter().map(to_ffi).collect();
    }
    let safe_zoom = if zoom.is_finite() && zoom > 0.05 { zoom as f64 } else { 1.0 };
    let (step_doc, straight_doc) = (SPACING / safe_zoom, STRAIGHTNESS / safe_zoom);

    let spaced = evenly_spaced(&clean, step_doc);
    if spaced.len() <= 2 { return spaced.into_iter().map(to_ffi).collect(); }
    let raw_xy: Vec<(f64, f64)> = spaced.iter().map(|s| (s.x, s.y)).collect();
    let corners = find_corners(&evened_out_xy(&raw_xy, CORNER_JITTER_RADIUS));

    let mut out: Vec<StrokeSample> = Vec::with_capacity(spaced.len());
    for (seg_idx, ends) in corners.windows(2).enumerate() {
        let (a, b) = (ends[0], ends[1]);
        let mut smoothed_xy = evened_out_xy(&raw_xy[a..=b], JITTER_RADIUS * safe_strength);
        let (start, end) = (smoothed_xy[0], smoothed_xy[smoothed_xy.len() - 1]);
        if smoothed_xy.len() > 2 && smoothed_xy.iter().all(|&p| off_chord_dist(p, start, end) <= straight_doc) {
            let denom = (smoothed_xy.len() - 1) as f64;
            for (k, p) in smoothed_xy.iter_mut().enumerate() {
                let t = k as f64 / denom;
                *p = (start.0 + (end.0 - start.0) * t, start.1 + (end.1 - start.1) * t);
            }
        }
        let skip = if seg_idx == 0 { 0 } else { 1 };
        for (k, &(sx, sy)) in smoothed_xy.iter().enumerate().skip(skip) {
            let mut s = spaced[a + k];
            s.x = sx;
            s.y = sy;
            out.push(to_ffi(s));
        }
    }
    out
}

/// Lightweight 1-pass corner-preserving online stabilizer for live streaming strokes.
pub struct OnlineInkSmoother {
    prev_raw: Option<Sample64>,
    prev_dir: Option<(f64, f64)>,
    filtered: Option<Sample64>,
    strength: f64,
}

impl OnlineInkSmoother {
    pub fn new(strength: f32) -> Self {
        Self { prev_raw: None, prev_dir: None, filtered: None, strength: finite_or(strength as f64, 0.0).clamp(0.0, 1.0) }
    }

    pub fn push(&mut self, sample: &StrokeSample) -> StrokeSample {
        let mut cur = sanitize(sample);
        if let Some(pf) = self.filtered { if cur.time_ms < pf.time_ms { cur.time_ms = pf.time_ms; } }
        let Some(pr) = self.prev_raw else {
            self.prev_raw = Some(cur);
            self.filtered = Some(cur);
            return to_ffi(cur);
        };
        let seg = (cur.x - pr.x, cur.y - pr.y);
        let corner_blend = if seg.0.hypot(seg.1) > 1e-4 {
            let blend = self.prev_dir.map_or(0.0, |pd| {
                let theta_deg = angle_between(pd, seg).to_degrees();
                let t = ((theta_deg - 30.0) / (75.0 - 30.0)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            });
            self.prev_dir = Some(seg);
            blend
        } else {
            0.0
        };
        self.prev_raw = Some(cur);
        let out = if self.strength <= 1e-4 {
            cur
        } else if let Some(pf) = self.filtered {
            let base_a = (1.0 - self.strength * 0.55).clamp(0.35, 1.0);
            let a = base_a + (1.0 - base_a) * corner_blend;
            Sample64 { x: pf.x + (cur.x - pf.x) * a, y: pf.y + (cur.y - pf.y) * a, ..cur }
        } else {
            cur
        };
        self.filtered = Some(out);
        to_ffi(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(x: f32, y: f32, pressure: f32, twist: f32, time_ms: f64) -> StrokeSample {
        StrokeSample { x, y, pressure, tilt_x: 0.2, tilt_y: -0.1, twist, time_ms }
    }

    #[test]
    fn test_jittery_straight_line_reduces_deviation() {
        let raw: Vec<StrokeSample> = (0..=60).map(|i| {
            let jitter = if i == 0 || i == 60 { 0.0 } else if i % 2 == 0 { 1.4 } else { -1.4 };
            mk(i as f32 * 3.0, 50.0 + jitter, 0.8, 15.0, i as f64 * 4.0)
        }).collect();
        let max_raw = raw.iter().map(|s| (s.y - 50.0).abs()).fold(0.0f32, f32::max);
        let out = smooth_stroke_samples(&raw, 1.0, 1.0);
        let max_out = out.iter().map(|s| (s.y - 50.0).abs()).fold(0.0f32, f32::max);
        assert!(out.len() >= 2 && max_out < max_raw * 0.25, "raw={max_raw}, out={max_out}");
    }

    #[test]
    fn test_right_angle_corner_preserved() {
        let mut raw: Vec<StrokeSample> = (0..=50).map(|i| mk(i as f32 * 2.0, 0.0, 1.0, 0.0, i as f64 * 3.0)).collect();
        raw.extend((1..=50).map(|i| mk(100.0, i as f32 * 2.0, 1.0, 0.0, (50 + i) as f64 * 3.0)));
        let out = smooth_stroke_samples(&raw, 1.0, 1.0);
        let min_d = out.iter().map(|s| (s.x - 100.0).hypot(s.y)).fold(f32::INFINITY, f32::min);
        assert!(min_d < 1.5, "90-deg corner rounded: {min_d}");
    }

    #[test]
    fn test_stylus_channels_preserved_without_nan() {
        let raw: Vec<StrokeSample> = (0..=30).map(|i| {
            let t = i as f32 / 30.0;
            mk(i as f32 * 4.0, (t * 3.0).sin() * 12.0, 0.2 + 0.7 * t, (350.0 + t * 20.0) % 360.0, i as f64 * 5.0)
        }).collect();
        let out = smooth_stroke_samples(&raw, 1.0, 0.8);
        assert!(out.len() >= 2 && out[out.len() - 1].time_ms >= out[0].time_ms);
        for s in &out {
            assert!(s.x.is_finite() && s.y.is_finite());
            assert!(s.pressure.is_finite() && (0.01..=1.0).contains(&s.pressure));
            assert!(s.twist.is_finite() && (0.0..360.0).contains(&s.twist));
            assert!(s.time_ms.is_finite() && s.time_ms >= 0.0);
        }
    }

    #[test]
    fn test_online_smoother_preserves_right_angle_corner() {
        let mut sm = OnlineInkSmoother::new(0.45);
        for i in 0..=10 { sm.push(&mk(i as f32 * 5.0, 0.0, 1.0, 0.0, i as f64 * 4.0)); }
        let corner = sm.push(&mk(50.0, 5.0, 1.0, 0.0, 44.0));
        assert!((corner.x - 50.0).abs() < 0.01 && (corner.y - 5.0).abs() < 0.01, "corner clipped: {corner:?}");
    }

    #[test]
    fn test_online_smoother_dampens_jitter_and_keeps_monotonic_time() {
        let (mut sm, mut prev_t, mut max_dev) = (OnlineInkSmoother::new(0.5), -1.0, 0.0f32);
        for i in 0..=20 {
            let j = if i == 0 { 0.0 } else if i % 2 == 0 { 0.8 } else { -0.8 };
            let s = sm.push(&mk(i as f32 * 6.0, 40.0 + j, 0.9, 30.0, i as f64 * 3.0));
            assert!(s.time_ms >= prev_t); prev_t = s.time_ms;
            if i > 1 { max_dev = max_dev.max((s.y - 40.0).abs()); }
        }
        assert!(max_dev < 0.65, "expected micro-jitter damping (<0.65 from 0.8), got {max_dev}");
    }

    #[test]
    fn smoothstep_corner_has_no_discontinuity_at_50_deg() {
        let mut sm49 = OnlineInkSmoother::new(0.6);
        let mut sm51 = OnlineInkSmoother::new(0.6);
        for i in 0..=10 {
            let s = mk(i as f32 * 5.0, 0.0, 1.0, 0.0, i as f64 * 4.0);
            sm49.push(&s);
            sm51.push(&s);
        }
        let r49 = 49.0_f32.to_radians();
        let r51 = 51.0_f32.to_radians();
        let o49 = sm49.push(&mk(50.0 + 5.0 * r49.cos(), 5.0 * r49.sin(), 1.0, 0.0, 44.0));
        let o51 = sm51.push(&mk(50.0 + 5.0 * r51.cos(), 5.0 * r51.sin(), 1.0, 0.0, 44.0));
        let diff = (o49.x - o51.x).hypot(o49.y - o51.y);
        assert!(diff < 0.5, "discontinuity across 50 deg: diff={diff} (o49={o49:?}, o51={o51:?})");
    }
}
