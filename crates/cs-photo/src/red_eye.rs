//! Selective red-eye / flash pupil reflection removal within radial eye regions.

use crate::buffer::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RedEyeTarget {
    pub center_x_norm: f32,
    pub center_y_norm: f32,
    pub radius_norm: f32,
    pub sensitivity: f32,
    pub darken: f32,
}

/// Remove unnatural red-flash pupil glare while preserving natural skin/iris chroma.
pub fn apply_red_eye_correction(img: &PhotoBuffer, targets: &[RedEyeTarget]) -> PhotoBuffer {
    if targets.is_empty() {
        return img.clone();
    }
    let mut out = img.clone();
    let max_dim = img.width.max(img.height).max(1) as f32;

    for target in targets {
        let cx = target.center_x_norm.clamp(0.0, 1.0) * img.width as f32;
        let cy = target.center_y_norm.clamp(0.0, 1.0) * img.height as f32;
        let r_px = (target.radius_norm.clamp(0.002, 0.25) * max_dim).max(2.0);
        let x0 = ((cx - r_px).floor() as i32).max(0) as u32;
        let x1 = ((cx + r_px).ceil() as i32).min(img.width as i32 - 1) as u32;
        let y0 = ((cy - r_px).floor() as i32).max(0) as u32;
        let y1 = ((cy + r_px).ceil() as i32).min(img.height as i32 - 1) as u32;
        let thresh = 1.65 - target.sensitivity.clamp(0.0, 1.0) * 0.45;
        let darken_k = (1.0 - target.darken.clamp(0.0, 0.9) * 0.75).max(0.1);

        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let d = (dx * dx + dy * dy).sqrt();
                if d > r_px {
                    continue;
                }
                let px = out.get_pixel(x, y);
                let g_plus_b = (px[1] + px[2]).max(1e-4);
                let red_ratio = px[0] / (0.5 * g_plus_b);
                if red_ratio > thresh && px[0] > 0.18 {
                    let radial_w = (1.0 - d / r_px).powf(0.65);
                    let neutral = (0.35 * px[1] + 0.65 * px[2]) * darken_k;
                    let blend = radial_w * ((red_ratio - thresh).min(1.0));
                    out.set_pixel(
                        x,
                        y,
                        [
                            px[0] * (1.0 - blend) + neutral * blend,
                            px[1] * (1.0 - blend * 0.4) + neutral * blend * 0.4,
                            px[2] * (1.0 - blend * 0.4) + neutral * blend * 0.4,
                            px[3],
                        ],
                    );
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn red_eye_suppresses_pupil_glare_without_affecting_background() {
        let mut img = PhotoBuffer::new_filled(32, 32, [0.45, 0.35, 0.30, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        img.set_pixel(16, 16, [0.95, 0.12, 0.12, 1.0]);
        let fixed = apply_red_eye_correction(
            &img,
            &[RedEyeTarget {
                center_x_norm: 16.0 / 32.0,
                center_y_norm: 16.0 / 32.0,
                radius_norm: 0.15,
                sensitivity: 0.7,
                darken: 0.6,
            }],
        );
        assert!(fixed.get_pixel(16, 16)[0] < 0.45);
        assert_eq!(fixed.get_pixel(2, 2), img.get_pixel(2, 2));
    }
}
