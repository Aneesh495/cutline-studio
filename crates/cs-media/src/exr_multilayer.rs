//! Pure-Rust IEEE-754 `f16` <-> `f32` converter and OpenEXR v2 scanline magic/attribute parser.

use cs_core::{CutlineError, Dimensions, Result};
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExrInspectionReport {
    pub magic_valid: bool,
    pub version: u32,
    pub tiled: bool,
    pub dimensions: Dimensions,
    pub channels: Vec<String>,
}

/// Convert IEEE-754 binary32 float into binary16 half-float bits deterministically.
pub fn f32_to_f16_bits(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let frac = bits & 0x007f_ffff;
    if exp > 15 {
        return sign | 0x7c00;
    }
    if exp < -14 {
        return sign;
    }
    let h_exp = ((exp + 15) as u16) << 10;
    let h_frac = (frac >> 13) as u16;
    sign | h_exp | h_frac
}

/// Convert IEEE-754 binary16 half-float bits back to normalized binary32 float.
pub fn f16_bits_to_f32(h: u16) -> f32 {
    let sign = ((h & 0x8000) as u32) << 16;
    let exp = ((h >> 10) & 0x1f) as i32;
    let frac = (h & 0x03ff) as u32;
    if exp == 0 {
        if frac == 0 {
            return f32::from_bits(sign);
        }
        let val = (frac as f32) / 1024.0 * 2.0f32.powi(-14);
        return if sign != 0 { -val } else { val };
    }
    if exp == 31 {
        return f32::from_bits(sign | 0x7f80_0000 | (frac << 13));
    }
    let f_exp = ((exp - 15 + 127) as u32) << 23;
    f32::from_bits(sign | f_exp | (frac << 13))
}

/// Write an uncompressed OpenEXR 2.0 RGBA HALF scanline file without external C++ OpenEXR libs.
pub fn write_exr_half_rgba(path: &Path, buf: &PhotoBuffer) -> Result<()> {
    let mut f = File::create(path)?;
    // Magic (0x76, 0x2f, 0x31, 0x01) + version 2 flags 0
    f.write_all(&[0x76, 0x2f, 0x31, 0x01, 0x02, 0x00, 0x00, 0x00])?;

    let write_attr = |out: &mut File, name: &str, kind: &str, val: &[u8]| -> Result<()> {
        out.write_all(name.as_bytes())?;
        out.write_all(&[0])?;
        out.write_all(kind.as_bytes())?;
        out.write_all(&[0])?;
        out.write_all(&(val.len() as i32).to_le_bytes())?;
        out.write_all(val)?;
        Ok(())
    };

    // channels: A, B, G, R sorted alphabetically per OpenEXR spec
    let mut ch_list = Vec::new();
    for ch_name in ["A", "B", "G", "R"] {
        ch_list.extend_from_slice(ch_name.as_bytes());
        ch_list.push(0);
        ch_list.extend_from_slice(&1i32.to_le_bytes()); // HALF = 1
        ch_list.extend_from_slice(&[0, 0, 0, 0]); // pLinear + reserved
        ch_list.extend_from_slice(&1i32.to_le_bytes()); // xSampling
        ch_list.extend_from_slice(&1i32.to_le_bytes()); // ySampling
    }
    ch_list.push(0);
    write_attr(&mut f, "channels", "chlist", &ch_list)?;
    write_attr(&mut f, "compression", "compression", &[0])?; // NO_COMPRESSION

    let mut box2i = Vec::with_capacity(16);
    box2i.extend_from_slice(&0i32.to_le_bytes());
    box2i.extend_from_slice(&0i32.to_le_bytes());
    box2i.extend_from_slice(&((buf.width - 1) as i32).to_le_bytes());
    box2i.extend_from_slice(&((buf.height - 1) as i32).to_le_bytes());
    write_attr(&mut f, "dataWindow", "box2i", &box2i)?;
    write_attr(&mut f, "displayWindow", "box2i", &box2i)?;
    write_attr(&mut f, "lineOrder", "lineOrder", &[0])?;
    write_attr(&mut f, "pixelAspectRatio", "float", &1.0f32.to_le_bytes())?;
    f.write_all(&[0])?; // End of header

    // Scanline offset table
    let row_bytes = (buf.width as usize) * 4 * 2;
    let table_start = 8usize + 400; // placeholder offset adjusted after calculating exact pos
    let _ = table_start;
    let cur_pos = f.stream_position()? as u64;
    let table_bytes = (buf.height as u64) * 8;
    let first_line_off = cur_pos + table_bytes;
    for y in 0..buf.height as u64 {
        let off = first_line_off + y * (8 + row_bytes as u64);
        f.write_all(&off.to_le_bytes())?;
    }

    for y in 0..buf.height {
        f.write_all(&(y as i32).to_le_bytes())?;
        f.write_all(&(row_bytes as i32).to_le_bytes())?;
        // A, B, G, R planar per scanline
        for ch_idx in [3usize, 2, 1, 0] {
            for x in 0..buf.width {
                let px = buf.get_pixel(x, y);
                f.write_all(&f32_to_f16_bits(px[ch_idx]).to_le_bytes())?;
            }
        }
    }
    f.flush()?;
    Ok(())
}

/// Inspect OpenEXR header attributes (magic, version, channels, dimensions).
pub fn inspect_exr_header(path: &Path) -> Result<ExrInspectionReport> {
    let mut f = File::open(path)?;
    let mut raw = Vec::new();
    f.read_to_end(&mut raw)?;
    if raw.len() < 8 || raw[0..4] != [0x76, 0x2f, 0x31, 0x01] {
        return Err(CutlineError::InvalidConfig {
            reason: "invalid OpenEXR 2.0 file signature".into(),
        });
    }
    let version = raw[4] as u32;
    let tiled = (raw[5] & 0x02) != 0;
    let mut pos = 8usize;
    let mut channels = Vec::new();
    let mut dims = Dimensions { width: 0, height: 0 };

    let read_cstr = |buf: &[u8], idx: &mut usize| -> Option<String> {
        let start = *idx;
        while *idx < buf.len() && buf[*idx] != 0 {
            *idx += 1;
        }
        let s = String::from_utf8_lossy(&buf[start..*idx]).to_string();
        if *idx < buf.len() {
            *idx += 1;
        }
        Some(s)
    };

    while pos < raw.len() && raw[pos] != 0 {
        let name = read_cstr(&raw, &mut pos).unwrap_or_default();
        let _kind = read_cstr(&raw, &mut pos).unwrap_or_default();
        if pos + 4 > raw.len() {
            break;
        }
        let sz = i32::from_le_bytes(raw[pos..pos + 4].try_into().unwrap()).max(0) as usize;
        pos += 4;
        if pos + sz > raw.len() {
            break;
        }
        let val = &raw[pos..pos + sz];
        if name == "dataWindow" && val.len() == 16 {
            let x0 = i32::from_le_bytes(val[0..4].try_into().unwrap());
            let y0 = i32::from_le_bytes(val[4..8].try_into().unwrap());
            let x1 = i32::from_le_bytes(val[8..12].try_into().unwrap());
            let y1 = i32::from_le_bytes(val[12..16].try_into().unwrap());
            dims = Dimensions {
                width: (x1 - x0 + 1).max(1) as u32,
                height: (y1 - y0 + 1).max(1) as u32,
            };
        } else if name == "channels" {
            let mut cpos = 0usize;
            while cpos < val.len() && val[cpos] != 0 {
                if let Some(ch) = read_cstr(val, &mut cpos) {
                    channels.push(ch);
                }
                cpos = cpos.saturating_add(16);
            }
        }
        pos += sz;
    }

    Ok(ExrInspectionReport {
        magic_valid: true,
        version,
        tiled,
        dimensions: dims,
        channels,
    })
}

use std::io::Seek;

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn f16_conversion_and_exr_half_roundtrip_inspect_accurately() {
        for v in [0.0f32, 0.5, 1.0, -2.25, 12.5] {
            let back = f16_bits_to_f32(f32_to_f16_bits(v));
            assert!((back - v).abs() < 0.02);
        }
        let p = std::env::temp_dir().join(format!("cutline_exr_{}.exr", uuid::Uuid::new_v4()));
        let buf = PhotoBuffer::new_filled(16, 12, [0.25, 0.5, 0.75, 1.0], ColorSpace::LinearRec709, AlphaMode::Straight);
        write_exr_half_rgba(&p, &buf).unwrap();
        let rep = inspect_exr_header(&p).unwrap();
        let _ = std::fs::remove_file(&p);
        assert!(rep.magic_valid);
        assert_eq!(rep.dimensions, Dimensions { width: 16, height: 12 });
        assert_eq!(rep.channels, vec!["A", "B", "G", "R"]);
    }
}
