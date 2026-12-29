//! `.cube` 1D and 3D LUT parser, serializer, and tetrahedral interpolation.

use cs_core::{CutlineError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LutKind {
    Lut1D,
    Lut3D,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CubeLut {
    pub title: String,
    pub kind: LutKind,
    pub size: usize,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    pub table: Vec<[f32; 3]>,
}

impl CubeLut {
    /// Generates an identity 3D `.cube` LUT of dimension `size x size x size`.
    pub fn identity_3d(size: usize) -> Result<Self> {
        if !(2..=65).contains(&size) {
            return Err(CutlineError::ColorError {
                reason: format!("3D LUT size must be in 2..=65, got {size}"),
            });
        }
        let mut table = Vec::with_capacity(size * size * size);
        let denom = (size - 1) as f32;
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    table.push([r as f32 / denom, g as f32 / denom, b as f32 / denom]);
                }
            }
        }
        Ok(Self {
            title: "Identity".to_string(),
            kind: LutKind::Lut3D,
            size,
            domain_min: [0.0, 0.0, 0.0],
            domain_max: [1.0, 1.0, 1.0],
            table,
        })
    }

    /// Parses an Adobe/Resolve `.cube` 1D or 3D LUT text file.
    pub fn parse_cube(text: &str) -> Result<Self> {
        let mut title = String::from("Untitled LUT");
        let mut kind: Option<LutKind> = None;
        let mut size: Option<usize> = None;
        let mut domain_min = [0.0f32, 0.0, 0.0];
        let mut domain_max = [1.0f32, 1.0, 1.0];
        let mut table = Vec::new();

        for (lineno, raw_line) in text.lines().enumerate() {
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("TITLE") {
                title = rest.trim().trim_matches('"').to_string();
                continue;
            }
            if let Some(rest) = line.strip_prefix("LUT_3D_SIZE") {
                let n: usize = rest.trim().parse().map_err(|_| CutlineError::ColorError {
                    reason: format!("invalid LUT_3D_SIZE at line {}", lineno + 1),
                })?;
                kind = Some(LutKind::Lut3D);
                size = Some(n);
                continue;
            }
            if let Some(rest) = line.strip_prefix("LUT_1D_SIZE") {
                let n: usize = rest.trim().parse().map_err(|_| CutlineError::ColorError {
                    reason: format!("invalid LUT_1D_SIZE at line {}", lineno + 1),
                })?;
                kind = Some(LutKind::Lut1D);
                size = Some(n);
                continue;
            }
            if let Some(rest) = line.strip_prefix("DOMAIN_MIN") {
                domain_min = parse_vec3(rest, lineno + 1)?;
                continue;
            }
            if let Some(rest) = line.strip_prefix("DOMAIN_MAX") {
                domain_max = parse_vec3(rest, lineno + 1)?;
                continue;
            }
            if line.starts_with("LUT_") || line.starts_with("DOMAIN_") {
                continue;
            }
            table.push(parse_vec3(line, lineno + 1)?);
        }

        let kind = kind.ok_or_else(|| CutlineError::ColorError {
            reason: "missing LUT_1D_SIZE or LUT_3D_SIZE".into(),
        })?;
        let size = size.ok_or_else(|| CutlineError::ColorError {
            reason: "missing LUT size".into(),
        })?;
        let expected = match kind {
            LutKind::Lut1D => size,
            LutKind::Lut3D => size * size * size,
        };
        if table.len() != expected {
            return Err(CutlineError::ColorError {
                reason: format!(
                    "expected {expected} LUT entries for {kind:?} size {size}, found {}",
                    table.len()
                ),
            });
        }
        Ok(Self {
            title,
            kind,
            size,
            domain_min,
            domain_max,
            table,
        })
    }

    pub fn to_cube_string(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("TITLE \"{}\"\n", self.title));
        out.push_str(&format!(
            "DOMAIN_MIN {} {} {}\n",
            self.domain_min[0], self.domain_min[1], self.domain_min[2]
        ));
        out.push_str(&format!(
            "DOMAIN_MAX {} {} {}\n",
            self.domain_max[0], self.domain_max[1], self.domain_max[2]
        ));
        match self.kind {
            LutKind::Lut1D => out.push_str(&format!("LUT_1D_SIZE {}\n", self.size)),
            LutKind::Lut3D => out.push_str(&format!("LUT_3D_SIZE {}\n", self.size)),
        }
        for entry in &self.table {
            out.push_str(&format!("{:.6} {:.6} {:.6}\n", entry[0], entry[1], entry[2]));
        }
        out
    }

    /// Evaluates the LUT using exact tetrahedral interpolation (for 3D LUTs)
    /// or piecewise linear interpolation (for 1D LUTs).
    #[inline]
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let n = (self.size - 1) as f32;
        let norm = |c: f32, i: usize| -> f32 {
            let span = (self.domain_max[i] - self.domain_min[i]).max(1e-6);
            ((c - self.domain_min[i]) / span).clamp(0.0, 1.0)
        };
        let r = norm(rgb[0], 0) * n;
        let g = norm(rgb[1], 1) * n;
        let b = norm(rgb[2], 2) * n;

        match self.kind {
            LutKind::Lut1D => [
                self.sample_1d(r, 0),
                self.sample_1d(g, 1),
                self.sample_1d(b, 2),
            ],
            LutKind::Lut3D => self.sample_3d_tetrahedral(r, g, b),
        }
    }

    fn sample_1d(&self, pos: f32, channel: usize) -> f32 {
        let max_i = self.size - 1;
        let i0 = (pos.floor() as usize).min(max_i);
        let i1 = (i0 + 1).min(max_i);
        let f = pos - (i0 as f32);
        let a = self.table[i0][channel];
        let b = self.table[i1][channel];
        a + (b - a) * f
    }

    /// Standard 6-tetrahedra interpolation within each cube cell.
    fn sample_3d_tetrahedral(&self, r: f32, g: f32, b: f32) -> [f32; 3] {
        let s = self.size;
        let max_i = s - 1;
        let r0 = (r.floor() as usize).min(max_i);
        let g0 = (g.floor() as usize).min(max_i);
        let b0 = (b.floor() as usize).min(max_i);
        let r1 = (r0 + 1).min(max_i);
        let g1 = (g0 + 1).min(max_i);
        let b1 = (b0 + 1).min(max_i);

        let fr = r - (r0 as f32);
        let fg = g - (g0 as f32);
        let fb = b - (b0 as f32);

        let at = |ri: usize, gi: usize, bi: usize| -> [f32; 3] {
            self.table[(bi * s + gi) * s + ri]
        };

        let c000 = at(r0, g0, b0);
        let c111 = at(r1, g1, b1);

        let (c1, c2, w1, w2, w3) = if fr >= fg {
            if fg >= fb {
                (at(r1, g0, b0), at(r1, g1, b0), fr, fg, fb)
            } else if fr >= fb {
                (at(r1, g0, b0), at(r1, g0, b1), fr, fb, fg)
            } else {
                (at(r0, g0, b1), at(r1, g0, b1), fb, fr, fg)
            }
        } else if fb > fg {
            (at(r0, g0, b1), at(r0, g1, b1), fb, fg, fr)
        } else if fb > fr {
            (at(r0, g1, b0), at(r0, g1, b1), fg, fb, fr)
        } else {
            (at(r0, g1, b0), at(r1, g1, b0), fg, fr, fb)
        };

        let mut out = [0.0f32; 3];
        for ch in 0..3 {
            out[ch] = c000[ch] * (1.0 - w1)
                + c1[ch] * (w1 - w2)
                + c2[ch] * (w2 - w3)
                + c111[ch] * w3;
        }
        out
    }
}

fn parse_vec3(s: &str, lineno: usize) -> Result<[f32; 3]> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 3 {
        return Err(CutlineError::ColorError {
            reason: format!("expected 3 floats at line {lineno}, found '{s}'"),
        });
    }
    let parse_f = |p: &str| {
        p.parse::<f32>().map_err(|_| CutlineError::ColorError {
            reason: format!("invalid float '{p}' at line {lineno}"),
        })
    };
    Ok([parse_f(parts[0])?, parse_f(parts[1])?, parse_f(parts[2])?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_lut_identity_and_roundtrip() {
        let lut = CubeLut::identity_3d(17).unwrap();
        let text = lut.to_cube_string();
        let parsed = CubeLut::parse_cube(&text).unwrap();
        let sample = [0.23, 0.57, 0.81];
        let mapped = parsed.apply(sample);
        for c in 0..3 {
            assert!((mapped[c] - sample[c]).abs() < 1e-5);
        }
    }
}
