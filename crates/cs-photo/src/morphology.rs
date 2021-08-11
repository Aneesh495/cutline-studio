//! Guided edge-aware mask refinement and CLAHE local contrast enhancement.

use crate::buffer::PhotoBuffer;

/// Refines a single-channel soft mask `[0, 1]` using the luminance of `guide` as an
/// edge-aware guided filter (He et al. fast box-mean formulation).
pub fn guided_refine_mask(guide: &PhotoBuffer, mask: &[f32], radius: i32, eps: f32) -> Vec<f32> {
    let w = guide.width as usize;
    let h = guide.height as usize;
    if mask.len() != w * h || w == 0 || h == 0 {
        return mask.to_vec();
    }
    let rad = radius.clamp(1, 16);
    let mut guide_luma = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let p = guide.get_pixel(x as u32, y as u32);
            guide_luma[y * w + x] = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
        }
    }

    let mean_i = box_mean(&guide_luma, w, h, rad);
    let mean_p = box_mean(mask, w, h, rad);

    let ii: Vec<f32> = guide_luma.iter().map(|&v| v * v).collect();
    let ip: Vec<f32> = guide_luma.iter().zip(mask.iter()).map(|(&a, &b)| a * b).collect();
    let corr_ii = box_mean(&ii, w, h, rad);
    let corr_ip = box_mean(&ip, w, h, rad);

    let mut a = vec![0.0f32; w * h];
    let mut b = vec![0.0f32; w * h];
    for i in 0..(w * h) {
        let var_i = (corr_ii[i] - mean_i[i] * mean_i[i]).max(0.0);
        let cov_ip = corr_ip[i] - mean_i[i] * mean_p[i];
        a[i] = cov_ip / (var_i + eps.max(1e-5));
        b[i] = mean_p[i] - a[i] * mean_i[i];
    }

    let mean_a = box_mean(&a, w, h, rad);
    let mean_b = box_mean(&b, w, h, rad);

    (0..(w * h))
        .map(|i| (mean_a[i] * guide_luma[i] + mean_b[i]).clamp(0.0, 1.0))
        .collect()
}

fn box_mean(src: &[f32], w: usize, h: usize, rad: i32) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.0f32;
            let mut cnt = 0.0f32;
            for dy in -rad..=rad {
                let sy = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                for dx in -rad..=rad {
                    let sx = (x as i32 + dx).clamp(0, w as i32 - 1) as usize;
                    sum += src[sy * w + sx];
                    cnt += 1.0;
                }
            }
            out[y * w + x] = sum / cnt.max(1.0);
        }
    }
    out
}

/// Applies Contrast-Limited Adaptive Histogram Equalization (CLAHE) to luminance.
pub fn apply_clahe_luma(buf: &PhotoBuffer, grid_tiles: u32, clip_limit: f32, blend: f32) -> PhotoBuffer {
    let gx = grid_tiles.clamp(2, 16) as usize;
    let gy = gx;
    let w = buf.width as usize;
    let h = buf.height as usize;
    if w < gx || h < gy || blend <= 1e-4 {
        return buf.clone();
    }

    let tile_w = w.div_ceil(gx);
    let tile_h = h.div_ceil(gy);
    let mut cdfs = vec![vec![0.0f32; 256]; gx * gy];

    for ty in 0..gy {
        for tx in 0..gx {
            let mut hist = [0u32; 256];
            let mut total = 0u32;
            let x0 = tx * tile_w;
            let y0 = ty * tile_h;
            let x1 = ((tx + 1) * tile_w).min(w);
            let y1 = ((ty + 1) * tile_h).min(h);
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = buf.get_pixel(x as u32, y as u32);
                    let lum = (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]).clamp(0.0, 1.0);
                    let bin = (lum * 255.0).round() as usize;
                    hist[bin] += 1;
                    total += 1;
                }
            }
            let clip_abs = ((clip_limit.max(1.0) * (total as f32)) / 256.0).ceil() as u32;
            let mut excess = 0u32;
            for hbin in &mut hist {
                if *hbin > clip_abs {
                    excess += *hbin - clip_abs;
                    *hbin = clip_abs;
                }
            }
            let redist = excess / 256;
            for hbin in &mut hist {
                *hbin += redist;
            }
            let mut cdf = 0u32;
            let denom = hist.iter().sum::<u32>().max(1) as f32;
            for (i, &hbin) in hist.iter().enumerate() {
                cdf += hbin;
                cdfs[ty * gx + tx][i] = (cdf as f32) / denom;
            }
        }
    }

    let mut out = buf.clone();
    let alpha = blend.clamp(0.0, 1.0);
    for y in 0..h {
        let fy = ((y as f32) / (tile_h as f32) - 0.5).clamp(0.0, (gy - 1) as f32);
        let ty0 = fy.floor() as usize;
        let ty1 = (ty0 + 1).min(gy - 1);
        let wy = fy - (ty0 as f32);
        for x in 0..w {
            let fx = ((x as f32) / (tile_w as f32) - 0.5).clamp(0.0, (gx - 1) as f32);
            let tx0 = fx.floor() as usize;
            let tx1 = (tx0 + 1).min(gx - 1);
            let wx = fx - (tx0 as f32);

            let p = buf.get_pixel(x as u32, y as u32);
            let lum = (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]).clamp(0.0, 1.0);
            let bin = (lum * 255.0).round() as usize;

            let v00 = cdfs[ty0 * gx + tx0][bin];
            let v10 = cdfs[ty0 * gx + tx1][bin];
            let v01 = cdfs[ty1 * gx + tx0][bin];
            let v11 = cdfs[ty1 * gx + tx1][bin];
            let top = v00 + (v10 - v00) * wx;
            let bot = v01 + (v11 - v01) * wx;
            let eq_lum = top + (bot - top) * wy;

            let target_lum = lum * (1.0 - alpha) + eq_lum * alpha;
            let gain = if lum > 1e-4 { target_lum / lum } else { 1.0 };
            out.set_pixel(
                x as u32,
                y as u32,
                [
                    (p[0] * gain).clamp(0.0, 1.0),
                    (p[1] * gain).clamp(0.0, 1.0),
                    (p[2] * gain).clamp(0.0, 1.0),
                    p[3],
                ],
            );
        }
    }
    out
}
