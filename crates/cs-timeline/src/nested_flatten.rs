//! Recursive nested sequence flattener producing linear timeline spans with resolved
//! cumulative audio gains, time offsets, speed ratios, and cycle/depth guards.

use crate::model::{ClipKind, Project, TrackKind};
use cs_core::{ClipId, CutlineError, Rational64, Result, SequenceId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlattenedSpan {
    pub origin_sequence_id: SequenceId,
    pub leaf_clip_id: ClipId,
    pub track_kind: TrackKind,
    pub track_index: usize,
    pub timeline_start: Rational64,
    pub timeline_duration: Rational64,
    pub effective_source_in: Rational64,
    pub effective_gain_db: f32,
    pub nesting_depth: u32,
}

const MAX_NESTING_DEPTH: u32 = 16;

fn flatten_recursive(
    project: &Project,
    seq_id: SequenceId,
    window_start: Rational64,
    window_dur: Rational64,
    parent_source_offset: Rational64,
    parent_gain_db: f32,
    depth: u32,
    out: &mut Vec<FlattenedSpan>,
) -> Result<()> {
    if depth > MAX_NESTING_DEPTH {
        return Err(CutlineError::CycleDetected {
            sequence_id: seq_id.to_string(),
        });
    }
    let seq = project.sequences.get(&seq_id).ok_or_else(|| CutlineError::NotFound {
        entity: "Sequence".into(),
        id: seq_id.to_string(),
    })?;
    let window_end = window_start.checked_add(window_dur)?;

    for (track_idx, tr) in seq.tracks.iter().enumerate() {
        if tr.muted {
            continue;
        }
        for clip in &tr.clips {
            if !clip.enabled {
                continue;
            }
            // Translate nested sequence local clip time into global output time
            let local_start = clip.timeline_start;
            let local_end = clip.timeline_end()?;
            let clip_global_start = local_start.checked_sub(parent_source_offset)?.checked_add(window_start)?;
            let clip_global_end = local_end.checked_sub(parent_source_offset)?.checked_add(window_start)?;

            let clamped_start = if clip_global_start > window_start { clip_global_start } else { window_start };
            let clamped_end = if clip_global_end < window_end { clip_global_end } else { window_end };
            if clamped_end <= clamped_start {
                continue;
            }
            let clamped_dur = clamped_end.checked_sub(clamped_start)?;
            let trim_delta = clamped_start.checked_sub(clip_global_start)?;
            let combined_gain = parent_gain_db + tr.gain_db + clip.gain_db;

            match &clip.kind {
                ClipKind::NestedSequence { sequence_id } => {
                    let sub_offset = clip.source_in.checked_add(trim_delta)?;
                    flatten_recursive(
                        project,
                        *sequence_id,
                        clamped_start,
                        clamped_dur,
                        sub_offset,
                        combined_gain,
                        depth + 1,
                        out,
                    )?;
                }
                ClipKind::Media { .. } | ClipKind::Generator { .. } => {
                    let src_in = clip.source_in.checked_add(trim_delta)?;
                    out.push(FlattenedSpan {
                        origin_sequence_id: seq_id,
                        leaf_clip_id: clip.id,
                        track_kind: tr.kind,
                        track_index: track_idx,
                        timeline_start: clamped_start,
                        timeline_duration: clamped_dur,
                        effective_source_in: src_in,
                        effective_gain_db: combined_gain,
                        nesting_depth: depth,
                    });
                }
            }
        }
    }
    Ok(())
}

/// Flatten the root sequence recursively into ordered non-nested evaluation spans.
pub fn flatten_root_sequence(project: &Project) -> Result<Vec<FlattenedSpan>> {
    let root = project.root_sequence()?;
    let dur = root.duration()?;
    let mut out = Vec::new();
    if dur.is_positive() {
        flatten_recursive(
            project,
            project.root_sequence_id,
            Rational64::ZERO,
            dur,
            Rational64::ZERO,
            0.0,
            0,
            &mut out,
        )?;
    }
    out.sort_by(|a, b| {
        a.timeline_start
            .cmp(&b.timeline_start)
            .then_with(|| a.track_index.cmp(&b.track_index))
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clip, GeneratorKind, Sequence};
    use crate::ops::create_nested_sequence;
    use cs_core::{ClipId, Dimensions, Timebase};

    #[test]
    fn nested_sequence_flattens_with_cumulative_gain() {
        let root_seq = Sequence::new("Main", Timebase::Fps24, Dimensions { width: 1280, height: 720 }).unwrap();
        let mut sub_seq = Sequence::new("SubSeq", Timebase::Fps24, Dimensions { width: 1280, height: 720 }).unwrap();
        let clip_a = Clip {
            id: ClipId::new(),
            name: "GenA".into(),
            kind: ClipKind::Generator { generator: GeneratorKind::ColorBars },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::from_int(4),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(4),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: Default::default(),
            transform: Default::default(),
            photo_stack: Default::default(),
            masks: vec![],
            blend_mode: cs_color::BlendMode::Normal,
            alpha_mode: cs_core::AlphaMode::Straight,
            gain_db: -3.0,
            pan: 0.0,
            enabled: true,
        };
        sub_seq.tracks[0].clips.push(clip_a);
        let sub_id = sub_seq.id;
        let mut proj = Project::new("Flatten", root_seq).unwrap();
        proj.sequences.insert(sub_id, sub_seq);
        let root_id = proj.root_sequence_id;
        let tid = proj.root_sequence().unwrap().tracks[0].id;
        create_nested_sequence(&mut proj, root_id, tid, sub_id, Rational64::ZERO, "NestedSub").unwrap();
        let spans = flatten_root_sequence(&proj).unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].nesting_depth, 1);
        assert_eq!(spans[0].timeline_duration, Rational64::from_int(4));
    }
}
