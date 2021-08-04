//! Minimal ICC v2/v4 matrix-shaper profile parser, validator, and sRGB/P3 profile builder.

use crate::matrices::{bradford_adapt, rgb_to_xyz_matrix, Mat3};
use cs_core::{ColorSpace, CutlineError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IccMatrixProfile {
    pub description: String,
    pub pcs: String,
    pub gamma: [f32; 3],
    pub matrix_d50: [[f32; 3]; 3],
}

impl IccMatrixProfile {
    /// Constructs a D50-adapted ICC matrix-shaper descriptor from a `ColorSpace`.
    pub fn from_color_space(space: ColorSpace) -> Self {
        let m_d65 = rgb_to_xyz_matrix(space);
        let d65 = [0.95047, 1.0, 1.08883];
        let d50 = [0.96422, 1.0, 0.82521];
        let adapt = bradford_adapt(d65, d50);
        let m_d50 = adapt.mul_mat(m_d65);
        let g = match space {
            ColorSpace::LinearSrgb | ColorSpace::LinearRec709 | ColorSpace::AcesCg => 1.0,
            _ => 2.2,
        };
        Self {
            description: space.ocio_name().to_string(),
            pcs: "XYZ ".to_string(),
            gamma: [g, g, g],
            matrix_d50: m_d50.0,
        }
    }

    /// Parses basic ICC binary header + tag directory (`acsp` signature, `rXYZ`, `gXYZ`, `bXYZ`).
    pub fn parse_icc_bytes(data: &[u8]) -> Result<Self> {
        if data.len() < 132 {
            return Err(CutlineError::ColorError {
                reason: "ICC profile shorter than 132-byte header".into(),
            });
        }
        if &data[36..40] != b"acsp" {
            return Err(CutlineError::ColorError {
                reason: "invalid ICC signature (expected 'acsp')".into(),
            });
        }
        let pcs = String::from_utf8_lossy(&data[20..24]).to_string();
        let tag_count = u32::from_be_bytes([data[128], data[129], data[130], data[131]]) as usize;
        let mut r_xyz = [0.43607f32, 0.22250, 0.01393];
        let mut g_xyz = [0.38515, 0.71687, 0.09710];
        let mut b_xyz = [0.14307, 0.06061, 0.71410];

        for i in 0..tag_count.min(64) {
            let off = 132 + i * 12;
            if off + 12 > data.len() {
                break;
            }
            let sig = &data[off..off + 4];
            let t_off = u32::from_be_bytes([data[off + 4], data[off + 5], data[off + 6], data[off + 7]])
                as usize;
            let t_sz = u32::from_be_bytes([data[off + 8], data[off + 9], data[off + 10], data[off + 11]])
                as usize;
            if t_off + t_sz > data.len() || t_sz < 20 {
                continue;
            }
            if &data[t_off..t_off + 4] == b"XYZ " {
                let xyz = [
                    s15fixed16(&data[t_off + 8..t_off + 12]),
                    s15fixed16(&data[t_off + 12..t_off + 16]),
                    s15fixed16(&data[t_off + 16..t_off + 20]),
                ];
                match sig {
                    b"rXYZ" => r_xyz = xyz,
                    b"gXYZ" => g_xyz = xyz,
                    b"bXYZ" => b_xyz = xyz,
                    _ => {}
                }
            }
        }

        let mat = Mat3([
            [r_xyz[0], g_xyz[0], b_xyz[0]],
            [r_xyz[1], g_xyz[1], b_xyz[1]],
            [r_xyz[2], g_xyz[2], b_xyz[2]],
        ]);
        Ok(Self {
            description: "Parsed ICC Profile".into(),
            pcs,
            gamma: [2.2, 2.2, 2.2],
            matrix_d50: mat.0,
        })
    }

    /// Serializes a minimal valid ICC v2 matrix-shaper profile blob (`acsp`).
    pub fn to_icc_bytes(&self) -> Vec<u8> {
        let mut out = vec![0u8; 132 + 3 * 12 + 3 * 20];
        let total_len = out.len() as u32;
        out[0..4].copy_from_slice(&total_len.to_be_bytes());
        out[4..8].copy_from_slice(b"CUTL");
        out[8..12].copy_from_slice(&0x0240_0000u32.to_be_bytes()); // ICC v2.4
        out[12..16].copy_from_slice(b"mntr");
        out[16..20].copy_from_slice(b"RGB ");
        out[20..24].copy_from_slice(b"XYZ ");
        out[36..40].copy_from_slice(b"acsp");
        out[128..132].copy_from_slice(&3u32.to_be_bytes()); // 3 tags: rXYZ, gXYZ, bXYZ

        let tags: [(&[u8; 4], [f32; 3]); 3] = [
            (
                b"rXYZ",
                [self.matrix_d50[0][0], self.matrix_d50[1][0], self.matrix_d50[2][0]],
            ),
            (
                b"gXYZ",
                [self.matrix_d50[0][1], self.matrix_d50[1][1], self.matrix_d50[2][1]],
            ),
            (
                b"bXYZ",
                [self.matrix_d50[0][2], self.matrix_d50[1][2], self.matrix_d50[2][2]],
            ),
        ];

        for (i, (sig, xyz)) in tags.iter().enumerate() {
            let dir = 132 + i * 12;
            let data_off = (132 + 3 * 12 + i * 20) as u32;
            out[dir..dir + 4].copy_from_slice(*sig);
            out[dir + 4..dir + 8].copy_from_slice(&data_off.to_be_bytes());
            out[dir + 8..dir + 12].copy_from_slice(&20u32.to_be_bytes());

            let d = data_off as usize;
            out[d..d + 4].copy_from_slice(b"XYZ ");
            out[d + 8..d + 12].copy_from_slice(&to_s15fixed16(xyz[0]).to_be_bytes());
            out[d + 12..d + 16].copy_from_slice(&to_s15fixed16(xyz[1]).to_be_bytes());
            out[d + 16..d + 20].copy_from_slice(&to_s15fixed16(xyz[2]).to_be_bytes());
        }
        out
    }
}

fn s15fixed16(b: &[u8]) -> f32 {
    let raw = i32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    (raw as f32) / 65536.0
}

fn to_s15fixed16(v: f32) -> i32 {
    (v * 65536.0).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icc_profile_serialize_and_parse_roundtrip() {
        let prof = IccMatrixProfile::from_color_space(ColorSpace::DisplayP3);
        let bytes = prof.to_icc_bytes();
        let parsed = IccMatrixProfile::parse_icc_bytes(&bytes).unwrap();
        assert!((parsed.matrix_d50[0][0] - prof.matrix_d50[0][0]).abs() < 1e-3);
    }
}
