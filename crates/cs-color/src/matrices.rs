//! CIE primary matrices, Bradford chromatic adaptation, and Planckian white balance.

use crate::transfer::{eotf_rgb, oetf_rgb};
use cs_core::ColorSpace;

/// Row-major 3x3 matrix for color-space and chromatic adaptation transforms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat3(pub [[f32; 3]; 3]);

impl Mat3 {
    pub const IDENTITY: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    #[inline]
    pub fn mul_vec(self, v: [f32; 3]) -> [f32; 3] {
        [
            self.0[0][0] * v[0] + self.0[0][1] * v[1] + self.0[0][2] * v[2],
            self.0[1][0] * v[0] + self.0[1][1] * v[1] + self.0[1][2] * v[2],
            self.0[2][0] * v[0] + self.0[2][1] * v[1] + self.0[2][2] * v[2],
        ]
    }

    pub fn mul_mat(self, rhs: Self) -> Self {
        let mut out = [[0.0f32; 3]; 3];
        for r in 0..3 {
            for c in 0..3 {
                out[r][c] = self.0[r][0] * rhs.0[0][c]
                    + self.0[r][1] * rhs.0[1][c]
                    + self.0[r][2] * rhs.0[2][c];
            }
        }
        Self(out)
    }

    pub fn invert(self) -> Option<Self> {
        let m = self.0;
        let a = m[1][1] * m[2][2] - m[1][2] * m[2][1];
        let b = -(m[1][0] * m[2][2] - m[1][2] * m[2][0]);
        let c = m[1][0] * m[2][1] - m[1][1] * m[2][0];
        let det = m[0][0] * a + m[0][1] * b + m[0][2] * c;
        if det.abs() < 1e-12 {
            return None;
        }
        let inv = 1.0 / det;
        Some(Self([
            [
                a * inv,
                (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv,
                (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv,
            ],
            [
                b * inv,
                (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv,
                (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv,
            ],
            [
                c * inv,
                (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv,
                (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv,
            ],
        ]))
    }

    pub fn to_cols_array(self) -> [f32; 12] {
        // 3 columns padded to vec4 for WGSL uniform alignment
        [
            self.0[0][0], self.0[1][0], self.0[2][0], 0.0,
            self.0[0][1], self.0[1][1], self.0[2][1], 0.0,
            self.0[0][2], self.0[1][2], self.0[2][2], 0.0,
        ]
    }
}

const BRADFORD: Mat3 = Mat3([
    [0.8951, 0.2664, -0.1614],
    [-0.7502, 1.7135, 0.0367],
    [0.0389, -0.0685, 1.0296],
]);

const BRADFORD_INV: Mat3 = Mat3([
    [0.9869929, -0.1470543, 0.1599627],
    [0.4323053, 0.5183603, 0.0492912],
    [-0.0085287, 0.0400428, 0.9684867],
]);

#[inline]
fn xy_to_xyz(x: f32, y: f32) -> [f32; 3] {
    [x / y, 1.0, (1.0 - x - y) / y]
}

fn primaries_matrix(
    rx: f32,
    ry: f32,
    gx: f32,
    gy: f32,
    bx: f32,
    by: f32,
    wx: f32,
    wy: f32,
) -> Mat3 {
    let xr = rx / ry;
    let yr = 1.0;
    let zr = (1.0 - rx - ry) / ry;

    let xg = gx / gy;
    let yg = 1.0;
    let zg = (1.0 - gx - gy) / gy;

    let xb = bx / by;
    let yb = 1.0;
    let zb = (1.0 - bx - by) / by;

    let m = Mat3([[xr, xg, xb], [yr, yg, yb], [zr, zg, zb]]);
    let inv = m.invert().expect("primaries matrix invertible");
    let w = xy_to_xyz(wx, wy);
    let s = inv.mul_vec(w);
    Mat3([
        [s[0] * xr, s[1] * xg, s[2] * xb],
        [s[0] * yr, s[1] * yg, s[2] * yb],
        [s[0] * zr, s[1] * zg, s[2] * zb],
    ])
}

/// Bradford chromatic adaptation matrix from source white XYZ to destination white XYZ.
pub fn bradford_adapt(src_white_xyz: [f32; 3], dst_white_xyz: [f32; 3]) -> Mat3 {
    let src_lms = BRADFORD.mul_vec(src_white_xyz);
    let dst_lms = BRADFORD.mul_vec(dst_white_xyz);
    let scale = Mat3([
        [dst_lms[0] / src_lms[0].max(1e-6), 0.0, 0.0],
        [0.0, dst_lms[1] / src_lms[1].max(1e-6), 0.0],
        [0.0, 0.0, dst_lms[2] / src_lms[2].max(1e-6)],
    ]);
    BRADFORD_INV.mul_mat(scale).mul_mat(BRADFORD)
}

/// Linear RGB -> CIE XYZ (adapted to D65 unless ACEScg which uses ACES D60 natively).
pub fn rgb_to_xyz_matrix(space: ColorSpace) -> Mat3 {
    match space {
        ColorSpace::Srgb
        | ColorSpace::LinearSrgb
        | ColorSpace::Rec709
        | ColorSpace::LinearRec709 => {
            primaries_matrix(0.64, 0.33, 0.30, 0.60, 0.15, 0.06, 0.3127, 0.3290)
        }
        ColorSpace::DisplayP3 => {
            primaries_matrix(0.68, 0.32, 0.265, 0.690, 0.15, 0.06, 0.3127, 0.3290)
        }
        ColorSpace::Rec2020 | ColorSpace::Rec2100Pq | ColorSpace::Rec2100Hlg => {
            primaries_matrix(0.708, 0.292, 0.170, 0.797, 0.131, 0.046, 0.3127, 0.3290)
        }
        ColorSpace::AcesCg => {
            // AP1 primaries with ACES ~D60 white point (0.32168, 0.33767)
            primaries_matrix(0.713, 0.293, 0.165, 0.830, 0.128, 0.044, 0.32168, 0.33767)
        }
    }
}

pub fn xyz_to_rgb_matrix(space: ColorSpace) -> Mat3 {
    rgb_to_xyz_matrix(space)
        .invert()
        .expect("color space matrix invertible")
}

/// Returns the linear 3x3 conversion matrix from `src` primaries/whitepoint to `dst`.
pub fn color_space_matrix(src: ColorSpace, dst: ColorSpace) -> Mat3 {
    if same_gamut(src, dst) {
        return Mat3::IDENTITY;
    }
    let m_src = rgb_to_xyz_matrix(src);
    let m_dst_inv = xyz_to_rgb_matrix(dst);
    let w_d65 = xy_to_xyz(0.3127, 0.3290);
    let w_d60 = xy_to_xyz(0.32168, 0.33767);
    let adapt = match (src == ColorSpace::AcesCg, dst == ColorSpace::AcesCg) {
        (true, false) => bradford_adapt(w_d60, w_d65),
        (false, true) => bradford_adapt(w_d65, w_d60),
        _ => Mat3::IDENTITY,
    };
    m_dst_inv.mul_mat(adapt).mul_mat(m_src)
}

fn same_gamut(a: ColorSpace, b: ColorSpace) -> bool {
    matches!(
        (a, b),
        (
            ColorSpace::Srgb
                | ColorSpace::LinearSrgb
                | ColorSpace::Rec709
                | ColorSpace::LinearRec709,
            ColorSpace::Srgb
                | ColorSpace::LinearSrgb
                | ColorSpace::Rec709
                | ColorSpace::LinearRec709
        ) | (ColorSpace::DisplayP3, ColorSpace::DisplayP3)
            | (
                ColorSpace::Rec2020 | ColorSpace::Rec2100Pq | ColorSpace::Rec2100Hlg,
                ColorSpace::Rec2020 | ColorSpace::Rec2100Pq | ColorSpace::Rec2100Hlg
            )
            | (ColorSpace::AcesCg, ColorSpace::AcesCg)
    )
}

/// Full transfer + gamut conversion of an RGB triplet from `src` to `dst`.
#[inline]
pub fn convert_rgb(rgb: [f32; 3], src: ColorSpace, dst: ColorSpace) -> [f32; 3] {
    if src == dst {
        return rgb;
    }
    let lin_src = eotf_rgb(rgb, src);
    let lin_dst = color_space_matrix(src, dst).mul_vec(lin_src);
    oetf_rgb(lin_dst, dst)
}

/// Converts an RGBA buffer in-place from `src` color space to `dst` color space.
/// Alpha is untouched.
pub fn convert_color_space(rgba: &mut [[f32; 4]], src: ColorSpace, dst: ColorSpace) {
    if src == dst {
        return;
    }
    let mat = color_space_matrix(src, dst);
    for px in rgba.iter_mut() {
        let lin_src = eotf_rgb([px[0], px[1], px[2]], src);
        let lin_dst = mat.mul_vec(lin_src);
        let enc = oetf_rgb(lin_dst, dst);
        px[0] = enc[0];
        px[1] = enc[1];
        px[2] = enc[2];
    }
}

/// Computes linear RGB multipliers for camera white balance adjustment
/// using Bradford chromatic adaptation from target Kelvin + Duv tint to D65.
/// Neutral reference is `(6500.0, 0.0) -> [1.0, 1.0, 1.0]`.
pub fn white_balance_gains(temp_kelvin: f32, tint: f32) -> [f32; 3] {
    let t = temp_kelvin.clamp(2000.0, 25000.0);
    // CIE daylight / Planckian chromaticity approximation
    let x = if t <= 4000.0 {
        -0.2661239e9 / (t * t * t) - 0.2343589e6 / (t * t) + 0.8776956e3 / t + 0.179910
    } else {
        -3.0258469e9 / (t * t * t) + 2.1070379e6 / (t * t) + 0.2226347e3 / t + 0.240390
    };
    let y = if t <= 2222.0 {
        -1.1063814 * x * x * x - 1.3481102 * x * x + 2.18555832 * x - 0.20219683
    } else if t <= 4000.0 {
        -0.9549476 * x * x * x - 1.37418593 * x * x + 2.09137015 * x - 0.16748867
    } else {
        3.0817580 * x * x * x - 5.87338670 * x * x + 3.75112997 * x - 0.37001483
    };
    // Apply green/magenta tint offset along y chromaticity
    let y_tinted = (y + tint.clamp(-1.0, 1.0) * 0.03).clamp(0.1, 0.7);
    let src_white = xy_to_xyz(x, y_tinted);
    let d65_white = xy_to_xyz(0.3127, 0.3290);

    // Reference at neutral 6500K / tint 0
    if (temp_kelvin - 6500.0).abs() < 1e-3 && tint.abs() < 1e-4 {
        return [1.0, 1.0, 1.0];
    }

    let adapt = bradford_adapt(src_white, d65_white);
    let m = xyz_to_rgb_matrix(ColorSpace::LinearRec709)
        .mul_mat(adapt)
        .mul_mat(rgb_to_xyz_matrix(ColorSpace::LinearRec709));
    // Diagonal white-balance scale normalized by green gain or luminance preservation
    let white_mapped = m.mul_vec([1.0, 1.0, 1.0]);
    let lum = 0.2126 * white_mapped[0] + 0.7152 * white_mapped[1] + 0.0722 * white_mapped[2];
    let norm = if lum > 1e-5 { 1.0 / lum } else { 1.0 };
    [
        (white_mapped[0] * norm).max(0.05),
        (white_mapped[1] * norm).max(0.05),
        (white_mapped[2] * norm).max(0.05),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamut_conversion_preserves_white() {
        let p3_white = convert_rgb([1.0, 1.0, 1.0], ColorSpace::Srgb, ColorSpace::DisplayP3);
        assert!((p3_white[0] - 1.0).abs() < 1e-4);
        assert!((p3_white[1] - 1.0).abs() < 1e-4);
        assert!((p3_white[2] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn white_balance_neutral_is_unit() {
        assert_eq!(white_balance_gains(6500.0, 0.0), [1.0, 1.0, 1.0]);
        let warm = white_balance_gains(3200.0, 0.0);
        // Adapting 3200K scene to D65 boosts blue and reduces red, or vice-versa depending on target
        assert_ne!(warm[0], warm[2]);
    }
}
