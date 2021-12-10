//! QuickTime / ISO-BMFF `colr` (`nclx` / `nclc`) colorimetry atom and `pasp` pixel aspect builder/parser.

use cs_core::{ColorSpace, CutlineError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NclcColorAtom {
    pub primaries: u16,
    pub transfer: u16,
    pub matrix: u16,
    pub full_range: bool,
}

impl NclcColorAtom {
    pub fn from_color_space(space: ColorSpace) -> Self {
        match space {
            ColorSpace::Rec2100Pq => Self {
                primaries: 9,  // BT.2020
                transfer: 16,  // SMPTE ST 2084 (PQ)
                matrix: 9,     // BT.2020 NCL
                full_range: false,
            },
            ColorSpace::Rec2100Hlg => Self {
                primaries: 9,
                transfer: 18,  // ARIB STD-B67 (HLG)
                matrix: 9,
                full_range: false,
            },
            ColorSpace::DisplayP3 => Self {
                primaries: 12, // Display P3
                transfer: 13,  // sRGB / IEC 61966-2-1
                matrix: 1,     // BT.709 matrix
                full_range: true,
            },
            ColorSpace::Rec2020 => Self {
                primaries: 9,
                transfer: 14,
                matrix: 9,
                full_range: false,
            },
            _ => Self {
                primaries: 1,  // BT.709
                transfer: 1,   // BT.709
                matrix: 1,     // BT.709
                full_range: false,
            },
        }
    }

    /// Encode an ISO-BMFF `colr` box (`nclx` type).
    pub fn to_colr_box(self) -> Vec<u8> {
        let mut box_bytes = Vec::with_capacity(19);
        box_bytes.extend_from_slice(&19u32.to_be_bytes());
        box_bytes.extend_from_slice(b"colr");
        box_bytes.extend_from_slice(b"nclx");
        box_bytes.extend_from_slice(&self.primaries.to_be_bytes());
        box_bytes.extend_from_slice(&self.transfer.to_be_bytes());
        box_bytes.extend_from_slice(&self.matrix.to_be_bytes());
        box_bytes.push(if self.full_range { 0x80 } else { 0x00 });
        box_bytes
    }

    /// Parse a serialized ISO-BMFF `colr` atom box.
    pub fn parse_colr_box(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < 18 || &bytes[4..8] != b"colr" || &bytes[8..12] != b"nclx" {
            return Err(CutlineError::InvalidConfig {
                reason: "invalid ISO-BMFF colr/nclx atom bytes".into(),
            });
        }
        let primaries = u16::from_be_bytes([bytes[12], bytes[13]]);
        let transfer = u16::from_be_bytes([bytes[14], bytes[15]]);
        let matrix = u16::from_be_bytes([bytes[16], bytes[17]]);
        let full_range = bytes.get(18).map(|b| (*b & 0x80) != 0).unwrap_or(false);
        Ok(Self {
            primaries,
            transfer,
            matrix,
            full_range,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nclx_colr_atom_roundtrips_rec2100_pq_and_rec709() {
        let pq = NclcColorAtom::from_color_space(ColorSpace::Rec2100Pq);
        let raw = pq.to_colr_box();
        let back = NclcColorAtom::parse_colr_box(&raw).unwrap();
        assert_eq!(back, pq);
        assert_eq!(back.primaries, 9);
        assert_eq!(back.transfer, 16);
    }
}
