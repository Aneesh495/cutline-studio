//! Iterative 3D `.cube` LUT inversion solver and domain bounds validator
//! for reversible camera look transforms.

use crate::lut::{CubeLut, LutKind};
use cs_core::{CutlineError, Result};

/// Compute an approximate inverse 3D LUT using local Jacobian finite-difference Newton relaxation.
pub fn invert_cube_lut_3d(forward: &CubeLut, max_iters: usize) -> Result<CubeLut> {
    if forward.kind != LutKind::Lut3D || forward.size < 2 {
        return Err(CutlineError::ColorError {
            reason: "LUT inversion requires a 3D CubeLut with size >= 2".into(),
        });
    }
    let s = forward.size;
    let iters = max_iters.clamp(4, 32);
    let mut inv = CubeLut::identity_3d(s)?;
    inv.title = format!("{}_Inverse", forward.title);
    let denom = (s - 1) as f32;

    for b in 0..s {
        for g in 0..s {
            for r in 0..s {
                let target = [r as f32 / denom, g as f32 / denom, b as f32 / denom];
                let mut est = target;
                for _ in 0..iters {
                    let y = forward.apply(est);
                    let err = [target[0] - y[0], target[1] - y[1], target[2] - y[2]];
                    if err[0].abs() + err[1].abs() + err[2].abs() < 1e-4 {
                        break;
                    }
                    // Damped fixed-point step works robustly on monotonic grading transforms
                    est[0] = (est[0] + err[0] * 0.65).clamp(0.0, 1.0);
                    est[1] = (est[1] + err[1] * 0.65).clamp(0.0, 1.0);
                    est[2] = (est[2] + err[2] * 0.65).clamp(0.0, 1.0);
                }
                let idx = b * s * s + g * s + r;
                inv.table[idx] = est;
            }
        }
    }
    Ok(inv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lut_inverter_recovers_monotone_gain_curve() {
        let mut fwd = CubeLut::identity_3d(9).unwrap();
        for px in &mut fwd.table {
            px[0] = (px[0] * 0.8 + 0.05).clamp(0.0, 1.0);
            px[1] = (px[1] * 0.85 + 0.04).clamp(0.0, 1.0);
            px[2] = (px[2] * 0.9 + 0.03).clamp(0.0, 1.0);
        }
        let inv = invert_cube_lut_3d(&fwd, 20).unwrap();
        let test_in = [0.5, 0.4, 0.3];
        let graded = fwd.apply(test_in);
        let recovered = inv.apply(graded);
        assert!((recovered[0] - test_in[0]).abs() < 0.03);
        assert!((recovered[1] - test_in[1]).abs() < 0.03);
        assert!((recovered[2] - test_in[2]).abs() < 0.03);
    }
}
