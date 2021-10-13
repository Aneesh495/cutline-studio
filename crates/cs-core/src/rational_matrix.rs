//! Exact rational 2D/3D affine matrices and rational polynomial interpolation
//! for drift-free pan/scan, crop, and keyframe geometry.

use cs_core_err_bridge::check_non_zero;
use crate::error::{CutlineError, Result};
use crate::rational::Rational64;
use serde::{Deserialize, Serialize};

mod cs_core_err_bridge {
    use crate::error::{CutlineError, Result};
    use crate::rational::Rational64;
    pub fn check_non_zero(r: Rational64) -> Result<Rational64> {
        if r.is_zero() {
            Err(CutlineError::ZeroDenominator)
        } else {
            Ok(r)
        }
    }
}

/// Exact 3x3 matrix over `Rational64` for 2D projective/affine clip geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RationalMat3 {
    pub m: [[Rational64; 3]; 3],
}

impl RationalMat3 {
    pub const IDENTITY: Self = Self {
        m: [
            [Rational64::ONE, Rational64::ZERO, Rational64::ZERO],
            [Rational64::ZERO, Rational64::ONE, Rational64::ZERO],
            [Rational64::ZERO, Rational64::ZERO, Rational64::ONE],
        ],
    };

    pub fn translation(tx: Rational64, ty: Rational64) -> Self {
        Self {
            m: [
                [Rational64::ONE, Rational64::ZERO, tx],
                [Rational64::ZERO, Rational64::ONE, ty],
                [Rational64::ZERO, Rational64::ZERO, Rational64::ONE],
            ],
        }
    }

    pub fn scale(sx: Rational64, sy: Rational64) -> Self {
        Self {
            m: [
                [sx, Rational64::ZERO, Rational64::ZERO],
                [Rational64::ZERO, sy, Rational64::ZERO],
                [Rational64::ZERO, Rational64::ZERO, Rational64::ONE],
            ],
        }
    }

    pub fn mul_vec(&self, v: [Rational64; 3]) -> Result<[Rational64; 3]> {
        let mut out = [Rational64::ZERO; 3];
        for r in 0..3 {
            let mut acc = Rational64::ZERO;
            for c in 0..3 {
                let prod = self.m[r][c].checked_mul(v[c])?;
                acc = acc.checked_add(prod)?;
            }
            out[r] = acc;
        }
        Ok(out)
    }

    pub fn mul_mat(&self, rhs: &Self) -> Result<Self> {
        let mut out = [[Rational64::ZERO; 3]; 3];
        for r in 0..3 {
            for c in 0..3 {
                let mut acc = Rational64::ZERO;
                for k in 0..3 {
                    let prod = self.m[r][k].checked_mul(rhs.m[k][c])?;
                    acc = acc.checked_add(prod)?;
                }
                out[r][c] = acc;
            }
        }
        Ok(Self { m: out })
    }

    pub fn determinant(&self) -> Result<Rational64> {
        let a = self.m[1][1]
            .checked_mul(self.m[2][2])?
            .checked_sub(self.m[1][2].checked_mul(self.m[2][1])?)?;
        let b = self.m[1][0]
            .checked_mul(self.m[2][2])?
            .checked_sub(self.m[1][2].checked_mul(self.m[2][0])?)?;
        let c = self.m[1][0]
            .checked_mul(self.m[2][1])?
            .checked_sub(self.m[1][1].checked_mul(self.m[2][0])?)?;
        self.m[0][0]
            .checked_mul(a)?
            .checked_sub(self.m[0][1].checked_mul(b)?)?
            .checked_add(self.m[0][2].checked_mul(c)?)
    }

    pub fn invert(&self) -> Result<Self> {
        let det = check_non_zero(self.determinant()?)?;
        let inv_det = det.reciprocal()?;
        let mut adj = [[Rational64::ZERO; 3]; 3];
        for r in 0..3 {
            for c in 0..3 {
                let r1 = (r + 1) % 3;
                let r2 = (r + 2) % 3;
                let c1 = (c + 1) % 3;
                let c2 = (c + 2) % 3;
                // Cofactor (signed minor) transposed into adjugate
                let minor = self.m[r1][c1]
                    .checked_mul(self.m[r2][c2])?
                    .checked_sub(self.m[r1][c2].checked_mul(self.m[r2][c1])?)?;
                adj[c][r] = minor.checked_mul(inv_det)?;
            }
        }
        Ok(Self { m: adj })
    }
}

/// Evaluates exact linear interpolation between `(t0, y0)` and `(t1, y1)` at `t`.
pub fn rational_lerp(
    t0: Rational64,
    y0: Rational64,
    t1: Rational64,
    y1: Rational64,
    t: Rational64,
) -> Result<Rational64> {
    if t <= t0 {
        return Ok(y0);
    }
    if t >= t1 {
        return Ok(y1);
    }
    let dt = t1.checked_sub(t0)?;
    if dt.is_zero() {
        return Err(CutlineError::ZeroDenominator);
    }
    let frac = t.checked_sub(t0)?.checked_div(dt)?;
    let dy = y1.checked_sub(y0)?;
    y0.checked_add(dy.checked_mul(frac)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rational_mat3_inverse_roundtrip() {
        let t = RationalMat3::translation(Rational64::new(3, 4).unwrap(), Rational64::new(-1, 2).unwrap());
        let s = RationalMat3::scale(Rational64::from_int(2), Rational64::new(3, 2).unwrap());
        let m = t.mul_mat(&s).unwrap();
        let inv = m.invert().unwrap();
        let prod = m.mul_mat(&inv).unwrap();
        assert_eq!(prod, RationalMat3::IDENTITY);
    }
}
