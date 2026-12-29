//! Procedural optical film-burn light-leak synthesizer and whip-pan directional motion smear.

use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct LightLeakParams {
    pub warmth: f32,
    pub angle_deg: f32,
    pub intensity: f32,
    pub center_offset: f32,
}

impl Default for LightLeakParams {
    fn default() -> Self {
        Self {
            warmth: 0.78,
            angle_deg: 28.0,
            intensity: 0.65,
            center_offset: 0.25,
        }
    }
}

/// Composite an additive directional organic amber/magenta light leak over frame pixels.
pub fn apply_film_light_leak(img: &PhotoBuffer, p: LightLeakParams) -> PhotoBuffer {
    let mut out = img.clone();
    let rad = p.angle_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let w = img.width.max(1) as f32;
    let h = img.height.max(1) as f32;

    for y in 0..img.height {
        for x in 0..img.width {
            let nx = (x as f32 / w) * 2.0 - 1.0;
            let ny = (y as f32 / h) * 2.0 - 1.0;
            let proj = (nx * cos_a + ny * sin_a - p.center_offset).clamp(-1.0, 1.0);
            let beam = (1.0 - proj.abs()).powf(2.2) * p.intensity.clamp(0.0, 2.0);
            let tint = [
                1.0 * beam,
                (0.45 * p.warmth + 0.15) * beam,
                (0.18 * (1.0 - p.warmth) + 0.05) * beam,
            ];
            let src = img.get_pixel(x, y);
            out.set_pixel(
                x,
                y,
                [
                    1.0 - (1.0 - src[0].clamp(0.0, 1.0)) * (1.0 - tint[0].clamp(0.0, 1.0)),
                    1.0 - (1.0 - src[1].clamp(0.0, 1.0)) * (1.0 - tint[1].clamp(0.0, 1.0)),
                    1.0 - (1.0 - src[2].clamp(0.0, 1.0)) * (1.0 - tint[2].clamp(0.0, 1.0)),
                    src[3],
                ],
            );
        }
    }
    out
}

/// Apply horizontal whip-pan directional blur along travel vector for stylized transitions.
pub fn apply_whip_pan_blur(img: &PhotoBuffer, spread_px: usize) -> PhotoBuffer {
    let mut out = img.clone();
    let half = (spread_px / 2).clamp(1, 24) as i32;
    let w = img.width as i32;

    for y in 0..img.height {
        for x in 0..img.width {
            let mut acc = [0.0f32; 4];
            let mut count = 0.0f32;
            for dx in -half..=half {
                let sx = (x as i32 + dx).clamp(0, w - 1) as u32;
                let px = img.get_pixel(sx, y);
                for c in 0..4 {
                    acc[c] += px[c];
                }
                count += 1.0;
            }
            out.set_pixel(x, y, [acc[0] / count, acc[1] / count, acc[2] / count, acc[3] / count]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn film_light_leak_screen_brightens_frame_warmly() {
        let img = PhotoBuffer::new_filled(16, 16, [0.1, 0.1, 0.1, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let out = apply_film_light_leak(&img, LightLeakParams::default());
        let px = out.get_pixel(10, 10);
        assert!(px[0] > 0.3 && px[0] > px[2]);
    }
}
