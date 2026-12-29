//! Sequence-wide audio track clip trim normalization planner toward target LUFS
//! broadcast standards (Web -14 LUFS, Cinema -24 LUFS, EBU R128 -23 LUFS).

use crate::model::{Sequence, TrackKind};
use cs_core::ClipId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum LoudnessStandard {
    WebStreamingMinus14,
    PodcastMinus16,
    EbuR128Minus23,
}

impl LoudnessStandard {
    pub fn target_lufs(self) -> f32 {
        match self {
            Self::WebStreamingMinus14 => -14.0,
            Self::PodcastMinus16 => -16.0,
            Self::EbuR128Minus23 => -23.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipGainTrimSuggestion {
    pub clip_id: ClipId,
    pub track_name: String,
    pub clip_name: String,
    pub current_gain_db: f32,
    pub suggested_trim_db: f32,
    pub new_gain_db: f32,
}

/// Apply bounded clip trim suggestions (`-12..+12 dB`) across active audio tracks to level mix loudness.
pub fn normalize_sequence_clip_gains(
    seq: &mut Sequence,
    measured_integrated_lufs: f32,
    standard: LoudnessStandard,
) -> Vec<ClipGainTrimSuggestion> {
    let target = standard.target_lufs();
    let delta_db = (target - measured_integrated_lufs).clamp(-12.0, 12.0);
    let mut plan = Vec::new();

    for tr in seq.tracks.iter_mut().filter(|t| t.kind == TrackKind::Audio && !t.locked) {
        for c in &mut tr.clips {
            if !c.enabled {
                continue;
            }
            let old = c.gain_db;
            let next = (old + delta_db).clamp(-48.0, 18.0);
            c.gain_db = next;
            plan.push(ClipGainTrimSuggestion {
                clip_id: c.id,
                track_name: tr.name.clone(),
                clip_name: c.name.clone(),
                current_gain_db: old,
                suggested_trim_db: delta_db,
                new_gain_db: next,
            });
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clip, ClipKind, GeneratorKind};
    use cs_core::{Dimensions, Rational64, Timebase};

    #[test]
    fn sequence_clip_loudness_planner_boosts_quiet_mix_toward_minus_14_lufs() {
        let mut seq = Sequence::new("Mix", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        seq.tracks[1].clips.push(Clip {
            id: ClipId::new(),
            name: "HostMic".into(),
            kind: ClipKind::Generator { generator: GeneratorKind::ColorBars },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::from_int(5),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(5),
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
        });
        let report = normalize_sequence_clip_gains(&mut seq, -20.0, LoudnessStandard::WebStreamingMinus14);
        assert_eq!(report.len(), 1);
        assert!((report[0].new_gain_db - 6.0).abs() < 1e-4);
    }
}
