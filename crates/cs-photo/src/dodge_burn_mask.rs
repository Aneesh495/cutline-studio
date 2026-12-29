//! Purple-fringe / longitudinal chromatic aberration highlight defringing filter
//! and soft pressure-feathered local brush vignette.

use crate::buffer::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DefringeParams {
    pub purple_amount: f32,
    pub green_amount: f32,
    pub edge_luma_threshold: f32,
}

impl Default for DefringeParams {
    fn default() -> Self {
        Self {
            purple_amount: 0.75,
            green_amount: 0.45,
            edge_luma_threshold: 0.55,
        }
    }
}

/// Suppress high-contrast axial chromatic purple/green halo fringes along highlight borders.
pub fn apply_chromatic_defringe(img: &PhotoBuffer, p: DefringeParams) -> PhotoBuffer {
    let mut out = img.clone();
    if img.width < 3 || img.height < 3 {
        return out;
    }

    for y in 1..(img.height - 1) {
        for x in 1..(img.width - 1) {
            let px = img.get_pixel(x, y);
            let mut max_nbr = 0.0f32;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let n = img.get_pixel((x as i32 + dx) as u32, (y as i32 + dy) as u32);
                    let lum = 0.2126 * n[0] + 0.7152 * n[1] + 0.0722 * n[2];
                    max_nbr = max_nbr.max(lum);
                }
            }
            if max_nbr < p.edge_luma_threshold {
                continue;
            }
            // Purple fringe: strong R & B over G
            let rb_min = px[0].min(px[2]);
            if rb_min > px[1] + 0.08 && p.purple_amount > 0.0 {
                let excess = rb_min - px[1];
                let avg = (px[0] + px[1] + px[2]) / 3.0;
                let k = p.purple_amount.clamp(0.0, 1.0) * (excess * 3.0).min(1.0);
                out.set_pixel(
                    x,
                    y,
                    [
                        px[0] * (1.0 - k) + avg * k,
                        px[1],
                        px[2] * (1.0 - k) + avg * k,
                        px[3],
                    ],
                );
            } else if px[1] > px[0].max(px[2]) + 0.08 && p.green_amount > 0.0 {
                let excess = px[1] - px[0].max(px[2]);
                let avg = (px[0] + px[1] + px[2]) / 3.0;
                let k = p.green_amount.clamp(0.0, 1.0) * (excess * 3.0).min(1.0);
                out.set_pixel(x, y, [px[0], px[1] * (1.0 - k) + avg * k, px[2], px[3]]);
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
    fn chromatic_defringe_neutralizes_purple_fringe_near_highlight_edge() {
        let mut img = PhotoBuffer::new_filled(16, 16, [0.1, 0.1, 0.1, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        img.set_pixel(7, 8, [0.95, 0.95, 0.95, 1.0]);
        img.set_pixel(8, 8, [0.75, 0.12, 0.80, 1.0]); // purple fringe neighbor
        let fixed = apply_chromatic_defringe(&img, DefringeParams::default());
        assert!(fixed.get_pixel(8, 8)[2] < 0.70);
    }
}
