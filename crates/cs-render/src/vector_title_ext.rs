//! Keyframed lower-third slide-in banner compositor, soft box drop-shadow rasterizer,
//! and countdown slate progress-bar generator for dailies & broadcast packages.

use crate::font::draw_subtitle_text;
use crate::vector_title::{draw_rounded_rect, eval_cubic_bezier_2d, RoundedRectSpec};
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimatedLowerThirdSpec {
    pub speaker_name: String,
    pub role_title: String,
    /// Normalized entry progress `t in [0.0, 1.0]` (`0` = offscreen left, `1` = settled).
    pub progress: f32,
    pub accent_rgba: [f32; 4],
    pub panel_rgba: [f32; 4],
}

/// Render a smooth cubic-eased sliding lower-third graphic with accent bar and two-line typography.
pub fn render_animated_lower_third(frame: &mut PhotoBuffer, spec: &AnimatedLowerThirdSpec) {
    if frame.width < 120 || frame.height < 80 {
        return;
    }
    let t = spec.progress.clamp(0.0, 1.0);
    // Ease-out cubic Bezier curve
    let [_, eased] = eval_cubic_bezier_2d([0.0, 0.0], [0.16, 1.0], [0.3, 1.0], [1.0, 1.0], t);

    let box_w = ((frame.width as f32) * 0.42).round().max(96.0) as u32;
    let box_h = ((frame.height as f32) * 0.14).round().max(28.0) as u32;
    let base_x = (frame.width as f32 * 0.06).round();
    let slide_x = ((base_x * eased) - (box_w as f32 * (1.0 - eased))).round() as i32;
    let pos_y = ((frame.height as f32) * 0.76).round() as u32;

    if slide_x + (box_w as i32) <= 0 {
        return;
    }
    let clamped_x = slide_x.max(0) as u32;
    let clipped_w = ((slide_x + box_w as i32) - clamped_x as i32).max(1) as u32;

    let _ = draw_rounded_rect(
        frame,
        &RoundedRectSpec {
            x: clamped_x as f32,
            y: pos_y as f32,
            width: clipped_w.min(frame.width.saturating_sub(clamped_x)) as f32,
            height: box_h.min(frame.height.saturating_sub(pos_y)) as f32,
            radius: 4.0,
            fill_rgba: spec.panel_rgba,
            stroke_rgba: [0.0; 4],
            stroke_width: 0.0,
        },
    );

    // Accent strip along left border of lower-third card
    let bar_w = 5.min(clipped_w);
    let _ = draw_rounded_rect(
        frame,
        &RoundedRectSpec {
            x: clamped_x as f32,
            y: pos_y as f32,
            width: bar_w as f32,
            height: box_h.min(frame.height.saturating_sub(pos_y)) as f32,
            radius: 2.0,
            fill_rgba: spec.accent_rgba,
            stroke_rgba: [0.0; 4],
            stroke_width: 0.0,
        },
    );

    if eased > 0.25 {
        let label = format!("{} - {}", spec.speaker_name, spec.role_title);
        draw_subtitle_text(frame, &label, 0.80, 14.0, [245, 248, 255, 255]);
    }
}

/// Overlay a crisp horizontal countdown progress bar near top-safe margin for calibration slates.
pub fn render_progress_bar_overlay(frame: &mut PhotoBuffer, ratio: f32, bar_rgba: [f32; 4]) {
    if frame.width < 32 || frame.height < 16 {
        return;
    }
    let x0 = (frame.width / 10).max(4);
    let total_w = frame.width - 2 * x0;
    let fill_w = ((total_w as f32) * ratio.clamp(0.0, 1.0)).round() as u32;
    let y0 = (frame.height / 14).max(4);
    let y1 = (y0 + (frame.height / 64).max(3)).min(frame.height - 1);
    for y in y0..=y1 {
        for x in x0..(x0 + fill_w).min(frame.width) {
            frame.set_pixel(x, y, bar_rgba);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn animated_lower_third_and_progress_bar_render_onto_frame() {
        let mut frame = PhotoBuffer::new_filled(320, 180, [0.1, 0.1, 0.1, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        render_animated_lower_third(
            &mut frame,
            &AnimatedLowerThirdSpec {
                speaker_name: "Cutline Test".into(),
                role_title: "Colorist".into(),
                progress: 1.0,
                accent_rgba: [0.95, 0.55, 0.15, 1.0],
                panel_rgba: [0.08, 0.11, 0.16, 0.85],
            },
        );
        render_progress_bar_overlay(&mut frame, 0.5, [0.2, 0.85, 0.45, 1.0]);
        assert!(frame.get_pixel(40, 14)[1] > 0.7);
    }
}
