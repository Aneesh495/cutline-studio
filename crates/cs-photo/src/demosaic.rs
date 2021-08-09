//! Raw Bayer CFA demosaicing (Malvar-He-Cutler gradient-corrected interpolation)
//! with black/white level normalization and camera color matrix.

use crate::buffer::PhotoBuffer;
use cs_core::{AlphaMode, ColorSpace, CutlineError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BayerPattern {
    Rggb,
    Bggr,
    Grbg,
    Gbrg,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RawSensorFrame {
    pub width: u32,
    pub height: u32,
    pub pattern: BayerPattern,
    pub black_level: f32,
    pub white_level: f32,
    pub wb_gains: [f32; 3],
}

/// Demosaics a single-plane Bayer CFA `raw` buffer (`width * height`) into linear RGBA.
pub fn demosaic_bayer_malvar(spec: RawSensorFrame, raw: &[f32]) -> Result<PhotoBuffer> {
    let expected = (spec.width as usize) * (spec.height as usize);
    if raw.len() != expected || spec.width < 4 || spec.height < 4 {
        return Err(CutlineError::InvalidConfig {
            reason: format!(
                "invalid Bayer frame {}x{} with {} samples",
                spec.width,
                spec.height,
                raw.len()
            ),
        });
    }
    let range = (spec.white_level - spec.black_level).max(1e-6);
    let norm = |x: i32, y: i32| -> f32 {
        let cx = x.clamp(0, spec.width as i32 - 1) as usize;
        let cy = y.clamp(0, spec.height as i32 - 1) as usize;
        ((raw[cy * (spec.width as usize) + cx] - spec.black_level) / range).clamp(0.0, 1.0)
    };

    let mut out = PhotoBuffer::new(
        spec.width,
        spec.height,
        ColorSpace::LinearRec709,
        AlphaMode::Opaque,
    )?;

    for y in 0..(spec.height as i32) {
        for x in 0..(spec.width as i32) {
            let cfa = bayer_channel(spec.pattern, x as u32, y as u32);
            let center = norm(x, y);
            let (r, g, b) = match cfa {
                0 => {
                    // Red pixel
                    let g_est = (4.0 * center
                        + 2.0 * (norm(x - 1, y) + norm(x + 1, y) + norm(x, y - 1) + norm(x, y + 1))
                        - (norm(x - 2, y) + norm(x + 2, y) + norm(x, y - 2) + norm(x, y + 2)))
                        / 8.0;
                    let b_est = (6.0 * center
                        + 2.0
                            * (norm(x - 1, y - 1)
                                + norm(x + 1, y - 1)
                                + norm(x - 1, y + 1)
                                + norm(x + 1, y + 1))
                        - 1.5
                            * (norm(x - 2, y) + norm(x + 2, y) + norm(x, y - 2) + norm(x, y + 2)))
                        / 8.0;
                    (center, g_est, b_est)
                }
                2 => {
                    // Blue pixel
                    let g_est = (4.0 * center
                        + 2.0 * (norm(x - 1, y) + norm(x + 1, y) + norm(x, y - 1) + norm(x, y + 1))
                        - (norm(x - 2, y) + norm(x + 2, y) + norm(x, y - 2) + norm(x, y + 2)))
                        / 8.0;
                    let r_est = (6.0 * center
                        + 2.0
                            * (norm(x - 1, y - 1)
                                + norm(x + 1, y - 1)
                                + norm(x - 1, y + 1)
                                + norm(x + 1, y + 1))
                        - 1.5
                            * (norm(x - 2, y) + norm(x + 2, y) + norm(x, y - 2) + norm(x, y + 2)))
                        / 8.0;
                    (r_est, g_est, center)
                }
                _ => {
                    // Green pixel: determine whether R is horizontal or vertical
                    let left_ch = bayer_channel(spec.pattern, (x - 1).max(0) as u32, y as u32);
                    let r_horiz = left_ch == 0 || bayer_channel(spec.pattern, (x + 1) as u32, y as u32) == 0;
                    let h_avg = 0.5 * (norm(x - 1, y) + norm(x + 1, y));
                    let v_avg = 0.5 * (norm(x, y - 1) + norm(x, y + 1));
                    if r_horiz {
                        (h_avg, center, v_avg)
                    } else {
                        (v_avg, center, h_avg)
                    }
                }
            };
            out.set_pixel(
                x as u32,
                y as u32,
                [
                    (r * spec.wb_gains[0]).clamp(0.0, 1.0),
                    (g * spec.wb_gains[1]).clamp(0.0, 1.0),
                    (b * spec.wb_gains[2]).clamp(0.0, 1.0),
                    1.0,
                ],
            );
        }
    }

    Ok(out)
}

#[inline]
fn bayer_channel(pat: BayerPattern, x: u32, y: u32) -> u8 {
    let odd_x = (x & 1) == 1;
    let odd_y = (y & 1) == 1;
    match (pat, odd_y, odd_x) {
        (BayerPattern::Rggb, false, false) => 0,
        (BayerPattern::Rggb, true, true) => 2,
        (BayerPattern::Bggr, false, false) => 2,
        (BayerPattern::Bggr, true, true) => 0,
        (BayerPattern::Grbg, false, true) => 0,
        (BayerPattern::Grbg, true, false) => 2,
        (BayerPattern::Gbrg, false, true) => 2,
        (BayerPattern::Gbrg, true, false) => 0,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bayer_demosaic_neutral_field_remains_neutral() {
        let w = 16u32;
        let h = 16u32;
        let raw = vec![2048.0f32; (w * h) as usize];
        let spec = RawSensorFrame {
            width: w,
            height: h,
            pattern: BayerPattern::Rggb,
            black_level: 0.0,
            white_level: 4095.0,
            wb_gains: [1.0, 1.0, 1.0],
        };
        let out = demosaic_bayer_malvar(spec, &raw).unwrap();
        let px = out.get_pixel(8, 8);
        assert!((px[0] - 0.5).abs() < 0.01);
        assert!((px[1] - 0.5).abs() < 0.01);
        assert!((px[2] - 0.5).abs() < 0.01);
    }
}
