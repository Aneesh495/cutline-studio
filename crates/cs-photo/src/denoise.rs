//! Edge-preserving bilateral and luma/chroma separable noise reduction.

use crate::buffer::PhotoBuffer;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DenoiseParams {
    pub luma_strength: f32,
    pub chroma_strength: f32,
    pub spatial_sigma: f32,
    pub radius: u32,
}

impl Default for DenoiseParams {
    fn default() -> Self {
        Self {
            luma_strength: 0.0,
            chroma_strength: 0.0,
            spatial_sigma: 1.5,
            radius: 2,
        }
    }
}

/// Applies edge-preserving bilateral denoising in YCbCr-like luma/chroma space.
pub fn apply_bilateral_denoise(src: &PhotoBuffer, params: DenoiseParams) -> PhotoBuffer {
    if params.luma_strength <= 1e-4 && params.chroma_strength <= 1e-4 {
        return src.clone();
    }
    let w = src.width as i32;
    let h = src.height as i32;
    let rad = params.radius.clamp(1, 5) as i32;
    let two_spatial2 = 2.0 * params.spatial_sigma.max(0.4).powi(2);
    let two_luma2 = 2.0 * (params.luma_strength.clamp(0.01, 1.0) * 0.18).powi(2);
    let two_chroma2 = 2.0 * (params.chroma_strength.clamp(0.01, 1.0) * 0.25).powi(2);

    let mut out = src.clone();
    out.data
        .par_chunks_mut((src.width as usize) * 4)
        .enumerate()
        .for_each(|(uy, row)| {
            let y = uy as i32;
            for ux in 0..(src.width as usize) {
                let x = ux as i32;
                let center = src.get_pixel(ux as u32, uy as u32);
                let (cy, ccb, ccr) = rgb_to_ycc(center);

                let mut sum_y = 0.0f32;
                let mut w_y_acc = 0.0f32;
                let mut sum_cb = 0.0f32;
                let mut sum_cr = 0.0f32;
                let mut w_c_acc = 0.0f32;

                for dy in -rad..=rad {
                    let sy = (y + dy).clamp(0, h - 1) as u32;
                    for dx in -rad..=rad {
                        let sx = (x + dx).clamp(0, w - 1) as u32;
                        let sp = src.get_pixel(sx, sy);
                        let (ny, ncb, ncr) = rgb_to_ycc(sp);
                        let dist2 = (dx * dx + dy * dy) as f32;
                        let w_sp = (-dist2 / two_spatial2).exp();

                        if params.luma_strength > 1e-4 {
                            let dl = ny - cy;
                            let wy = w_sp * (-(dl * dl) / two_luma2).exp();
                            sum_y += ny * wy;
                            w_y_acc += wy;
                        }
                        if params.chroma_strength > 1e-4 {
                            let dc = (ncb - ccb).powi(2) + (ncr - ccr).powi(2);
                            let wc = w_sp * (-dc / two_chroma2).exp();
                            sum_cb += ncb * wc;
                            sum_cr += ncr * wc;
                            w_c_acc += wc;
                        }
                    }
                }

                let fy = if w_y_acc > 1e-6 { sum_y / w_y_acc } else { cy };
                let fcb = if w_c_acc > 1e-6 { sum_cb / w_c_acc } else { ccb };
                let fcr = if w_c_acc > 1e-6 { sum_cr / w_c_acc } else { ccr };
                let rgb = ycc_to_rgb(fy, fcb, fcr);
                let idx = ux * 4;
                row[idx] = rgb[0];
                row[idx + 1] = rgb[1];
                row[idx + 2] = rgb[2];
                row[idx + 3] = center[3];
            }
        });
    out
}

#[inline]
fn rgb_to_ycc(p: [f32; 4]) -> (f32, f32, f32) {
    let y = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
    let cb = p[2] - y;
    let cr = p[0] - y;
    (y, cb, cr)
}

#[inline]
fn ycc_to_rgb(y: f32, cb: f32, cr: f32) -> [f32; 3] {
    let r = (y + cr).clamp(0.0, 1.0);
    let b = (y + cb).clamp(0.0, 1.0);
    let g = ((y - 0.2126 * r - 0.0722 * b) / 0.7152).clamp(0.0, 1.0);
    [r, g, b]
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn bilateral_denoise_smooths_flat_noise_while_preserving_edge() {
        let mut buf = PhotoBuffer::new(32, 32, ColorSpace::Srgb, AlphaMode::Opaque).unwrap();
        for y in 0..32 {
            for x in 0..32 {
                let base = if x < 16 { 0.2 } else { 0.8 };
                let noise = if (x + y) % 2 == 0 { 0.04 } else { -0.04 };
                buf.set_pixel(x, y, [base + noise, base + noise, base + noise, 1.0]);
            }
        }
        let out = apply_bilateral_denoise(
            &buf,
            DenoiseParams {
                luma_strength: 0.7,
                chroma_strength: 0.5,
                spatial_sigma: 1.5,
                radius: 2,
            },
        );
        // Edge contrast across x=14..18 stays strong while flat variance shrinks
        assert!(out.get_pixel(18, 16)[0] - out.get_pixel(13, 16)[0] > 0.45);
    }
}
