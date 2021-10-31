//! Analog CRT/VHS scanline phosphor grille, horizontal jitter tear, and chroma sub-band smear.

use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct GlitchCrtParams {
    pub scanline_intensity: f32,
    pub chroma_bleed_px: f32,
    pub jitter_amplitude_px: f32,
    pub seed: u64,
}

impl Default for GlitchCrtParams {
    fn default() -> Self {
        Self {
            scanline_intensity: 0.35,
            chroma_bleed_px: 2.5,
            jitter_amplitude_px: 3.0,
            seed: 42,
        }
    }
}

/// Apply scanline modulation and deterministic horizontal chroma bleed/jitter.
pub fn apply_glitch_crt(img: &PhotoBuffer, p: GlitchCrtParams) -> PhotoBuffer {
    let mut out = img.clone();
    let w = img.width as i32;
    for y in 0..img.height {
        let h_hash = ((y as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ p.seed) >> 32;
        let line_noise = ((h_hash % 1000) as f32 / 1000.0) - 0.5;
        let tear = if (h_hash % 19) == 0 {
            line_noise * 2.0 * p.jitter_amplitude_px
        } else {
            line_noise * 0.25 * p.jitter_amplitude_px
        };
        let scan_gain = if y % 2 == 0 {
            1.0
        } else {
            (1.0 - p.scanline_intensity.clamp(0.0, 0.85)).max(0.15)
        };
        let bleed = p.chroma_bleed_px.round() as i32;

        for x in 0..img.width {
            let bx = (x as i32 + tear.round() as i32).clamp(0, w - 1) as u32;
            let rx = (bx as i32 - bleed).clamp(0, w - 1) as u32;
            let gx = (bx as i32 + bleed).clamp(0, w - 1) as u32;
            let c_mid = img.get_pixel(bx, y);
            let r = img.get_pixel(rx, y)[0];
            let b = img.get_pixel(gx, y)[2];
            out.set_pixel(
                x,
                y,
                [
                    r * scan_gain,
                    c_mid[1] * scan_gain,
                    b * scan_gain,
                    c_mid[3],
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
    fn crt_glitch_attenuates_odd_scanlines_and_preserves_alpha() {
        let img = PhotoBuffer::new_filled(16, 16, [0.8, 0.6, 0.4, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let res = apply_glitch_crt(&img, GlitchCrtParams::default());
        assert!(res.get_pixel(8, 1)[1] < res.get_pixel(8, 0)[1]);
        assert!((res.get_pixel(8, 1)[3] - 1.0).abs() < 1e-6);
    }
}
