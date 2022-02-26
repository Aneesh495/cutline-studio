//! Non-destructive batch sequence operations: per-track photo preset stamping,
//! disabled-clip cleanup, range marker shifting, and timebase validation.

use crate::model::{Sequence, TrackKind};
use cs_core::{Rational64, Result};
use cs_photo::PhotoPreset;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchSequenceOpSummary {
    pub affected_clips: usize,
    pub removed_clips: usize,
    pub shifted_markers: usize,
}

/// Apply a `PhotoPreset` uniformly across every enabled clip on a given video track index.
pub fn batch_apply_preset_to_video_track(
    seq: &mut Sequence,
    video_track_index: usize,
    preset: &PhotoPreset,
) -> usize {
    let mut updated = 0usize;
    if let Some(tr) = seq
        .tracks
        .iter_mut()
        .filter(|t| t.kind == TrackKind::Video && !t.locked)
        .nth(video_track_index)
    {
        for c in &mut tr.clips {
            if c.enabled {
                preset.apply_to(&mut c.photo_stack);
                updated += 1;
            }
        }
    }
    updated
}

/// Remove all disabled clips from unlocked tracks across `seq` cleanly.
pub fn prune_disabled_clips(seq: &mut Sequence) -> usize {
    let mut removed = 0usize;
    for tr in &mut seq.tracks {
        if tr.locked {
            continue;
        }
        let before = tr.clips.len();
        tr.clips.retain(|c| c.enabled);
        removed += before.saturating_sub(tr.clips.len());
    }
    removed
}

/// Shift all sequence markers within `[from_time, to_time]` by rational `delta`, clamping at zero.
pub fn shift_markers_in_range(
    seq: &mut Sequence,
    from_time: Rational64,
    to_time: Rational64,
    delta: Rational64,
) -> Result<usize> {
    let mut count = 0usize;
    for m in &mut seq.markers {
        if m.time >= from_time && m.time <= to_time {
            let candidate = m.time.checked_add(delta)?;
            m.time = if candidate.is_negative() {
                Rational64::ZERO
            } else {
                candidate
            };
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clip, ClipKind, GeneratorKind, Marker};
    use cs_core::{ClipId, Dimensions, MarkerId, Timebase};
    use cs_photo::builtin_photo_presets;

    #[test]
    fn batch_preset_prune_and_marker_shift_behave_accurately() {
        let mut seq = Sequence::new("BatchOp", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let c1 = Clip {
            id: ClipId::new(),
            name: "Active".into(),
            kind: ClipKind::Generator { generator: GeneratorKind::ColorBars },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::from_int(3),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(3),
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
        let mut c2 = c1.clone();
        c2.id = ClipId::new();
        c2.name = "Disabled".into();
        c2.enabled = false;
        seq.tracks[0].clips.push(c1);
        seq.tracks[0].clips.push(c2);
        seq.markers.push(Marker {
            id: MarkerId::new(),
            time: Rational64::from_int(2),
            duration: Rational64::ZERO,
            label: "M1".into(),
            note: "".into(),
            color: "CYAN".into(),
        });

        let presets = builtin_photo_presets();
        assert_eq!(batch_apply_preset_to_video_track(&mut seq, 0, &presets[0]), 1);
        assert_eq!(prune_disabled_clips(&mut seq), 1);
        assert_eq!(
            shift_markers_in_range(
                &mut seq,
                Rational64::from_int(1),
                Rational64::from_int(5),
                Rational64::from_int(2)
            )
            .unwrap(),
            1
        );
        assert_eq!(seq.markers[0].time, Rational64::from_int(4));
    }
}
