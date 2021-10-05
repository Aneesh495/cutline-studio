//! Autodesk `.3dl` and CineSpace `.csp` LUT parsers converting into `cs_color::CubeLut`.

use cs_color::{CubeLut, LutKind};
use cs_core::{CutlineError, Result};

/// Parses a `.3dl` 3D LUT file into a normalized `CubeLut`.
pub fn parse_3dl_lut(text: &str, title: impl Into<String>) -> Result<CubeLut> {
    let mut rows: Vec<[f32; 3]> = Vec::new();
    let mut max_val = 4095.0f32;
    let mut header_seen = false;

    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let nums: Vec<f32> = line
            .split_whitespace()
            .filter_map(|t| t.parse::<f32>().ok())
            .collect();
        if !header_seen && nums.len() > 3 {
            header_seen = true;
            continue; // shaper mesh header row
        }
        if nums.len() == 3 {
            max_val = max_val.max(nums[0]).max(nums[1]).max(nums[2]);
            rows.push([nums[0], nums[1], nums[2]]);
        }
    }

    let len = rows.len();
    let size = (len as f64).cbrt().round() as usize;
    if size < 2 || size * size * size != len {
        return Err(CutlineError::ColorError {
            reason: format!(".3dl entry count {len} is not a valid N^3 cube"),
        });
    }
    let scale = if max_val > 1.5 {
        if max_val <= 1023.0 {
            1023.0
        } else {
            4095.0
        }
    } else {
        1.0
    };
    for p in &mut rows {
        p[0] /= scale;
        p[1] /= scale;
        p[2] /= scale;
    }

    Ok(CubeLut {
        title: title.into(),
        kind: LutKind::Lut3D,
        size,
        domain_min: [0.0, 0.0, 0.0],
        domain_max: [1.0, 1.0, 1.0],
        table: rows,
    })
}
