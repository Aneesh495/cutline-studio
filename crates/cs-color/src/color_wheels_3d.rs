//! Log Shadow/Midtone/Highlight color wheels with adjustable luminance pivot zones
//! and direct 3D `.cube` LUT baking for portable look delivery.

use crate::lut::{CubeLut, LutKind};
use cs_core::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct LogZoneWheels {
    pub shadows_rgb: [f32; 3],
    pub midtones_rgb: [f32; 3],
    pub highlights_rgb: [f32; 3],
    pub offset_rgb: [f32; 3],
    pub shadow_pivot: f32,
    pub highlight_pivot: f32,
}

impl Default for LogZoneWheels {
    fn default() -> Self {
        Self {
            shadows_rgb: [0.0; 3],
            midtones_rgb: [0.0; 3],
            highlights_rgb: [0.0; 3],
            offset_rgb: [0.0; 3],
            shadow_pivot: 0.35,
            highlight_pivot: 0.65,
        }
    }
}

impl LogZoneWheels {
    /// Evaluate smooth overlapping log-zone wheel offsets on normalized `[0, 1]` sRGB/log RGB.
    pub fn apply(self, rgb: [f32; 3]) -> [f32; 3] {
        let lum = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]).clamp(0.0, 1.0);
        let sp = self.shadow_pivot.clamp(0.05, 0.48);
        let hp = self.highlight_pivot.clamp(0.52, 0.95);

        let w_shad = (1.0 - (lum / sp).clamp(0.0, 1.0)).powi(2);
        let w_high = (((lum - hp) / (1.0 - hp)).clamp(0.0, 1.0)).powi(2);
        let w_mid = (1.0 - w_shad - w_high).max(0.0);

        let mut out = [0.0f32; 3];
        for c in 0..3 {
            let delta = self.offset_rgb[c]
                + self.shadows_rgb[c] * w_shad
                + self.midtones_rgb[c] * w_mid
                + self.highlights_rgb[c] * w_high;
            out[c] = (rgb[c] + delta).clamp(0.0, 1.0);
        }
        out
    }

    /// Bake this log wheel grade directly into a portable 3D `.cube` LUT.
    pub fn bake_to_cube_lut(self, title: impl Into<String>, size: usize) -> Result<CubeLut> {
        let mut lut = CubeLut::identity_3d(size)?;
        lut.kind = LutKind::Lut3D;
        lut.title = title.into();
        for entry in &mut lut.table {
            *entry = self.apply(*entry);
        }
        Ok(lut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_wheels_bake_preserves_identity_at_zero_and_tints_shadows_cool() {
        let def = LogZoneWheels::default();
        assert_eq!(def.apply([0.4, 0.5, 0.6]), [0.4, 0.5, 0.6]);

        let teal_shadows = LogZoneWheels {
            shadows_rgb: [-0.05, 0.02, 0.08],
            highlights_rgb: [0.04, 0.01, -0.04],
            ..LogZoneWheels::default()
        };
        let lut = teal_shadows.bake_to_cube_lut("TealShadows", 17).unwrap();
        let dark = lut.apply([0.08, 0.08, 0.08]);
        assert!(dark[2] > dark[0]);
    }
}
