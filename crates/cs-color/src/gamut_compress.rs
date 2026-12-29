//! ACES Reference Gamut Compression (smooth cyan/yellow/magenta excursion compression
//! protecting negative-channel neon LED clipping before ODT tone mapping).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct GamutCompressConfig {
    /// Core threshold in `[0.5, 0.99]` where compression begins.
    pub threshold: [f32; 3],
    /// Normalized excursion limit `[1.05, 1.8]` mapped cleanly to 1.0 gamut boundary.
    pub limit: [f32; 3],
    /// Smooth roll-off power in `[1.0, 2.5]`.
    pub power: f32,
}

impl Default for GamutCompressConfig {
    fn default() -> Self {
        Self {
            threshold: [0.815, 0.803, 0.880],
            limit: [1.147, 1.264, 1.312],
            power: 1.2,
        }
    }
}

fn compress_channel_distance(dist: f32, thresh: f32, limit: f32, power: f32) -> f32 {
    if dist <= thresh {
        return dist;
    }
    let scale = (limit - thresh) / ((limit - thresh).powf(-power) - 1.0).powf(1.0 / power).max(1e-4);
    let nd = (dist - thresh) / scale.max(1e-4);
    let s = thresh + scale * nd / (1.0 + nd.powf(power)).powf(1.0 / power);
    s.min(1.0)
}

/// Apply smooth achromatic-axis gamut compression to linear RGB triplet, preserving neutral grays identically.
pub fn apply_aces_gamut_compress(rgb: [f32; 3], cfg: GamutCompressConfig) -> [f32; 3] {
    let ach = rgb[0].max(rgb[1]).max(rgb[2]);
    if ach.abs() <= 1e-6 {
        return rgb;
    }
    let mut dist = [
        (ach - rgb[0]) / ach.abs(),
        (ach - rgb[1]) / ach.abs(),
        (ach - rgb[2]) / ach.abs(),
    ];
    for c in 0..3 {
        if dist[c] > 0.0 {
            dist[c] = compress_channel_distance(dist[c], cfg.threshold[c], cfg.limit[c], cfg.power);
        }
    }
    [
        ach - dist[0] * ach.abs(),
        ach - dist[1] * ach.abs(),
        ach - dist[2] * ach.abs(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamut_compress_brings_negative_neon_rgb_inside_positive_gamut() {
        let neon_blue = [-0.24, 0.10, 1.15];
        let out = apply_aces_gamut_compress(neon_blue, GamutCompressConfig::default());
        assert!(out[0] >= -1e-4);
        let gray = [0.42, 0.42, 0.42];
        assert_eq!(apply_aces_gamut_compress(gray, GamutCompressConfig::default()), gray);
    }
}
