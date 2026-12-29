//! Chroma Keyer (with spill suppression) and Luma Keyer matte extraction.

use cs_color::rgb_to_hsl;
use cs_core::{AlphaMode, Result};
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChromaKeyParams {
    /// Target key hue in degrees (`120.0` for green screen, `240.0` for blue screen).
    pub key_hue_deg: f32,
    pub hue_tolerance_deg: f32,
    pub softness: f32,
    pub min_saturation: f32,
    pub spill_suppression: f32,
}

impl Default for ChromaKeyParams {
    fn default() -> Self {
        Self {
            key_hue_deg: 120.0,
            hue_tolerance_deg: 28.0,
            softness: 12.0,
            min_saturation: 0.20,
            spill_suppression: 0.85,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LumaKeyParams {
    pub low_threshold: f32,
    pub high_threshold: f32,
    pub softness: f32,
    pub invert: bool,
}

impl Default for LumaKeyParams {
    fn default() -> Self {
        Self {
            low_threshold: 0.08,
            high_threshold: 0.92,
            softness: 0.05,
            invert: false,
        }
    }
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Extracts an alpha matte for green/blue screen footage and suppresses color spill on edges.
pub fn apply_chroma_key(src: &PhotoBuffer, params: ChromaKeyParams) -> Result<PhotoBuffer> {
    let mut out = src.clone();
    out.alpha_mode = AlphaMode::Straight;
    let tol = params.hue_tolerance_deg.max(1.0);
    let soft = params.softness.max(0.5);
    let is_green_screen = (params.key_hue_deg - 120.0).abs() < 60.0;

    for y in 0..src.height {
        for x in 0..src.width {
            let p = src.get_pixel(x, y);
            let (h, s, _l) = rgb_to_hsl([p[0], p[1], p[2]]);
            let mut diff = (h - params.key_hue_deg).abs();
            if diff > 180.0 {
                diff = 360.0 - diff;
            }
            let hue_alpha = smoothstep(tol, tol + soft, diff);
            let sat_guard = 1.0 - smoothstep(params.min_saturation * 0.5, params.min_saturation, s);
            let alpha = (hue_alpha.max(sat_guard) * p[3]).clamp(0.0, 1.0);

            // Spill suppression clamps green (or blue) to average of other two channels
            let mut r = p[0];
            let mut g = p[1];
            let mut b = p[2];
            let sp = params.spill_suppression.clamp(0.0, 1.0);
            if sp > 1e-4 {
                if is_green_screen {
                    let limit = 0.5 * (r + b);
                    if g > limit {
                        g = g * (1.0 - sp) + limit * sp;
                    }
                } else {
                    let limit = 0.5 * (r + g);
                    if b > limit {
                        b = b * (1.0 - sp) + limit * sp;
                    }
                }
            }
            out.set_pixel(x, y, [r, g, b, alpha]);
            let _ = &mut r;
        }
    }
    Ok(out)
}

pub fn apply_luma_key(src: &PhotoBuffer, params: LumaKeyParams) -> Result<PhotoBuffer> {
    let mut out = src.clone();
    out.alpha_mode = AlphaMode::Straight;
    let soft = params.softness.max(0.002);
    for y in 0..src.height {
        for x in 0..src.width {
            let p = src.get_pixel(x, y);
            let lum = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
            let low_a = smoothstep(params.low_threshold - soft, params.low_threshold + soft, lum);
            let high_a = 1.0 - smoothstep(params.high_threshold - soft, params.high_threshold + soft, lum);
            let mut a = (low_a * high_a).clamp(0.0, 1.0);
            if params.invert {
                a = 1.0 - a;
            }
            out.set_pixel(x, y, [p[0], p[1], p[2], p[3] * a]);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::ColorSpace;

    #[test]
    fn chroma_key_transparents_green_keeps_skin_foreground() {
        let mut buf = PhotoBuffer::new(16, 16, ColorSpace::Srgb, AlphaMode::Opaque).unwrap();
        for y in 0..16 {
            for x in 0..16 {
                if x < 8 {
                    buf.set_pixel(x, y, [0.05, 0.92, 0.12, 1.0]); // Green screen
                } else {
                    buf.set_pixel(x, y, [0.85, 0.55, 0.42, 1.0]); // Warm skin tone
                }
            }
        }
        let keyed = apply_chroma_key(&buf, ChromaKeyParams::default()).unwrap();
        assert!(keyed.get_pixel(2, 8)[3] < 0.05);
        assert!(keyed.get_pixel(12, 8)[3] > 0.95);
    }
}
