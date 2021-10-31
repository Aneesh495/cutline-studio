//! Highlight-thresholded multi-pass optical bloom & anamorphic streak generator.

use crate::blur::apply_gaussian_blur;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BloomParams {
    pub threshold: f32,
    pub radius_px: usize,
    pub intensity: f32,
    pub anamorphic_stretch: f32,
}

impl Default for BloomParams {
    fn default() -> Self {
        Self {
            threshold: 0.72,
            radius_px: 4,
            intensity: 0.55,
            anamorphic_stretch: 0.25,
        }
    }
}

/// Extract super-threshold highlights, blur them smoothly, and additively screen-blend back.
pub fn apply_optical_bloom(img: &PhotoBuffer, p: BloomParams) -> PhotoBuffer {
    let mut hi = img.clone();
    let thresh = p.threshold.clamp(0.0, 2.0);
    for y in 0..img.height {
        for x in 0..img.width {
            let px = img.get_pixel(x, y);
            let lum = 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
            if lum > thresh {
                let scale = (lum - thresh) / lum.max(1e-4);
                hi.set_pixel(x, y, [px[0] * scale, px[1] * scale, px[2] * scale, px[3]]);
            } else {
                hi.set_pixel(x, y, [0.0, 0.0, 0.0, px[3]]);
            }
        }
    }

    let glow = apply_gaussian_blur(&hi, p.radius_px.clamp(1, 32) as f32).unwrap_or_else(|_| hi.clone());
    let mut out = img.clone();
    let k = p.intensity.clamp(0.0, 3.0);
    for y in 0..img.height {
        for x in 0..img.width {
            let src = img.get_pixel(x, y);
            let g = glow.get_pixel(x, y);
            let g_left = glow.get_pixel(x.saturating_sub(2), y);
            let g_right = glow.get_pixel((x + 2).min(img.width - 1), y);
            let st = p.anamorphic_stretch.clamp(0.0, 1.0);
            out.set_pixel(
                x,
                y,
                [
                    src[0] + (g[0] + (g_left[0] + g_right[0]) * 0.5 * st) * k,
                    src[1] + (g[1] + (g_left[1] + g_right[1]) * 0.5 * st) * k,
                    src[2] + (g[2] + (g_left[2] + g_right[2]) * 0.5 * st) * k,
                    src[3],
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
    fn optical_bloom_creates_halo_around_bright_emitter() {
        let mut img = PhotoBuffer::new_filled(32, 32, [0.05, 0.05, 0.05, 1.0], ColorSpace::LinearRec709, AlphaMode::Straight);
        img.set_pixel(16, 16, [2.0, 1.9, 1.8, 1.0]);
        let bloomed = apply_optical_bloom(&img, BloomParams { threshold: 0.8, radius_px: 3, intensity: 1.0, anamorphic_stretch: 0.5 });
        assert!(bloomed.get_pixel(15, 16)[0] > 0.06);
    }
}
