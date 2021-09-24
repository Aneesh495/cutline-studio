//! Frequency separation retouching and Dodge & Burn brush engine.

use crate::buffer::PhotoBuffer;
use crate::heal::evaluate_local_mask;
use crate::params::LocalMaskShape;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DodgeBurnStroke {
    pub is_dodge: bool,
    pub strength: f32,
    pub points: Vec<[f32; 2]>,
    pub radius: f32,
    pub feather: f32,
}

/// Decomposes `src` into `(low_freq, high_freq_centered_at_0_5)` buffers for portrait retouching.
pub fn decompose_frequency_separation(src: &PhotoBuffer, blur_radius: i32) -> (PhotoBuffer, PhotoBuffer) {
    let w = src.width as i32;
    let h = src.height as i32;
    let rad = blur_radius.clamp(1, 12);
    let mut low = src.clone();
    let mut high = src.clone();

    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f32; 3];
            let mut cnt = 0.0f32;
            for dy in -rad..=rad {
                let sy = (y + dy).clamp(0, h - 1) as u32;
                for dx in -rad..=rad {
                    let sx = (x + dx).clamp(0, w - 1) as u32;
                    let p = src.get_pixel(sx, sy);
                    sum[0] += p[0];
                    sum[1] += p[1];
                    sum[2] += p[2];
                    cnt += 1.0;
                }
            }
            let lf = [sum[0] / cnt, sum[1] / cnt, sum[2] / cnt];
            let orig = src.get_pixel(x as u32, y as u32);
            low.set_pixel(x as u32, y as u32, [lf[0], lf[1], lf[2], orig[3]]);
            high.set_pixel(
                x as u32,
                y as u32,
                [
                    (orig[0] - lf[0] + 0.5).clamp(0.0, 1.0),
                    (orig[1] - lf[1] + 0.5).clamp(0.0, 1.0),
                    (orig[2] - lf[2] + 0.5).clamp(0.0, 1.0),
                    orig[3],
                ],
            );
        }
    }
    (low, high)
}

/// Recombines frequency-separated `(low, high)` layers back into a unified `PhotoBuffer`.
pub fn recombine_frequency_separation(low: &PhotoBuffer, high: &PhotoBuffer) -> PhotoBuffer {
    let mut out = low.clone();
    for y in 0..low.height.min(high.height) {
        for x in 0..low.width.min(high.width) {
            let l = low.get_pixel(x, y);
            let h = high.get_pixel(x, y);
            out.set_pixel(
                x,
                y,
                [
                    (l[0] + (h[0] - 0.5)).clamp(0.0, 1.0),
                    (l[1] + (h[1] - 0.5)).clamp(0.0, 1.0),
                    (l[2] + (h[2] - 0.5)).clamp(0.0, 1.0),
                    l[3],
                ],
            );
        }
    }
    out
}

/// Applies non-destructive Dodge (brighten) or Burn (darken) brush strokes.
pub fn apply_dodge_and_burn(buf: &mut PhotoBuffer, strokes: &[DodgeBurnStroke]) {
    if strokes.is_empty() {
        return;
    }
    let w = buf.width as f32;
    let h = buf.height as f32;
    for y in 0..buf.height {
        let ny = (y as f32 + 0.5) / h;
        for x in 0..buf.width {
            let nx = (x as f32 + 0.5) / w;
            let mut p = buf.get_pixel(x, y);
            for st in strokes {
                let mask = LocalMaskShape::Brush {
                    points: st.points.clone(),
                    radius: st.radius,
                    feather: st.feather,
                };
                let mw = evaluate_local_mask(&mask, nx, ny) * st.strength.clamp(0.0, 1.0);
                if mw > 1e-4 {
                    let factor = if st.is_dodge {
                        1.0 + mw * 0.5
                    } else {
                        1.0 / (1.0 + mw * 0.5)
                    };
                    p[0] = (p[0] * factor).clamp(0.0, 1.0);
                    p[1] = (p[1] * factor).clamp(0.0, 1.0);
                    p[2] = (p[2] * factor).clamp(0.0, 1.0);
                }
            }
            buf.set_pixel(x, y, p);
        }
    }
}
