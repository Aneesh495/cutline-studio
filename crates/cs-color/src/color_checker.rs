//! 24-patch ColorChecker reference chart and 3x3 Color Correction Matrix (CCM) least-squares solver.

use cs_color_core_bridge::ColorCheckerPatch;
use cs_core::{AlphaMode, ColorSpace, CutlineError, Result};

mod cs_color_core_bridge {
    use serde::{Deserialize, Serialize};
    #[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
    pub struct ColorCheckerPatch {
        pub name: &'static str,
        pub srgb: [f32; 3],
    }
}

pub use cs_color_core_bridge::ColorCheckerPatch as ReferencePatch;

/// 24 standard sRGB reference patches approximating the classic 24-patch ColorChecker.
pub const CLASSIC_24_PATCHES: [ColorCheckerPatch; 24] = [
    ColorCheckerPatch { name: "Dark Skin", srgb: [0.45, 0.32, 0.27] },
    ColorCheckerPatch { name: "Light Skin", srgb: [0.76, 0.59, 0.51] },
    ColorCheckerPatch { name: "Blue Sky", srgb: [0.38, 0.48, 0.62] },
    ColorCheckerPatch { name: "Foliage", srgb: [0.34, 0.42, 0.26] },
    ColorCheckerPatch { name: "Blue Flower", srgb: [0.52, 0.50, 0.69] },
    ColorCheckerPatch { name: "Bluish Green", srgb: [0.40, 0.74, 0.67] },
    ColorCheckerPatch { name: "Orange", srgb: [0.84, 0.49, 0.17] },
    ColorCheckerPatch { name: "Purplish Blue", srgb: [0.31, 0.36, 0.65] },
    ColorCheckerPatch { name: "Moderate Red", srgb: [0.76, 0.35, 0.39] },
    ColorCheckerPatch { name: "Purple", srgb: [0.37, 0.24, 0.42] },
    ColorCheckerPatch { name: "Yellow Green", srgb: [0.62, 0.74, 0.25] },
    ColorCheckerPatch { name: "Orange Yellow", srgb: [0.88, 0.64, 0.18] },
    ColorCheckerPatch { name: "Blue", srgb: [0.18, 0.24, 0.59] },
    ColorCheckerPatch { name: "Green", srgb: [0.27, 0.58, 0.29] },
    ColorCheckerPatch { name: "Red", srgb: [0.69, 0.20, 0.24] },
    ColorCheckerPatch { name: "Yellow", srgb: [0.91, 0.78, 0.12] },
    ColorCheckerPatch { name: "Magenta", srgb: [0.73, 0.34, 0.59] },
    ColorCheckerPatch { name: "Cyan", srgb: [0.03, 0.52, 0.65] },
    ColorCheckerPatch { name: "White 9.5", srgb: [0.95, 0.95, 0.95] },
    ColorCheckerPatch { name: "Neutral 8", srgb: [0.78, 0.78, 0.78] },
    ColorCheckerPatch { name: "Neutral 6.5", srgb: [0.63, 0.63, 0.63] },
    ColorCheckerPatch { name: "Neutral 5", srgb: [0.48, 0.48, 0.48] },
    ColorCheckerPatch { name: "Neutral 3.5", srgb: [0.33, 0.33, 0.33] },
    ColorCheckerPatch { name: "Black 2", srgb: [0.20, 0.20, 0.20] },
];

/// Solves a 3x3 linear Color Correction Matrix `M` minimizing `sum || M * measured_i - ref_i ||^2`
/// using normal equations `(A^T A) M = A^T B` and Gauss-Jordan elimination.
pub fn solve_color_correction_matrix(
    measured_linear: &[[f32; 3]],
    reference_linear: &[[f32; 3]],
) -> Result<[[f32; 3]; 3]> {
    if measured_linear.len() < 3 || measured_linear.len() != reference_linear.len() {
        return Err(CutlineError::ColorError {
            reason: "CCM solver requires >= 3 paired linear RGB samples".into(),
        });
    }

    let mut ata = [[0.0f64; 3]; 3];
    let mut atb = [[0.0f64; 3]; 3];

    for (m, r) in measured_linear.iter().zip(reference_linear.iter()) {
        for i in 0..3 {
            for j in 0..3 {
                ata[i][j] += (m[i] as f64) * (m[j] as f64);
                atb[i][j] += (m[i] as f64) * (r[j] as f64);
            }
        }
    }

    // Small ridge regularization for numerical stability on collinear samples
    for i in 0..3 {
        ata[i][i] += 1e-6;
    }

    let inv = invert_3x3_f64(ata).ok_or_else(|| CutlineError::ColorError {
        reason: "singular measured RGB matrix in CCM solver".into(),
    })?;

    // M^T = inv * atb -> M[row][col] = (inv * atb)[col][row]
    let mut ccm = [[0.0f32; 3]; 3];
    for row in 0..3 {
        for col in 0..3 {
            let mut acc = 0.0f64;
            for k in 0..3 {
                acc += inv[col][k] * atb[k][row];
            }
            ccm[row][col] = acc as f32;
        }
    }
    let _ = (ColorSpace::Srgb, AlphaMode::Opaque);
    Ok(ccm)
}

fn invert_3x3_f64(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let a = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let b = -(m[1][0] * m[2][2] - m[1][2] * m[2][0]);
    let c = m[1][0] * m[2][1] - m[1][1] * m[2][0];
    let det = m[0][0] * a + m[0][1] * b + m[0][2] * c;
    if det.abs() < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    Some([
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
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrices::Mat3;

    #[test]
    fn ccm_solver_recovers_known_camera_matrix() {
        let true_m = Mat3([
            [1.15, -0.10, -0.05],
            [-0.08, 1.12, -0.04],
            [0.02, -0.12, 1.10],
        ]);
        let inv_m = true_m.invert().unwrap();
        let refs: Vec<[f32; 3]> = CLASSIC_24_PATCHES.iter().map(|p| p.srgb).collect();
        let meas: Vec<[f32; 3]> = refs.iter().map(|&r| inv_m.mul_vec(r)).collect();

        let solved = solve_color_correction_matrix(&meas, &refs).unwrap();
        for r in 0..3 {
            for c in 0..3 {
                assert!((solved[r][c] - true_m.0[r][c]).abs() < 1e-3);
            }
        }
    }
}
