//! Curated non-destructive photo and cinema preset bank shipped with Cutline Studio.

use crate::curves::{ChannelCurves, CurvePoint, SplineCurve};
use crate::params::{PhotoEditStack, PhotoPreset};

fn curve_with_midtones(shadows: f32, mids: f32, highlights: f32) -> ChannelCurves {
    ChannelCurves {
        master: SplineCurve::new(vec![
            CurvePoint { x: 0.0, y: 0.0 },
            CurvePoint { x: 0.25, y: (0.25 + shadows).clamp(0.0, 1.0) },
            CurvePoint { x: 0.50, y: (0.50 + mids).clamp(0.0, 1.0) },
            CurvePoint { x: 0.75, y: (0.75 + highlights).clamp(0.0, 1.0) },
            CurvePoint { x: 1.0, y: 1.0 },
        ])
        .unwrap_or_default(),
        ..ChannelCurves::default()
    }
}

/// Return Cutline Studio's built-in non-destructive look presets for batch grading.
pub fn builtin_photo_presets() -> Vec<PhotoPreset> {
    vec![
        PhotoPreset {
            name: "Neutral Daylight Clean".into(),
            description: "Balanced contrast with gentle shadow lift and natural skin saturation.".into(),
            preserve_crop: true,
            stack: PhotoEditStack {
                exposure_ev: 0.10,
                contrast: 0.12,
                highlights: -0.15,
                shadows: 0.20,
                temperature_kelvin: 6100.0,
                saturation: 1.04,
                vibrance: 0.12,
                sharpen_amount: 0.18,
                curves: curve_with_midtones(0.01, 0.0, 0.01),
                ..PhotoEditStack::default()
            },
        },
        PhotoPreset {
            name: "Archival Matte Silver".into(),
            description: "Low-saturation silver gelatin contrast with rolled blacks and crisp midtones.".into(),
            preserve_crop: true,
            stack: PhotoEditStack {
                contrast: 0.28,
                highlights: -0.10,
                shadows: -0.05,
                blacks: 0.08,
                saturation: 0.05,
                sharpen_amount: 0.24,
                curves: curve_with_midtones(-0.03, 0.02, 0.03),
                ..PhotoEditStack::default()
            },
        },
        PhotoPreset {
            name: "Tungsten Cine Warmth".into(),
            description: "Warm amber highlights and cool shadow punch for night interiors.".into(),
            preserve_crop: true,
            stack: PhotoEditStack {
                exposure_ev: 0.05,
                contrast: 0.18,
                highlights: -0.22,
                shadows: 0.14,
                temperature_kelvin: 7400.0,
                tint: 0.04,
                saturation: 1.08,
                vibrance: 0.15,
                curves: curve_with_midtones(-0.02, 0.01, -0.01),
                ..PhotoEditStack::default()
            },
        },
        PhotoPreset {
            name: "High-Key Crisp Editorial".into(),
            description: "Airy bright exposure with protected highlights and subtle local clarity.".into(),
            preserve_crop: true,
            stack: PhotoEditStack {
                exposure_ev: 0.35,
                contrast: 0.06,
                highlights: -0.30,
                shadows: 0.32,
                whites: 0.15,
                temperature_kelvin: 6300.0,
                saturation: 0.96,
                vibrance: 0.10,
                sharpen_amount: 0.22,
                ..PhotoEditStack::default()
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_presets_validate_and_apply_cleanly() {
        let presets = builtin_photo_presets();
        assert_eq!(presets.len(), 4);
        let mut stack = PhotoEditStack::default();
        stack.crop.x = 0.1;
        stack.crop.width = 0.8;
        for preset in &presets {
            preset.stack.validate().unwrap();
            preset.apply_to(&mut stack);
            assert!((stack.crop.x - 0.1).abs() < 1e-6);
        }
    }
}
