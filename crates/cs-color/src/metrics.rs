//! Perceptual color accuracy metrics (CIE Lab, Delta-E 76, CIEDE2000) and
//! Porter-Duff / blend-mode alpha compositing semantics.

use crate::matrices::rgb_to_xyz_matrix;
use crate::transfer::eotf_rgb;
use cs_core::{AlphaMode, ColorSpace};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Add,
    Overlay,
    Difference,
}

#[inline]
pub fn premultiply(rgba: [f32; 4], mode: AlphaMode) -> [f32; 4] {
    match mode {
        AlphaMode::Premultiplied => rgba,
        AlphaMode::Opaque => [rgba[0], rgba[1], rgba[2], 1.0],
        AlphaMode::Straight => [
            rgba[0] * rgba[3],
            rgba[1] * rgba[3],
            rgba[2] * rgba[3],
            rgba[3],
        ],
    }
}

#[inline]
pub fn unpremultiply(rgba: [f32; 4], mode: AlphaMode) -> [f32; 4] {
    match mode {
        AlphaMode::Straight => rgba,
        AlphaMode::Opaque => [rgba[0], rgba[1], rgba[2], 1.0],
        AlphaMode::Premultiplied => {
            if rgba[3] <= 1e-6 {
                [0.0, 0.0, 0.0, 0.0]
            } else {
                [
                    rgba[0] / rgba[3],
                    rgba[1] / rgba[3],
                    rgba[2] / rgba[3],
                    rgba[3],
                ]
            }
        }
    }
}

/// Blends `fg` over `bg` in linear premultiplied RGBA space.
#[inline]
pub fn blend_pixel(bg: [f32; 4], fg: [f32; 4], mode: BlendMode, opacity: f32) -> [f32; 4] {
    let op = opacity.clamp(0.0, 1.0);
    let fg_p = [fg[0] * op, fg[1] * op, fg[2] * op, fg[3] * op];
    let fa = fg_p[3].clamp(0.0, 1.0);
    let ba = bg[3].clamp(0.0, 1.0);

    if fa <= 1e-7 {
        return bg;
    }

    let blend_channel = |b: f32, f: f32| -> f32 {
        match mode {
            BlendMode::Normal => f + b * (1.0 - fa),
            BlendMode::Multiply => {
                let bs = if ba > 1e-6 { b / ba } else { 0.0 };
                let fs = f / fa;
                (bs * fs) * fa * ba + f * (1.0 - ba) + b * (1.0 - fa)
            }
            BlendMode::Screen => f + b - f * b,
            BlendMode::Add => f + b,
            BlendMode::Overlay => {
                let bs = if ba > 1e-6 { b / ba } else { 0.0 };
                let fs = f / fa;
                let o = if bs < 0.5 {
                    2.0 * bs * fs
                } else {
                    1.0 - 2.0 * (1.0 - bs) * (1.0 - fs)
                };
                o * fa * ba + f * (1.0 - ba) + b * (1.0 - fa)
            }
            BlendMode::Difference => (f - b).abs() + b * (1.0 - fa) * 0.0,
        }
    };

    if matches!(mode, BlendMode::Difference) {
        let bs = [
            if ba > 1e-6 { bg[0] / ba } else { 0.0 },
            if ba > 1e-6 { bg[1] / ba } else { 0.0 },
            if ba > 1e-6 { bg[2] / ba } else { 0.0 },
        ];
        let fs = [fg_p[0] / fa, fg_p[1] / fa, fg_p[2] / fa];
        return [
            (bs[0] - fs[0]).abs() * fa * ba + fg_p[0] * (1.0 - ba) + bg[0] * (1.0 - fa),
            (bs[1] - fs[1]).abs() * fa * ba + fg_p[1] * (1.0 - ba) + bg[1] * (1.0 - fa),
            (bs[2] - fs[2]).abs() * fa * ba + fg_p[2] * (1.0 - ba) + bg[2] * (1.0 - fa),
            fa + ba * (1.0 - fa),
        ];
    }

    [
        blend_channel(bg[0], fg_p[0]),
        blend_channel(bg[1], fg_p[1]),
        blend_channel(bg[2], fg_p[2]),
        (fa + ba * (1.0 - fa)).clamp(0.0, 1.0),
    ]
}

/// Converts encoded RGB in `space` to CIE L*a*b* (D65 reference white).
pub fn rgb_to_lab(rgb: [f32; 3], space: ColorSpace) -> [f32; 3] {
    let lin = eotf_rgb(rgb, space);
    let xyz = rgb_to_xyz_matrix(space).mul_vec(lin);
    // D65 reference white
    let xr = xyz[0] / 0.95047;
    let yr = xyz[1] / 1.00000;
    let zr = xyz[2] / 1.08883;

    let f = |t: f32| -> f32 {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let fx = f(xr);
    let fy = f(yr);
    let fz = f(zr);

    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

pub fn delta_e_76(lab1: [f32; 3], lab2: [f32; 3]) -> f32 {
    let dl = lab1[0] - lab2[0];
    let da = lab1[1] - lab2[1];
    let db = lab1[2] - lab2[2];
    (dl * dl + da * da + db * db).sqrt()
}

/// Perceptual CIEDE2000 color difference between two CIE Lab colors.
pub fn ciede2000(lab1: [f32; 3], lab2: [f32; 3]) -> f32 {
    let (l1, a1, b1) = (lab1[0] as f64, lab1[1] as f64, lab1[2] as f64);
    let (l2, a2, b2) = (lab2[0] as f64, lab2[1] as f64, lab2[2] as f64);

    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let c_bar = 0.5 * (c1 + c2);
    let c_bar7 = c_bar.powi(7);
    let g = 0.5 * (1.0 - (c_bar7 / (c_bar7 + 25.0_f64.powi(7))).sqrt());

    let a1_p = (1.0 + g) * a1;
    let a2_p = (1.0 + g) * a2;
    let c1_p = (a1_p * a1_p + b1 * b1).sqrt();
    let c2_p = (a2_p * a2_p + b2 * b2).sqrt();

    let h_prime = |b: f64, a_p: f64| -> f64 {
        if b == 0.0 && a_p == 0.0 {
            0.0
        } else {
            b.atan2(a_p).to_degrees().rem_euclid(360.0)
        }
    };
    let h1_p = h_prime(b1, a1_p);
    let h2_p = h_prime(b2, a2_p);

    let dl_p = l2 - l1;
    let dc_p = c2_p - c1_p;
    let dh_p = if c1_p * c2_p == 0.0 {
        0.0
    } else {
        let diff = h2_p - h1_p;
        if diff.abs() <= 180.0 {
            diff
        } else if diff > 180.0 {
            diff - 360.0
        } else {
            diff + 360.0
        }
    };
    let big_dh_p = 2.0 * (c1_p * c2_p).sqrt() * (dh_p.to_radians() / 2.0).sin();

    let l_bar_p = 0.5 * (l1 + l2);
    let c_bar_p = 0.5 * (c1_p + c2_p);
    let h_bar_p = if c1_p * c2_p == 0.0 {
        h1_p + h2_p
    } else if (h1_p - h2_p).abs() <= 180.0 {
        0.5 * (h1_p + h2_p)
    } else if (h1_p + h2_p) < 360.0 {
        0.5 * (h1_p + h2_p + 360.0)
    } else {
        0.5 * (h1_p + h2_p - 360.0)
    };

    let t = 1.0
        - 0.17 * (h_bar_p - 30.0).to_radians().cos()
        + 0.24 * (2.0 * h_bar_p).to_radians().cos()
        + 0.32 * (3.0 * h_bar_p + 6.0).to_radians().cos()
        - 0.20 * (4.0 * h_bar_p - 63.0).to_radians().cos();

    let d_theta = 30.0 * (-(((h_bar_p - 275.0) / 25.0).powi(2))).exp();
    let c_bar_p7 = c_bar_p.powi(7);
    let rc = 2.0 * (c_bar_p7 / (c_bar_p7 + 25.0_f64.powi(7))).sqrt();

    let l_term = (l_bar_p - 50.0).powi(2);
    let sl = 1.0 + (0.015 * l_term) / (20.0 + l_term).sqrt();
    let sc = 1.0 + 0.045 * c_bar_p;
    let sh = 1.0 + 0.015 * c_bar_p * t;
    let rt = -(2.0 * d_theta).to_radians().sin() * rc;

    let dl = dl_p / sl;
    let dc = dc_p / sc;
    let dh = big_dh_p / sh;

    (dl * dl + dc * dc + dh * dh + rt * dc * dh).sqrt() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ciede2000_identity_is_zero() {
        let lab = rgb_to_lab([0.5, 0.3, 0.8], ColorSpace::Srgb);
        assert!(ciede2000(lab, lab) < 1e-5);
    }
}
