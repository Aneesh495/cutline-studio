//! Perceptual OKLab / OKLCH color space conversions and chroma/lightness curves.

use cs_color::{eotf_rgb, oetf_rgb};
use cs_core::ColorSpace;

/// Converts linear Rec.709 / sRGB `[0, 1]` RGB to perceptual OKLab `(L, a, b)`.
#[inline]
pub fn linear_srgb_to_oklab(rgb: [f32; 3]) -> [f32; 3] {
    let l = 0.41222147 * rgb[0] + 0.53633254 * rgb[1] + 0.05144599 * rgb[2];
    let m = 0.21190350 * rgb[0] + 0.68069955 * rgb[1] + 0.10739696 * rgb[2];
    let s = 0.08830246 * rgb[0] + 0.28171884 * rgb[1] + 0.62997870 * rgb[2];

    let l_ = l.max(0.0).cbrt();
    let m_ = m.max(0.0).cbrt();
    let s_ = s.max(0.0).cbrt();

    [
        0.21045426 * l_ + 0.79361779 * m_ - 0.00407205 * s_,
        1.97799850 * l_ - 2.42859220 * m_ + 0.45059371 * s_,
        0.02590404 * l_ + 0.78277177 * m_ - 0.80867577 * s_,
    ]
}

/// Converts OKLab `(L, a, b)` back to linear sRGB.
#[inline]
pub fn oklab_to_linear_srgb(lab: [f32; 3]) -> [f32; 3] {
    let l_ = lab[0] + 0.39633778 * lab[1] + 0.21580376 * lab[2];
    let m_ = lab[0] - 0.10556135 * lab[1] - 0.06385417 * lab[2];
    let s_ = lab[0] - 0.08948418 * lab[1] - 1.29148555 * lab[2];

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    [
        (4.07674166 * l - 3.30771159 * m + 0.23096993 * s).max(0.0),
        (-1.26843800 * l + 2.60975740 * m - 0.34131940 * s).max(0.0),
        (-0.00419609 * l - 0.70341861 * m + 1.70761470 * s).max(0.0),
    ]
}

/// Applies perceptual OKLCH lightness/chroma/hue adjustments without skewing hues.
pub fn adjust_oklch_pixel(
    srgb: [f32; 3],
    lightness_shift: f32,
    chroma_scale: f32,
    hue_rotate_deg: f32,
) -> [f32; 3] {
    let lin = eotf_rgb(srgb, ColorSpace::Srgb);
    let lab = linear_srgb_to_oklab(lin);
    let rad = hue_rotate_deg.to_radians();
    let cos_h = rad.cos();
    let sin_h = rad.sin();
    let a = (lab[1] * cos_h - lab[2] * sin_h) * chroma_scale.max(0.0);
    let b = (lab[1] * sin_h + lab[2] * cos_h) * chroma_scale.max(0.0);
    let l = (lab[0] + lightness_shift).clamp(0.0, 1.0);
    let out_lin = oklab_to_linear_srgb([l, a, b]);
    let enc = oetf_rgb(out_lin, ColorSpace::Srgb);
    [
        enc[0].clamp(0.0, 1.0),
        enc[1].clamp(0.0, 1.0),
        enc[2].clamp(0.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_roundtrip_accurate() {
        let rgb = [0.35, 0.62, 0.18];
        let lab = linear_srgb_to_oklab(rgb);
        let back = oklab_to_linear_srgb(lab);
        for c in 0..3 {
            assert!((back[c] - rgb[c]).abs() < 1e-4);
        }
    }
}
