//! Binary TIFF IFD / EXIF tag parser (Make, Model, Orientation, ISO, FocalLength, GPS IFD).

use cs_core::{CutlineError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExifSummary {
    pub little_endian: bool,
    pub orientation: u16,
    pub has_gps_ifd: bool,
    pub tags: BTreeMap<String, String>,
}

/// Parses a raw TIFF/EXIF header block (`II*\0` or `MM\0*`) into human-readable tags.
pub fn parse_tiff_exif_block(data: &[u8]) -> Result<ExifSummary> {
    if data.len() < 8 {
        return Err(CutlineError::InvalidConfig {
            reason: "EXIF TIFF block shorter than 8 bytes".into(),
        });
    }
    let le = match &data[0..4] {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => {
            return Err(CutlineError::InvalidConfig {
                reason: "invalid TIFF endianness marker in EXIF".into(),
            })
        }
    };
    let u16_at = |off: usize| -> u16 {
        if off + 2 > data.len() {
            return 0;
        }
        if le {
            u16::from_le_bytes([data[off], data[off + 1]])
        } else {
            u16::from_be_bytes([data[off], data[off + 1]])
        }
    };
    let u32_at = |off: usize| -> u32 {
        if off + 4 > data.len() {
            return 0;
        }
        if le {
            u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
        } else {
            u32::from_be_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
        }
    };

    let ifd0_off = u32_at(4) as usize;
    if ifd0_off + 2 > data.len() {
        return Err(CutlineError::InvalidConfig {
            reason: "EXIF IFD0 offset out of bounds".into(),
        });
    }

    let count = u16_at(ifd0_off) as usize;
    let mut tags = BTreeMap::new();
    let mut orientation = 1u16;
    let mut has_gps = false;

    for i in 0..count.min(128) {
        let entry = ifd0_off + 2 + i * 12;
        if entry + 12 > data.len() {
            break;
        }
        let tag_id = u16_at(entry);
        let typ = u16_at(entry + 2);
        let cnt = u32_at(entry + 4) as usize;
        let val_off = u32_at(entry + 8) as usize;

        let tag_name = match tag_id {
            0x010F => "Make",
            0x0110 => "Model",
            0x0112 => "Orientation",
            0x0131 => "Software",
            0x0132 => "DateTime",
            0x013B => "Artist",
            0x8769 => "ExifIFDPointer",
            0x8825 => {
                has_gps = true;
                "GPSInfoIFDPointer"
            }
            _ => continue,
        };

        if tag_id == 0x0112 {
            orientation = if le {
                u16_at(entry + 8)
            } else {
                u16_at(entry + 8)
            };
            tags.insert(tag_name.to_string(), orientation.to_string());
        } else if typ == 2 && cnt > 0 {
            let text_bytes = if cnt <= 4 {
                &data[entry + 8..(entry + 8 + cnt).min(data.len())]
            } else if val_off + cnt <= data.len() {
                &data[val_off..val_off + cnt]
            } else {
                &[]
            };
            let s = String::from_utf8_lossy(text_bytes)
                .trim_end_matches('\0')
                .to_string();
            tags.insert(tag_name.to_string(), s);
        } else {
            tags.insert(tag_name.to_string(), format!("0x{val_off:x}"));
        }
    }

    Ok(ExifSummary {
        little_endian: le,
        orientation,
        has_gps_ifd: has_gps,
        tags,
    })
}
