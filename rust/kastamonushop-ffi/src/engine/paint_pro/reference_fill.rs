//! Reference-layer, gap-closing (0..8 px), anti-gap expand (+0..4 px) ColorDrop flood fill
//! with linear premultiplied Porter-Duff Over compositing, 3x3 boundary anti-aliasing,
//! and optional PhotoCraft pattern fill.

use std::collections::VecDeque;

use photocraft_color::convert::{linear_to_srgb, srgb_to_linear};
use photocraft_geom::Rect;
use photocraft_raster::Surface;

/// Separable 1D max dilation on a binary (`0`/`1`) mask in `O(w * h)` time.
fn dilate_binary(src: &[u8], w: usize, h: usize, radius: usize) -> Vec<u8> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let mut horiz = vec![0u8; w * h];
    for y in 0..h {
        let row = y * w;
        let mut count = 0usize;
        let init_end = radius.min(w - 1);
        for x in 0..=init_end {
            if src[row + x] != 0 {
                count += 1;
            }
        }
        for x in 0..w {
            if count > 0 {
                horiz[row + x] = 1;
            }
            if x >= radius && src[row + x - radius] != 0 {
                count -= 1;
            }
            let add_x = x + radius + 1;
            if add_x < w && src[row + add_x] != 0 {
                count += 1;
            }
        }
    }
    let mut out = vec![0u8; w * h];
    for x in 0..w {
        let mut count = 0usize;
        let init_end = radius.min(h - 1);
        for y in 0..=init_end {
            if horiz[y * w + x] != 0 {
                count += 1;
            }
        }
        for y in 0..h {
            if count > 0 {
                out[y * w + x] = 1;
            }
            if y >= radius && horiz[(y - radius) * w + x] != 0 {
                count -= 1;
            }
            let add_y = y + radius + 1;
            if add_y < h && horiz[add_y * w + x] != 0 {
                count += 1;
            }
        }
    }
    out
}

/// Computes a gap-closed, anti-gap expanded flood-fill mask (`0` or `255`) from an RGBA8 reference image.
pub fn compute_gap_closed_fill_mask(
    ref_rgba: &[u8],
    w: usize,
    h: usize,
    seed_x: usize,
    seed_y: usize,
    tolerance: u8,
    gap_closing_px: u32,
    expand_px: u32,
) -> Vec<u8> {
    let n = w.saturating_mul(h);
    if n == 0 || ref_rgba.len() < n * 4 || seed_x >= w || seed_y >= h {
        return vec![0u8; n];
    }

    let seed_idx = (seed_y * w + seed_x) * 4;
    let sr = ref_rgba[seed_idx] as i32;
    let sg = ref_rgba[seed_idx + 1] as i32;
    let sb = ref_rgba[seed_idx + 2] as i32;
    let sa = ref_rgba[seed_idx + 3] as i32;
    let tol = tolerance as i32;

    // 1. Build barrier mask (1 = outside tolerance, 0 = fillable)
    let mut barrier = vec![0u8; n];
    for i in 0..n {
        let p = i * 4;
        let dr = (ref_rgba[p] as i32 - sr).abs();
        let dg = (ref_rgba[p + 1] as i32 - sg).abs();
        let db = (ref_rgba[p + 2] as i32 - sb).abs();
        let da = (ref_rgba[p + 3] as i32 - sa).abs();
        if dr.max(dg).max(db).max(da) > tol {
            barrier[i] = 1;
        }
    }

    // 2. Morphological barrier dilation to seal 1..8 px gaps in lineart
    let gap_r = (gap_closing_px as usize).min(8);
    let mut closed_barrier = if gap_r > 0 {
        dilate_binary(&barrier, w, h, gap_r)
    } else {
        barrier.clone()
    };

    let seed_flat = seed_y * w + seed_x;
    if barrier[seed_flat] == 0 {
        closed_barrier[seed_flat] = 0;
    }

    // 3. 4-connected BFS flood fill on closed_barrier == 0
    let mut filled = vec![0u8; n];
    if closed_barrier[seed_flat] == 0 {
        let mut queue = VecDeque::with_capacity(1024);
        filled[seed_flat] = 1;
        queue.push_back((seed_x, seed_y));
        while let Some((x, y)) = queue.pop_front() {
            if x > 0 {
                let ni = y * w + (x - 1);
                if filled[ni] == 0 && closed_barrier[ni] == 0 {
                    filled[ni] = 1;
                    queue.push_back((x - 1, y));
                }
            }
            if x + 1 < w {
                let ni = y * w + (x + 1);
                if filled[ni] == 0 && closed_barrier[ni] == 0 {
                    filled[ni] = 1;
                    queue.push_back((x + 1, y));
                }
            }
            if y > 0 {
                let ni = (y - 1) * w + x;
                if filled[ni] == 0 && closed_barrier[ni] == 0 {
                    filled[ni] = 1;
                    queue.push_back((x, y - 1));
                }
            }
            if y + 1 < h {
                let ni = (y + 1) * w + x;
                if filled[ni] == 0 && closed_barrier[ni] == 0 {
                    filled[ni] = 1;
                    queue.push_back((x, y + 1));
                }
            }
        }
    }

    // 4. Constrained recovery of the gap_r margin against original barrier so fill hugs lineart
    if gap_r > 0 {
        let recovered = dilate_binary(&filled, w, h, gap_r);
        for i in 0..n {
            if recovered[i] != 0 && barrier[i] == 0 {
                filled[i] = 1;
            }
        }
    }

    // 5. Anti-gap expand (+1..4 px) under lineart edges to eliminate white halo pixels
    let exp_r = (expand_px as usize).min(4);
    let final_bin = if exp_r > 0 {
        dilate_binary(&filled, w, h, exp_r)
    } else {
        filled
    };

    final_bin.into_iter().map(|v| if v != 0 { 255 } else { 0 }).collect()
}

/// Applies gentle 3x3 anti-aliasing ONLY to boundary pixels of a binary (`0`/`255`) mask.
/// Interior pixels remain strictly `1.0`, exterior pixels remain `0.0`.
pub fn smooth_binary_mask_aa(mask: &[u8], w: usize, h: usize) -> Vec<f32> {
    let n = w.saturating_mul(h);
    if n == 0 || mask.len() < n {
        return vec![0.0; n];
    }
    let mut out = vec![0.0f32; n];
    for y in 0..h {
        let ym1 = y.saturating_sub(1);
        let yp1 = (y + 1).min(h - 1);
        for x in 0..w {
            let xm1 = x.saturating_sub(1);
            let xp1 = (x + 1).min(w - 1);
            let c = mask[y * w + x];
            let up = mask[ym1 * w + x];
            let dn = mask[yp1 * w + x];
            let lt = mask[y * w + xm1];
            let rt = mask[y * w + xp1];
            if c >= 250 && up >= 250 && dn >= 250 && lt >= 250 && rt >= 250 {
                out[y * w + x] = 1.0;
                continue;
            }
            let ul = mask[ym1 * w + xm1];
            let ur = mask[ym1 * w + xp1];
            let dl = mask[yp1 * w + xm1];
            let dr = mask[yp1 * w + xp1];
            if c == 0 && up == 0 && dn == 0 && lt == 0 && rt == 0 && ul == 0 && ur == 0 && dl == 0 && dr == 0 {
                continue;
            }
            let sum = (ul as f32)
                + (ur as f32)
                + (dl as f32)
                + (dr as f32)
                + 2.0 * ((up as f32) + (dn as f32) + (lt as f32) + (rt as f32))
                + 4.0 * (c as f32);
            out[y * w + x] = (sum / (16.0 * 255.0)).clamp(0.0, 1.0);
        }
    }
    out
}

/// Returns tight bounding box `(min_x, min_y, max_x_excl, max_y_excl)` of non-zero mask pixels.
pub fn compute_mask_bbox(mask: &[f32], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    if w == 0 || h == 0 || mask.len() < w * h {
        return None;
    }
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut found = false;
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            if mask[row + x] > 1e-4 {
                found = true;
                if x < min_x {
                    min_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if x + 1 > max_x {
                    max_x = x + 1;
                }
                if y + 1 > max_y {
                    max_y = y + 1;
                }
            }
        }
    }
    if found {
        Some((min_x, min_y, max_x, max_y))
    } else {
        None
    }
}

/// Parses `#RRGGBB` or `#AARRGGBB` into `[r, g, b]` u8 components.
pub fn parse_hex_rgb_u8(hex: &str) -> [u8; 3] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(255);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(255);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(255);
        [r, g, b]
    } else if clean.len() == 8 {
        let r = u8::from_str_radix(&clean[2..4], 16).unwrap_or(255);
        let g = u8::from_str_radix(&clean[4..6], 16).unwrap_or(255);
        let b = u8::from_str_radix(&clean[6..8], 16).unwrap_or(255);
        [r, g, b]
    } else {
        [255, 255, 255]
    }
}

/// Parses `#RRGGBB` or `#AARRGGBB` into sRGB `[r, g, b]` in `0.0..=1.0`.
pub fn parse_hex_rgb_f32(hex: &str) -> [f32; 3] {
    let rgb = parse_hex_rgb_u8(hex);
    [rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0]
}

/// Composites a masked solid color onto an sRGB `[f32; 4]` region buffer using
/// linear-light premultiplied Porter-Duff Source-Over (zero dark fringing).
pub fn composite_linear_premul_region(
    dst_rgba_f32: &mut [[f32; 4]],
    mask_alpha: &[f32],
    src_srgb_rgb: [f32; 3],
    opacity: f32,
) {
    let op = opacity.clamp(0.01, 1.0);
    let sr = srgb_to_linear(src_srgb_rgb[0]);
    let sg = srgb_to_linear(src_srgb_rgb[1]);
    let sb = srgb_to_linear(src_srgb_rgb[2]);
    let n = mask_alpha.len().min(dst_rgba_f32.len());
    for i in 0..n {
        let sa = (mask_alpha[i].clamp(0.0, 1.0) * op).clamp(0.0, 1.0);
        if sa <= 1e-6 {
            continue;
        }
        let dst = dst_rgba_f32[i];
        let da = dst[3].clamp(0.0, 1.0);
        let inv_sa = 1.0 - sa;
        let oa = (sa + da * inv_sa).clamp(0.0, 1.0);
        if oa > 1e-6 {
            let dr_pm = srgb_to_linear(dst[0].clamp(0.0, 1.0)) * da;
            let dg_pm = srgb_to_linear(dst[1].clamp(0.0, 1.0)) * da;
            let db_pm = srgb_to_linear(dst[2].clamp(0.0, 1.0)) * da;
            let or_lin = ((sr * sa + dr_pm * inv_sa) / oa).clamp(0.0, 1.0);
            let og_lin = ((sg * sa + dg_pm * inv_sa) / oa).clamp(0.0, 1.0);
            let ob_lin = ((sb * sa + db_pm * inv_sa) / oa).clamp(0.0, 1.0);
            dst_rgba_f32[i] = [
                linear_to_srgb(or_lin).clamp(0.0, 1.0),
                linear_to_srgb(og_lin).clamp(0.0, 1.0),
                linear_to_srgb(ob_lin).clamp(0.0, 1.0),
                oa,
            ];
        }
    }
}

/// Writes `&[[f32; 4]]` into `surf` over `region` via `Surface::write_region`,
/// matching the surface's channel count (RGBA=4, RGB=3, GrayA=2, Gray=1).
pub fn write_rgba_f32_region(surf: &mut Surface, region: Rect, pixels: &[[f32; 4]]) {
    let ch = surf.channels();
    let mut flat = Vec::with_capacity(pixels.len() * ch);
    match ch {
        4 => {
            for px in pixels {
                flat.extend_from_slice(px);
            }
        }
        3 => {
            for px in pixels {
                flat.push(px[0]);
                flat.push(px[1]);
                flat.push(px[2]);
            }
        }
        2 => {
            for px in pixels {
                let luma = 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
                flat.push(luma);
                flat.push(px[3]);
            }
        }
        _ => {
            for px in pixels {
                let luma = 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
                flat.push(luma);
                for _ in 1..ch {
                    flat.push(px[3]);
                }
            }
        }
    }
    surf.write_region(region, &flat);
}

#[cfg(test)]
mod tests {
    use super::{
        composite_linear_premul_region, compute_gap_closed_fill_mask, compute_mask_bbox,
        write_rgba_f32_region, smooth_binary_mask_aa,
    };
    use photocraft_color::PixelFormat;
    use photocraft_geom::Rect;
    use photocraft_raster::Surface;

    #[test]
    fn gap_closing_prevents_leak_and_expands_anti_gap() {
        let (w, h) = (40usize, 40usize);
        let mut rgba = vec![255u8; w * h * 4];
        for y in 10..=30 {
            for x in 10..=30 {
                let on_border = x == 10 || x == 30 || y == 10 || y == 30;
                let in_gap = x == 30 && (19..=21).contains(&y);
                if on_border && !in_gap {
                    let p = (y * w + x) * 4;
                    rgba[p] = 0;
                    rgba[p + 1] = 0;
                    rgba[p + 2] = 0;
                    rgba[p + 3] = 255;
                }
            }
        }

        let leaked = compute_gap_closed_fill_mask(&rgba, w, h, 20, 20, 16, 0, 0);
        assert_eq!(leaked[2 * w + 2], 255, "expected leak without gap closing");

        let sealed = compute_gap_closed_fill_mask(&rgba, w, h, 20, 20, 16, 3, 1);
        assert_eq!(sealed[20 * w + 20], 255, "interior must be filled");
        assert_eq!(sealed[2 * w + 2], 0, "must not leak outside box");
        assert_eq!(sealed[20 * w + 10], 255, "anti-gap expand (+1px) must reach lineart border");
    }

    #[test]
    fn linear_premul_composite_no_dark_fringe_and_dirty_rect_only() {
        // 1. Linear premultiplied blending of red over opaque green at 50% produces bright sRGB (~0.735), not dark 0.50 fringe
        let mut dst = vec![[0.0f32, 1.0, 0.0, 1.0]];
        composite_linear_premul_region(&mut dst, &[0.5], [1.0, 0.0, 0.0], 1.0);
        assert!(dst[0][0] > 0.70, "linear red channel must avoid dark gamma fringe, got {}", dst[0][0]);
        assert!(dst[0][1] > 0.70, "linear green channel must avoid dark gamma fringe, got {}", dst[0][1]);
        assert!((dst[0][3] - 1.0).abs() < 1e-4);

        // 2. Dirty-rect Surface::write_region leaves pixels outside fill_rect untouched
        let (w, h) = (32usize, 32usize);
        let mut surf = Surface::new(PixelFormat::RGBA8);
        let bg = vec![[0.1f32, 0.2, 0.9, 1.0]; w * h];
        write_rgba_f32_region(&mut surf, Rect::new(0, 0, w as i32, h as i32), &bg);

        let mut bin_mask = vec![0u8; w * h];
        for y in 10..20 {
            for x in 10..20 {
                bin_mask[y * w + x] = 255;
            }
        }
        let aa_mask = smooth_binary_mask_aa(&bin_mask, w, h);
        let (x0, y0, x1, y1) = match compute_mask_bbox(&aa_mask, w, h) {
            Some(b) => b,
            None => {
                assert!(false, "expected non-empty bbox");
                return;
            }
        };
        let fill_rect = Rect::new(x0 as i32, y0 as i32, x1 as i32, y1 as i32);
        let rw = x1 - x0;
        let rh = y1 - y0;
        let mut sub_mask = Vec::with_capacity(rw * rh);
        for y in y0..y1 {
            sub_mask.extend_from_slice(&aa_mask[y * w + x0..y * w + x1]);
        }
        let mut region_px = vec![[0.0f32; 4]; rw * rh];
        surf.read_rgba_into(fill_rect, &mut region_px);
        composite_linear_premul_region(&mut region_px, &sub_mask, [1.0, 0.2, 0.1], 1.0);
        write_rgba_f32_region(&mut surf, fill_rect, &region_px);

        let mut check_out = vec![[0.0f32; 4]; 1];
        surf.read_rgba_into(Rect::new(2, 2, 3, 3), &mut check_out);
        assert!((check_out[0][2] - 0.9).abs() < 0.02, "pixel outside fill_rect must remain unchanged");
        let mut check_in = vec![[0.0f32; 4]; 1];
        surf.read_rgba_into(Rect::new(15, 15, 16, 16), &mut check_in);
        assert!(check_in[0][0] > 0.95, "pixel inside fill_rect must be painted red");
    }
}
