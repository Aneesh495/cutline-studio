//! Film grain synthesis, red-orange halation bloom, chromatic aberration, and high-pass clarity.

use crate::blur::apply_gaussian_blur;
use cs_core::Result;
use cs_photo::{resample_bilinear, PhotoBuffer};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FilmGrainParams {
    pub amount: f32,
    pub grain_size: f32,
    pub halation_amount: f32,
    pub halation_radius: f32,
    pub seed: u64,
}

impl Default for FilmGrainParams {
    fn default() -> Self {
        Self {
            amount: 0.08,
            grain_size: 1.5,
            halation_amount: 0.25,
            halation_radius: 4.0,
            seed: 42,
        }
    }
}

/// Deterministic spatial hash noise for reproducible film grain across renders.
#[inline]
fn hash_noise(x: u32, y: u32, seed: u64) -> f32 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ seed.wrapping_mul(0x94D0_49BB_1331_11EB);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    // Map to [-1.0, 1.0]
    ((h & 0xFFFF) as f32 / 32767.5) - 1.0
}

pub fn apply_film_grain_and_halation(
    src: &PhotoBuffer,
    params: FilmGrainParams,
) -> Result<PhotoBuffer> {
    let mut work = src.clone();

    // 1. Halation: extract bright specular highlights, blur widely, tint warm red-orange, additively bloom
    if params.halation_amount > 1e-4 {
        let mut bright = PhotoBuffer::new(
            src.width,
            src.height,
            src.color_space,
            src.alpha_mode,
        )?;
        for y in 0..src.height {
            for x in 0..src.width {
                let p = src.get_pixel(x, y);
                let lum = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
                let excess = (lum - 0.72).max(0.0) / 0.28;
                bright.set_pixel(
                    x,
                    y,
                    [excess * 1.0, excess * 0.28, excess * 0.05, 1.0],
                );
            }
        }
        let bloom = apply_gaussian_blur(&bright, params.halation_radius.clamp(1.0, 16.0))?;
        let ha = params.halation_amount.clamp(0.0, 2.0);
        for y in 0..src.height {
            for x in 0..src.width {
                let p = work.get_pixel(x, y);
                let b = bloom.get_pixel(x, y);
                work.set_pixel(
                    x,
                    y,
                    [
                        (p[0] + b[0] * ha).clamp(0.0, 1.0),
                        (p[1] + b[1] * ha).clamp(0.0, 1.0),
                        (p[2] + b[2] * ha).clamp(0.0, 1.0),
                        p[3],
                    ],
                );
            }
        }
    }

    // 2. Midtone-weighted deterministic grain
    if params.amount > 1e-4 {
        let amt = params.amount.clamp(0.0, 0.5);
        let cell = params.grain_size.max(1.0);
        let w = work.width as usize;
        let snapshot = work.clone();
        work.data
            .par_chunks_mut(w * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let gy = ((y as f32) / cell) as u32;
                for x in 0..w {
                    let gx = ((x as f32) / cell) as u32;
                    let p = snapshot.get_pixel(x as u32, y as u32);
                    let lum = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
                    let mid_weight = 4.0 * lum * (1.0 - lum);
                    let n_luma = hash_noise(gx, gy, params.seed);
                    let n_r = n_luma + 0.25 * hash_noise(gx, gy, params.seed + 1);
                    let n_g = n_luma + 0.25 * hash_noise(gx, gy, params.seed + 2);
                    let n_b = n_luma + 0.25 * hash_noise(gx, gy, params.seed + 3);
                    let idx = x * 4;
                    row[idx] = (p[0] + n_r * amt * mid_weight).clamp(0.0, 1.0);
                    row[idx + 1] = (p[1] + n_g * amt * mid_weight).clamp(0.0, 1.0);
                    row[idx + 2] = (p[2] + n_b * amt * mid_weight).clamp(0.0, 1.0);
                    row[idx + 3] = p[3];
                }
            });
    }

    Ok(work)
}

/// Applies radial RGB chromatic aberration edge fringing.
pub fn apply_chromatic_aberration(src: &PhotoBuffer, shift_px: f32) -> Result<PhotoBuffer> {
    if shift_px.abs() <= 0.05 {
        return Ok(src.clone());
    }
    let w = src.width as f32;
    let h = src.height as f32;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let norm = cx.hypot(cy).max(1.0);
    let mut out = src.clone();

    for y in 0..src.height {
        for x in 0..src.width {
            let dx = (x as f32 - cx) / norm;
            let dy = (y as f32 - cy) / norm;
            let pr = resample_bilinear(src, x as f32 + dx * shift_px, y as f32 + dy * shift_px);
            let pg = src.get_pixel(x, y);
            let pb = resample_bilinear(src, x as f32 - dx * shift_px, y as f32 - dy * shift_px);
            out.set_pixel(x, y, [pr[0], pg[1], pb[2], pg[3]]);
        }
    }
    Ok(out)
}

/// Enhances micro-contrast using a wide Gaussian high-pass overlay.
pub fn apply_clarity_highpass(
    src: &PhotoBuffer,
    amount: f32,
    radius_sigma: f32,
) -> Result<PhotoBuffer> {
    if amount.abs() <= 1e-4 {
        return Ok(src.clone());
    }
    let blurred = apply_gaussian_blur(src, radius_sigma.clamp(1.0, 16.0))?;
    let mut out = src.clone();
    let k = amount.clamp(-1.0, 1.5);
    for y in 0..src.height {
        for x in 0..src.width {
            let p = src.get_pixel(x, y);
            let b = blurred.get_pixel(x, y);
            out.set_pixel(
                x,
                y,
                [
                    (p[0] + (p[0] - b[0]) * k).clamp(0.0, 1.0),
                    (p[1] + (p[1] - b[1]) * k).clamp(0.0, 1.0),
                    (p[2] + (p[2] - b[2]) * k).clamp(0.0, 1.0),
                    p[3],
                ],
            );
        }
    }
    Ok(out)
}
