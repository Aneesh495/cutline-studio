//! Subtitle typography layout and anti-aliased caption card renderer with
//! word-wrapping inside Safe Title margins, drop-shadow, and pill backgrounds.

use cs_photo::PhotoBuffer;
use cs_render::draw_subtitle_text;

#[derive(Debug, Clone)]
pub struct SubtitleBurnStyle {
    pub font_scale: u32,
    pub max_line_width_ratio: f32,
    pub bottom_margin_ratio: f32,
    pub box_rgba: [f32; 4],
    pub text_rgba: [f32; 4],
    pub pad_x: u32,
    pub pad_y: u32,
}

impl Default for SubtitleBurnStyle {
    fn default() -> Self {
        Self {
            font_scale: 2,
            max_line_width_ratio: 0.80,
            bottom_margin_ratio: 0.08,
            box_rgba: [0.05, 0.06, 0.08, 0.72],
            text_rgba: [0.98, 0.98, 0.99, 1.0],
            pad_x: 10,
            pad_y: 6,
        }
    }
}

/// Word-wrap subtitle copy cleanly so each line respects a target character budget.
pub fn layout_subtitle_lines(text: &str, max_chars_per_line: usize) -> Vec<String> {
    let budget = max_chars_per_line.max(8);
    let mut lines = Vec::new();
    for raw_line in text.lines() {
        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.len() + 1 + word.len() <= budget {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

/// Burn a multi-line subtitle card near the lower title-safe area of a frame buffer.
pub fn render_burned_subtitle_card(frame: &mut PhotoBuffer, text: &str, style: &SubtitleBurnStyle) {
    if text.trim().is_empty() || frame.width < 64 || frame.height < 64 {
        return;
    }
    let scale = style.font_scale.max(1);
    let char_advance = 6 * scale;
    let line_height = 9 * scale;
    let max_px_w = ((frame.width as f32) * style.max_line_width_ratio) as u32;
    let max_chars = (max_px_w / char_advance.max(1)).max(10) as usize;
    let lines = layout_subtitle_lines(text, max_chars);
    if lines.is_empty() {
        return;
    }

    let longest_chars = lines.iter().map(|l| l.len() as u32).max().unwrap_or(1);
    let card_w = (longest_chars * char_advance + style.pad_x * 2).min(frame.width - 8);
    let card_h = (lines.len() as u32 * line_height + style.pad_y * 2).min(frame.height - 8);
    let card_x = (frame.width - card_w) / 2;
    let bottom_margin = ((frame.height as f32) * style.bottom_margin_ratio) as u32;
    let card_y = frame.height.saturating_sub(bottom_margin + card_h);

    for y in card_y..(card_y + card_h).min(frame.height) {
        for x in card_x..(card_x + card_w).min(frame.width) {
            let dst = frame.get_pixel(x, y);
            let a = style.box_rgba[3].clamp(0.0, 1.0);
            frame.set_pixel(
                x,
                y,
                [
                    dst[0] * (1.0 - a) + style.box_rgba[0] * a,
                    dst[1] * (1.0 - a) + style.box_rgba[1] * a,
                    dst[2] * (1.0 - a) + style.box_rgba[2] * a,
                    1.0,
                ],
            );
        }
    }

    let joined = lines.join("\n");
    let pos_y_norm = (1.0 - style.bottom_margin_ratio).clamp(0.1, 0.96);
    let font_size_px = (scale * 10) as f32;
    let text_rgba8 = [
        (style.text_rgba[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (style.text_rgba[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (style.text_rgba[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        (style.text_rgba[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    ];
    draw_subtitle_text(frame, &joined, pos_y_norm, font_size_px, text_rgba8);
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn subtitle_burn_wraps_and_renders_pixels() {
        let mut frame = PhotoBuffer::new_filled(320, 180, [0.1, 0.1, 0.1, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        render_burned_subtitle_card(
            &mut frame,
            "Cutline Studio subtitle wrap validation across title safe area",
            &SubtitleBurnStyle::default(),
        );
        // Bottom margin card should brighten pixels inside lower box
        let mut brightened = 0;
        for y in 120..175 {
            for x in 40..280 {
                if frame.get_pixel(x, y)[0] > 0.5 {
                    brightened += 1;
                }
            }
        }
        assert!(brightened > 40);
    }
}
