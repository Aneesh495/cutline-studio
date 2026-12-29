//! ASC CDL (Slope/Offset/Power/Saturation), 3-way Lift/Gamma/Gain color wheels,
//! HSL 6-sector secondary hue curves, and split toning.

use cs_core::{CutlineError, Result};
use serde::{Deserialize, Serialize};

/// ASC Color Decision List (CDL) SOP + Saturation transform.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AscCdl {
    pub slope: [f32; 3],
    pub offset: [f32; 3],
    pub power: [f32; 3],
    pub saturation: f32,
}

impl Default for AscCdl {
    fn default() -> Self {
        Self {
            slope: [1.0, 1.0, 1.0],
            offset: [0.0, 0.0, 0.0],
            power: [1.0, 1.0, 1.0],
            saturation: 1.0,
        }
    }
}

impl AscCdl {
    pub fn validate(&self) -> Result<()> {
        for c in 0..3 {
            if self.slope[c] < 0.0 || self.power[c] <= 0.0 {
                return Err(CutlineError::ColorError {
                    reason: "ASC CDL slope must be >= 0 and power > 0".into(),
                });
            }
        }
        if self.saturation < 0.0 {
            return Err(CutlineError::ColorError {
                reason: "ASC CDL saturation must be >= 0".into(),
            });
        }
        Ok(())
    }

    #[inline]
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let mut out = [0.0f32; 3];
        for c in 0..3 {
            let v = rgb[c] * self.slope[c] + self.offset[c];
            out[c] = if v > 0.0 { v.powf(self.power[c]) } else { 0.0 };
        }
        let luma = 0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2];
        [
            (luma + self.saturation * (out[0] - luma)).max(0.0),
            (luma + self.saturation * (out[1] - luma)).max(0.0),
            (luma + self.saturation * (out[2] - luma)).max(0.0),
        ]
    }

    pub fn to_xml(&self, id: &str) -> String {
        format!(
            "<ColorDecisionList xmlns=\"urn:ASC:CDL:v1.01\">\n  <ColorDecision>\n    <SOPNode id=\"{id}\">\n      <Slope>{:.6} {:.6} {:.6}</Slope>\n      <Offset>{:.6} {:.6} {:.6}</Offset>\n      <Power>{:.6} {:.6} {:.6}</Power>\n    </SOPNode>\n    <SatNode>\n      <Saturation>{:.6}</Saturation>\n    </SatNode>\n  </ColorDecision>\n</ColorDecisionList>\n",
            self.slope[0], self.slope[1], self.slope[2],
            self.offset[0], self.offset[1], self.offset[2],
            self.power[0], self.power[1], self.power[2],
            self.saturation
        )
    }

    pub fn from_xml(xml: &str) -> Result<Self> {
        let mut cdl = Self::default();
        if let Some(s) = extract_xml_tag(xml, "Slope") {
            cdl.slope = parse_3f(&s)?;
        }
        if let Some(o) = extract_xml_tag(xml, "Offset") {
            cdl.offset = parse_3f(&o)?;
        }
        if let Some(p) = extract_xml_tag(xml, "Power") {
            cdl.power = parse_3f(&p)?;
        }
        if let Some(sat) = extract_xml_tag(xml, "Saturation") {
            cdl.saturation = sat.trim().parse::<f32>().map_err(|_| CutlineError::ColorError {
                reason: format!("invalid CDL Saturation '{sat}'"),
            })?;
        }
        cdl.validate()?;
        Ok(cdl)
    }
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].to_string())
}

fn parse_3f(s: &str) -> Result<[f32; 3]> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 3 {
        return Err(CutlineError::ColorError {
            reason: format!("expected 3 floats in CDL tag, got '{s}'"),
        });
    }
    let f = |p: &str| {
        p.parse::<f32>().map_err(|_| CutlineError::ColorError {
            reason: format!("invalid float '{p}' in CDL"),
        })
    };
    Ok([f(parts[0])?, f(parts[1])?, f(parts[2])?])
}

/// 3-Way Lift / Gamma / Gain primary color wheels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThreeWayWheels {
    /// Shadow offset `[-0.5, 0.5]` per RGB + master wheel.
    pub lift: [f32; 4],
    /// Midtone exponent shift `[-0.5, 0.5]` per RGB + master.
    pub gamma: [f32; 4],
    /// Highlight multiplier `[0.0, 4.0]` per RGB + master.
    pub gain: [f32; 4],
    /// Global pedestal offset.
    pub offset: [f32; 3],
}

impl Default for ThreeWayWheels {
    fn default() -> Self {
        Self {
            lift: [0.0, 0.0, 0.0, 0.0],
            gamma: [0.0, 0.0, 0.0, 0.0],
            gain: [1.0, 1.0, 1.0, 1.0],
            offset: [0.0, 0.0, 0.0],
        }
    }
}

impl ThreeWayWheels {
    #[inline]
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let mut out = [0.0f32; 3];
        for c in 0..3 {
            let l = self.lift[c] + self.lift[3];
            let g_mul = (self.gain[c] * self.gain[3]).max(0.0);
            let gam = (1.0 - (self.gamma[c] + self.gamma[3])).clamp(0.2, 3.0);
            // Lift affects shadows without clipping highlights: x * (gain - lift) + lift
            let v = (rgb[c] + self.offset[c]) * (g_mul - l) + l;
            out[c] = if v > 0.0 { v.powf(gam) } else { 0.0 };
        }
        out
    }
}

/// 6-sector HSL secondary color adjustments (Red, Yellow, Green, Cyan, Blue, Magenta).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HslSixVectors {
    pub hue_shift_deg: [f32; 6],
    pub sat_scale: [f32; 6],
    pub lum_shift: [f32; 6],
}

impl Default for HslSixVectors {
    fn default() -> Self {
        Self {
            hue_shift_deg: [0.0; 6],
            sat_scale: [1.0; 6],
            lum_shift: [0.0; 6],
        }
    }
}

impl HslSixVectors {
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let (h, s, l) = rgb_to_hsl(rgb);
        if s < 1e-4 {
            return rgb;
        }
        let sector_f = (h / 60.0).rem_euclid(6.0);
        let i0 = (sector_f.floor() as usize) % 6;
        let i1 = (i0 + 1) % 6;
        let frac = sector_f - sector_f.floor();

        let dh = self.hue_shift_deg[i0] * (1.0 - frac) + self.hue_shift_deg[i1] * frac;
        let ds = self.sat_scale[i0] * (1.0 - frac) + self.sat_scale[i1] * frac;
        let dl = self.lum_shift[i0] * (1.0 - frac) + self.lum_shift[i1] * frac;

        let new_h = (h + dh).rem_euclid(360.0);
        let new_s = (s * ds).clamp(0.0, 1.0);
        let new_l = (l + dl * s).clamp(0.0, 1.0);
        hsl_to_rgb(new_h, new_s, new_l)
    }
}

pub fn rgb_to_hsl(rgb: [f32; 3]) -> (f32, f32, f32) {
    let r = rgb[0].clamp(0.0, 1.0);
    let g = rgb[1].clamp(0.0, 1.0);
    let b = rgb[2].clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = 0.5 * (max + min);
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min).max(1e-6)
    } else {
        d / (max + min).max(1e-6)
    };
    let h = if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-6 {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    if s < 1e-6 {
        return [l, l, l];
    }
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - ((hp % 2.0) - 1.0).abs());
    let (r1, g1, b1) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = l - 0.5 * c;
    [(r1 + m).clamp(0.0, 1.0), (g1 + m).clamp(0.0, 1.0), (b1 + m).clamp(0.0, 1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asc_cdl_xml_and_hsl_roundtrip() {
        let cdl = AscCdl {
            slope: [1.1, 1.0, 0.95],
            offset: [0.01, 0.0, -0.01],
            power: [1.0, 1.05, 0.98],
            saturation: 1.12,
        };
        let xml = cdl.to_xml("shot1");
        let parsed = AscCdl::from_xml(&xml).unwrap();
        assert!((parsed.slope[0] - 1.1).abs() < 1e-5);
        assert!((parsed.saturation - 1.12).abs() < 1e-5);

        let rgb = [0.72, 0.31, 0.49];
        let (h, s, l) = rgb_to_hsl(rgb);
        let back = hsl_to_rgb(h, s, l);
        for c in 0..3 {
            assert!((back[c] - rgb[c]).abs() < 1e-4);
        }
    }
}
