//! Stroke Taper, Velocity/Tilt Dynamics, %0-%100 Stabilizer & Pull-String (İpli Çekme).
//! Isolated inside `paint_pro/` so `brush_paint.rs` stays well below the monolith ceiling.

use serde_json::{Value, json};

use crate::engine::types::StrokeSample;

/// User-configurable stroke feel parameters shared between Kotlin UI and Rust live stroke engine.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PaintStrokeFeelConfig {
    /// 0.0..1.0 online smoothing strength (%0-%100 Stabilizer).
    pub stabilizer: f32,
    /// 0.0..48.0 px pull-string radius (0 = off; Krita/ibisPaint lazy-mouse lineart feel).
    pub pull_string_px: f32,
    /// 0.0..1.0 stroke start taper ratio.
    pub taper_start: f32,
    /// 0.0..1.0 stroke end taper ratio.
    pub taper_end: f32,
    /// -1.0..1.0 velocity-to-size/pressure modulation (negative = thinner when fast, positive = thicker).
    pub velocity_size: f32,
    /// Enables tilt-based shading modulation when stylus tilt is present.
    pub tilt_shading: bool,
    /// Enables 350ms hold QuickShape snapping on canvas.
    pub quick_shape_enabled: bool,
    /// Cubic Bezier pressure curve control point P1 X (0.0..=1.0).
    pub curve_x1: f32,
    /// Cubic Bezier pressure curve control point P1 Y (0.0..=1.0).
    pub curve_y1: f32,
    /// Cubic Bezier pressure curve control point P2 X (0.0..=1.0).
    pub curve_x2: f32,
    /// Cubic Bezier pressure curve control point P2 Y (0.0..=1.0).
    pub curve_y2: f32,
    /// Enables 6-band Kubelka-Munk spectral pigment mixing on wet/mixer strokes.
    pub pigment_mix_enabled: bool,
}

impl Default for PaintStrokeFeelConfig {
    fn default() -> Self {
        Self {
            stabilizer: 0.20,
            pull_string_px: 0.0,
            taper_start: 0.0,
            taper_end: 0.0,
            velocity_size: 0.0,
            tilt_shading: false,
            quick_shape_enabled: true,
            curve_x1: 0.33,
            curve_y1: 0.33,
            curve_x2: 0.67,
            curve_y2: 0.67,
            pigment_mix_enabled: false,
        }
    }
}

impl PaintStrokeFeelConfig {
    pub fn sanitized(&self) -> Self {
        let finite = |v: f32, fb: f32| if v.is_finite() { v } else { fb };
        Self {
            stabilizer: finite(self.stabilizer, 0.20).clamp(0.0, 1.0),
            pull_string_px: finite(self.pull_string_px, 0.0).clamp(0.0, 48.0),
            taper_start: finite(self.taper_start, 0.0).clamp(0.0, 1.0),
            taper_end: finite(self.taper_end, 0.0).clamp(0.0, 1.0),
            velocity_size: finite(self.velocity_size, 0.0).clamp(-1.0, 1.0),
            tilt_shading: self.tilt_shading,
            quick_shape_enabled: self.quick_shape_enabled,
            curve_x1: finite(self.curve_x1, 0.33).clamp(0.0, 1.0),
            curve_y1: finite(self.curve_y1, 0.33).clamp(0.0, 1.0),
            curve_x2: finite(self.curve_x2, 0.67).clamp(0.0, 1.0),
            curve_y2: finite(self.curve_y2, 0.67).clamp(0.0, 1.0),
            pigment_mix_enabled: self.pigment_mix_enabled,
        }
    }
}

#[inline]
fn cubic_bezier_01(t: f32, c1: f32, c2: f32) -> f32 {
    let u = 1.0 - t;
    let tt = t * t;
    3.0 * u * u * t * c1 + 3.0 * u * tt * c2 + tt * t
}

/// Builds a strictly monotonic 256-entry pressure LUT for P0=(0,0), P1=(x1,y1), P2=(x2,y2), P3=(1,1).
pub fn build_pressure_curve_lut(x1: f32, y1: f32, x2: f32, y2: f32) -> [f32; 256] {
    let cx1 = if x1.is_finite() { x1.clamp(0.0, 1.0) } else { 0.33 };
    let cy1 = if y1.is_finite() { y1.clamp(0.0, 1.0) } else { 0.33 };
    let cx2 = if x2.is_finite() { x2.clamp(0.0, 1.0) } else { 0.67 };
    let cy2 = if y2.is_finite() { y2.clamp(0.0, 1.0) } else { 0.67 };
    let mut lut = [0.0f32; 256];
    lut[0] = 0.0;
    lut[255] = 1.0;
    let mut prev = 0.0f32;
    for i in 1..255 {
        let target_x = i as f32 / 255.0;
        let mut lo = 0.0f32;
        let mut hi = 1.0f32;
        for _ in 0..14 {
            let mid = 0.5 * (lo + hi);
            if cubic_bezier_01(mid, cx1, cx2) < target_x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let t = 0.5 * (lo + hi);
        let y = cubic_bezier_01(t, cy1, cy2).clamp(0.0, 1.0).max(prev);
        lut[i] = y;
        prev = y;
    }
    lut
}

/// Samples a precomputed 256-entry pressure LUT with linear interpolation.
#[inline]
pub fn sample_pressure_curve(lut: &[f32; 256], raw_p: f32) -> f32 {
    if !raw_p.is_finite() {
        return 1.0;
    }
    let p = raw_p.clamp(0.0, 1.0);
    let scaled = p * 255.0;
    let idx = (scaled.floor() as usize).min(254);
    let frac = scaled - idx as f32;
    (lut[idx] + (lut[idx + 1] - lut[idx]) * frac).clamp(0.0, 1.0)
}

/// Stateful per-stroke processor applying Pull-String, Velocity->Size, Tilt Shading, and Start Taper.
#[derive(Clone, Debug)]
pub struct LiveStrokeDynamics {
    cfg: PaintStrokeFeelConfig,
    pressure_lut: [f32; 256],
    anchor: Option<(f32, f32)>,
    last_time_ms: Option<f64>,
    arc_len: f32,
}

impl LiveStrokeDynamics {
    pub fn new(cfg: PaintStrokeFeelConfig) -> Self {
        let c = cfg.sanitized();
        let pressure_lut = build_pressure_curve_lut(c.curve_x1, c.curve_y1, c.curve_x2, c.curve_y2);
        Self {
            cfg: c,
            pressure_lut,
            anchor: None,
            last_time_ms: None,
            arc_len: 0.0,
        }
    }

    pub fn config(&self) -> PaintStrokeFeelConfig {
        self.cfg
    }

    /// Processes a raw incoming sample. Returns `None` if pull-string is active and cursor
    /// has not yet moved outside the string radius.
    pub fn process_live(&mut self, sample: &StrokeSample) -> Option<StrokeSample> {
        let mut out = sample.clone();
        if out.pressure.is_finite() && out.pressure < 0.999 {
            out.pressure = sample_pressure_curve(&self.pressure_lut, out.pressure).clamp(0.05, 1.0);
        }
        let (ax, ay) = match self.anchor {
            None => {
                self.anchor = Some((sample.x, sample.y));
                self.last_time_ms = Some(sample.time_ms);
                if self.cfg.taper_start > 1e-4 {
                    out.pressure = (out.pressure * 0.12).clamp(0.05, 1.0);
                }
                return Some(out);
            }
            Some(prev) => prev,
        };

        let dx = sample.x - ax;
        let dy = sample.y - ay;
        let dist = dx.hypot(dy);
        let r = self.cfg.pull_string_px;
        let (nx, ny, step_len) = if r > 0.25 {
            if dist <= r {
                return None;
            }
            let pull = dist - r;
            let inv = 1.0 / dist.max(1e-5);
            (ax + dx * inv * pull, ay + dy * inv * pull, pull)
        } else {
            (sample.x, sample.y, dist)
        };

        self.anchor = Some((nx, ny));
        self.arc_len += step_len;

        let dt_ms = self
            .last_time_ms
            .map(|t0| (sample.time_ms - t0).max(1.0))
            .unwrap_or(16.0) as f32;
        self.last_time_ms = Some(sample.time_ms);

        // Velocity -> Size/Pressure dynamics
        let speed_px_ms = step_len / dt_ms.max(1.0);
        let vel_norm = (speed_px_ms / 2.5).clamp(0.0, 1.0);
        let scale_v = (1.0 + self.cfg.velocity_size * vel_norm).clamp(0.15, 1.5);

        // Optional tilt shading attenuation for angled stylus strokes
        let tilt_scale = if self.cfg.tilt_shading {
            let tilt_mag = sample.tilt_x.hypot(sample.tilt_y).clamp(0.0, 1.0);
            1.0 - 0.35 * tilt_mag
        } else {
            1.0
        };

        // Live start taper over first L_start = taper_start * 40 px
        let l_start = self.cfg.taper_start * 40.0;
        let start_taper = if l_start > 1e-3 && self.arc_len < l_start {
            let u = (self.arc_len / l_start).clamp(0.0, 1.0);
            let sm = u * u * (3.0 - 2.0 * u);
            0.12 + 0.88 * sm
        } else {
            1.0
        };

        out.x = nx;
        out.y = ny;
        out.pressure = (sample.pressure * scale_v * tilt_scale * start_taper).clamp(0.05, 1.0);
        Some(out)
    }
}

/// Applies smoothstep start & end taper across a completed stroke sample list.
pub fn apply_taper_to_samples(samples: &mut [StrokeSample], taper_start: f32, taper_end: f32) {
    let n = samples.len();
    if n < 2 {
        return;
    }
    let ts = taper_start.clamp(0.0, 1.0);
    let te = taper_end.clamp(0.0, 1.0);
    if ts <= 1e-4 && te <= 1e-4 {
        return;
    }
    let mut cum = Vec::with_capacity(n);
    cum.push(0.0_f32);
    for i in 1..n {
        let d = (samples[i].x - samples[i - 1].x).hypot(samples[i].y - samples[i - 1].y);
        cum.push(cum[i - 1] + d);
    }
    let total_len = cum[n - 1];
    if total_len < 1e-3 {
        return;
    }
    let l_start = ts * (total_len * 0.45).min(40.0);
    let l_end = te * (total_len * 0.45).min(40.0);

    for (i, s) in samples.iter_mut().enumerate() {
        let d_start = cum[i];
        let d_end = total_len - cum[i];
        let mut mul = 1.0_f32;
        if l_start > 1e-3 && d_start < l_start {
            let u = (d_start / l_start).clamp(0.0, 1.0);
            mul *= 0.12 + 0.88 * (u * u * (3.0 - 2.0 * u));
        }
        if l_end > 1e-3 && d_end < l_end {
            let u = (d_end / l_end).clamp(0.0, 1.0);
            mul *= 0.12 + 0.88 * (u * u * (3.0 - 2.0 * u));
        }
        s.pressure = (s.pressure * mul).clamp(0.05, 1.0);
    }
}

/// Applies end taper to serialized `points_json` right before `finish_live_stroke` commits.
pub fn apply_end_taper_to_points_json(points_json: &mut [Value], taper_end: f32) {
    let te = taper_end.clamp(0.0, 1.0);
    let n = points_json.len();
    if te <= 1e-4 || n < 3 {
        return;
    }
    let mut xy = Vec::with_capacity(n);
    for v in points_json.iter() {
        let x = v.get("x").and_then(|c| c.as_f64()).unwrap_or(0.0) as f32;
        let y = v.get("y").and_then(|c| c.as_f64()).unwrap_or(0.0) as f32;
        xy.push((x, y));
    }
    let mut cum = Vec::with_capacity(n);
    cum.push(0.0_f32);
    for i in 1..n {
        cum.push(cum[i - 1] + (xy[i].0 - xy[i - 1].0).hypot(xy[i].1 - xy[i - 1].1));
    }
    let total_len = cum[n - 1];
    if total_len < 1e-3 {
        return;
    }
    let l_end = te * (total_len * 0.45).min(40.0);
    if l_end <= 1e-3 {
        return;
    }
    for (i, v) in points_json.iter_mut().enumerate() {
        let d_end = total_len - cum[i];
        if d_end < l_end {
            let u = (d_end / l_end).clamp(0.0, 1.0);
            let mul = 0.12 + 0.88 * (u * u * (3.0 - 2.0 * u));
            if let Some(p) = v.get("pressure").and_then(|c| c.as_f64()) {
                let np = ((p as f32) * mul).clamp(0.05, 1.0);
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("pressure".into(), json!(np));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LiveStrokeDynamics, PaintStrokeFeelConfig, apply_taper_to_samples, build_pressure_curve_lut, sample_pressure_curve};
    use crate::engine::types::StrokeSample;

    fn mk(x: f32, y: f32, pressure: f32, t: f64) -> StrokeSample {
        StrokeSample { x, y, pressure, tilt_x: 0.0, tilt_y: 0.0, twist: 0.0, time_ms: t }
    }

    #[test]
    fn taper_and_pull_string_behave_smoothly() {
        let cfg = PaintStrokeFeelConfig {
            stabilizer: 0.5,
            pull_string_px: 12.0,
            taper_start: 1.0,
            taper_end: 1.0,
            velocity_size: -0.4,
            tilt_shading: false,
            quick_shape_enabled: true,
            ..Default::default()
        };
        let mut dyn_state = LiveStrokeDynamics::new(cfg);

        // First sample accepted immediately with start taper applied
        let s0 = dyn_state.process_live(&mk(0.0, 0.0, 1.0, 0.0));
        assert!(s0.is_some());
        if let Some(p0) = s0 {
            assert!(p0.pressure <= 0.15, "start taper should thin first sample: {}", p0.pressure);
        }

        // Moves within pull_string_px (12 px) must be suppressed
        assert!(dyn_state.process_live(&mk(5.0, 0.0, 1.0, 8.0)).is_none());
        assert!(dyn_state.process_live(&mk(11.5, 0.0, 1.0, 16.0)).is_none());

        // Move beyond 12 px pulls anchor smoothly along direction
        let pulled = dyn_state.process_live(&mk(20.0, 0.0, 1.0, 24.0));
        assert!(pulled.is_some());
        if let Some(p1) = pulled {
            assert!((p1.x - 8.0).abs() < 0.01, "expected anchor at x=8.0, got {}", p1.x);
        }

        // Full stroke start+end taper check
        let mut line: Vec<StrokeSample> = (0..=40)
            .map(|i| mk(i as f32 * 4.0, 10.0, 1.0, i as f64 * 4.0))
            .collect();
        apply_taper_to_samples(&mut line, 1.0, 1.0);
        assert!(line[0].pressure < 0.20, "start should taper: {}", line[0].pressure);
        assert!(line[20].pressure > 0.95, "middle should stay full: {}", line[20].pressure);
        assert!(line[40].pressure < 0.20, "end should taper: {}", line[40].pressure);
    }

    #[test]
    fn pressure_curve_lut_monotonic_and_endpoints_exact() {
        let presets = [
            (0.33, 0.33, 0.67, 0.67),
            (0.20, 0.65, 0.55, 0.92),
            (0.55, 0.08, 0.85, 0.35),
        ];
        for (x1, y1, x2, y2) in presets {
            let lut = build_pressure_curve_lut(x1, y1, x2, y2);
            assert_eq!(lut[0], 0.0);
            assert_eq!(lut[255], 1.0);
            for i in 1..256 {
                assert!(lut[i] >= lut[i - 1], "LUT must be monotonic at {}", i);
            }
            assert!((sample_pressure_curve(&lut, 0.0) - 0.0).abs() < 1e-6);
            assert!((sample_pressure_curve(&lut, 1.0) - 1.0).abs() < 1e-6);
        }
        let soft = build_pressure_curve_lut(0.20, 0.65, 0.55, 0.92);
        let hard = build_pressure_curve_lut(0.55, 0.08, 0.85, 0.35);
        assert!(sample_pressure_curve(&soft, 0.5) > 0.5);
        assert!(sample_pressure_curve(&hard, 0.5) < 0.5);
    }
}
