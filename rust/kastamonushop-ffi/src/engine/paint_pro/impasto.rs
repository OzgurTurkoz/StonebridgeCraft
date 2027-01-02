//! Sparse tile-based Multi-Channel Impasto (Height + Wetness) surface (v4.6.7).
//!
//! Allocates 64x64 tiles lazily only where thick media brushes deposit pigment, keeping
//! memory footprint at 0 bytes when impasto is inactive.

use std::collections::HashMap;
use photocraft_geom::Rect;

const TILE_SIZE: usize = 64;
const TILE_LEN: usize = TILE_SIZE * TILE_SIZE;

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct ImpastoConfig {
    pub enabled: bool,
    pub depth: f32,
    pub gloss: f32,
    pub light_angle_deg: f32,
}

impl Default for ImpastoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            depth: 0.45,
            gloss: 0.35,
            light_angle_deg: 135.0,
        }
    }
}

impl ImpastoConfig {
    pub fn sanitized(&self) -> Self {
        let fin = |v: f32, fb: f32| if v.is_finite() { v } else { fb };
        Self {
            enabled: self.enabled,
            depth: fin(self.depth, 0.45).clamp(0.0, 2.0),
            gloss: fin(self.gloss, 0.35).clamp(0.0, 1.0),
            light_angle_deg: fin(self.light_angle_deg, 135.0).rem_euclid(360.0),
        }
    }
}

#[derive(Default)]
pub struct ImpastoSurface {
    pub config: ImpastoConfig,
    height_tiles: HashMap<(i32, i32), Box<[f32; TILE_LEN]>>,
    wetness_tiles: HashMap<(i32, i32), Box<[u8; TILE_LEN]>>,
    pub dirty_rect: Option<Rect>,
    pub generation: u64,
}

impl ImpastoSurface {
    pub fn clear(&mut self) {
        self.height_tiles.clear();
        self.wetness_tiles.clear();
        self.dirty_rect = None;
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn set_config(&mut self, cfg: ImpastoConfig) {
        self.config = cfg.sanitized();
        self.generation = self.generation.wrapping_add(1);
    }

    #[inline]
    pub fn sample_height(&self, x: i32, y: i32) -> f32 {
        let tx = x.div_euclid(TILE_SIZE as i32);
        let ty = y.div_euclid(TILE_SIZE as i32);
        let lx = x.rem_euclid(TILE_SIZE as i32) as usize;
        let ly = y.rem_euclid(TILE_SIZE as i32) as usize;
        self.height_tiles
            .get(&(tx, ty))
            .map(|t| t[ly * TILE_SIZE + lx])
            .unwrap_or(0.0)
    }

    #[inline]
    pub fn sample_wetness(&self, x: i32, y: i32) -> u8 {
        let tx = x.div_euclid(TILE_SIZE as i32);
        let ty = y.div_euclid(TILE_SIZE as i32);
        let lx = x.rem_euclid(TILE_SIZE as i32) as usize;
        let ly = y.rem_euclid(TILE_SIZE as i32) as usize;
        self.wetness_tiles
            .get(&(tx, ty))
            .map(|t| t[ly * TILE_SIZE + lx])
            .unwrap_or(0)
    }

    /// Deposits pressure-driven impasto height & wetness over a brush dab footprint.
    pub fn deposit_impasto_dab_region(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        pressure: f32,
        wetness: f32,
        doc_w: u32,
        doc_h: u32,
    ) -> Rect {
        if !self.config.enabled || doc_w == 0 || doc_h == 0 {
            return Rect::EMPTY;
        }
        let r = radius.clamp(1.0, 256.0);
        let x0 = ((cx - r).floor() as i32).clamp(0, doc_w as i32);
        let y0 = ((cy - r).floor() as i32).clamp(0, doc_h as i32);
        let x1 = ((cx + r).ceil() as i32).clamp(0, doc_w as i32);
        let y1 = ((cy + r).ceil() as i32).clamp(0, doc_h as i32);
        if x1 <= x0 || y1 <= y0 {
            return Rect::EMPTY;
        }
        let inv_r = 1.0 / r;
        let deposit = (pressure.clamp(0.05, 1.0) * self.config.depth * 0.28).clamp(0.01, 0.85);
        let wet_add = (wetness.clamp(0.0, 1.0) * 180.0).round() as u8;

        for py in y0..y1 {
            let dy = (py as f32 + 0.5 - cy) * inv_r;
            let ty = py.div_euclid(TILE_SIZE as i32);
            let ly = py.rem_euclid(TILE_SIZE as i32) as usize;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5 - cx) * inv_r;
                let d2 = dx * dx + dy * dy;
                if d2 >= 1.0 {
                    continue;
                }
                let falloff = (1.0 - d2).powf(1.35);
                let tx = px.div_euclid(TILE_SIZE as i32);
                let lx = px.rem_euclid(TILE_SIZE as i32) as usize;
                let idx = ly * TILE_SIZE + lx;
                let h_tile = self
                    .height_tiles
                    .entry((tx, ty))
                    .or_insert_with(|| Box::new([0.0f32; TILE_LEN]));
                h_tile[idx] = (h_tile[idx] + deposit * falloff).clamp(0.0, 4.0);
                if wet_add > 0 {
                    let w_tile = self
                        .wetness_tiles
                        .entry((tx, ty))
                        .or_insert_with(|| Box::new([0u8; TILE_LEN]));
                    let inc = ((wet_add as f32) * falloff).round() as u8;
                    w_tile[idx] = w_tile[idx].saturating_add(inc);
                }
            }
        }
        let dmg = Rect::new(x0, y0, x1, y1);
        self.dirty_rect = Some(match self.dirty_rect {
            Some(prev) => prev.union(&dmg),
            None => dmg,
        });
        self.generation = self.generation.wrapping_add(1);
        dmg
    }

    /// Dries all wet canvas tiles (`decay = 0.0` dries completely, `0.5` halves wetness).
    pub fn dry_wet_canvas(&mut self, decay: f32) {
        let keep = decay.clamp(0.0, 1.0);
        if keep <= 1e-4 {
            self.wetness_tiles.clear();
        } else {
            for tile in self.wetness_tiles.values_mut() {
                for v in tile.iter_mut() {
                    *v = ((*v as f32) * keep).round() as u8;
                }
            }
        }
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn has_height_data(&self) -> bool {
        self.config.enabled && !self.height_tiles.is_empty()
    }

    /// Packs a dirty region of height values into `R8Unorm` (0..255 mapped to 0..4.0 height)
    /// for lightweight cross-backend (Vulkan + GLES) GPU Sobel normal embossing.
    pub fn pack_height_region_r8(&self, rect: Rect, out: &mut Vec<u8>) {
        let w = rect.width().max(0) as usize;
        let h = rect.height().max(0) as usize;
        out.clear();
        out.resize(w * h, 0);
        if w == 0 || h == 0 || self.height_tiles.is_empty() {
            return;
        }
        for row in 0..h {
            let py = rect.y0 + row as i32;
            for col in 0..w {
                let px = rect.x0 + col as i32;
                let hv = (self.sample_height(px, py) * 0.25).clamp(0.0, 1.0);
                out[row * w + col] = (hv * 255.0).round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impasto_deposit_and_dry_updates_height_and_wetness() {
        let mut imp = ImpastoSurface::default();
        imp.set_config(ImpastoConfig { enabled: true, depth: 0.8, gloss: 0.5, light_angle_deg: 135.0 });
        let dmg = imp.deposit_impasto_dab_region(32.0, 32.0, 10.0, 0.9, 0.8, 256, 256);
        assert!(!dmg.is_empty());
        assert!(imp.sample_height(32, 32) > 0.1);
        assert!(imp.sample_wetness(32, 32) > 50);

        imp.dry_wet_canvas(0.0);
        assert_eq!(imp.sample_wetness(32, 32), 0);
        assert!(imp.sample_height(32, 32) > 0.1);
    }
}
