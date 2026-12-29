//! Deterministic k-means dominant color swatch extractor with CIEDE2000 perceptual cluster merge.

use crate::metrics::{ciede2000, rgb_to_lab};
use cs_core::ColorSpace;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorSwatch {
    pub rgb_srgb: [f32; 3],
    pub hex: String,
    pub weight: f32,
}

fn srgb_to_hex(rgb: [f32; 3]) -> String {
    let r = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Extract up to `k` representative swatches from sRGB pixel triplets, merging perceptually close
/// clusters within `min_delta_e`.
pub fn extract_dominant_palette(pixels_srgb: &[[f32; 3]], k: usize, min_delta_e: f32) -> Vec<ColorSwatch> {
    if pixels_srgb.is_empty() || k == 0 {
        return Vec::new();
    }
    let k = k.clamp(1, 16).min(pixels_srgb.len());
    // Deterministic furthest-point seeding so repeating/alternating pixels still yield distinct seeds.
    let seed_step = (pixels_srgb.len() / 512).max(1);
    let mut centroids: Vec<[f32; 3]> = vec![pixels_srgb[0]];
    while centroids.len() < k {
        let mut best_pt = pixels_srgb[0];
        let mut best_dist = -1.0f32;
        for &px in pixels_srgb.iter().step_by(seed_step) {
            let min_d = centroids
                .iter()
                .map(|&c| (px[0] - c[0]).powi(2) + (px[1] - c[1]).powi(2) + (px[2] - c[2]).powi(2))
                .fold(f32::MAX, f32::min);
            if min_d > best_dist {
                best_dist = min_d;
                best_pt = px;
            }
        }
        centroids.push(best_pt);
    }
    let mut counts = vec![0usize; k];

    for _iter in 0..8 {
        let mut sums = vec![[0.0f64; 3]; k];
        counts.fill(0);
        for &px in pixels_srgb {
            let mut best_c = 0usize;
            let mut best_d = f32::MAX;
            for (ci, &c) in centroids.iter().enumerate() {
                let d = (px[0] - c[0]).powi(2) + (px[1] - c[1]).powi(2) + (px[2] - c[2]).powi(2);
                if d < best_d {
                    best_d = d;
                    best_c = ci;
                }
            }
            sums[best_c][0] += px[0] as f64;
            sums[best_c][1] += px[1] as f64;
            sums[best_c][2] += px[2] as f64;
            counts[best_c] += 1;
        }
        for ci in 0..k {
            if counts[ci] > 0 {
                let n = counts[ci] as f64;
                centroids[ci] = [
                    (sums[ci][0] / n) as f32,
                    (sums[ci][1] / n) as f32,
                    (sums[ci][2] / n) as f32,
                ];
            }
        }
    }

    let total = counts.iter().sum::<usize>().max(1) as f32;
    let mut raw: Vec<([f32; 3], f32)> = centroids
        .into_iter()
        .zip(counts)
        .filter(|(_, c)| *c > 0)
        .map(|(rgb, c)| (rgb, c as f32 / total))
        .collect();
    raw.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut merged: Vec<([f32; 3], f32)> = Vec::new();
    for (rgb, w) in raw {
        let lab = rgb_to_lab(rgb, ColorSpace::Srgb);
        if let Some(existing) = merged.iter_mut().find(|(m_rgb, _)| {
            ciede2000(rgb_to_lab(*m_rgb, ColorSpace::Srgb), lab) < min_delta_e
        }) {
            let w_sum = existing.1 + w;
            for c in 0..3 {
                existing.0[c] = (existing.0[c] * existing.1 + rgb[c] * w) / w_sum;
            }
            existing.1 = w_sum;
        } else {
            merged.push((rgb, w));
        }
    }

    merged
        .into_iter()
        .map(|(rgb_srgb, weight)| ColorSwatch {
            hex: srgb_to_hex(rgb_srgb),
            rgb_srgb,
            weight,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_extractor_separates_primary_colors() {
        let mut pts = Vec::new();
        for _ in 0..100 {
            pts.push([0.9, 0.1, 0.1]);
            pts.push([0.1, 0.2, 0.9]);
        }
        let swatches = extract_dominant_palette(&pts, 4, 8.0);
        assert_eq!(swatches.len(), 2);
        assert!((swatches[0].weight + swatches[1].weight - 1.0).abs() < 1e-4);
    }
}
