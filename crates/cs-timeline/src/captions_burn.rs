//! Safe-margin caption line wrapper and ASS/SSA subtitle exporter/parser.

use crate::subtitles::SubtitleCue;
use cs_core::{Rational64, Result};

/// Wraps caption text to fit within `max_chars_per_line` without breaking words mid-token.
pub fn wrap_caption_lines(text: &str, max_chars_per_line: usize) -> String {
    let limit = max_chars_per_line.max(8);
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if cur.is_empty() {
            cur.push_str(word);
        } else if cur.len() + 1 + word.len() <= limit {
            cur.push(' ');
            cur.push_str(word);
        } else {
            lines.push(cur);
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines.join("\n")
}

/// Exports subtitle cues to SubStation Alpha (`.ass`) script text.
pub fn export_ass_subtitles(title: &str, cues: &[SubtitleCue]) -> String {
    let mut out = format!(
        "[Script Info]\nTitle: {title}\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\n\n\
         [V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, Alignment, MarginV\n\
         Style: Default,CutlineSans,48,&H00FFFFFF,2,60\n\n\
         [Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
    );
    for c in cues {
        let txt = c.text.replace('\n', "\\N");
        out.push_str(&format!(
            "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
            format_ass_ts(c.start),
            format_ass_ts(c.end),
            txt
        ));
    }
    out
}

fn format_ass_ts(t: Rational64) -> String {
    let cs_total = (t.to_f64() * 100.0).round().max(0.0) as u64;
    let cs = cs_total % 100;
    let s_tot = cs_total / 100;
    let s = s_tot % 60;
    let m = (s_tot / 60) % 60;
    let h = s_tot / 3600;
    format!("{h}:{m:02}:{s:02}.{cs:02}")
}

pub fn parse_ass_subtitles(text: &str) -> Result<Vec<SubtitleCue>> {
    let mut cues = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Dialogue:") {
            let parts: Vec<&str> = rest.splitn(10, ',').collect();
            if parts.len() == 10 {
                let start = parse_ass_ts(parts[1])?;
                let end = parse_ass_ts(parts[2])?;
                let body = parts[9].replace("\\N", "\n");
                cues.push(SubtitleCue {
                    id: format!("ass-{}", cues.len() + 1),
                    start,
                    end,
                    text: body,
                    font_family: "CutlineSans".into(),
                    font_size: 28.0,
                    color_rgba: [255, 255, 255, 255],
                    position_y: 0.86,
                });
            }
        }
    }
    Ok(cues)
}

fn parse_ass_ts(s: &str) -> Result<Rational64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 3 {
        return Ok(Rational64::ZERO);
    }
    let h: i64 = parts[0].parse().unwrap_or(0);
    let m: i64 = parts[1].parse().unwrap_or(0);
    let sec_f: f64 = parts[2].parse().unwrap_or(0.0);
    let total_ms = ((h * 3600 + m * 60) as f64 + sec_f) * 1000.0;
    Ok(Rational64::from_millis(total_ms.round() as i64))
}
