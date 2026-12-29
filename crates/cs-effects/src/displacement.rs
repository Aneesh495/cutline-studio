//! Luminance-driven refractive UV displacement warp (heat haze, ripple turbulence).

use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DisplacementParams {
    pub amplitude_x_px: f32,
    pub amplitude_y_px: f32,
    pub frequency: f32,
    pub phase_rad: f32,
}

impl Default for DisplacementParams {
    fn default() -> Self {
        Self {
            amplitude_x_px: 4.0,
            amplitude_y_px: 2.5,
            frequency: 0.25,
            phase_rad: 0.0,
        }
    }
}

/// Apply sinusoidal + luminance-modulated UV refraction displacement with bilinear clamping.
pub fn apply_turbulence_displacement(img: &PhotoBuffer, p: DisplacementParams) -> PhotoBuffer {
    let mut out = img.clone();
    let w = img.width as f32;
    let h = img.height as f32;

    for y in 0..img.height {
        for x in 0..img.width {
            let px = img.get_pixel(x, y);
            let lum = 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
            let dx = ((y as f32 * p.frequency + p.phase_rad).sin() + (lum - 0.5)) * p.amplitude_x_px;
            let dy = ((x as f32 * p.frequency + p.phase_rad * 1.3).cos() + (lum - 0.5)) * p.amplitude_y_px;
            let sx = (x as f32 + dx).clamp(0.0, w - 1.0).round() as u32;
            let sy = (y as f32 + dy).clamp(0.0, h - 1.0).round() as u32;
            out.set_pixel(x, y, img.get_pixel(sx, sy));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn zero_amplitude_displacement_is_exact_identity() {
        let mut img = PhotoBuffer::new_filled(16, 16, [0.2, 0.3, 0.4, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        img.set_pixel(4, 4, [0.9, 0.1, 0.1, 1.0]);
        let res = apply_turbulence_displacement(
            &img,
            DisplacementParams { amplitude_x_px: 0.0, amplitude_y_px: 0.0, frequency: 0.5, phase_rad: 0.0 },
        );
        assert_eq!(res.get_pixel(4, 4), img.get_pixel(4, 4));
    }
}
