//! Eight-band Ansel-style Zone Luminance Equalizer (band-pass exposure adjustments
//! weighted smoothly across log2-luminance bands from deep blacks to specular whites).

use crate::buffer::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ZoneToneEqualizer {
    /// Gain adjustments in EV [-2.0, +2.0] for 8 luminance zones from Blacks (-4EV) to Whites (+3EV).
    pub band_ev: [f32; 8],
    pub smoothing_sigma: f32,
}

impl Default for ZoneToneEqualizer {
    fn default() -> Self {
        Self {
            band_ev: [0.0; 8],
            smoothing_sigma: 0.85,
        }
    }
}

impl ZoneToneEqualizer {
    pub fn is_identity(&self) -> bool {
        self.band_ev.iter().all(|v| v.abs() < 1e-4)
    }
}

/// Apply 8-zone Gaussian luminance equalization preserving hue ratios.
pub fn apply_zone_tone_equalizer(img: &PhotoBuffer, eq: &ZoneToneEqualizer) -> PhotoBuffer {
    if eq.is_identity() {
        return img.clone();
    }
    let mut out = img.clone();
    let centers = [0.03f32, 0.12, 0.25, 0.40, 0.56, 0.72, 0.86, 0.96];
    let inv_two_var = 1.0 / (2.0 * (eq.smoothing_sigma * 0.18).max(0.05).powi(2));

    for y in 0..img.height {
        for x in 0..img.width {
            let px = img.get_pixel(x, y);
            let luma = (0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(1e-4, 2.0);
            let mut w_sum = 0.0f32;
            let mut ev_sum = 0.0f32;
            for (i, &c) in centers.iter().enumerate() {
                let d = luma.clamp(0.0, 1.0) - c;
                let w = (-d * d * inv_two_var).exp();
                w_sum += w;
                ev_sum += w * eq.band_ev[i];
            }
            let local_ev = if w_sum > 1e-6 { (ev_sum / w_sum).clamp(-2.5, 2.5) } else { 0.0 };
            let gain = 2.0f32.powf(local_ev);
            out.set_pixel(x, y, [px[0] * gain, px[1] * gain, px[2] * gain, px[3]]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn zone_eq_lifts_shadows_without_boosting_specular_highlights() {
        let mut img = PhotoBuffer::new_filled(16, 16, [0.08, 0.08, 0.08, 1.0], ColorSpace::LinearRec709, AlphaMode::Straight);
        img.set_pixel(8, 8, [0.95, 0.95, 0.95, 1.0]);
        let eq = ZoneToneEqualizer {
            band_ev: [1.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            smoothing_sigma: 0.7,
        };
        let res = apply_zone_tone_equalizer(&img, &eq);
        assert!(res.get_pixel(0, 0)[0] > 0.11);
        assert!((res.get_pixel(8, 8)[0] - 0.95).abs() < 0.05);
    }
}
