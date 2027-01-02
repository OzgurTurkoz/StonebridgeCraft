//! 1/2/3-Point Perspective & 30-degree Isometric Drawing Assist (v4.6.7).
//!
//! Locks onto the best vanishing-point ray or orthogonal/isometric axis after 12px of
//! initial stroke travel and smoothly projects all subsequent points onto that line.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuideMode {
    Off,
    Perspective1Pt,
    Perspective2Pt,
    Perspective3Pt,
    Isometric30,
}

impl GuideMode {
    pub fn from_str_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "1pt" | "perspective_1pt" | "1p" => Self::Perspective1Pt,
            "2pt" | "perspective_2pt" | "2p" => Self::Perspective2Pt,
            "3pt" | "perspective_3pt" | "3p" => Self::Perspective3Pt,
            "iso" | "isometric" | "isometric_30" => Self::Isometric30,
            _ => Self::Off,
        }
    }

    pub fn as_str_id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Perspective1Pt => "1pt",
            Self::Perspective2Pt => "2pt",
            Self::Perspective3Pt => "3pt",
            Self::Isometric30 => "iso",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct VanishingPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PerspectiveGuideConfig {
    pub mode: String,
    pub assist_enabled: bool,
    pub vanishing_points: Vec<VanishingPoint>,
}

impl Default for PerspectiveGuideConfig {
    fn default() -> Self {
        Self {
            mode: "off".to_string(),
            assist_enabled: false,
            vanishing_points: Vec::new(),
        }
    }
}

/// Candidate unit directions from `start_xy` for the active perspective/isometric mode.
fn candidate_directions(start_xy: (f32, f32), mode: GuideMode, vps: &[VanishingPoint]) -> Vec<(f32, f32)> {
    let mut dirs: Vec<(f32, f32)> = Vec::with_capacity(6);
    match mode {
        GuideMode::Off => return dirs,
        GuideMode::Isometric30 => {
            let c30 = 0.866_025_4f32;
            let s30 = 0.5f32;
            dirs.push((0.0, 1.0));
            dirs.push((c30, s30));
            dirs.push((c30, -s30));
        }
        GuideMode::Perspective1Pt => {
            dirs.push((1.0, 0.0));
            dirs.push((0.0, 1.0));
            if let Some(vp) = vps.first() {
                push_unit_dir(&mut dirs, vp.x - start_xy.0, vp.y - start_xy.1);
            }
        }
        GuideMode::Perspective2Pt => {
            dirs.push((0.0, 1.0));
            for vp in vps.iter().take(2) {
                push_unit_dir(&mut dirs, vp.x - start_xy.0, vp.y - start_xy.1);
            }
        }
        GuideMode::Perspective3Pt => {
            for vp in vps.iter().take(3) {
                push_unit_dir(&mut dirs, vp.x - start_xy.0, vp.y - start_xy.1);
            }
            if dirs.is_empty() {
                dirs.push((1.0, 0.0));
                dirs.push((0.0, 1.0));
            }
        }
    }
    dirs
}

#[inline]
fn push_unit_dir(out: &mut Vec<(f32, f32)>, dx: f32, dy: f32) {
    let len = dx.hypot(dy);
    if len > 1e-3 {
        out.push((dx / len, dy / len));
    }
}

/// Picks the best-aligned candidate direction for a stroke vector `(dx, dy)` and projects `cur_xy` onto it.
pub fn snap_point_to_guide(
    start_xy: (f32, f32),
    cur_xy: (f32, f32),
    mode: GuideMode,
    vps: &[VanishingPoint],
    assist_enabled: bool,
) -> (f32, f32) {
    if !assist_enabled || mode == GuideMode::Off {
        return cur_xy;
    }
    let dx = cur_xy.0 - start_xy.0;
    let dy = cur_xy.1 - start_xy.1;
    let dist = dx.hypot(dy);
    if dist < 1e-3 {
        return cur_xy;
    }
    let dirs = candidate_directions(start_xy, mode, vps);
    if dirs.is_empty() {
        return cur_xy;
    }
    let ux = dx / dist;
    let uy = dy / dist;
    let mut best = dirs[0];
    let mut best_align = -1.0f32;
    for &(cx, cy) in &dirs {
        let align = (ux * cx + uy * cy).abs();
        if align > best_align {
            best_align = align;
            best = (cx, cy);
        }
    }
    let proj = dx * best.0 + dy * best.1;
    (start_xy.0 + best.0 * proj, start_xy.1 + best.1 * proj)
}

/// Stateful per-stroke guide locker: locks direction after 12px travel so lines never jump mid-stroke.
#[derive(Clone, Debug, Default)]
pub struct ActiveGuideLock {
    pub start_xy: (f32, f32),
    pub locked_dir: Option<(f32, f32)>,
}

impl ActiveGuideLock {
    pub fn begin(x: f32, y: f32) -> Self {
        Self {
            start_xy: (x, y),
            locked_dir: None,
        }
    }

    pub fn apply(&mut self, x: f32, y: f32, cfg: &PerspectiveGuideConfig) -> (f32, f32) {
        let mode = GuideMode::from_str_id(&cfg.mode);
        if !cfg.assist_enabled || mode == GuideMode::Off {
            return (x, y);
        }
        let dx = x - self.start_xy.0;
        let dy = y - self.start_xy.1;
        let dist = dx.hypot(dy);
        if let Some((bx, by)) = self.locked_dir {
            let proj = dx * bx + dy * by;
            return (self.start_xy.0 + bx * proj, self.start_xy.1 + by * proj);
        }
        if dist < 12.0 {
            return snap_point_to_guide(self.start_xy, (x, y), mode, &cfg.vanishing_points, true);
        }
        let snapped = snap_point_to_guide(self.start_xy, (x, y), mode, &cfg.vanishing_points, true);
        let sdx = snapped.0 - self.start_xy.0;
        let sdy = snapped.1 - self.start_xy.1;
        let slen = sdx.hypot(sdy);
        if slen > 1e-3 {
            self.locked_dir = Some((sdx / slen, sdy / slen));
        }
        snapped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perspective_snap_locks_to_vanishing_ray_and_isometric_axis() {
        let vp = vec![VanishingPoint { x: 500.0, y: 100.0 }];
        // Start at (100, 100), move mostly toward VP at (500, 100) with small vertical jitter
        let snapped = snap_point_to_guide((100.0, 100.0), (220.0, 108.0), GuideMode::Perspective1Pt, &vp, true);
        assert!((snapped.1 - 100.0).abs() < 0.01, "Expected horizontal VP ray y=100, got {:?}", snapped);
        assert!((snapped.0 - 220.0).abs() < 0.01);

        // Isometric 30-degree ray from (0, 0)
        let iso = snap_point_to_guide((0.0, 0.0), (86.6, 54.0), GuideMode::Isometric30, &[], true);
        let angle_deg = iso.1.atan2(iso.0).to_degrees();
        assert!((angle_deg - 30.0).abs() < 0.5, "Expected ~30 deg isometric snap, got {angle_deg}");
    }
}
