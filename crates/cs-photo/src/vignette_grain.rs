//! Elliptical geometric vignette with highlight preservation and silver-halide stochastic film grain.

use crate::buffer::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct VignetteGrainParams {
    pub vignette_amount: f32,
    pub vignette_midpoint: f32,
    pub vignette_roundness: f32,
    pub grain_amount: f32,
    pub seed: u64,
}

impl Default for VignetteGrainParams {
    fn default() -> Self {
        Self {
            vignette_amount: -0.35,
            vignette_midpoint: 0.50,
            vignette_roundness: 0.75,
            grain_amount: 0.04,
            seed: 2026,
        }
    }
}

/// Apply optical elliptical corner vignette and luminance-weighted silver-halide film grain.
pub fn apply_vignette_and_grain(img: &PhotoBuffer, p: VignetteGrainParams) -> PhotoBuffer {
    let mut out = img.clone();
    let w = img.width.max(1) as f32;
    let h = img.height.max(1) as f32;
    let aspect = (w / h).max(0.25);

    for y in 0..img.height {
        for x in 0..img.width {
            let nx = ((x as f32 + 0.5) / w) * 2.0 - 1.0;
            let ny = ((y as f32 + 0.5) / h) * 2.0 - 1.0;
            let ax = nx * (aspect * p.vignette_roundness + (1.0 - p.vignette_roundness));
            let rad = (ax * ax + ny * ny).sqrt() / std::f32::consts::SQRT_2;

            let vig_t = ((rad - p.vignette_midpoint.clamp(0.1, 0.9)) / 0.55).clamp(0.0, 1.0);
            let smooth = vig_t * vig_t * (3.0 - 2.0 * vig_t);
            let vig_gain = (1.0 + p.vignette_amount.clamp(-0.95, 0.95) * smooth).max(0.05);

            // Deterministic xorshift-style spatial hash for zero-allocation stochastic grain
            let mut h_u = ((x as u64).wrapping_mul(0x9e3779b97f4a7c15))
                ^ ((y as u64).wrapping_mul(0xbf58476d1ce4e5b9))
                ^ p.seed;
            h_u ^= h_u >> 30;
            h_u = h_u.wrapping_mul(0xbf58476d1ce4e5b9);
            h_u ^= h_u >> 27;
            let noise_u = ((h_u & 0xffff) as f32 / 65535.0) - 0.5;

            let px = img.get_pixel(x, y);
            let luma = (0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0);
            // Midtone peak film grain response curve
            let grain_env = 4.0 * luma * (1.0 - luma) + 0.15;
            let g_delta = noise_u * 2.0 * p.grain_amount.clamp(0.0, 0.4) * grain_env;

            out.set_pixel(
                x,
                y,
                [
                    (px[0] * vig_gain + g_delta).max(0.0),
                    (px[1] * vig_gain + g_delta).max(0.0),
                    (px[2] * vig_gain + g_delta).max(0.0),
                    px[3],
                ],
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn vignette_darkens_corners_while_preserving_center_exposure() {
        let img = PhotoBuffer::new_filled(32, 32, [0.5, 0.5, 0.5, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let res = apply_vignette_and_grain(
            &img,
            VignetteGrainParams {
                vignette_amount: -0.6,
                vignette_midpoint: 0.4,
                vignette_roundness: 1.0,
                grain_amount: 0.0,
                seed: 1,
            },
        );
        assert!(res.get_pixel(0, 0)[0] < res.get_pixel(16, 16)[0]);
        assert!((res.get_pixel(16, 16)[0] - 0.5).abs() < 1e-4);
    }
}
