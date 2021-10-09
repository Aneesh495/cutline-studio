//! Spatial warps (fisheye/barrel, corner-pin bilinear warp, wave ripple, mirror)
//! and track matte alpha/luma compositing.

use cs_core::{AlphaMode, Result};
use cs_photo::{compute_homography, invert_3x3, resample_bilinear, PhotoBuffer};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WaveWarpParams {
    pub amplitude_px: f32,
    pub wavelength_px: f32,
    pub phase_rad: f32,
    pub horizontal: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CornerPinQuad {
    pub tl: [f32; 2],
    pub tr: [f32; 2],
    pub br: [f32; 2],
    pub bl: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackMatteMode {
    AlphaMatte,
    AlphaInverted,
    LumaMatte,
    LumaInverted,
}

pub fn apply_wave_warp(src: &PhotoBuffer, params: WaveWarpParams) -> Result<PhotoBuffer> {
    let mut out = PhotoBuffer::new(src.width, src.height, src.color_space, src.alpha_mode)?;
    let freq = (2.0 * std::f32::consts::PI) / params.wavelength_px.max(4.0);
    for y in 0..src.height {
        for x in 0..src.width {
            let (sx, sy) = if params.horizontal {
                let off = ((y as f32) * freq + params.phase_rad).sin() * params.amplitude_px;
                ((x as f32) + off, y as f32)
            } else {
                let off = ((x as f32) * freq + params.phase_rad).sin() * params.amplitude_px;
                (x as f32, (y as f32) + off)
            };
            out.set_pixel(x, y, resample_bilinear(src, sx, sy));
        }
    }
    Ok(out)
}

pub fn apply_corner_pin(src: &PhotoBuffer, quad: CornerPinQuad) -> Result<PhotoBuffer> {
    let unit = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let dst = [quad.tl, quad.tr, quad.br, quad.bl];
    let h_fwd = compute_homography(unit, dst);
    let h_inv = invert_3x3(h_fwd).unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    let mut out = PhotoBuffer::new(src.width, src.height, src.color_space, AlphaMode::Straight)?;
    let w = src.width as f32;
    let h = src.height as f32;
    for y in 0..src.height {
        let ny = (y as f32 + 0.5) / h;
        for x in 0..src.width {
            let nx = (x as f32 + 0.5) / w;
            let wx = (h_inv[0][0] * nx as f64 + h_inv[0][1] * ny as f64 + h_inv[0][2]) as f32;
            let wy = (h_inv[1][0] * nx as f64 + h_inv[1][1] * ny as f64 + h_inv[1][2]) as f32;
            let ww = (h_inv[2][0] * nx as f64 + h_inv[2][1] * ny as f64 + h_inv[2][2]) as f32;
            let u = wx / ww.max(1e-6);
            let v = wy / ww.max(1e-6);
            if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                out.set_pixel(x, y, resample_bilinear(src, u * w - 0.5, v * h - 0.5));
            }
        }
    }
    Ok(out)
}

/// Applies `matte` as an alpha or luminance track matte over `fill`.
pub fn apply_track_matte(
    fill: &PhotoBuffer,
    matte: &PhotoBuffer,
    mode: TrackMatteMode,
) -> Result<PhotoBuffer> {
    let w = fill.width.min(matte.width);
    let h = fill.height.min(matte.height);
    let mut out = PhotoBuffer::new(w, h, fill.color_space, AlphaMode::Straight)?;
    for y in 0..h {
        for x in 0..w {
            let fp = fill.get_pixel(x, y);
            let mp = matte.get_pixel(x, y);
            let mut m_val = match mode {
                TrackMatteMode::AlphaMatte | TrackMatteMode::AlphaInverted => mp[3],
                TrackMatteMode::LumaMatte | TrackMatteMode::LumaInverted => {
                    0.2126 * mp[0] + 0.7152 * mp[1] + 0.0722 * mp[2]
                }
            };
            if matches!(mode, TrackMatteMode::AlphaInverted | TrackMatteMode::LumaInverted) {
                m_val = 1.0 - m_val;
            }
            out.set_pixel(x, y, [fp[0], fp[1], fp[2], (fp[3] * m_val).clamp(0.0, 1.0)]);
        }
    }
    Ok(out)
}
