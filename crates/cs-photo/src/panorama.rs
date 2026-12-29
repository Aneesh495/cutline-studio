//! Horizontal photo panorama registration (SAD overlap match) and feather seam blending.

use crate::buffer::PhotoBuffer;
use cs_core::{CutlineError, Result};

/// Aligns `right` horizontally against `left` by searching overlap offsets in `[min_ov, max_ov]`
/// and blends the seam smoothly.
pub fn stitch_horizontal_panorama(left: &PhotoBuffer, right: &PhotoBuffer) -> Result<PhotoBuffer> {
    let h = left.height.min(right.height);
    if left.width < 16 || right.width < 16 || h < 8 {
        return Err(CutlineError::InvalidConfig {
            reason: "panorama inputs too small".into(),
        });
    }
    let min_ov = (left.width.min(right.width) / 8).max(4);
    let max_ov = (left.width.min(right.width) / 2).max(min_ov + 1);

    let mut best_ov = min_ov;
    let mut best_err = f32::MAX;

    for ov in min_ov..=max_ov {
        let mut sad = 0.0f32;
        let mut cnt = 0.0f32;
        let lx0 = left.width - ov;
        for y in (0..h).step_by(2) {
            for dx in (0..ov).step_by(2) {
                let pl = left.get_pixel(lx0 + dx, y);
                let pr = right.get_pixel(dx, y);
                sad += (pl[0] - pr[0]).abs() + (pl[1] - pr[1]).abs() + (pl[2] - pr[2]).abs();
                cnt += 1.0;
            }
        }
        let mean = sad / cnt.max(1.0);
        if mean < best_err {
            best_err = mean;
            best_ov = ov;
        }
    }

    let total_w = left.width + right.width - best_ov;
    let mut out = PhotoBuffer::new(total_w, h, left.color_space, left.alpha_mode)?;
    let lx0 = left.width - best_ov;

    for y in 0..h {
        for x in 0..lx0 {
            out.set_pixel(x, y, left.get_pixel(x, y));
        }
        for dx in 0..best_ov {
            let alpha = (dx as f32 + 0.5) / (best_ov as f32);
            let pl = left.get_pixel(lx0 + dx, y);
            let pr = right.get_pixel(dx, y);
            out.set_pixel(
                lx0 + dx,
                y,
                [
                    pl[0] * (1.0 - alpha) + pr[0] * alpha,
                    pl[1] * (1.0 - alpha) + pr[1] * alpha,
                    pl[2] * (1.0 - alpha) + pr[2] * alpha,
                    pl[3] * (1.0 - alpha) + pr[3] * alpha,
                ],
            );
        }
        for x in best_ov..right.width {
            out.set_pixel(lx0 + x, y, right.get_pixel(x, y));
        }
    }
    Ok(out)
}
