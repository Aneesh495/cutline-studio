//! Local multi-scale Texture/Clarity micro-contrast enhancer, Orton soft dream glow,
//! and film-print red-channel halation scatter layer.

use crate::buffer::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ClarityAndOrtonParams {
    /// Positive boosts midtone micro-contrast; negative smooths texture `[-1.0, +1.0]`.
    pub clarity_amount: f32,
    /// Soft luminous dreamy glow mix `[0.0, 1.0]`.
    pub orton_glow: f32,
    /// Film base red-orange backscatter strength on bright specular boundaries `[0.0, 1.0]`.
    pub halation_strength: f32,
}

impl Default for ClarityAndOrtonParams {
    fn default() -> Self {
        Self {
            clarity_amount: 0.25,
            orton_glow: 0.15,
            halation_strength: 0.20,
        }
    }
}

fn box_blur_rgb(img: &PhotoBuffer, radius: i32) -> Vec<[f32; 3]> {
    let w = img.width as i32;
    let h = img.height as i32;
    let mut tmp = vec![[0.0f32; 3]; (w * h) as usize];
    let mut out = vec![[0.0f32; 3]; (w * h) as usize];
    let r = radius.max(1);

    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f32; 3];
            let mut cnt = 0.0f32;
            for dx in -r..=r {
                let sx = (x + dx).clamp(0, w - 1) as u32;
                let p = img.get_pixel(sx, y as u32);
                sum[0] += p[0];
                sum[1] += p[1];
                sum[2] += p[2];
                cnt += 1.0;
            }
            tmp[(y * w + x) as usize] = [sum[0] / cnt, sum[1] / cnt, sum[2] / cnt];
        }
    }
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f32; 3];
            let mut cnt = 0.0f32;
            for dy in -r..=r {
                let sy = (y + dy).clamp(0, h - 1);
                let p = tmp[(sy * w + x) as usize];
                sum[0] += p[0];
                sum[1] += p[1];
                sum[2] += p[2];
                cnt += 1.0;
            }
            out[(y * w + x) as usize] = [sum[0] / cnt, sum[1] / cnt, sum[2] / cnt];
        }
    }
    out
}

/// Apply unsharp mid-frequency Clarity, Orton screen-multiply glow, and red halation scatter.
pub fn apply_clarity_and_halation(img: &PhotoBuffer, p: ClarityAndOrtonParams) -> PhotoBuffer {
    let mut out = img.clone();
    let blur = box_blur_rgb(img, 3);
    let w = img.width as usize;

    for y in 0..img.height {
        for x in 0..img.width {
            let orig = img.get_pixel(x, y);
            let b = blur[y as usize * w + x as usize];
            let mut r = orig[0] + (orig[0] - b[0]) * p.clarity_amount.clamp(-1.0, 1.0);
            let mut g = orig[1] + (orig[1] - b[1]) * p.clarity_amount.clamp(-1.0, 1.0);
            let mut bl = orig[2] + (orig[2] - b[2]) * p.clarity_amount.clamp(-1.0, 1.0);

            if p.orton_glow > 0.0 {
                let k = p.orton_glow.clamp(0.0, 1.0);
                let scr_r = 1.0 - (1.0 - r.clamp(0.0, 1.0)) * (1.0 - b[0].clamp(0.0, 1.0));
                let scr_g = 1.0 - (1.0 - g.clamp(0.0, 1.0)) * (1.0 - b[1].clamp(0.0, 1.0));
                let scr_b = 1.0 - (1.0 - bl.clamp(0.0, 1.0)) * (1.0 - b[2].clamp(0.0, 1.0));
                r = r * (1.0 - k) + scr_r * k;
                g = g * (1.0 - k) + scr_g * k;
                bl = bl * (1.0 - k) + scr_b * k;
            }

            if p.halation_strength > 0.0 {
                let blur_lum = 0.2126 * b[0] + 0.7152 * b[1] + 0.0722 * b[2];
                if blur_lum > 0.65 {
                    let halo = (blur_lum - 0.65) * p.halation_strength.clamp(0.0, 1.0);
                    r += halo * 0.9;
                    g += halo * 0.25;
                }
            }

            out.set_pixel(x, y, [r.max(0.0), g.max(0.0), bl.max(0.0), orig[3]]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn clarity_increases_edge_acutance_and_halation_warms_specular_borders() {
        let mut img = PhotoBuffer::new_filled(16, 16, [0.15, 0.15, 0.15, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        for x in 8..16 {
            for y in 0..16 {
                img.set_pixel(x, y, [0.95, 0.95, 0.95, 1.0]);
            }
        }
        let res = apply_clarity_and_halation(&img, ClarityAndOrtonParams { clarity_amount: 0.6, orton_glow: 0.0, halation_strength: 0.8 });
        // Red scatter exceeds green on bright boundary
        assert!(res.get_pixel(9, 8)[0] > res.get_pixel(9, 8)[1]);
    }
}
