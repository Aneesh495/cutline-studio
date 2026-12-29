//! Shot-to-shot Reinhard / mean-variance linear RGB histogram color matching solver.

use crate::buffer::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ChannelStats {
    pub mean: [f32; 3],
    pub std_dev: [f32; 3],
}

/// Compute per-channel RGB mean and standard deviation for shot color matching.
pub fn compute_channel_stats(img: &PhotoBuffer) -> ChannelStats {
    let n = (img.width as usize * img.height as usize).max(1) as f64;
    let mut sum = [0.0f64; 3];
    let mut sum_sq = [0.0f64; 3];

    for y in 0..img.height {
        for x in 0..img.width {
            let p = img.get_pixel(x, y);
            for c in 0..3 {
                let v = p[c] as f64;
                sum[c] += v;
                sum_sq[c] += v * v;
            }
        }
    }
    let mut mean = [0.0f32; 3];
    let mut std_dev = [0.0f32; 3];
    for c in 0..3 {
        let m = sum[c] / n;
        let var = (sum_sq[c] / n - m * m).max(1e-6);
        mean[c] = m as f32;
        std_dev[c] = var.sqrt() as f32;
    }
    ChannelStats { mean, std_dev }
}

/// Transfer `reference` shot color distribution onto `target` with blend `strength in [0, 1]`.
pub fn match_shot_color_statistics(
    target: &PhotoBuffer,
    reference: &PhotoBuffer,
    strength: f32,
) -> PhotoBuffer {
    let src_st = compute_channel_stats(target);
    let ref_st = compute_channel_stats(reference);
    let mix_t = strength.clamp(0.0, 1.0);
    let mut out = target.clone();

    for y in 0..target.height {
        for x in 0..target.width {
            let px = target.get_pixel(x, y);
            let mut res = [0.0f32; 4];
            for c in 0..3 {
                let matched = ((px[c] - src_st.mean[c]) / src_st.std_dev[c].max(1e-4))
                    * ref_st.std_dev[c]
                    + ref_st.mean[c];
                res[c] = (px[c] * (1.0 - mix_t) + matched * mix_t).max(0.0);
            }
            res[3] = px[3];
            out.set_pixel(x, y, res);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn shot_color_match_aligns_target_mean_toward_reference() {
        let ref_img = PhotoBuffer::new_filled(16, 16, [0.75, 0.55, 0.35, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let dark_img = PhotoBuffer::new_filled(16, 16, [0.25, 0.25, 0.25, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let matched = match_shot_color_statistics(&dark_img, &ref_img, 1.0);
        let m = matched.get_pixel(8, 8);
        assert!((m[0] - 0.75).abs() < 1e-3);
        assert!((m[1] - 0.55).abs() < 1e-3);
    }
}
