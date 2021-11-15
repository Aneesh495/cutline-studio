//! Broadcast Safe-Action / Safe-Title overlay guides and SMPTE timecode HUD rasterizer.

use crate::font::draw_subtitle_text;
use cs_photo::PhotoBuffer;

#[derive(Debug, Clone, Copy)]
pub struct OverlayGuideStyle {
    pub draw_action_safe: bool,
    pub draw_title_safe: bool,
    pub draw_center_crosshair: bool,
    pub line_rgba: [f32; 4],
}

impl Default for OverlayGuideStyle {
    fn default() -> Self {
        Self {
            draw_action_safe: true,
            draw_title_safe: true,
            draw_center_crosshair: true,
            line_rgba: [0.35, 0.78, 0.98, 0.65],
        }
    }
}

fn draw_rect_outline(frame: &mut PhotoBuffer, x0: u32, y0: u32, x1: u32, y1: u32, rgba: [f32; 4]) {
    let a = rgba[3].clamp(0.0, 1.0);
    let mut blend_px = |px: u32, py: u32| {
        if px < frame.width && py < frame.height {
            let d = frame.get_pixel(px, py);
            frame.set_pixel(
                px,
                py,
                [
                    d[0] * (1.0 - a) + rgba[0] * a,
                    d[1] * (1.0 - a) + rgba[1] * a,
                    d[2] * (1.0 - a) + rgba[2] * a,
                    1.0,
                ],
            );
        }
    };
    for x in x0..=x1 {
        blend_px(x, y0);
        blend_px(x, y1);
    }
    for y in y0..=y1 {
        blend_px(x0, y);
        blend_px(x1, y);
    }
}

/// Overlay broadcast Action-Safe (93%), Title-Safe (90%), and center crosshair onto a monitor preview frame.
pub fn overlay_safe_area_guides(frame: &mut PhotoBuffer, style: OverlayGuideStyle) {
    if frame.width < 32 || frame.height < 32 {
        return;
    }
    if style.draw_action_safe {
        let mx = ((frame.width as f32) * 0.035).round() as u32;
        let my = ((frame.height as f32) * 0.035).round() as u32;
        draw_rect_outline(frame, mx, my, frame.width - 1 - mx, frame.height - 1 - my, style.line_rgba);
    }
    if style.draw_title_safe {
        let mx = ((frame.width as f32) * 0.05).round() as u32;
        let my = ((frame.height as f32) * 0.05).round() as u32;
        draw_rect_outline(
            frame,
            mx,
            my,
            frame.width - 1 - mx,
            frame.height - 1 - my,
            [0.98, 0.72, 0.28, style.line_rgba[3]],
        );
    }
    if style.draw_center_crosshair {
        let cx = frame.width / 2;
        let cy = frame.height / 2;
        let r = (frame.height / 28).max(4);
        draw_rect_outline(frame, cx.saturating_sub(r), cy, cx + r, cy, style.line_rgba);
        draw_rect_outline(frame, cx, cy.saturating_sub(r), cx, cy + r, style.line_rgba);
    }
}

/// Overlay an upper-corner SMPTE timecode HUD badge cleanly for dailies review exports.
pub fn overlay_timecode_hud(frame: &mut PhotoBuffer, tc_label: &str) {
    draw_subtitle_text(frame, tc_label, 0.12, 12.0, [245, 245, 245, 255]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn safe_guides_and_tc_hud_draw_cleanly() {
        let mut frame = PhotoBuffer::new_filled(160, 90, [0.1, 0.1, 0.1, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        overlay_safe_area_guides(&mut frame, OverlayGuideStyle::default());
        overlay_timecode_hud(&mut frame, "01:00:04;12");
        // Center crosshair pixel differs from background
        assert!(frame.get_pixel(80, 45)[2] > 0.2);
    }
}
