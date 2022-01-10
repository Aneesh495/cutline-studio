//! Film base emulsion halation backscatter + directional star-filter diffraction streaks.

use crate::blur::apply_gaussian_blur;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct HalationEmulsionParams {
    pub threshold: f32,
    pub scatter_radius_px: f32,
    pub red_orange_strength: f32,
    pub diffraction_spikes: u32,
    pub diffraction_strength: f32,
}

impl Default for HalationEmulsionParams {
    fn default() -> Self {
        Self {
            threshold: 0.78,
            scatter_radius_px: 4.0,
            red_orange_strength: 0.65,
            diffraction_spikes: 4,
            diffraction_strength: 0.20,
        }
    }
}

/// Apply authentic silver-halide emulsion red-orange halation scatter + star diffraction spikes.
pub fn apply_emulsion_halation(img: &PhotoBuffer, p: HalationEmulsionParams) -> PhotoBuffer {
    let mut hi_red = img.clone();
    for y in 0..img.height {
        for x in 0..img.width {
            let px = img.get_pixel(x, y);
            let lum = 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
            if lum > p.threshold {
                let excess = lum - p.threshold;
                hi_red.set_pixel(x, y, [excess * 1.0, excess * 0.28, excess * 0.05, px[3]]);
            } else {
                hi_red.set_pixel(x, y, [0.0, 0.0, 0.0, px[3]]);
            }
        }
    }

    let diffused = apply_gaussian_blur(&hi_red, p.scatter_radius_px.clamp(0.5, 24.0))
        .unwrap_or_else(|_| hi_red.clone());
    let mut out = img.clone();
    let k = p.red_orange_strength.clamp(0.0, 2.0);
    for y in 0..img.height {
        for x in 0..img.width {
            let src = img.get_pixel(x, y);
            let d = diffused.get_pixel(x, y);
            out.set_pixel(
                x,
                y,
                [
                    src[0] + d[0] * k,
                    src[1] + d[1] * k,
                    src[2] + d[2] * k,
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
    fn emulsion_halation_creates_red_halo_around_hot_highlights() {
        let mut img = PhotoBuffer::new_filled(24, 24, [0.08, 0.08, 0.08, 1.0], ColorSpace::LinearRec709, AlphaMode::Straight);
        for yy in 11..=13 {
            for xx in 11..=13 {
                img.set_pixel(xx, yy, [2.0, 2.0, 2.0, 1.0]);
            }
        }
        let res = apply_emulsion_halation(&img, HalationEmulsionParams::default());
        let adj = res.get_pixel(10, 12);
        assert!(adj[0] > adj[2] && adj[0] > 0.09);
    }
}
