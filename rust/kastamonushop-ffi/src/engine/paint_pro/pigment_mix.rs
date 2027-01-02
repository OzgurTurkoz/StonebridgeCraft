//! Kubelka-Munk spectral pigment mixing (v4.6.7).
//!
//! Uses a 6-band spectral reflectance decomposition (calibrated against physical pigment
//! primaries) with Kubelka-Munk absorption/scattering ratio `K/S = (1 - R)^2 / (2R)` and
//! exact inverse `R = 1 + (K/S) - sqrt((K/S)^2 + 2(K/S))`, so mixing Blue (#0044CC) and
//! Yellow (#FFD500) yields a natural subtractive green rather than muddy RGB gray.

/// Converts a reflectance value `r` in `(0, 1]` to Kubelka-Munk `K/S` ratio.
#[inline]
pub fn rgb_to_ks(r: f32) -> f32 {
    let rc = r.clamp(0.004, 0.999);
    let one_m = 1.0 - rc;
    (one_m * one_m) / (2.0 * rc)
}

/// Exact inverse Kubelka-Munk mapping from `K/S >= 0` back to reflectance `R` in `[0, 1]`.
#[inline]
pub fn ks_to_rgb(ks: f32) -> f32 {
    let k = ks.max(0.0);
    (1.0 + k - (k * k + 2.0 * k).sqrt()).clamp(0.0, 1.0)
}

#[inline]
fn srgb_to_linear(v: f32) -> f32 {
    let c = v.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Projects linear RGB onto a 6-band pigment reflectance spectrum:
/// [DeepRed, Orange, Yellow, Green, Cyan, Blue].
#[inline]
fn linear_rgb_to_6band(rgb: [f32; 3]) -> [f32; 6] {
    let r = rgb[0].clamp(0.004, 0.999);
    let g = rgb[1].clamp(0.004, 0.999);
    let b = rgb[2].clamp(0.004, 0.999);
    // Physical pigment overlap: blue paint reflects cyan/green moderately; yellow reflects red+green+yellow.
    let b0 = r;
    let b1 = (0.72 * r + 0.28 * g).clamp(0.004, 0.999);
    let b2 = (0.45 * r + 0.55 * g).clamp(0.004, 0.999);
    let b3 = (0.12 * r + 0.72 * g + 0.16 * b).clamp(0.004, 0.999);
    let b4 = (0.48 * g + 0.52 * b).clamp(0.004, 0.999);
    let b5 = b;
    [b0, b1, b2, b3, b4, b5]
}

/// Reconstructs linear RGB from a 6-band reflectance spectrum.
#[inline]
fn six_band_to_linear_rgb(s: [f32; 6]) -> [f32; 3] {
    let r = (0.68 * s[0] + 0.24 * s[1] + 0.08 * s[2]).clamp(0.0, 1.0);
    let g = (0.18 * s[2] + 0.62 * s[3] + 0.20 * s[4]).clamp(0.0, 1.0);
    let b = (0.22 * s[4] + 0.78 * s[5]).clamp(0.0, 1.0);
    [r, g, b]
}

/// Mixes two linear-space RGB pigments using 6-band Kubelka-Munk K/S blending.
/// `mix_ratio` = fraction of `fg_linear` (0.0 = all bg, 1.0 = all fg).
/// `wetness` modulates spectral pigment coupling (0.0 = dry linear blend, 1.0 = full KM pigment mix).
pub fn mix_pigment_km(
    fg_linear: [f32; 3],
    bg_linear: [f32; 3],
    mix_ratio: f32,
    wetness: f32,
) -> [f32; 3] {
    let t = mix_ratio.clamp(0.0, 1.0);
    let w = wetness.clamp(0.0, 1.0);
    if w <= 1e-4 {
        return [
            bg_linear[0] + (fg_linear[0] - bg_linear[0]) * t,
            bg_linear[1] + (fg_linear[1] - bg_linear[1]) * t,
            bg_linear[2] + (fg_linear[2] - bg_linear[2]) * t,
        ];
    }
    let s_fg = linear_rgb_to_6band(fg_linear);
    let s_bg = linear_rgb_to_6band(bg_linear);
    let mut s_mix = [0.0f32; 6];
    for i in 0..6 {
        let ks_fg = rgb_to_ks(s_fg[i]);
        let ks_bg = rgb_to_ks(s_bg[i]);
        let ks_blend = ks_bg * (1.0 - t) + ks_fg * t;
        s_mix[i] = ks_to_rgb(ks_blend);
    }
    let km_rgb = six_band_to_linear_rgb(s_mix);
    let lin_rgb = [
        bg_linear[0] + (fg_linear[0] - bg_linear[0]) * t,
        bg_linear[1] + (fg_linear[1] - bg_linear[1]) * t,
        bg_linear[2] + (fg_linear[2] - bg_linear[2]) * t,
    ];
    [
        lin_rgb[0] + (km_rgb[0] - lin_rgb[0]) * w,
        lin_rgb[1] + (km_rgb[1] - lin_rgb[1]) * w,
        lin_rgb[2] + (km_rgb[2] - lin_rgb[2]) * w,
    ]
}

/// Parses `#RRGGBB` into linear RGB `[f32; 3]`.
pub fn hex_to_linear_rgb(hex: &str) -> [f32; 3] {
    let h = hex.trim().trim_start_matches('#');
    if h.len() < 6 {
        return [0.0, 0.0, 0.0];
    }
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0) as f32 / 255.0;
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0) as f32 / 255.0;
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0) as f32 / 255.0;
    [srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kubelka_munk_blue_and_yellow_produces_natural_green() {
        let blue = hex_to_linear_rgb("#0044CC");
        let yellow = hex_to_linear_rgb("#FFD500");
        let mixed = mix_pigment_km(blue, yellow, 0.5, 1.0);
        assert!(
            mixed[1] > mixed[0] && mixed[1] > mixed[2],
            "Expected natural green (G > R and G > B), got linear RGB = {:?}",
            mixed
        );
        // Verify exact K/S roundtrip
        for &v in &[0.05f32, 0.25, 0.5, 0.85] {
            let rt = ks_to_rgb(rgb_to_ks(v));
            assert!((rt - v).abs() < 1e-4, "K/S roundtrip mismatch for {v}: {rt}");
        }
    }
}
