//! Voice Activity Detector (RMS energy gate) + pause-split aligner converting spoken
//! audio beds and text lines into frame-accurate `SubtitleCue` blocks.

use crate::subtitles::SubtitleCue;
use cs_core::{Rational64, Result};
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub struct VadConfig {
    pub rms_threshold: f32,
    pub min_speech_ms: u64,
    pub min_silence_ms: u64,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            rms_threshold: 0.03,
            min_speech_ms: 250,
            min_silence_ms: 200,
        }
    }
}

/// Detect contiguous active speech spans `(start_ms, end_ms)` from mono float samples.
pub fn detect_speech_segments_ms(samples: &[f32], sample_rate_hz: u32, cfg: VadConfig) -> Vec<(u64, u64)> {
    let win_samples = ((sample_rate_hz as usize * 50) / 1000).max(1);
    let mut active_windows = Vec::new();
    for chunk in samples.chunks(win_samples) {
        let rms = (chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len() as f32).sqrt();
        active_windows.push(rms >= cfg.rms_threshold);
    }

    let mut spans = Vec::new();
    let mut cur_start: Option<usize> = None;
    let mut gap_count = 0usize;
    let min_gap_wins = (cfg.min_silence_ms / 50).max(1) as usize;

    for (idx, &act) in active_windows.iter().enumerate() {
        if act {
            if cur_start.is_none() {
                cur_start = Some(idx);
            }
            gap_count = 0;
        } else if let Some(s) = cur_start {
            gap_count += 1;
            if gap_count >= min_gap_wins {
                let end_idx = idx - gap_count + 1;
                let dur_ms = (end_idx - s) as u64 * 50;
                if dur_ms >= cfg.min_speech_ms {
                    spans.push((s as u64 * 50, end_idx as u64 * 50));
                }
                cur_start = None;
                gap_count = 0;
            }
        }
    }
    if let Some(s) = cur_start {
        let end_idx = active_windows.len();
        let dur_ms = (end_idx - s) as u64 * 50;
        if dur_ms >= cfg.min_speech_ms {
            spans.push((s as u64 * 50, end_idx as u64 * 50));
        }
    }
    spans
}

/// Align transcript lines evenly across detected speech activity spans to emit `SubtitleCue`s.
pub fn align_lines_to_speech_cues(
    spans_ms: &[(u64, u64)],
    lines: &[&str],
) -> Result<Vec<SubtitleCue>> {
    let mut cues = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let (s_ms, e_ms) = if idx < spans_ms.len() {
            spans_ms[idx]
        } else {
            let base = (idx as u64) * 2000;
            (base, base + 1800)
        };
        cues.push(SubtitleCue {
            id: Uuid::new_v4().to_string(),
            start: Rational64::new(s_ms as i64, 1000)?,
            end: Rational64::new(e_ms.max(s_ms + 200) as i64, 1000)?,
            text: (*line).to_string(),
            font_family: "Cutline Sans".into(),
            font_size: 28.0,
            color_rgba: [245, 245, 248, 255],
            position_y: 0.88,
        });
    }
    Ok(cues)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vad_detects_two_speech_bursts_and_aligns_subtitle_cues() {
        let sr = 48_000u32;
        let mut audio = vec![0.0f32; sr as usize * 3];
        // Burst 1: 0.2s..0.8s, Burst 2: 1.5s..2.2s
        for s in &mut audio[(sr as usize / 5)..(sr as usize * 4 / 5)] {
            *s = 0.25;
        }
        for s in &mut audio[(sr as usize * 3 / 2)..(sr as usize * 11 / 5)] {
            *s = 0.30;
        }
        let spans = detect_speech_segments_ms(&audio, sr, VadConfig::default());
        assert_eq!(spans.len(), 2);
        let cues = align_lines_to_speech_cues(&spans, &["First phrase", "Second phrase"]).unwrap();
        assert_eq!(cues.len(), 2);
        assert!(cues[1].start > cues[0].end);
    }
}
