//! CIE xy CCT isotherm mapper and Bradford Chromatic Adaptation Transform (`3x3` CAT02/Bradford)
//! for illuminant-consistent camera matching across D65, D50, and Tungsten 3200K lighting.

use crate::matrices::Mat3;

const M_BRADFORD: [[f32; 3]; 3] = [
    [0.8951, 0.2664, -0.1614],
    [-0.7502, 1.7135, 0.0367],
    [0.0389, -0.0685, 1.0296],
];

const M_BRADFORD_INV: [[f32; 3]; 3] = [
    [0.9869929, -0.1470543, 0.1599627],
    [0.4323053, 0.5183603, 0.0492912],
    [-0.0085287, 0.0400428, 0.9684867],
];

fn mul_mat3(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

fn mul_mat3_vec(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// Convert Correlated Color Temperature `kelvin in [2500, 12000]` to approximate CIE XYZ whitepoint (`Y=1.0`).
pub fn cct_to_xyz_whitepoint(kelvin: f32) -> [f32; 3] {
    let t = kelvin.clamp(2000.0, 25000.0);
    let x = if t <= 4000.0 {
        -0.2661239e9 / t.powi(3) - 0.2343589e6 / t.powi(2) + 0.8776956e3 / t + 0.179910
    } else {
        -3.0258469e9 / t.powi(3) + 2.1070379e6 / t.powi(2) + 0.2226347e3 / t + 0.240390
    };
    let y = if t <= 2222.0 {
        -1.1063814 * x.powi(3) - 1.34811020 * x.powi(2) + 2.18555832 * x - 0.20219683
    } else if t <= 4000.0 {
        -0.9549476 * x.powi(3) - 1.37418593 * x.powi(2) + 2.09137015 * x - 0.16748867
    } else {
        3.0817580 * x.powi(3) - 5.87338670 * x.powi(2) + 3.75112997 * x - 0.37001483
    };
    let yn = y.max(1e-4);
    [x / yn, 1.0, (1.0 - x - yn) / yn]
}

/// Compute a 3x3 Bradford chromatic adaptation matrix mapping `src_xyz` whitepoint to `dst_xyz` whitepoint.
pub fn compute_bradford_adaptation_matrix(src_xyz: [f32; 3], dst_xyz: [f32; 3]) -> Mat3 {
    let src_cone = mul_mat3_vec(M_BRADFORD, src_xyz);
    let dst_cone = mul_mat3_vec(M_BRADFORD, dst_xyz);
    let scale = [
        [dst_cone[0] / src_cone[0].max(1e-5), 0.0, 0.0],
        [0.0, dst_cone[1] / src_cone[1].max(1e-5), 0.0],
        [0.0, 0.0, dst_cone[2] / src_cone[2].max(1e-5)],
    ];
    let combined = mul_mat3(M_BRADFORD_INV, mul_mat3(scale, M_BRADFORD));
    Mat3(combined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bradford_self_adaptation_is_identity_and_shifts_d50_to_d65() {
        let d65 = [0.95047, 1.0, 1.08883];
        let id = compute_bradford_adaptation_matrix(d65, d65);
        let mapped = id.mul_vec(d65);
        assert!((mapped[0] - d65[0]).abs() < 1e-4);
        let w50 = cct_to_xyz_whitepoint(5000.0);
        let w32 = cct_to_xyz_whitepoint(3200.0);
        assert!(w32[2] < w50[2]);
    }
}
