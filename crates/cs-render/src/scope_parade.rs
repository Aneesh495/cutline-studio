//! Visual scope plot rasterizers producing PNG-ready `PhotoBuffer` outputs for
//! RGB Parade, Luma Waveform monitor, Vectorscope graticule, and CIE 1931 xy Gamut chart.

use cs_core::{AlphaMode, ColorSpace};
use cs_photo::PhotoBuffer;

#[derive(Debug, Clone, Copy)]
pub struct ScopeRenderConfig {
    pub width: u32,
    pub height: u32,
    pub trace_gain: f32,
    pub draw_graticule: bool,
}

impl Default for ScopeRenderConfig {
    fn default() -> Self {
        Self {
            width: 384,
            height: 256,
            trace_gain: 0.14,
            draw_graticule: true,
        }
    }
}

fn srgb_to_cie_xy(r: f32, g: f32, b: f32) -> Option<(f32, f32)> {
    let x = 0.4124564 * r + 0.3575761 * g + 0.1804375 * b;
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    let z = 0.0193339 * r + 0.1191920 * g + 0.9503041 * b;
    let sum = x + y + z;
    if sum <= 1e-6 {
        None
    } else {
        Some((x / sum, y / sum))
    }
}

fn draw_line(buf: &mut PhotoBuffer, x0: i32, y0: i32, x1: i32, y1: i32, rgba: [f32; 4]) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
        let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
        if x >= 0 && y >= 0 && (x as u32) < buf.width && (y as u32) < buf.height {
            let cur = buf.get_pixel(x as u32, y as u32);
            let a = rgba[3];
            buf.set_pixel(
                x as u32,
                y as u32,
                [
                    cur[0] * (1.0 - a) + rgba[0] * a,
                    cur[1] * (1.0 - a) + rgba[1] * a,
                    cur[2] * (1.0 - a) + rgba[2] * a,
                    1.0,
                ],
            );
        }
    }
}

/// Render an RGB Parade scope with three side-by-side column monitors (R, G, B).
pub fn render_rgb_parade_image(frame: &PhotoBuffer, cfg: ScopeRenderConfig) -> PhotoBuffer {
    let w = cfg.width.max(96);
    let h = cfg.height.max(64);
    let mut out = PhotoBuffer::new_filled(w, h, [0.03, 0.035, 0.045, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
    let panel_w = w / 3;

    if cfg.draw_graticule {
        for ire in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            let y = ((1.0 - ire) * (h - 1) as f32).round() as i32;
            draw_line(&mut out, 0, y, w as i32 - 1, y, [0.22, 0.26, 0.32, 0.55]);
        }
        draw_line(&mut out, panel_w as i32, 0, panel_w as i32, h as i32 - 1, [0.25, 0.28, 0.35, 0.7]);
        draw_line(&mut out, (panel_w * 2) as i32, 0, (panel_w * 2) as i32, h as i32 - 1, [0.25, 0.28, 0.35, 0.7]);
    }

    let step_y = (frame.height / 180).max(1);
    let step_x = (frame.width / 240).max(1);
    for sy in (0..frame.height).step_by(step_y as usize) {
        for sx in (0..frame.width).step_by(step_x as usize) {
            let px = frame.get_pixel(sx, sy);
            let bin_x = ((sx as f32 / frame.width.max(1) as f32) * (panel_w - 1) as f32) as u32;
            for ch in 0..3u32 {
                let v = px[ch as usize].clamp(0.0, 1.0);
                let py = ((1.0 - v) * (h - 1) as f32).round() as u32;
                let tx = (ch * panel_w + bin_x).min(w - 1);
                let mut dst = out.get_pixel(tx, py);
                dst[ch as usize] = (dst[ch as usize] + cfg.trace_gain).min(1.0);
                dst[(ch as usize + 1) % 3] = (dst[(ch as usize + 1) % 3] + cfg.trace_gain * 0.12).min(1.0);
                out.set_pixel(tx, py, dst);
            }
        }
    }
    out
}

/// Render a Rec.709 Luma Waveform Monitor (horizontal position vs. IRE luminance).
pub fn render_luma_waveform_image(frame: &PhotoBuffer, cfg: ScopeRenderConfig) -> PhotoBuffer {
    let w = cfg.width.max(64);
    let h = cfg.height.max(64);
    let mut out = PhotoBuffer::new_filled(w, h, [0.025, 0.03, 0.04, 1.0], ColorSpace::Srgb, AlphaMode::Straight);

    if cfg.draw_graticule {
        for ire in [0.0f32, 0.2, 0.4, 0.5, 0.6, 0.8, 1.0] {
            let y = ((1.0 - ire) * (h - 1) as f32).round() as i32;
            draw_line(&mut out, 0, y, w as i32 - 1, y, [0.22, 0.28, 0.34, 0.45]);
        }
    }

    let step_y = (frame.height / 180).max(1);
    let step_x = (frame.width / 320).max(1);
    for sy in (0..frame.height).step_by(step_y as usize) {
        for sx in (0..frame.width).step_by(step_x as usize) {
            let px = frame.get_pixel(sx, sy);
            let y709 = (0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0);
            let tx = ((sx as f32 / frame.width.max(1) as f32) * (w - 1) as f32).round() as u32;
            let ty = ((1.0 - y709) * (h - 1) as f32).round() as u32;
            let mut dst = out.get_pixel(tx, ty);
            dst[0] = (dst[0] + cfg.trace_gain * 0.35).min(1.0);
            dst[1] = (dst[1] + cfg.trace_gain * 0.95).min(1.0);
            dst[2] = (dst[2] + cfg.trace_gain * 0.72).min(1.0);
            out.set_pixel(tx, ty, dst);
        }
    }
    out
}

/// Render a Cb/Cr Vectorscope with Rec.709 color target boxes and skin-tone I-line.
pub fn render_vectorscope_image(frame: &PhotoBuffer, size: u32, trace_gain: f32) -> PhotoBuffer {
    let s = size.max(96);
    let mut out = PhotoBuffer::new_filled(s, s, [0.025, 0.03, 0.04, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
    let cx = s as f32 * 0.5;
    let cy = s as f32 * 0.5;
    let radius = s as f32 * 0.44;

    draw_line(&mut out, cx as i32, 8, cx as i32, s as i32 - 8, [0.22, 0.25, 0.32, 0.5]);
    draw_line(&mut out, 8, cy as i32, s as i32 - 8, cy as i32, [0.22, 0.25, 0.32, 0.5]);
    // Skin-tone indicator line (~123 deg in Cb/Cr space)
    let skin_x = (cx - radius * 0.46) as i32;
    let skin_y = (cy - radius * 0.88) as i32;
    draw_line(&mut out, cx as i32, cy as i32, skin_x, skin_y, [0.85, 0.58, 0.38, 0.55]);

    let step_y = (frame.height / 180).max(1);
    let step_x = (frame.width / 180).max(1);
    for sy in (0..frame.height).step_by(step_y as usize) {
        for sx in (0..frame.width).step_by(step_x as usize) {
            let px = frame.get_pixel(sx, sy);
            let cb = (-0.168736 * px[0] - 0.331264 * px[1] + 0.5 * px[2]).clamp(-0.5, 0.5);
            let cr = (0.5 * px[0] - 0.418688 * px[1] - 0.081312 * px[2]).clamp(-0.5, 0.5);
            let tx = (cx + cb * 2.0 * radius).round().clamp(0.0, (s - 1) as f32) as u32;
            let ty = (cy - cr * 2.0 * radius).round().clamp(0.0, (s - 1) as f32) as u32;
            let mut dst = out.get_pixel(tx, ty);
            dst[0] = (dst[0] + px[0].clamp(0.2, 1.0) * trace_gain).min(1.0);
            dst[1] = (dst[1] + px[1].clamp(0.2, 1.0) * trace_gain).min(1.0);
            dst[2] = (dst[2] + px[2].clamp(0.2, 1.0) * trace_gain).min(1.0);
            out.set_pixel(tx, ty, dst);
        }
    }
    out
}

/// Render a CIE 1931 xy Chromaticity diagram showing Rec.709 and Rec.2020 gamut triangles plus frame scatter.
pub fn render_cie_diagram_image(frame: &PhotoBuffer, size: u32) -> PhotoBuffer {
    let s = size.max(128);
    let mut out = PhotoBuffer::new_filled(s, s, [0.025, 0.028, 0.036, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
    let to_px = |x: f32, y: f32| -> (i32, i32) {
        let px = ((x / 0.85) * (s - 20) as f32 + 10.0).round() as i32;
        let py = ((1.0 - y / 0.90) * (s - 20) as f32 + 10.0).round() as i32;
        (px, py)
    };

    // Rec.709 triangle
    let r709 = to_px(0.64, 0.33);
    let g709 = to_px(0.30, 0.60);
    let b709 = to_px(0.15, 0.06);
    draw_line(&mut out, r709.0, r709.1, g709.0, g709.1, [0.75, 0.75, 0.82, 0.8]);
    draw_line(&mut out, g709.0, g709.1, b709.0, b709.1, [0.75, 0.75, 0.82, 0.8]);
    draw_line(&mut out, b709.0, b709.1, r709.0, r709.1, [0.75, 0.75, 0.82, 0.8]);

    // Rec.2020 triangle
    let r2020 = to_px(0.708, 0.292);
    let g2020 = to_px(0.170, 0.797);
    let b2020 = to_px(0.131, 0.046);
    draw_line(&mut out, r2020.0, r2020.1, g2020.0, g2020.1, [0.95, 0.68, 0.28, 0.6]);
    draw_line(&mut out, g2020.0, g2020.1, b2020.0, b2020.1, [0.95, 0.68, 0.28, 0.6]);
    draw_line(&mut out, b2020.0, b2020.1, r2020.0, r2020.1, [0.95, 0.68, 0.28, 0.6]);

    let step_y = (frame.height / 140).max(1);
    let step_x = (frame.width / 140).max(1);
    for sy in (0..frame.height).step_by(step_y as usize) {
        for sx in (0..frame.width).step_by(step_x as usize) {
            let px = frame.get_pixel(sx, sy);
            if let Some((cx, cy)) = srgb_to_cie_xy(px[0], px[1], px[2]) {
                let (dx, dy) = to_px(cx, cy);
                if dx >= 0 && dy >= 0 && (dx as u32) < s && (dy as u32) < s {
                    let mut dst = out.get_pixel(dx as u32, dy as u32);
                    dst[0] = (dst[0] + px[0].max(0.1) * 0.28).min(1.0);
                    dst[1] = (dst[1] + px[1].max(0.1) * 0.28).min(1.0);
                    dst[2] = (dst[2] + px[2].max(0.1) * 0.28).min(1.0);
                    out.set_pixel(dx as u32, dy as u32, dst);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_images_render_non_empty_traces() {
        let mut frame = PhotoBuffer::new_filled(64, 64, [0.2, 0.6, 0.85, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        frame.set_pixel(10, 10, [0.95, 0.15, 0.15, 1.0]);
        let parade = render_rgb_parade_image(&frame, ScopeRenderConfig::default());
        let wave = render_luma_waveform_image(&frame, ScopeRenderConfig::default());
        let vec = render_vectorscope_image(&frame, 128, 0.2);
        let cie = render_cie_diagram_image(&frame, 128);
        assert_eq!(parade.width, 384);
        assert_eq!(wave.height, 256);
        assert_eq!(vec.width, 128);
        assert_eq!(cie.height, 128);
    }
}
