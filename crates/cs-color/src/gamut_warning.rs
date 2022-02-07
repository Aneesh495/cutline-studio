//! Rec.709 / sRGB / Display P3 out-of-gamut pixel excursion inspector & diagnostic mask.

use crate::matrices::convert_rgb;
use cs_core::ColorSpace;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamutCheckReport {
    pub target_space: ColorSpace,
    pub total_pixels: usize,
    pub out_of_gamut_pixels: usize,
    pub out_of_gamut_pct: f64,
    pub max_negative_channel: f32,
    pub max_positive_channel: f32,
}

/// Evaluate how many pixels converted from `source_space` into `target_space` escape `[0.0, 1.0]`.
pub fn audit_buffer_gamut(
    pixels_rgb: &[[f32; 3]],
    source_space: ColorSpace,
    target_space: ColorSpace,
) -> GamutCheckReport {
    let mut oog = 0usize;
    let mut min_c = 0.0f32;
    let mut max_c = 1.0f32;
    for &px in pixels_rgb {
        let converted = convert_rgb(px, source_space, target_space);
        min_c = min_c.min(converted[0]).min(converted[1]).min(converted[2]);
        max_c = max_c.max(converted[0]).max(converted[1]).max(converted[2]);
        if converted.iter().any(|&v| !(-1e-4..=1.0001).contains(&v)) {
            oog += 1;
        }
    }
    let total = pixels_rgb.len().max(1);
    GamutCheckReport {
        target_space,
        total_pixels: pixels_rgb.len(),
        out_of_gamut_pixels: oog,
        out_of_gamut_pct: (oog as f64 / total as f64) * 100.0,
        max_negative_channel: min_c,
        max_positive_channel: max_c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_rec2020_saturated_cyan_triggers_rec709_gamut_warning() {
        let samples = vec![
            [0.0, 0.95, 0.85], // deep wide-gamut Rec.2020 cyan
            [0.4, 0.4, 0.4],   // D65 neutral gray
        ];
        let rep = audit_buffer_gamut(&samples, ColorSpace::Rec2020, ColorSpace::Rec709);
        assert_eq!(rep.out_of_gamut_pixels, 1);
        assert!(rep.max_negative_channel < -0.05);
    }
}
