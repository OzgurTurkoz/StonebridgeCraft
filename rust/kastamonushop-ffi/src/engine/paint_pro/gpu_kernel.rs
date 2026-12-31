//! Analytical super-Gaussian brush kernel LUT generator and LRU cache.
//!
//! Inspired by Graphite's `basic_brush/kernel.rs` (Apache-2.0 / MIT), adapted for
//! mobile `wgpu` 30 with zero external math/half crates: pure Rust `f64` integration,
//! `128x128` `R16Float` lookup table, IEEE-754 `f32 -> f16` packing, and an 8-entry LRU cache.

pub const LUT_SIZE: usize = 128;
pub const LUT_V_MAX: f64 = 4.0;
pub const LUT_T_MAX: f64 = 4.0;
pub const RIDGE_GAIN: f32 = 2.0;
pub const RIDGE_NORM: f32 = 1.156_517_6; // 1.0 / (1.0 - exp(-2.0))
pub const SIGMA_PER_DIAMETER: f32 = 0.25;

const SOFTEST: f64 = 0.7;
const HARDEST: f64 = 48.0;
const EDGE_ALPHA: f64 = 0.05;
const EDGE_WIDTH_FACTOR: f64 = 3.09;
const MIN_EDGE_TEXELS: f64 = 1.5;
const LRU_CAPACITY: usize = 8;

/// Maps normalized hardness `[0.0, 1.0]` to super-Gaussian exponent `p in [SOFTEST, HARDEST]`.
pub fn hardness_to_exponent(hardness: f32) -> f64 {
    let h = (hardness as f64).clamp(0.0, 1.0);
    SOFTEST * (HARDEST / SOFTEST).powf(h)
}

/// Radius scale factor so that the brush profile reaches `EDGE_ALPHA` at `r = 2.0` (1.0 * diameter/2).
pub fn radius_scale(exponent: f64) -> f64 {
    let p = exponent.max(SOFTEST);
    let neg_ln_edge = -EDGE_ALPHA.ln();
    let r_edge = (2.0 * neg_ln_edge.powf(1.0 / p)).sqrt();
    r_edge / 2.0
}

/// Outer support radius in normalized sigma units beyond which kernel contribution is negligible.
pub fn support_radius(exponent: f64) -> f64 {
    let p = exponent.max(SOFTEST);
    let r_scale = radius_scale(p);
    let edge = edge_width(p);
    (2.0 * r_scale + edge).min(LUT_V_MAX)
}

/// Characteristic edge falloff width for a given super-Gaussian exponent.
pub fn edge_width(exponent: f64) -> f64 {
    let p = exponent.max(SOFTEST);
    let w = EDGE_WIDTH_FACTOR / p.powf(0.85);
    let min_w = MIN_EDGE_TEXELS * (LUT_V_MAX / LUT_SIZE as f64);
    w.max(min_w)
}

/// Evaluates the 2D super-Gaussian kernel `exp(-((v^2 + s^2) / 2)^p)`.
#[inline]
pub fn eval_kernel(v: f64, s: f64, exponent: f64) -> f64 {
    let r2_half = 0.5 * (v * v + s * s);
    (-r2_half.powf(exponent)).exp()
}

/// Integrates `eval_kernel(v, s, p)` over `s in [0, t]` using 48-point composite midpoint quadrature.
fn integrate_kernel_line(v: f64, t: f64, exponent: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    const STEPS: usize = 48;
    let dt = t / STEPS as f64;
    let mut sum = 0.0;
    for i in 0..STEPS {
        let s = (i as f64 + 0.5) * dt;
        sum += eval_kernel(v, s, exponent);
    }
    sum * dt
}

/// Pure-Rust IEEE-754 `f32 -> f16` bit conversion (zero external dependencies).
pub fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32;
    let frac = bits & 0x007f_ffff;

    if exp == 255 {
        return if frac != 0 {
            sign | 0x7e00 | ((frac >> 13) as u16).max(1)
        } else {
            sign | 0x7c00
        };
    }

    let unbiased = exp - 127;
    if unbiased < -24 {
        return sign;
    }
    if unbiased < -14 {
        let shift = (-14 - unbiased) as u32;
        let mant = (frac | 0x0080_0000) >> (shift + 13);
        return sign | (mant as u16);
    }
    if unbiased > 15 {
        return sign | 0x7c00;
    }

    let h_exp = ((unbiased + 15) as u16) << 10;
    let h_frac = ((frac + 0x0000_1000) >> 13) as u16;
    sign | h_exp.wrapping_add(h_frac)
}

/// Decodes IEEE-754 `f16` bits back to `f32` (used for verification and diagnostics).
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exp = ((bits >> 10) & 0x1f) as u32;
    let frac = (bits & 0x03ff) as u32;
    let out = if exp == 0 {
        if frac == 0 {
            sign
        } else {
            let mut m = frac;
            let mut e = 127 - 14;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | (e << 23) | ((m & 0x03ff) << 13)
        }
    } else if exp == 31 {
        sign | 0x7f80_0000 | (frac << 13)
    } else {
        sign | ((exp + 112) << 23) | (frac << 13)
    };
    f32::from_bits(out)
}

/// Generated `128x128` `R16Float` line-integral lookup table for a single hardness value.
#[derive(Clone, Debug)]
pub struct KernelLutData {
    pub width: u32,
    pub height: u32,
    pub texels_f16: Vec<u16>,
    pub exponent: f64,
    pub radius_scale: f64,
    pub support_radius: f64,
}

/// Generates a `128x128` super-Gaussian line-integral LUT packed as `R16Float` (`Vec<u16>`).
pub fn generate_kernel_lut(hardness: f32) -> KernelLutData {
    let exponent = hardness_to_exponent(hardness);
    let r_scale = radius_scale(exponent);
    let support = support_radius(exponent);
    let ridge_integral = (2.0 * integrate_kernel_line(0.0, LUT_T_MAX, exponent)).max(1e-6);
    let inv_ridge = 1.0 / ridge_integral;
    let mut texels = Vec::with_capacity(LUT_SIZE * LUT_SIZE);
    let inv_max = 1.0 / (LUT_SIZE - 1) as f64;

    for row in 0..LUT_SIZE {
        let t = (row as f64 * inv_max) * LUT_T_MAX;
        for col in 0..LUT_SIZE {
            let v = (col as f64 * inv_max) * LUT_V_MAX;
            let integral = integrate_kernel_line(v, t, exponent) * inv_ridge;
            texels.push(f32_to_f16(integral as f32));
        }
    }

    KernelLutData {
        width: LUT_SIZE as u32,
        height: LUT_SIZE as u32,
        texels_f16: texels,
        exponent,
        radius_scale: r_scale,
        support_radius: support,
    }
}

/// Quantizes normalized hardness `[0.0, 1.0]` to a cache key (`0..=1000`).
#[inline]
pub fn hardness_cache_key(hardness: f32) -> u16 {
    (hardness.clamp(0.0, 1.0) * 1000.0).round() as u16
}

/// 8-entry LRU cache of `KernelLutData` keyed by quantized hardness.
#[derive(Default, Debug)]
pub struct KernelLutCache {
    entries: Vec<(u16, KernelLutData)>,
}

impl KernelLutCache {
    pub fn new() -> Self {
        Self {
            entries: Vec::with_capacity(LRU_CAPACITY),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns cached LUT for `hardness`, generating and inserting it on a cache miss.
    pub fn get_or_generate(&mut self, hardness: f32) -> (&KernelLutData, bool) {
        let key = hardness_cache_key(hardness);
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            let item = self.entries.remove(pos);
            self.entries.push(item);
            let last_idx = self.entries.len() - 1;
            return (&self.entries[last_idx].1, true);
        }
        if self.entries.len() >= LRU_CAPACITY {
            self.entries.remove(0);
        }
        let lut = generate_kernel_lut(hardness);
        self.entries.push((key, lut));
        let last_idx = self.entries.len() - 1;
        (&self.entries[last_idx].1, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lut_dimensions_and_finite() {
        let lut = generate_kernel_lut(0.5);
        assert_eq!(lut.width, LUT_SIZE as u32);
        assert_eq!(lut.height, LUT_SIZE as u32);
        assert_eq!(lut.texels_f16.len(), LUT_SIZE * LUT_SIZE);
        for &bits in &lut.texels_f16 {
            let v = f16_to_f32(bits);
            assert!(v.is_finite() && v >= 0.0, "non-finite LUT value: {v}");
        }
    }

    #[test]
    fn lut_monotonic_in_t_and_decreasing_in_v() {
        let lut = generate_kernel_lut(0.35);
        // Increasing t (rows) should never decrease the line integral for fixed v
        for col in [0, 8, 24, 48] {
            let mut prev = -1.0_f32;
            for row in 0..LUT_SIZE {
                let val = f16_to_f32(lut.texels_f16[row * LUT_SIZE + col]);
                assert!(val + 1e-3 >= prev, "non-monotonic in t at col={col}, row={row}: {val} < {prev}");
                prev = val;
            }
        }
        // Increasing v (cols) should never increase the line integral for fixed t
        for row in [8, 32, 96] {
            let mut prev = f32::MAX;
            for col in 0..LUT_SIZE {
                let val = f16_to_f32(lut.texels_f16[row * LUT_SIZE + col]);
                assert!(val <= prev + 1e-3, "not decreasing in v at row={row}, col={col}: {val} > {prev}");
                prev = val;
            }
        }
    }

    #[test]
    fn edge_alpha_calibration_matches_0_05() {
        for &h in &[0.0_f32, 0.25, 0.5, 0.85, 1.0] {
            let p = hardness_to_exponent(h);
            let r = 2.0 * radius_scale(p);
            let alpha_at_edge = eval_kernel(r, 0.0, p);
            assert!(
                (alpha_at_edge - EDGE_ALPHA).abs() < 1e-6,
                "hardness={h}: expected EDGE_ALPHA={EDGE_ALPHA}, got {alpha_at_edge}"
            );
        }
    }

    #[test]
    fn f32_to_f16_accuracy_under_1e3() {
        let samples = [0.0_f32, 0.001, 0.05, 0.25, 0.5, 1.0, 1.75, 2.5, 3.99];
        for &x in &samples {
            let rt = f16_to_f32(f32_to_f16(x));
            let err = (rt - x).abs();
            assert!(err < 1e-3 * x.max(1.0), "f16 roundtrip error too large for {x}: {rt} (err={err})");
        }
    }

    #[test]
    fn lru_cache_eviction_and_hit() {
        let mut cache = KernelLutCache::new();
        let (_, hit0) = cache.get_or_generate(0.2);
        assert!(!hit0);
        let (_, hit1) = cache.get_or_generate(0.2);
        assert!(hit1);
        for i in 0..10 {
            cache.get_or_generate(i as f32 / 10.0);
        }
        assert_eq!(cache.len(), LRU_CAPACITY);
    }

    #[test]
    fn normalized_lut_long_line_center_equals_one() {
        for &h in &[0.0_f32, 0.5, 0.85, 1.0] {
            let lut = generate_kernel_lut(h);
            let half_line = f16_to_f32(lut.texels_f16[(LUT_SIZE - 1) * LUT_SIZE]);
            let full_line = 2.0 * half_line;
            assert!(
                (full_line - 1.0).abs() <= 0.01,
                "hardness={h}: expected 2*lut(v=0, t=4.0) ~= 1.0, got {full_line}"
            );
        }
    }
}
