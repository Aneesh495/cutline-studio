//! Hue-centered skin-tone region weight detector and protective chroma-smoothing filter
//! preventing over-sharpening or unnatural clipping on human skin hues.

use crate::buffer::PhotoBuffer;
use cs_color::{hsl_to_rgb, rgb_to_hsl};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SkinProtectionParams {
    pub hue_center_deg: f32,
    pub hue_width_deg: f32,
    pub smoothing_strength: f32,
    pub saturation_guard: f32,
}

impl Default for SkinProtectionParams {
    fn default() -> Self {
        Self {
            hue_center_deg: 24.0,
            hue_width_deg: 22.0,
            smoothing_strength: 0.40,
            saturation_guard: 0.85,
        }
    }
}

/// Compute soft `[0.0, 1.0]` skin-tone probability weight from RGB values.
pub fn skin_hue_weight(rgb: [f32; 3], hue_center_deg: f32, hue_width_deg: f32) -> f32 {
    let (h, s, l) = rgb_to_hsl(rgb);
    if s < 0.08 || l < 0.08 || l > 0.94 {
        return 0.0;
    }
    let h_deg = h;
    let mut diff = (h_deg - hue_center_deg).abs();
    if diff > 180.0 {
        diff = 360.0 - diff;
    }
    let norm = (diff / hue_width_deg.max(5.0)).clamp(0.0, 1.0);
    1.0 - norm * norm * (3.0 - 2.0 * norm)
}

/// Selectively attenuate harsh excess skin saturation and apply gentle local chroma-weighted smoothing.
pub fn apply_skin_tone_protection(img: &PhotoBuffer, p: SkinProtectionParams) -> PhotoBuffer {
    let mut out = img.clone();
    let w = img.width as i32;
    let h = img.height as i32;

    for y in 0..h {
        for x in 0..w {
            let px = img.get_pixel(x as u32, y as u32);
            let sw = skin_hue_weight([px[0], px[1], px[2]], p.hue_center_deg, p.hue_width_deg);
            if sw <= 0.02 {
                continue;
            }
            // Local 3x3 average for soft skin pore smoothing without losing global contours
            let mut avg = [0.0f32; 3];
            let mut cnt = 0.0f32;
            for dy in -1i32..=1 {
                let sy = (y + dy).clamp(0, h - 1) as u32;
                for dx in -1i32..=1 {
                    let sx = (x + dx).clamp(0, w - 1) as u32;
                    let n = img.get_pixel(sx, sy);
                    avg[0] += n[0];
                    avg[1] += n[1];
                    avg[2] += n[2];
                    cnt += 1.0;
                }
            }
            avg[0] /= cnt;
            avg[1] /= cnt;
            avg[2] /= cnt;

            let blend = sw * p.smoothing_strength.clamp(0.0, 0.9);
            let mixed = [
                px[0] * (1.0 - blend) + avg[0] * blend,
                px[1] * (1.0 - blend) + avg[1] * blend,
                px[2] * (1.0 - blend) + avg[2] * blend,
            ];
            let (hue, sat, lum) = rgb_to_hsl(mixed);
            let guarded_sat = sat * (1.0 - sw * (1.0 - p.saturation_guard.clamp(0.3, 1.0)));
            let final_rgb = hsl_to_rgb(hue, guarded_sat, lum);
            out.set_pixel(x as u32, y as u32, [final_rgb[0], final_rgb[1], final_rgb[2], px[3]]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn skin_protection_detects_warm_skin_hue_and_ignores_blue_sky() {
        assert!(skin_hue_weight([0.78, 0.56, 0.44], 24.0, 22.0) > 0.6);
        assert!(skin_hue_weight([0.15, 0.45, 0.90], 24.0, 22.0) < 0.05);
        let mut img = PhotoBuffer::new_filled(8, 8, [0.78, 0.56, 0.44, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        img.set_pixel(0, 0, [0.15, 0.45, 0.90, 1.0]);
        let clean = apply_skin_tone_protection(&img, SkinProtectionParams::default());
        assert_eq!(clean.get_pixel(0, 0), img.get_pixel(0, 0));
    }
}
