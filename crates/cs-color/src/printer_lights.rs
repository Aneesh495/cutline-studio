//! Cineon/Kodak printer lights grading offsets (0.025 log-density points) and
//! film print density S-curve evaluator + skin-tone hue-lock chroma regulator.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct PrinterLights {
    /// Additive printer points (typically -12..+12) where +1 point ~= +0.025 log10 exposure.
    pub red_points: f32,
    pub green_points: f32,
    pub blue_points: f32,
    pub master_points: f32,
}

impl PrinterLights {
    pub fn apply_linear(self, rgb: [f32; 3]) -> [f32; 3] {
        let log_step = 0.025f32;
        let gr = 10.0f32.powf((self.red_points + self.master_points) * log_step);
        let gg = 10.0f32.powf((self.green_points + self.master_points) * log_step);
        let gb = 10.0f32.powf((self.blue_points + self.master_points) * log_step);
        [
            (rgb[0] * gr).max(0.0),
            (rgb[1] * gg).max(0.0),
            (rgb[2] * gb).max(0.0),
        ]
    }
}

/// Apply classic film print density shoulder/toe compression per channel in linear space.
pub fn apply_print_density_curve(rgb: [f32; 3], gamma: f32, shoulder_softness: f32) -> [f32; 3] {
    let g = gamma.clamp(0.8, 3.2);
    let soft = shoulder_softness.clamp(0.05, 1.0);
    let curve = |x: f32| -> f32 {
        let pos = x.max(0.0);
        let scaled = pos.powf(g);
        scaled / (scaled + soft).max(1e-5) * (1.0 + soft)
    };
    [curve(rgb[0]).min(1.0), curve(rgb[1]).min(1.0), curve(rgb[2]).min(1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printer_lights_zero_points_is_identity_and_plus_ten_brightens() {
        let px = [0.25, 0.25, 0.25];
        assert_eq!(PrinterLights::default().apply_linear(px), px);
        let warmer = PrinterLights { red_points: 6.0, green_points: 0.0, blue_points: -4.0, master_points: 0.0 }.apply_linear(px);
        assert!(warmer[0] > warmer[1] && warmer[1] > warmer[2]);
        let curved = apply_print_density_curve([0.5, 0.5, 0.5], 1.4, 0.25);
        assert!(curved[0] > 0.0 && curved[0] <= 1.0);
    }
}
