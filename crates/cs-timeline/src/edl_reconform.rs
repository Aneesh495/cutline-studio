//! EDL/Sequence reconform diff engine matching shots between offline and new cuts
//! so existing color grades and audio mixes transfer accurately across re-edits.

use crate::model::{Clip, Sequence, TrackKind};
use cs_core::{ClipId, Rational64, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconformAction {
    Unchanged,
    MovedInTimeline,
    TrimmedOrSlipped,
    NewClip,
    RemovedClip,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconformDelta {
    pub clip_name: String,
    pub clip_id: Option<ClipId>,
    pub action: ReconformAction,
    pub delta_timeline_start: Rational64,
    pub delta_duration: Rational64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconformReport {
    pub unchanged: usize,
    pub moved: usize,
    pub trimmed: usize,
    pub inserted: usize,
    pub removed: usize,
    pub deltas: Vec<ReconformDelta>,
}

fn collect_video_clips(seq: &Sequence) -> Vec<&Clip> {
    let mut out = Vec::new();
    for tr in seq.tracks.iter().filter(|t| t.kind == TrackKind::Video) {
        for c in &tr.clips {
            out.push(c);
        }
    }
    out
}

/// Compare an `old_seq` cut against an updated `new_seq` cut and classify every shot delta.
/// Also transfers `photo_stack`, `gain_db`, and `blend_mode` onto matching unchanged/moved shots.
pub fn reconform_sequence(old_seq: &Sequence, new_seq: &mut Sequence) -> Result<ReconformReport> {
    let old_clips = collect_video_clips(old_seq);
    let mut old_by_key: HashMap<(String, Rational64, Rational64), &Clip> = HashMap::new();
    let mut old_by_name: HashMap<String, &Clip> = HashMap::new();
    for c in &old_clips {
        old_by_key.insert((c.name.clone(), c.source_in, c.source_out), c);
        old_by_name.entry(c.name.clone()).or_insert(c);
    }

    let mut matched_old_ids = std::collections::HashSet::new();
    let mut deltas = Vec::new();
    let mut unchanged = 0usize;
    let mut moved = 0usize;
    let mut trimmed = 0usize;
    let mut inserted = 0usize;

    for tr in new_seq.tracks.iter_mut().filter(|t| t.kind == TrackKind::Video) {
        for nc in &mut tr.clips {
            if let Some(oc) = old_by_key.get(&(nc.name.clone(), nc.source_in, nc.source_out)) {
                matched_old_ids.insert(oc.id);
                nc.photo_stack = oc.photo_stack.clone();
                nc.blend_mode = oc.blend_mode;
                nc.gain_db = oc.gain_db;
                let dt = nc.timeline_start.checked_sub(oc.timeline_start)?;
                let dd = nc.timeline_duration.checked_sub(oc.timeline_duration)?;
                let action = if dt == Rational64::ZERO && dd == Rational64::ZERO {
                    unchanged += 1;
                    ReconformAction::Unchanged
                } else {
                    moved += 1;
                    ReconformAction::MovedInTimeline
                };
                deltas.push(ReconformDelta {
                    clip_name: nc.name.clone(),
                    clip_id: Some(nc.id),
                    action,
                    delta_timeline_start: dt,
                    delta_duration: dd,
                });
            } else if let Some(oc) = old_by_name.get(&nc.name) {
                matched_old_ids.insert(oc.id);
                nc.photo_stack = oc.photo_stack.clone();
                trimmed += 1;
                deltas.push(ReconformDelta {
                    clip_name: nc.name.clone(),
                    clip_id: Some(nc.id),
                    action: ReconformAction::TrimmedOrSlipped,
                    delta_timeline_start: nc.timeline_start.checked_sub(oc.timeline_start)?,
                    delta_duration: nc.timeline_duration.checked_sub(oc.timeline_duration)?,
                });
            } else {
                inserted += 1;
                deltas.push(ReconformDelta {
                    clip_name: nc.name.clone(),
                    clip_id: Some(nc.id),
                    action: ReconformAction::NewClip,
                    delta_timeline_start: nc.timeline_start,
                    delta_duration: nc.timeline_duration,
                });
            }
        }
    }

    let mut removed = 0usize;
    for oc in old_clips {
        if !matched_old_ids.contains(&oc.id) {
            removed += 1;
            deltas.push(ReconformDelta {
                clip_name: oc.name.clone(),
                clip_id: Some(oc.id),
                action: ReconformAction::RemovedClip,
                delta_timeline_start: oc.timeline_start,
                delta_duration: oc.timeline_duration,
            });
        }
    }

    Ok(ReconformReport {
        unchanged,
        moved,
        trimmed,
        inserted,
        removed,
        deltas,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ClipKind, GeneratorKind};
    use cs_core::{Dimensions, Timebase};

    #[test]
    fn reconform_transfers_grade_to_moved_shot_and_flags_insertions() {
        let mut s_old = Sequence::new("Cut1", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let mut c1 = Clip {
            id: ClipId::new(),
            name: "ShotA".into(),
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
        c1.photo_stack.exposure_ev = 0.75;
        s_old.tracks[0].clips.push(c1.clone());

        let mut s_new = s_old.clone();
        s_new.tracks[0].clips[0].timeline_start = Rational64::from_int(2);
        s_new.tracks[0].clips[0].photo_stack.exposure_ev = 0.0;
        let mut c2 = c1;
        c2.id = ClipId::new();
        c2.name = "ShotB_New".into();
        c2.timeline_start = Rational64::from_int(5);
        s_new.tracks[0].clips.push(c2);

        let rep = reconform_sequence(&s_old, &mut s_new).unwrap();
        assert_eq!(rep.moved, 1);
        assert_eq!(rep.inserted, 1);
        assert!((s_new.tracks[0].clips[0].photo_stack.exposure_ev - 0.75).abs() < 1e-6);
    }
}
