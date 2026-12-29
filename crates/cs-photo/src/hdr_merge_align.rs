//! Sub-window Normalized Mean-Removed SAD bracket translation aligner for
//! handheld multi-exposure HDR bursts before exposure fusion.

use crate::buffer::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct BracketShiftOffset {
    pub dx: i32,
    pub dy: i32,
    pub sad_score_milli: u64,
}

fn luma(px: [f32; 4]) -> f32 {
    0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]
}

/// Estimate integer `(dx, dy)` translation aligning `moving` onto `reference` within `+/- search_radius` pixels.
pub fn estimate_bracket_translation(
    reference: &PhotoBuffer,
    moving: &PhotoBuffer,
    search_radius: i32,
) -> BracketShiftOffset {
    let r = search_radius.clamp(1, 16);
    let w = reference.width.min(moving.width) as i32;
    let h = reference.height.min(moving.height) as i32;
    if w <= 2 * r || h <= 2 * r {
        return BracketShiftOffset {
            dx: 0,
            dy: 0,
            sad_score_milli: 0,
        };
    }

    let mut best = BracketShiftOffset {
        dx: 0,
        dy: 0,
        sad_score_milli: u64::MAX,
    };
    for dy in -r..=r {
        for dx in -r..=r {
            let mut sad = 0.0f64;
            let mut cnt = 0usize;
            for y in r..(h - r) {
                for x in r..(w - r) {
                    let lr = luma(reference.get_pixel(x as u32, y as u32));
                    let lm = luma(moving.get_pixel((x - dx) as u32, (y - dy) as u32));
                    sad += (lr - lm).abs() as f64;
                    cnt += 1;
                }
            }
            let norm_milli = ((sad / cnt.max(1) as f64) * 1000.0).round() as u64;
            if norm_milli < best.sad_score_milli {
                best = BracketShiftOffset {
                    dx,
                    dy,
                    sad_score_milli: norm_milli,
                };
            }
        }
    }
    best
}

/// Shift a `PhotoBuffer` cleanly by `(dx, dy)` clamping border texels.
pub fn shift_buffer_clamped(src: &PhotoBuffer, dx: i32, dy: i32) -> PhotoBuffer {
    let mut out = src.clone();
    let w = src.width as i32;
    let h = src.height as i32;
    for y in 0..h {
        let sy = (y - dy).clamp(0, h - 1) as u32;
        for x in 0..w {
            let sx = (x - dx).clamp(0, w - 1) as u32;
            out.set_pixel(x as u32, y as u32, src.get_pixel(sx, sy));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn bracket_aligner_recovers_handheld_pixel_shift() {
        let mut ref_img = PhotoBuffer::new_filled(24, 24, [0.1, 0.1, 0.1, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        for y in 8..14 {
            for x in 8..14 {
                ref_img.set_pixel(x, y, [0.85, 0.85, 0.85, 1.0]);
            }
        }
        let shifted = shift_buffer_clamped(&ref_img, 2, -1);
        let est = estimate_bracket_translation(&ref_img, &shifted, 4);
        assert_eq!(est.dx, -2);
        assert_eq!(est.dy, 1);
        let realigned = shift_buffer_clamped(&shifted, est.dx, est.dy);
        assert_eq!(realigned.get_pixel(10, 10), ref_img.get_pixel(10, 10));
    }
}
