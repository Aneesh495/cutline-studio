//! Deterministic built-in bitmap font renderer and missing-font fallback handling.

use cs_core::{Diagnostic, DiagnosticCode, Severity};
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontResolution {
    pub requested: String,
    pub resolved: String,
    pub used_fallback: bool,
    pub diagnostic: Option<Diagnostic>,
}

const KNOWN_BUILTIN_FONTS: &[&str] = &["CutlineSans", "CutlineMono", "DejaVuSans", "SystemUI"];

pub fn resolve_font(requested: &str) -> FontResolution {
    if KNOWN_BUILTIN_FONTS.iter().any(|&f| f.eq_ignore_ascii_case(requested)) {
        FontResolution {
            requested: requested.to_string(),
            resolved: requested.to_string(),
            used_fallback: false,
            diagnostic: None,
        }
    } else {
        FontResolution {
            requested: requested.to_string(),
            resolved: "CutlineSans-BuiltinFallback".to_string(),
            used_fallback: true,
            diagnostic: Some(Diagnostic::new(
                DiagnosticCode::FontFallbackUsed,
                Severity::Warning,
                format!(
                    "Font '{}' not installed; using deterministic built-in bitmap fallback",
                    requested
                ),
                Some("Install the font or switch subtitle style to CutlineSans.".into()),
            )),
        }
    }
}

/// Renders crisp scaled 5x7 glyphs with a dark translucent pill backdrop onto `buf`.
pub fn draw_subtitle_text(
    buf: &mut PhotoBuffer,
    text: &str,
    pos_y_norm: f32,
    font_size_px: f32,
    color_rgba: [u8; 4],
) {
    if text.trim().is_empty() {
        return;
    }
    let scale = ((font_size_px / 10.0).round() as u32).clamp(1, 8);
    let glyph_w = 5 * scale;
    let glyph_h = 7 * scale;
    let adv_x = 6 * scale;
    let pad_x = 8 * scale;
    let pad_y = 4 * scale;

    let lines: Vec<&str> = text.lines().collect();
    let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as u32;
    let box_w = max_chars * adv_x + pad_x * 2;
    let line_h = glyph_h + 2 * scale;
    let box_h = (lines.len() as u32) * line_h + pad_y * 2;

    let box_x = (buf.width.saturating_sub(box_w)) / 2;
    let anchor_y = ((pos_y_norm.clamp(0.05, 0.95)) * (buf.height as f32)) as u32;
    let box_y = anchor_y.saturating_sub(box_h / 2).min(buf.height.saturating_sub(box_h));

    // Semi-transparent backdrop box
    for y in box_y..(box_y + box_h).min(buf.height) {
        for x in box_x..(box_x + box_w).min(buf.width) {
            let bg = buf.get_pixel(x, y);
            let a = 0.65;
            buf.set_pixel(
                x,
                y,
                [bg[0] * (1.0 - a), bg[1] * (1.0 - a), bg[2] * (1.0 - a), bg[3]],
            );
        }
    }

    let fg = [
        (color_rgba[0] as f32) / 255.0,
        (color_rgba[1] as f32) / 255.0,
        (color_rgba[2] as f32) / 255.0,
        (color_rgba[3] as f32) / 255.0,
    ];

    for (li, line) in lines.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let line_w = (chars.len() as u32) * adv_x;
        let start_x = box_x + (box_w.saturating_sub(line_w)) / 2;
        let start_y = box_y + pad_y + (li as u32) * line_h;

        for (ci, ch) in chars.iter().enumerate() {
            let bitmap = glyph_5x7(*ch);
            let gx0 = start_x + (ci as u32) * adv_x;
            for row in 0..7u32 {
                let bits = bitmap[row as usize];
                for col in 0..5u32 {
                    if (bits >> (4 - col)) & 1 == 1 {
                        for sy in 0..scale {
                            for sx in 0..scale {
                                let px = gx0 + col * scale + sx;
                                let py = start_y + row * scale + sy;
                                if px < buf.width && py < buf.height {
                                    let _ = glyph_w;
                                    buf.set_pixel(px, py, fg);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// 5x7 uppercase/lowercase/digit/punctuation font table (5 bits per row, 7 rows).
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10011, 0b10101, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        ';' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b01000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b01000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        ' ' => [0b00000; 7],
        _ => [0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111],
    }
}
