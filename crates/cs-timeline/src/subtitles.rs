//! SRT and WebVTT subtitle parsing, serialization, and cue lookup.

use cs_core::{CutlineError, Rational64, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubtitleCue {
    pub id: String,
    pub start: Rational64,
    pub end: Rational64,
    pub text: String,
    pub font_family: String,
    pub font_size: f32,
    pub color_rgba: [u8; 4],
    /// Normalized vertical anchor (`0.88` near bottom safe title).
    pub position_y: f32,
}

impl SubtitleCue {
    pub fn is_active_at(&self, t: Rational64) -> bool {
        t >= self.start && t < self.end
    }
}

fn parse_timestamp_ms(s: &str) -> Result<Rational64> {
    let norm = s.trim().replace(',', ".");
    let parts: Vec<&str> = norm.split(':').collect();
    let (h, m, sec_ms) = match parts.len() {
        3 => (
            parts[0].parse::<i64>().map_err(|_| bad_ts(s))?,
            parts[1].parse::<i64>().map_err(|_| bad_ts(s))?,
            parts[2],
        ),
        2 => (0, parts[0].parse::<i64>().map_err(|_| bad_ts(s))?, parts[1]),
        _ => return Err(bad_ts(s)),
    };
    let sec_parts: Vec<&str> = sec_ms.split('.').collect();
    let sec = sec_parts[0].parse::<i64>().map_err(|_| bad_ts(s))?;
    let ms = if sec_parts.len() > 1 {
        let frac = format!("{:0<3}", &sec_parts[1][..sec_parts[1].len().min(3)]);
        frac.parse::<i64>().map_err(|_| bad_ts(s))?
    } else {
        0
    };
    let total_ms = ((h * 3600 + m * 60 + sec) * 1000) + ms;
    Ok(Rational64::from_millis(total_ms))
}

fn bad_ts(s: &str) -> CutlineError {
    CutlineError::InvalidTimecode {
        input: s.to_string(),
        reason: "invalid SRT/VTT timestamp".into(),
    }
}

fn format_ts(t: Rational64, comma_sep: bool) -> String {
    let ms_total = (t.to_f64() * 1000.0).round().max(0.0) as u64;
    let ms = ms_total % 1000;
    let total_s = ms_total / 1000;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    let sep = if comma_sep { ',' } else { '.' };
    format!("{h:02}:{m:02}:{s:02}{sep}{ms:03}")
}

pub fn parse_srt(input: &str) -> Result<Vec<SubtitleCue>> {
    let mut cues = Vec::new();
    let normalized = input.replace("\r\n", "\n");
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.is_empty() {
            continue;
        }
        let (idx_line, ts_line, text_start) = if lines.len() >= 2 && lines[1].contains("-->") {
            (lines[0], lines[1], 2)
        } else if lines[0].contains("-->") {
            ("", lines[0], 1)
        } else {
            continue;
        };
        let parts: Vec<&str> = ts_line.split("-->").collect();
        if parts.len() != 2 {
            return Err(bad_ts(ts_line));
        }
        let start = parse_timestamp_ms(parts[0])?;
        let end = parse_timestamp_ms(parts[1].split_whitespace().next().unwrap_or(""))?;
        let text = lines[text_start..].join("\n");
        cues.push(SubtitleCue {
            id: if idx_line.is_empty() {
                format!("cue-{}", cues.len() + 1)
            } else {
                idx_line.to_string()
            },
            start,
            end,
            text,
            font_family: "CutlineSans".to_string(),
            font_size: 28.0,
            color_rgba: [255, 255, 255, 255],
            position_y: 0.86,
        });
    }
    Ok(cues)
}

pub fn parse_vtt(input: &str) -> Result<Vec<SubtitleCue>> {
    let stripped = input
        .strip_prefix('\u{feff}')
        .unwrap_or(input)
        .replace("\r\n", "\n");
    let body = stripped
        .lines()
        .skip_while(|l| l.trim().starts_with("WEBVTT") || l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    parse_srt(&body)
}

pub fn serialize_srt(cues: &[SubtitleCue]) -> String {
    let mut out = String::new();
    for (i, c) in cues.iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            format_ts(c.start, true),
            format_ts(c.end, true),
            c.text
        ));
    }
    out
}

pub fn serialize_vtt(cues: &[SubtitleCue]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for c in cues {
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            format_ts(c.start, false),
            format_ts(c.end, false),
            c.text
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_vtt_roundtrip() {
        let srt = "1\n00:00:01,500 --> 00:00:04,250\nColor calibrated frame\n\n";
        let cues = parse_srt(srt).unwrap();
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].start, Rational64::from_millis(1500));
        assert_eq!(cues[0].end, Rational64::from_millis(4250));
        let vtt = serialize_vtt(&cues);
        let cues2 = parse_vtt(&vtt).unwrap();
        assert_eq!(cues2[0].text, "Color calibrated frame");
    }
}
