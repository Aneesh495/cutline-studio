//! Built-in procedural 3D creative & technical LUT library (`Kodak2383Print`, `BleachBypass`,
//! `TealOrange`, `SLog3ToRec709`, `LogC3ToRec709`).

use crate::aces::{linear_to_log, log_to_linear, CameraLogProfile};
use crate::lut::{CubeLut, LutKind};
use crate::transfer::{eotf_rgb, oetf_rgb};
use cs_core::{ColorSpace, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinLutPreset {
    Kodak2383Print,
    BleachBypass,
    TealOrange,
    SLog3ToRec709,
    LogC3ToRec709,
}

pub fn generate_builtin_lut(preset: BuiltinLutPreset, size: usize) -> Result<CubeLut> {
    let mut lut = CubeLut::identity_3d(size)?;
    lut.kind = LutKind::Lut3D;
    lut.title = format!("{preset:?}");

    for entry in &mut lut.table {
        let rgb = *entry;
        let mapped = match preset {
            BuiltinLutPreset::Kodak2383Print => {
                // Classic S-curve contrast + warm highlight roll-off + rich shadow cyan/teal toe
                let sc = |x: f32| -> f32 {
                    let t = x.clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                };
                let r = (sc(rgb[0]) * 1.03 + 0.01 * rgb[1]).clamp(0.0, 1.0);
                let g = sc(rgb[1]);
                let b = (sc(rgb[2]) * 0.94 + 0.03 * (1.0 - rgb[0])).clamp(0.0, 1.0);
                [r, g, b]
            }
            BuiltinLutPreset::BleachBypass => {
                let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
                let contrast = |x: f32| ((x - 0.5) * 1.38 + 0.5).clamp(0.0, 1.0);
                [
                    contrast(rgb[0] * 0.55 + luma * 0.45),
                    contrast(rgb[1] * 0.55 + luma * 0.45),
                    contrast(rgb[2] * 0.55 + luma * 0.45),
                ]
            }
            BuiltinLutPreset::TealOrange => {
                let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
                let sh_w = (1.0 - luma).powi(2) * 0.20;
                let hi_w = luma.powi(2) * 0.20;
                [
                    (rgb[0] - sh_w + hi_w).clamp(0.0, 1.0),
                    (rgb[1] + sh_w * 0.35 + hi_w * 0.1).clamp(0.0, 1.0),
                    (rgb[2] + sh_w - hi_w).clamp(0.0, 1.0),
                ]
            }
            BuiltinLutPreset::SLog3ToRec709 => {
                let lin = [
                    log_to_linear(rgb[0], CameraLogProfile::SonySLog3),
                    log_to_linear(rgb[1], CameraLogProfile::SonySLog3),
                    log_to_linear(rgb[2], CameraLogProfile::SonySLog3),
                ];
                let tm = [
                    lin[0] / (1.0 + lin[0]),
                    lin[1] / (1.0 + lin[1]),
                    lin[2] / (1.0 + lin[2]),
                ];
                oetf_rgb(tm, ColorSpace::Rec709)
            }
            BuiltinLutPreset::LogC3ToRec709 => {
                let lin = [
                    log_to_linear(rgb[0], CameraLogProfile::ArriLogC3),
                    log_to_linear(rgb[1], CameraLogProfile::ArriLogC3),
                    log_to_linear(rgb[2], CameraLogProfile::ArriLogC3),
                ];
                let tm = [
                    lin[0] / (1.0 + lin[0]),
                    lin[1] / (1.0 + lin[1]),
                    lin[2] / (1.0 + lin[2]),
                ];
                oetf_rgb(tm, ColorSpace::Rec709)
            }
        };
        *entry = mapped;
    }

    let _ = (linear_to_log, eotf_rgb);
    Ok(lut)
}
