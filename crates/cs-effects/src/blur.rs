//! Separable Gaussian blur, directional motion blur, radial zoom blur, and bokeh highlight blur.

use cs_core::Result;
use cs_photo::{resample_bilinear, PhotoBuffer};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BokehParams {
    pub radius_px: u32,
    pub highlight_threshold: f32,
    pub highlight_boost: f32,
}

impl Default for BokehParams {
    fn default() -> Self {
        Self {
            radius_px: 4,
            highlight_threshold: 0.78,
            highlight_boost: 1.5,
        }
    }
}

/// Applies a separable 2-pass Gaussian blur (`O(R)` per pixel) across RGBA channels.
pub fn apply_gaussian_blur(src: &PhotoBuffer, sigma: f32) -> Result<PhotoBuffer> {
    if sigma <= 0.05 {
        return Ok(src.clone());
    }
    let rad = (sigma * 3.0).ceil().clamp(1.0, 32.0) as i32;
    let kernel = build_gaussian_kernel(sigma, rad);
    let w = src.width as usize;
    let h = src.height as usize;

    // Horizontal pass
    let mut horiz = vec![0.0f32; src.data.len()];
    horiz
        .par_chunks_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for (ki, dx) in (-rad..=rad).enumerate() {
                    let sx = (x as i32 + dx).clamp(0, w as i32 - 1) as u32;
                    let p = src.get_pixel(sx, y as u32);
                    let kw = kernel[ki];
                    for c in 0..4 {
                        acc[c] += p[c] * kw;
                    }
                }
                let idx = x * 4;
                row[idx..idx + 4].copy_from_slice(&acc);
            }
        });

    let horiz_buf = PhotoBuffer {
        width: src.width,
        height: src.height,
        color_space: src.color_space,
        alpha_mode: src.alpha_mode,
        data: horiz,
    };

    // Vertical pass
    let mut vert = vec![0.0f32; src.data.len()];
    vert.par_chunks_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for (ki, dy) in (-rad..=rad).enumerate() {
                    let sy = (y as i32 + dy).clamp(0, h as i32 - 1) as u32;
                    let p = horiz_buf.get_pixel(x as u32, sy);
                    let kw = kernel[ki];
                    for c in 0..4 {
                        acc[c] += p[c] * kw;
                    }
                }
                let idx = x * 4;
                row[idx..idx + 4].copy_from_slice(&acc);
            }
        });

    Ok(PhotoBuffer {
        width: src.width,
        height: src.height,
        color_space: src.color_space,
        alpha_mode: src.alpha_mode,
        data: vert,
    })
}

fn build_gaussian_kernel(sigma: f32, rad: i32) -> Vec<f32> {
    let two_s2 = 2.0 * sigma * sigma;
    let mut k = Vec::with_capacity((rad * 2 + 1) as usize);
    let mut sum = 0.0f32;
    for d in -rad..=rad {
        let w = (-((d * d) as f32) / two_s2).exp();
        k.push(w);
        sum += w;
    }
    let inv = 1.0 / sum.max(1e-7);
    for v in &mut k {
        *v *= inv;
    }
    k
}

/// Applies directional motion blur along `angle_deg` over `length_px`.
pub fn apply_directional_motion_blur(
    src: &PhotoBuffer,
    angle_deg: f32,
    length_px: f32,
    samples: usize,
) -> Result<PhotoBuffer> {
    if length_px <= 0.25 || samples <= 1 {
        return Ok(src.clone());
    }
    let n = samples.clamp(3, 64);
    let rad = angle_deg.to_radians();
    let dir_x = rad.cos();
    let dir_y = rad.sin();
    let w = src.width as usize;

    let mut out_data = vec![0.0f32; src.data.len()];
    out_data
        .par_chunks_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for s in 0..n {
                    let t = (s as f32 / (n - 1) as f32) - 0.5;
                    let sx = (x as f32) + dir_x * length_px * t;
                    let sy = (y as f32) + dir_y * length_px * t;
                    let p = resample_bilinear(src, sx, sy);
                    for c in 0..4 {
                        acc[c] += p[c];
                    }
                }
                let inv = 1.0 / (n as f32);
                let idx = x * 4;
                for c in 0..4 {
                    row[idx + c] = acc[c] * inv;
                }
            }
        });

    Ok(PhotoBuffer {
        width: src.width,
        height: src.height,
        color_space: src.color_space,
        alpha_mode: src.alpha_mode,
        data: out_data,
    })
}

/// Applies radial zoom blur emanating from normalized `(center_x, center_y)`.
pub fn apply_radial_zoom_blur(
    src: &PhotoBuffer,
    center_x: f32,
    center_y: f32,
    strength: f32,
    samples: usize,
) -> Result<PhotoBuffer> {
    if strength.abs() <= 1e-4 || samples <= 1 {
        return Ok(src.clone());
    }
    let n = samples.clamp(4, 32);
    let cx = center_x * (src.width as f32);
    let cy = center_y * (src.height as f32);
    let w = src.width as usize;

    let mut out_data = vec![0.0f32; src.data.len()];
    out_data
        .par_chunks_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let fy = y as f32;
            for x in 0..w {
                let fx = x as f32;
                let dx = fx - cx;
                let dy = fy - cy;
                let mut acc = [0.0f32; 4];
                for s in 0..n {
                    let scale = 1.0 - strength.clamp(0.0, 0.5) * (s as f32 / (n - 1) as f32);
                    let sx = cx + dx * scale;
                    let sy = cy + dy * scale;
                    let p = resample_bilinear(src, sx, sy);
                    for c in 0..4 {
                        acc[c] += p[c];
                    }
                }
                let inv = 1.0 / (n as f32);
                let idx = x * 4;
                for c in 0..4 {
                    row[idx + c] = acc[c] * inv;
                }
            }
        });

    Ok(PhotoBuffer {
        width: src.width,
        height: src.height,
        color_space: src.color_space,
        alpha_mode: src.alpha_mode,
        data: out_data,
    })
}

/// Applies circular disc bokeh blur with highlight specular bloom weighting.
pub fn apply_bokeh_blur(src: &PhotoBuffer, params: BokehParams) -> Result<PhotoBuffer> {
    let rad = params.radius_px.clamp(1, 14) as i32;
    let r2 = (rad * rad) as f32;
    let w = src.width as usize;
    let h = src.height as i32;

    let mut offsets = Vec::new();
    for dy in -rad..=rad {
        for dx in -rad..=rad {
            if ((dx * dx + dy * dy) as f32) <= r2 {
                offsets.push((dx, dy));
            }
        }
    }

    let mut out_data = vec![0.0f32; src.data.len()];
    out_data
        .par_chunks_mut(w * 4)
        .enumerate()
        .for_each(|(uy, row)| {
            let y = uy as i32;
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                let mut w_sum = 0.0f32;
                for &(dx, dy) in &offsets {
                    let sx = (x as i32 + dx).clamp(0, w as i32 - 1) as u32;
                    let sy = (y + dy).clamp(0, h - 1) as u32;
                    let p = src.get_pixel(sx, sy);
                    let lum = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
                    let weight = if lum > params.highlight_threshold {
                        params.highlight_boost
                    } else {
                        1.0
                    };
                    for c in 0..4 {
                        acc[c] += p[c] * weight;
                    }
                    w_sum += weight;
                }
                let inv = 1.0 / w_sum.max(1e-6);
                let idx = x * 4;
                for c in 0..4 {
                    row[idx + c] = (acc[c] * inv).clamp(0.0, 1.0);
                }
            }
        });

    Ok(PhotoBuffer {
        width: src.width,
        height: src.height,
        color_space: src.color_space,
        alpha_mode: src.alpha_mode,
        data: out_data,
    })
}
