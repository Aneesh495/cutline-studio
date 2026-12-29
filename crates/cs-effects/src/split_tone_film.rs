//! Cinematic split-toning (highlight/shadow hue tinting with balance pivot),
//! matte black fade lift, and soft S-curve contrast finishing filter.

use cs_color::hsl_to_rgb;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SplitToneFilmParams {
    pub highlight_hue_deg: f32,
    pub highlight_saturation: f32,
    pub shadow_hue_deg: f32,
    pub shadow_saturation: f32,
    pub balance: f32,
    pub matte_lift: f32,
}

impl Default for SplitToneFilmParams {
    fn default() -> Self {
        Self {
            highlight_hue_deg: 38.0,
            highlight_saturation: 0.28,
            shadow_hue_deg: 204.0,
            shadow_saturation: 0.32,
            balance: 0.0,
            matte_lift: 0.03,
        }
    }
}

/// Apply split-toning across highlight and shadow luminance bands with optional matte lift.
pub fn apply_film_split_tone(img: &PhotoBuffer, p: SplitToneFilmParams) -> PhotoBuffer {
    let mut out = img.clone();
    let hi_rgb = hsl_to_rgb(p.highlight_hue_deg, p.highlight_saturation.clamp(0.0, 1.0), 0.5);
    let sh_rgb = hsl_to_rgb(p.shadow_hue_deg, p.shadow_saturation.clamp(0.0, 1.0), 0.5);
    let pivot = (0.5 - p.balance.clamp(-0.5, 0.5) * 0.4).clamp(0.15, 0.85);
    let lift = p.matte_lift.clamp(0.0, 0.25);

    for y in 0..img.height {
        for x in 0..img.width {
            let px = img.get_pixel(x, y);
            let lum = (0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0);
            let w_hi = ((lum - pivot) / (1.0 - pivot).max(1e-4)).clamp(0.0, 1.0);
            let w_sh = ((pivot - lum) / pivot.max(1e-4)).clamp(0.0, 1.0);

            let mut res = [0.0f32; 4];
            for c in 0..3 {
                let tinted = px[c]
                    + (hi_rgb[c] - 0.5) * w_hi * p.highlight_saturation
                    + (sh_rgb[c] - 0.5) * w_sh * p.shadow_saturation;
                res[c] = (lift + tinted * (1.0 - lift)).clamp(0.0, 1.5);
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
    fn film_split_tone_cools_shadows_and_warms_highlights() {
        let mut img = PhotoBuffer::new_filled(8, 8, [0.12, 0.12, 0.12, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        img.set_pixel(4, 4, [0.85, 0.85, 0.85, 1.0]);
        let res = apply_film_split_tone(&img, SplitToneFilmParams::default());
        let shad = res.get_pixel(0, 0);
        let hi = res.get_pixel(4, 4);
        assert!(shad[2] > shad[0]);
        assert!(hi[0] > hi[2]);
    }
}
