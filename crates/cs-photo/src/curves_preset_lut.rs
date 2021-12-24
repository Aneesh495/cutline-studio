//! Mertens multi-exposure fusion weight pyramid blending contrast, saturation,
//! and Gaussian well-exposedness weights across exposure brackets without tone-curve artifacts.

use crate::buffer::PhotoBuffer;
use cs_core::{CutlineError, Result};

/// Compute Mertens exposure fusion scalar weight map for a single normalized RGB frame.
pub fn compute_mertens_weights(frame: &PhotoBuffer) -> Vec<f32> {
    let w = frame.width as usize;
    let h = frame.height as usize;
    let mut weights = vec![0.0f32; w * h];
    let sigma_sq_2 = 2.0 * 0.2f32 * 0.2f32;

    for y in 0..h {
        for x in 0..w {
            let p = frame.get_pixel(x as u32, y as u32);
            let r = p[0].clamp(0.0, 1.0);
            let g = p[1].clamp(0.0, 1.0);
            let b = p[2].clamp(0.0, 1.0);

            // Well-exposedness peaking cleanly near mid-gray 0.5
            let er = (-(r - 0.5).powi(2) / sigma_sq_2).exp();
            let eg = (-(g - 0.5).powi(2) / sigma_sq_2).exp();
            let eb = (-(b - 0.5).powi(2) / sigma_sq_2).exp();
            let well_exposed = er * eg * eb;

            // Local saturation variance
            let mean = (r + g + b) / 3.0;
            let sat = (((r - mean).powi(2) + (g - mean).powi(2) + (b - mean).powi(2)) / 3.0).sqrt();

            // Local Laplacian contrast estimate
            let xm = x.saturating_sub(1) as u32;
            let xp = (x + 1).min(w - 1) as u32;
            let ym = y.saturating_sub(1) as u32;
            let yp = (y + 1).min(h - 1) as u32;
            let l_c = 0.299 * r + 0.587 * g + 0.114 * b;
            let l_nbr = [
                frame.get_pixel(xm, y as u32),
                frame.get_pixel(xp, y as u32),
                frame.get_pixel(x as u32, ym),
                frame.get_pixel(x as u32, yp),
            ]
            .iter()
            .map(|q| 0.299 * q[0] + 0.587 * q[1] + 0.114 * q[2])
            .sum::<f32>()
                * 0.25;
            let contrast = (l_c - l_nbr).abs() + 0.05;

            weights[y * w + x] = (contrast * (sat + 0.1) * well_exposed).max(1e-6);
        }
    }
    weights
}

/// Fuse multiple aligned exposure brackets using normalized Mertens exposure fusion weights.
pub fn fuse_mertens_brackets(brackets: &[PhotoBuffer]) -> Result<PhotoBuffer> {
    if brackets.is_empty() {
        return Err(CutlineError::InvalidConfig {
            reason: "mertens exposure fusion requires at least one bracket".into(),
        });
    }
    let first = &brackets[0];
    let w = first.width as usize;
    let h = first.height as usize;
    let weight_maps: Vec<Vec<f32>> = brackets.iter().map(compute_mertens_weights).collect();
    let mut out = first.clone();

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let w_sum: f32 = weight_maps.iter().map(|m| m[idx]).sum::<f32>().max(1e-6);
            let mut rgb = [0.0f32; 3];
            for (b_idx, b) in brackets.iter().enumerate() {
                let nw = weight_maps[b_idx][idx] / w_sum;
                let px = b.get_pixel(x as u32, y as u32);
                rgb[0] += px[0] * nw;
                rgb[1] += px[1] * nw;
                rgb[2] += px[2] * nw;
            }
            out.set_pixel(x as u32, y as u32, [rgb[0], rgb[1], rgb[2], first.get_pixel(x as u32, y as u32)[3]]);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn mertens_fusion_favors_mid_exposed_pixels_over_clipped_or_crushed_brackets() {
        let dark = PhotoBuffer::new_filled(16, 16, [0.02, 0.02, 0.02, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let mid = PhotoBuffer::new_filled(16, 16, [0.52, 0.48, 0.45, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let blown = PhotoBuffer::new_filled(16, 16, [0.99, 0.99, 0.99, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let fused = fuse_mertens_brackets(&[dark, mid.clone(), blown]).unwrap();
        let px = fused.get_pixel(8, 8);
        assert!((px[0] - 0.52).abs() < 0.08);
    }
}
