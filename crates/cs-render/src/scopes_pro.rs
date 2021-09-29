//! CIE 1931 xy Gamut analysis, False Color IRE exposure overlay, and Sobel Focus Peaking.

use cs_color::{eotf_rgb, rgb_to_xyz_matrix};
use cs_core::Result;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GamutReport {
    pub total_sampled: usize,
    pub out_of_rec709_count: usize,
    pub sample_xy: Vec<[f32; 2]>,
}

/// Computes CIE 1931 xy chromaticity coordinates and checks Rec.709 gamut bounds.
pub fn analyze_cie_gamut(buf: &PhotoBuffer, stride: u32) -> GamutReport {
    let step = stride.max(1);
    let m = rgb_to_xyz_matrix(buf.color_space);
    let mut sample_xy = Vec::new();
    let mut out_of_rec709 = 0usize;
    let mut total = 0usize;

    for y in (0..buf.height).step_by(step as usize) {
        for x in (0..buf.width).step_by(step as usize) {
            let p = buf.get_pixel(x, y);
            let lin = eotf_rgb([p[0], p[1], p[2]], buf.color_space);
            if lin[0] < 0.0 || lin[1] < 0.0 || lin[2] < 0.0 || lin[0] > 1.0 || lin[1] > 1.0 || lin[2] > 1.0 {
                out_of_rec709 += 1;
            }
            let xyz = m.mul_vec(lin);
            let sum = xyz[0] + xyz[1] + xyz[2];
            if sum > 1e-5 {
                sample_xy.push([xyz[0] / sum, xyz[1] / sum]);
            }
            total += 1;
        }
    }

    GamutReport {
        total_sampled: total,
        out_of_rec709_count: out_of_rec709,
        sample_xy,
    }
}

/// Maps pixel luminance (IRE 0..100) into standard false-color exposure zones.
pub fn render_false_color_ire(buf: &PhotoBuffer) -> Result<PhotoBuffer> {
    let mut out = PhotoBuffer::new(buf.width, buf.height, buf.color_space, buf.alpha_mode)?;
    for y in 0..buf.height {
        for x in 0..buf.width {
            let p = buf.get_pixel(x, y);
            let ire = (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]).clamp(0.0, 1.0) * 100.0;
            let fc = if ire < 4.0 {
                [0.45, 0.0, 0.70, 1.0] // Crushed purple
            } else if ire < 18.0 {
                [0.10, 0.25, 0.90, 1.0] // Shadow blue
            } else if ire < 45.0 {
                [0.35, 0.35, 0.35, 1.0] // Neutral gray
            } else if ire < 56.0 {
                [0.20, 0.80, 0.30, 1.0] // 18% middle gray green
            } else if ire < 72.0 {
                [0.92, 0.55, 0.65, 1.0] // Skin tone pink
            } else if ire < 94.0 {
                [0.95, 0.85, 0.15, 1.0] // Near-clipping yellow
            } else {
                [0.95, 0.10, 0.10, 1.0] // Clipped red
            };
            out.set_pixel(x, y, fc);
        }
    }
    Ok(out)
}

/// Overlays red Sobel high-frequency focus peaking edges onto a monochrome luma underlay.
pub fn render_focus_peaking(buf: &PhotoBuffer, threshold: f32) -> Result<PhotoBuffer> {
    let mut out = PhotoBuffer::new(buf.width, buf.height, buf.color_space, buf.alpha_mode)?;
    let luma_at = |x: u32, y: u32| -> f32 {
        let p = buf.get_pixel(x.min(buf.width - 1), y.min(buf.height - 1));
        0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
    };

    for y in 0..buf.height {
        for x in 0..buf.width {
            let l = luma_at(x, y);
            if x == 0 || y == 0 || x + 1 >= buf.width || y + 1 >= buf.height {
                out.set_pixel(x, y, [l, l, l, 1.0]);
                continue;
            }
            let gx = -luma_at(x - 1, y - 1) + luma_at(x + 1, y - 1)
                - 2.0 * luma_at(x - 1, y)
                + 2.0 * luma_at(x + 1, y)
                - luma_at(x - 1, y + 1)
                + luma_at(x + 1, y + 1);
            let gy = -luma_at(x - 1, y - 1) - 2.0 * luma_at(x, y - 1) - luma_at(x + 1, y - 1)
                + luma_at(x - 1, y + 1)
                + 2.0 * luma_at(x, y + 1)
                + luma_at(x + 1, y + 1);
            let mag = (gx * gx + gy * gy).sqrt();
            if mag >= threshold {
                out.set_pixel(x, y, [0.98, 0.18, 0.18, 1.0]);
            } else {
                out.set_pixel(x, y, [l * 0.7, l * 0.7, l * 0.7, 1.0]);
            }
        }
    }
    Ok(out)
}
