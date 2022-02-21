//! Linear-light Mitchell-Netravali / Catmull-Rom bicubic image rescaler
//! preventing dark gamma fringes around high-contrast highlights during thumbnail and proxy scaling.

use cs_color::{eotf_rgb, oetf_rgb};
use cs_core::Result;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BicubicKernel {
    MitchellNetravali,
    CatmullRom,
}

fn cubic_weight(x: f32, b: f32, c: f32) -> f32 {
    let ax = x.abs();
    let x2 = ax * ax;
    let x3 = x2 * ax;
    if ax < 1.0 {
        ((12.0 - 9.0 * b - 6.0 * c) * x3 + (-18.0 + 12.0 * b + 6.0 * c) * x2 + (6.0 - 2.0 * b))
            / 6.0
    } else if ax < 2.0 {
        ((-b - 6.0 * c) * x3
            + (6.0 * b + 30.0 * c) * x2
            + (-12.0 * b - 48.0 * c) * ax
            + (8.0 * b + 24.0 * c))
            / 6.0
    } else {
        0.0
    }
}

/// Resize a `PhotoBuffer` accurately in linearized color space using Mitchell-Netravali or Catmull-Rom filtering.
pub fn resize_bicubic_linear(
    src: &PhotoBuffer,
    dst_width: u32,
    dst_height: u32,
    kernel: BicubicKernel,
) -> Result<PhotoBuffer> {
    let mut dst = PhotoBuffer::new(dst_width, dst_height, src.color_space, src.alpha_mode)?;
    let (b, c) = match kernel {
        BicubicKernel::MitchellNetravali => (1.0 / 3.0, 1.0 / 3.0),
        BicubicKernel::CatmullRom => (0.0, 0.5),
    };

    let scale_x = src.width as f32 / dst_width.max(1) as f32;
    let scale_y = src.height as f32 / dst_height.max(1) as f32;
    let sw = src.width as usize;
    let sh = src.height as usize;

    // Pre-linearize source pixels once
    let mut lin_src = Vec::with_capacity(sw * sh);
    for y in 0..src.height {
        for x in 0..src.width {
            let p = src.get_pixel(x, y);
            let lin = eotf_rgb([p[0], p[1], p[2]], src.color_space);
            lin_src.push([lin[0], lin[1], lin[2], p[3]]);
        }
    }

    for dy in 0..dst_height {
        let sy_f = (dy as f32 + 0.5) * scale_y - 0.5;
        let iy0 = sy_f.floor() as isize;
        for dx in 0..dst_width {
            let sx_f = (dx as f32 + 0.5) * scale_x - 0.5;
            let ix0 = sx_f.floor() as isize;

            let mut acc = [0.0f32; 4];
            let mut w_sum = 0.0f32;
            for ky in -1isize..=2 {
                let wy = cubic_weight(sy_f - (iy0 + ky) as f32, b, c);
                let py = (iy0 + ky).clamp(0, sh as isize - 1) as usize;
                for kx in -1isize..=2 {
                    let wx = cubic_weight(sx_f - (ix0 + kx) as f32, b, c);
                    let w = wx * wy;
                    let px = (ix0 + kx).clamp(0, sw as isize - 1) as usize;
                    let sp = lin_src[py * sw + px];
                    acc[0] += sp[0] * w;
                    acc[1] += sp[1] * w;
                    acc[2] += sp[2] * w;
                    acc[3] += sp[3] * w;
                    w_sum += w;
                }
            }
            let norm = if w_sum.abs() > 1e-6 { 1.0 / w_sum } else { 1.0 };
            let enc = oetf_rgb(
                [
                    (acc[0] * norm).max(0.0),
                    (acc[1] * norm).max(0.0),
                    (acc[2] * norm).max(0.0),
                ],
                dst.color_space,
            );
            dst.set_pixel(dx, dy, [enc[0], enc[1], enc[2], (acc[3] * norm).clamp(0.0, 1.0)]);
        }
    }
    Ok(dst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn bicubic_linear_rescaler_preserves_uniform_tone_and_dimensions() {
        let src = PhotoBuffer::new_filled(16, 16, [0.45, 0.55, 0.65, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let scaled = resize_bicubic_linear(&src, 8, 8, BicubicKernel::CatmullRom).unwrap();
        assert_eq!(scaled.width, 8);
        assert_eq!(scaled.height, 8);
        assert!((scaled.get_pixel(4, 4)[1] - 0.55).abs() < 1e-3);
    }
}
