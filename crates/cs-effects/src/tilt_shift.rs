//! Optical tilt-shift / miniature lens blur with smooth focal-plane orientation,
//! sharp band falloff width, and variable-radius Gaussian bokeh interpolation.

use crate::blur::apply_gaussian_blur;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TiltShiftParams {
    pub focus_center_y: f32,
    pub focus_band_half_width: f32,
    pub transition_width: f32,
    pub angle_deg: f32,
    pub max_blur_sigma: f32,
}

impl Default for TiltShiftParams {
    fn default() -> Self {
        Self {
            focus_center_y: 0.50,
            focus_band_half_width: 0.14,
            transition_width: 0.22,
            angle_deg: 0.0,
            max_blur_sigma: 4.0,
        }
    }
}

/// Apply smooth spatially-varying miniature tilt-shift blur blending sharp plane with blurred bokeh.
pub fn apply_tilt_shift_blur(img: &PhotoBuffer, p: TiltShiftParams) -> PhotoBuffer {
    let blurred = apply_gaussian_blur(img, p.max_blur_sigma.clamp(0.5, 16.0))
        .unwrap_or_else(|_| img.clone());
    let mut out = img.clone();
    let rad = p.angle_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let w = img.width.max(1) as f32;
    let h = img.height.max(1) as f32;

    for y in 0..img.height {
        for x in 0..img.width {
            let nx = (x as f32 + 0.5) / w - 0.5;
            let ny = (y as f32 + 0.5) / h - p.focus_center_y;
            let dist = (-nx * sin_a + ny * cos_a).abs();
            let t = ((dist - p.focus_band_half_width.max(0.01)) / p.transition_width.max(0.02))
                .clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);

            let s = img.get_pixel(x, y);
            let b = blurred.get_pixel(x, y);
            out.set_pixel(
                x,
                y,
                [
                    s[0] * (1.0 - smooth) + b[0] * smooth,
                    s[1] * (1.0 - smooth) + b[1] * smooth,
                    s[2] * (1.0 - smooth) + b[2] * smooth,
                    s[3],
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
    fn tilt_shift_keeps_center_focal_band_sharp_while_blurring_extremes() {
        let mut img = PhotoBuffer::new_filled(32, 32, [0.2, 0.2, 0.2, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        img.set_pixel(16, 16, [0.9, 0.9, 0.9, 1.0]); // on sharp focal band
        img.set_pixel(16, 2, [0.9, 0.9, 0.9, 1.0]);  // out-of-focus edge
        let res = apply_tilt_shift_blur(&img, TiltShiftParams::default());
        assert!((res.get_pixel(16, 16)[0] - 0.9).abs() < 1e-4);
        assert!(res.get_pixel(16, 2)[0] < 0.75);
    }
}
