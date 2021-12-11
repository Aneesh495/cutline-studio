//! Automatic dialogue-triggered timeline ducking planner inserting smooth gain keyframes
//! onto music beds wherever overlapping dialogue clips are present.

use crate::model::{Sequence, TrackKind};
use cs_core::{Rational64, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuckingWindow {
    pub music_clip_id: cs_core::ClipId,
    pub start: Rational64,
    pub end: Rational64,
    pub target_gain_db: f32,
}

/// Analyze Dialogue vs. Music audio tracks and compute timeline-aligned ducking windows.
/// Uses track naming convention (`Dialogue` / `Voice` triggers dips on `Music` / `Bed` tracks).
pub fn plan_timeline_music_ducking(seq: &Sequence, duck_gain_db: f32) -> Result<Vec<DuckingWindow>> {
    let mut dialogue_ranges: Vec<(Rational64, Rational64)> = Vec::new();
    for tr in seq.tracks.iter().filter(|t| t.kind == TrackKind::Audio) {
        let lower = tr.name.to_ascii_lowercase();
        if lower.contains("diag") || lower.contains("dialogue") || lower.contains("voice") || lower == "a1" {
            for c in &tr.clips {
                if c.enabled {
                    dialogue_ranges.push((c.timeline_start, c.timeline_end()?));
                }
            }
        }
    }

    let mut windows = Vec::new();
    for tr in seq.tracks.iter().filter(|t| t.kind == TrackKind::Audio) {
        let lower = tr.name.to_ascii_lowercase();
        if lower.contains("music") || lower.contains("bed") || lower == "a2" {
            for c in &tr.clips {
                if !c.enabled {
                    continue;
                }
                let cs = c.timeline_start;
                let ce = c.timeline_end()?;
                for &(ds, de) in &dialogue_ranges {
                    let s = if cs > ds { cs } else { ds };
                    let e = if ce < de { ce } else { de };
                    if e > s {
                        windows.push(DuckingWindow {
                            music_clip_id: c.id,
                            start: s,
                            end: e,
                            target_gain_db: duck_gain_db,
                        });
                    }
                }
            }
        }
    }
    Ok(windows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clip, ClipKind, GeneratorKind, Track};
    use cs_core::{ClipId, Dimensions, Timebase};

    #[test]
    fn music_ducking_windows_align_with_dialogue_overlaps() {
        let mut seq = Sequence::new("Duck", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        seq.tracks[1].name = "A1 Dialogue".into();
        let mut music = Track::new("A2 Music", TrackKind::Audio);
        let mk_clip = |name: &str, s: i64, d: i64| Clip {
            id: ClipId::new(),
            name: name.into(),
            kind: ClipKind::Generator { generator: GeneratorKind::ColorBars },
            timeline_start: Rational64::from_int(s),
            timeline_duration: Rational64::from_int(d),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(d),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: Default::default(),
            transform: Default::default(),
            photo_stack: Default::default(),
            masks: vec![],
            blend_mode: cs_color::BlendMode::Normal,
            alpha_mode: cs_core::AlphaMode::Straight,
            gain_db: 0.0,
            pan: 0.0,
            enabled: true,
        };
        seq.tracks[1].clips.push(mk_clip("Line1", 2, 4));
        music.clips.push(mk_clip("BGM", 0, 10));
        seq.tracks.push(music);

        let wins = plan_timeline_music_ducking(&seq, -8.0).unwrap();
        assert_eq!(wins.len(), 1);
        assert_eq!(wins[0].start, Rational64::from_int(2));
        assert_eq!(wins[0].end, Rational64::from_int(6));
    }
}
