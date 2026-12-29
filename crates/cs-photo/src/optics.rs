//! Brown-Conrady lens distortion correction, lateral chromatic aberration, and vignette modeling.

use crate::buffer::PhotoBuffer;
use crate::geometry::resample_bilinear;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LensCorrectionParams {
    /// Radial distortion coefficients `k1, k2`.
    pub k1: f32,
    pub k2: f32,
    /// Tangential distortion `p1, p2`.
    pub p1: f32,
    pub p2: f32,
    /// Lateral chromatic aberration radial scale for Red and Blue channels.
    pub ca_red_scale: f32,
    pub ca_blue_scale: f32,
    /// Optical vignette compensation (`>0` brightens corners, `<0` darkens corners).
    pub vignette_amount: f32,
    pub vignette_midpoint: f32,
}

impl Default for LensCorrectionParams {
    fn default() -> Self {
        Self {
            k1: 0.0,
            k2: 0.0,
            p1: 0.0,
            p2: 0.0,
            ca_red_scale: 1.0,
            ca_blue_scale: 1.0,
            vignette_amount: 0.0,
            vignette_midpoint: 0.5,
        }
    }
}

impl LensCorrectionParams {
    pub fn is_identity(&self) -> bool {
        self.k1.abs() < 1e-6
            && self.k2.abs() < 1e-6
            && self.p1.abs() < 1e-6
            && self.p2.abs() < 1e-6
            && (self.ca_red_scale - 1.0).abs() < 1e-6
            && (self.ca_blue_scale - 1.0).abs() < 1e-6
            && self.vignette_amount.abs() < 1e-6
    }
}

pub fn apply_lens_correction(src: &PhotoBuffer, params: LensCorrectionParams) -> PhotoBuffer {
    if params.is_identity() {
        return src.clone();
    }
    let w = src.width as f32;
    let h = src.height as f32;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let norm_r = cx.hypot(cy).max(1.0);

    let mut out = src.clone();
    out.data
        .par_chunks_mut((src.width as usize) * 4)
        .enumerate()
        .for_each(|(uy, row)| {
            let y = uy as f32 + 0.5;
            for ux in 0..(src.width as usize) {
                let x = ux as f32 + 0.5;
                let nx = (x - cx) / norm_r;
                let ny = (y - cy) / norm_r;
                let r2 = nx * nx + ny * ny;
                let r4 = r2 * r2;
                let radial = 1.0 + params.k1 * r2 + params.k2 * r4;
                let dx = nx * radial + 2.0 * params.p1 * nx * ny + params.p2 * (r2 + 2.0 * nx * nx);
                let dy = ny * radial + params.p1 * (r2 + 2.0 * ny * ny) + 2.0 * params.p2 * nx * ny;

                let sx_g = cx + dx * norm_r - 0.5;
                let sy_g = cy + dy * norm_r - 0.5;
                let pg = resample_bilinear(src, sx_g, sy_g);

                let pr = if (params.ca_red_scale - 1.0).abs() > 1e-5 {
                    let sx_r = cx + dx * params.ca_red_scale * norm_r - 0.5;
                    let sy_r = cy + dy * params.ca_red_scale * norm_r - 0.5;
                    resample_bilinear(src, sx_r, sy_r)[0]
                } else {
                    pg[0]
                };
                let pb = if (params.ca_blue_scale - 1.0).abs() > 1e-5 {
                    let sx_b = cx + dx * params.ca_blue_scale * norm_r - 0.5;
                    let sy_b = cy + dy * params.ca_blue_scale * norm_r - 0.5;
                    resample_bilinear(src, sx_b, sy_b)[2]
                } else {
                    pg[2]
                };

                let vig_gain = if params.vignette_amount.abs() > 1e-5 {
                    let r = r2.sqrt();
                    let falloff = (r / params.vignette_midpoint.max(0.1)).powi(2);
                    (1.0 + params.vignette_amount * falloff).clamp(0.1, 4.0)
                } else {
                    1.0
                };

                let idx = ux * 4;
                row[idx] = (pr * vig_gain).clamp(0.0, 1.0);
                row[idx + 1] = (pg[1] * vig_gain).clamp(0.0, 1.0);
                row[idx + 2] = (pb * vig_gain).clamp(0.0, 1.0);
                row[idx + 3] = pg[3];
            }
        });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn vignette_compensation_brightens_corners() {
        let mut buf = PhotoBuffer::new(40, 40, ColorSpace::Srgb, AlphaMode::Opaque).unwrap();
        for y in 0..40 {
            for x in 0..40 {
                buf.set_pixel(x, y, [0.4, 0.4, 0.4, 1.0]);
            }
        }
        let out = apply_lens_correction(
            &buf,
            LensCorrectionParams {
                vignette_amount: 0.5,
                ..Default::default()
            },
        );
        assert!(out.get_pixel(0, 0)[0] > out.get_pixel(20, 20)[0]);
    }
}
