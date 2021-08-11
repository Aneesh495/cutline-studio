//! Exposure-bracketed HDR fusion (Mertens contrast/saturation/well-exposedness weighting).

use crate::buffer::PhotoBuffer;
use cs_core::{CutlineError, Result};

/// Fuses an aligned stack of exposure-bracketed `PhotoBuffer`s into a single detail-rich HDR composite.
pub fn merge_exposure_brackets(brackets: &[PhotoBuffer]) -> Result<PhotoBuffer> {
    if brackets.is_empty() {
        return Err(CutlineError::InvalidConfig {
            reason: "HDR bracket merge requires at least one frame".into(),
        });
    }
    let w = brackets[0].width;
    let h = brackets[0].height;
    for b in brackets {
        if b.width != w || b.height != h {
            return Err(CutlineError::InvalidConfig {
                reason: "all HDR brackets must have identical dimensions".into(),
            });
        }
    }

    let n = brackets.len();
    let mut weight_maps = vec![vec![0.0f32; (w as usize) * (h as usize)]; n];

    for (k, buf) in brackets.iter().enumerate() {
        for y in 0..h {
            for x in 0..w {
                let p = buf.get_pixel(x, y);
                let lum = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
                // Local Laplacian contrast estimate
                let l = buf.get_pixel(x.saturating_sub(1), y);
                let r = buf.get_pixel((x + 1).min(w - 1), y);
                let u = buf.get_pixel(x, y.saturating_sub(1));
                let d = buf.get_pixel(x, (y + 1).min(h - 1));
                let neighbor_lum = 0.25
                    * ((0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2])
                        + (0.2126 * r[0] + 0.7152 * r[1] + 0.0722 * r[2])
                        + (0.2126 * u[0] + 0.7152 * u[1] + 0.0722 * u[2])
                        + (0.2126 * d[0] + 0.7152 * d[1] + 0.0722 * d[2]));
                let contrast = (lum - neighbor_lum).abs() + 1e-3;

                // Saturation std-dev
                let mean_rgb = (p[0] + p[1] + p[2]) / 3.0;
                let sat = (((p[0] - mean_rgb).powi(2)
                    + (p[1] - mean_rgb).powi(2)
                    + (p[2] - mean_rgb).powi(2))
                    / 3.0)
                    .sqrt()
                    + 1e-3;

                // Well-exposedness Gaussian centered at 0.5
                let sigma2 = 2.0 * 0.2f32.powi(2);
                let exp_w = (-(p[0] - 0.5).powi(2) / sigma2).exp()
                    * (-(p[1] - 0.5).powi(2) / sigma2).exp()
                    * (-(p[2] - 0.5).powi(2) / sigma2).exp()
                    + 1e-4;

                weight_maps[k][(y as usize) * (w as usize) + (x as usize)] =
                    contrast * sat * exp_w;
            }
        }
    }

    let mut out = PhotoBuffer::new(w, h, brackets[0].color_space, brackets[0].alpha_mode)?;
    for y in 0..h {
        for x in 0..w {
            let idx = (y as usize) * (w as usize) + (x as usize);
            let mut w_sum = 0.0f32;
            for wm in &weight_maps {
                w_sum += wm[idx];
            }
            let inv = 1.0 / w_sum.max(1e-7);
            let mut acc = [0.0f32; 4];
            for (k, buf) in brackets.iter().enumerate() {
                let w_norm = weight_maps[k][idx] * inv;
                let p = buf.get_pixel(x, y);
                for c in 0..4 {
                    acc[c] += p[c] * w_norm;
                }
            }
            out.set_pixel(x, y, acc);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn hdr_merge_recovers_dark_and_bright_zones() {
        let mut dark = PhotoBuffer::new(16, 16, ColorSpace::Srgb, AlphaMode::Opaque).unwrap();
        let mut bright = PhotoBuffer::new(16, 16, ColorSpace::Srgb, AlphaMode::Opaque).unwrap();
        for y in 0..16 {
            for x in 0..16 {
                if x < 8 {
                    dark.set_pixel(x, y, [0.5, 0.5, 0.5, 1.0]);
                    bright.set_pixel(x, y, [1.0, 1.0, 1.0, 1.0]);
                } else {
                    dark.set_pixel(x, y, [0.02, 0.02, 0.02, 1.0]);
                    bright.set_pixel(x, y, [0.45, 0.45, 0.45, 1.0]);
                }
            }
        }
        let merged = merge_exposure_brackets(&[dark, bright]).unwrap();
        assert!(merged.get_pixel(2, 8)[0] < 0.85);
        assert!(merged.get_pixel(12, 8)[0] > 0.25);
    }
}
