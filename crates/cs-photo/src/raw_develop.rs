//! Camera RAW develop tools: highlight recovery, split toning, and dark-channel atmospheric dehaze.

use crate::buffer::PhotoBuffer;
use cs_color::hsl_to_rgb;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SplitToneParams {
    pub shadow_hue_deg: f32,
    pub shadow_sat: f32,
    pub highlight_hue_deg: f32,
    pub highlight_sat: f32,
    /// Balance in `[-1.0, 1.0]`.
    pub balance: f32,
}

impl Default for SplitToneParams {
    fn default() -> Self {
        Self {
            shadow_hue_deg: 210.0,
            shadow_sat: 0.0,
            highlight_hue_deg: 42.0,
            highlight_sat: 0.0,
            balance: 0.0,
        }
    }
}

/// Applies photographic Split Toning to shadow and highlight luminance ranges.
pub fn apply_split_toning(buf: &mut PhotoBuffer, params: SplitToneParams) {
    if params.shadow_sat <= 1e-4 && params.highlight_sat <= 1e-4 {
        return;
    }
    let sh_rgb = hsl_to_rgb(params.shadow_hue_deg, 1.0, 0.5);
    let hi_rgb = hsl_to_rgb(params.highlight_hue_deg, 1.0, 0.5);
    let pivot = (0.5 - params.balance * 0.25).clamp(0.15, 0.85);

    for px in buf.data.chunks_exact_mut(4) {
        let lum = 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
        if lum < pivot && params.shadow_sat > 1e-4 {
            let w = ((pivot - lum) / pivot) * params.shadow_sat.clamp(0.0, 1.0) * 0.35;
            for c in 0..3 {
                px[c] = (px[c] * (1.0 - w) + sh_rgb[c] * w).clamp(0.0, 1.0);
            }
        } else if lum >= pivot && params.highlight_sat > 1e-4 {
            let w = ((lum - pivot) / (1.0 - pivot).max(1e-4))
                * params.highlight_sat.clamp(0.0, 1.0)
                * 0.35;
            for c in 0..3 {
                px[c] = (px[c] * (1.0 - w) + hi_rgb[c] * w).clamp(0.0, 1.0);
            }
        }
    }
}

/// Dark-channel atmospheric haze removal (`strength in [0.0, 1.0]`).
pub fn apply_dehaze(src: &PhotoBuffer, strength: f32) -> PhotoBuffer {
    let s = strength.clamp(0.0, 0.95);
    if s <= 1e-4 {
        return src.clone();
    }
    // Estimate atmospheric airlight from brightest 1% dark-channel pixels
    let mut max_air = [0.85f32, 0.85, 0.85];
    let mut brightest = 0.0f32;
    for px in src.data.chunks_exact(4) {
        let dc = px[0].min(px[1]).min(px[2]);
        if dc > brightest {
            brightest = dc;
            max_air = [px[0].max(0.5), px[1].max(0.5), px[2].max(0.5)];
        }
    }

    let mut out = src.clone();
    for px in out.data.chunks_exact_mut(4) {
        let dark = (px[0] / max_air[0])
            .min(px[1] / max_air[1])
            .min(px[2] / max_air[2]);
        let transmission = (1.0 - s * dark).clamp(0.25, 1.0);
        for c in 0..3 {
            px[c] = (((px[c] - max_air[c]) / transmission) + max_air[c]).clamp(0.0, 1.0);
        }
    }
    out
}

/// Reconstructs partially clipped highlights by extrapolating unclipped color channels.
pub fn recover_clipped_highlights(buf: &mut PhotoBuffer, clip_threshold: f32) {
    let thr = clip_threshold.clamp(0.75, 0.99);
    for px in buf.data.chunks_exact_mut(4) {
        let max_c = px[0].max(px[1]).max(px[2]);
        let min_c = px[0].min(px[1]).min(px[2]);
        if max_c > thr && min_c < thr {
            // Pull clipped channels smoothly toward neutral white roll-off
            let blend = ((max_c - thr) / (1.0 - thr).max(1e-4)).clamp(0.0, 1.0);
            let avg = (px[0] + px[1] + px[2]) / 3.0;
            for c in 0..3 {
                px[c] = (px[c] * (1.0 - blend * 0.6) + avg * (blend * 0.6)).clamp(0.0, 1.0);
            }
        }
    }
}
