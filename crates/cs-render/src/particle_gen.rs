//! Procedural video generators: SMPTE RP 219 HD color bars, calibration slate,
//! and audio-reactive spectrum bars overlay.

use crate::font::draw_subtitle_text;
use cs_core::{AlphaMode, ColorSpace, Dimensions, Rational64, Result};
use cs_photo::PhotoBuffer;

/// Generates SMPTE RP 219 multi-band HD color bars (top 75% bars, middle reversed chroma,
/// bottom PLUGE + 100% white reference block).
pub fn generate_smpte_rp219_bars(dims: Dimensions) -> Result<PhotoBuffer> {
    let mut buf = PhotoBuffer::new(dims.width, dims.height, ColorSpace::Rec709, AlphaMode::Opaque)?;
    let top_bars: [[f32; 3]; 7] = [
        [0.75, 0.75, 0.75],
        [0.75, 0.75, 0.0],
        [0.0, 0.75, 0.75],
        [0.0, 0.75, 0.0],
        [0.75, 0.0, 0.75],
        [0.75, 0.0, 0.0],
        [0.0, 0.0, 0.75],
    ];
    let mid_bars: [[f32; 3]; 7] = [
        [0.0, 0.0, 0.75],
        [0.075, 0.075, 0.075],
        [0.75, 0.0, 0.75],
        [0.075, 0.075, 0.075],
        [0.0, 0.75, 0.75],
        [0.075, 0.075, 0.075],
        [0.75, 0.75, 0.75],
    ];

    for y in 0..dims.height {
        let ny = (y as f32) / (dims.height as f32);
        for x in 0..dims.width {
            let nx = (x as f32) / (dims.width as f32);
            let col = ((nx * 7.0) as usize).min(6);
            let rgb = if ny < 0.67 {
                top_bars[col]
            } else if ny < 0.75 {
                mid_bars[col]
            } else if nx < 0.25 {
                [0.0, 0.13, 0.30] // -I
            } else if nx < 0.45 {
                [1.0, 1.0, 1.0] // 100% white
            } else if nx < 0.60 {
                [0.19, 0.0, 0.38] // +Q
            } else if nx < 0.85 {
                let ramp = (nx - 0.60) / 0.25;
                [ramp, ramp, ramp]
            } else {
                // PLUGE steps (black -2%, 0%, +2%)
                if nx < 0.90 {
                    [0.02, 0.02, 0.02]
                } else if nx < 0.95 {
                    [0.05, 0.05, 0.05]
                } else {
                    [0.09, 0.09, 0.09]
                }
            };
            buf.set_pixel(x, y, [rgb[0], rgb[1], rgb[2], 1.0]);
        }
    }
    Ok(buf)
}

/// Generates a slate frame with frame counter, rational timecode label, and alignment crosshair.
pub fn generate_calibration_slate(
    dims: Dimensions,
    title: &str,
    timecode_label: &str,
    t: Rational64,
) -> Result<PhotoBuffer> {
    let mut buf = PhotoBuffer::new(dims.width, dims.height, ColorSpace::Srgb, AlphaMode::Opaque)?;
    for y in 0..dims.height {
        for x in 0..dims.width {
            let is_grid = (x % 32 == 0) || (y % 32 == 0);
            let bg = if is_grid { 0.14 } else { 0.08 };
            buf.set_pixel(x, y, [bg, bg + 0.02, bg + 0.04, 1.0]);
        }
    }
    let cx = dims.width / 2;
    let cy = dims.height / 2;
    for x in 0..dims.width {
        buf.set_pixel(x, cy, [0.25, 0.65, 0.95, 1.0]);
    }
    for y in 0..dims.height {
        buf.set_pixel(cx, y, [0.25, 0.65, 0.95, 1.0]);
    }
    let text = format!("{title}\n{timecode_label} ({:.3}s)", t.to_f64());
    draw_subtitle_text(&mut buf, &text, 0.5, (dims.height as f32 * 0.05).max(12.0), [255, 255, 255, 255]);
    Ok(buf)
}
