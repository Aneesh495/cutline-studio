//! HDR-to-SDR tone mapping curves for scene-referred linear compositing.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ToneMapper {
    None,
    #[default]
    AcesFilmic,
    ReinhardExtended,
    HableUncharted2,
}

#[inline]
pub fn tone_map_rgb(rgb: [f32; 3], mapper: ToneMapper, white_point: f32) -> [f32; 3] {
    match mapper {
        ToneMapper::None => rgb,
        ToneMapper::AcesFilmic => [
            aces_filmic(rgb[0]),
            aces_filmic(rgb[1]),
            aces_filmic(rgb[2]),
        ],
        ToneMapper::ReinhardExtended => {
            let wp2 = (white_point.max(1.0)).powi(2);
            let lum = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]).max(0.0);
            if lum < 1e-6 {
                return [0.0, 0.0, 0.0];
            }
            let num = lum * (1.0 + lum / wp2);
            let mapped_lum = num / (1.0 + lum);
            let scale = mapped_lum / lum;
            [rgb[0] * scale, rgb[1] * scale, rgb[2] * scale]
        }
        ToneMapper::HableUncharted2 => {
            let wp = hable_curve(white_point.max(1.0));
            [
                hable_curve(rgb[0].max(0.0)) / wp,
                hable_curve(rgb[1].max(0.0)) / wp,
                hable_curve(rgb[2].max(0.0)) / wp,
            ]
        }
    }
}

#[inline]
fn aces_filmic(x: f32) -> f32 {
    let x = x.max(0.0);
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    ((x * (a * x + b)) / (x * (c * x + d) + e)).clamp(0.0, 1.0)
}

#[inline]
fn hable_curve(x: f32) -> f32 {
    let a = 0.15;
    let b = 0.50;
    let c = 0.10;
    let d = 0.20;
    let e = 0.02;
    let f = 0.30;
    ((x * (a * x + c * b) + d * e) / (x * (a * x + b) + d * f)) - e / f
}
