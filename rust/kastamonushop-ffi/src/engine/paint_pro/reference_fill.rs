//! Reference-layer, gap-closing (0..8 px), anti-gap expand (+0..4 px) ColorDrop flood fill
//! with optional solid color or PhotoCraft pattern fill.

use std::collections::VecDeque;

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

    // Ensure seed pixel itself can start BFS even if clicked close to a line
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

/// Porter-Duff source-over composites a masked solid color onto an RGBA8 buffer in place.
pub fn composite_masked_color_rgba8(dst_rgba: &mut [u8], mask: &[u8], rgb: [u8; 3], opacity: f32) {
    let op = opacity.clamp(0.01, 1.0);
    let sr = rgb[0] as f32 / 255.0;
    let sg = rgb[1] as f32 / 255.0;
    let sb = rgb[2] as f32 / 255.0;
    let n = mask.len().min(dst_rgba.len() / 4);
    for i in 0..n {
        let m = mask[i];
        if m == 0 {
            continue;
        }
        let sa = (m as f32 / 255.0) * op;
        let p = i * 4;
        let dr = dst_rgba[p] as f32 / 255.0;
        let dg = dst_rgba[p + 1] as f32 / 255.0;
        let db = dst_rgba[p + 2] as f32 / 255.0;
        let da = dst_rgba[p + 3] as f32 / 255.0;
        let oa = sa + da * (1.0 - sa);
        if oa > 1e-6 {
            let or = (sr * sa + dr * da * (1.0 - sa)) / oa;
            let og = (sg * sa + dg * da * (1.0 - sa)) / oa;
            let ob = (sb * sa + db * da * (1.0 - sa)) / oa;
            dst_rgba[p] = (or.clamp(0.0, 1.0) * 255.0).round() as u8;
            dst_rgba[p + 1] = (og.clamp(0.0, 1.0) * 255.0).round() as u8;
            dst_rgba[p + 2] = (ob.clamp(0.0, 1.0) * 255.0).round() as u8;
            dst_rgba[p + 3] = (oa.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::compute_gap_closed_fill_mask;

    #[test]
    fn gap_closing_prevents_leak_and_expands_anti_gap() {
        let (w, h) = (40usize, 40usize);
        let mut rgba = vec![255u8; w * h * 4]; // white canvas
        // Draw a black box from (10,10) to (30,30) with a 3-pixel gap on the right wall (y=19..=21)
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

        // Without gap closing: leaks to outside pixel (2, 2)
        let leaked = compute_gap_closed_fill_mask(&rgba, w, h, 20, 20, 16, 0, 0);
        assert_eq!(leaked[2 * w + 2], 255, "expected leak without gap closing");

        // With gap_closing_px=3 and expand_px=1: does NOT leak outside, AND covers border pixel (10, 20)
        let sealed = compute_gap_closed_fill_mask(&rgba, w, h, 20, 20, 16, 3, 1);
        assert_eq!(sealed[20 * w + 20], 255, "interior must be filled");
        assert_eq!(sealed[2 * w + 2], 0, "must not leak outside box");
        assert_eq!(sealed[20 * w + 10], 255, "anti-gap expand (+1px) must reach lineart border");
    }
}
