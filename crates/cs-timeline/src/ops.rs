//! NLE timeline edit operations: insert, overwrite, lift, extract, razor, ripple/roll trim,
//! slip, slide, J/L cuts, and nested compound sequence creation with cycle detection.

use crate::model::{Clip, ClipKind, Project, Sequence, TrackKind};
use cs_core::{ClipId, CutlineError, Rational64, Result, SequenceId, TrackId};

fn find_clip_index(clips: &[Clip], clip_id: ClipId) -> Result<usize> {
    clips
        .iter()
        .position(|c| c.id == clip_id)
        .ok_or_else(|| CutlineError::NotFound {
            entity: "Clip".into(),
            id: clip_id.to_string(),
        })
}

/// Inserts `clip` at `clip.timeline_start`, shifting overlapping/downstream clips right.
pub fn insert_clip(seq: &mut Sequence, track_id: TrackId, clip: Clip) -> Result<()> {
    clip.validate()?;
    let tr = seq.track_mut(track_id)?;
    let insert_at = clip.timeline_start;
    let shift = clip.timeline_duration;
    for existing in &mut tr.clips {
        if existing.timeline_start >= insert_at {
            existing.timeline_start = existing.timeline_start.checked_add(shift)?;
        }
    }
    tr.clips.push(clip);
    tr.sort_clips();
    Ok(())
}

/// Overwrites any clips overlapping `[clip.timeline_start, clip.timeline_end)`, trimming or splitting them.
pub fn overwrite_clip(seq: &mut Sequence, track_id: TrackId, clip: Clip) -> Result<()> {
    clip.validate()?;
    let tr = seq.track_mut(track_id)?;
    let new_start = clip.timeline_start;
    let new_end = clip.timeline_end()?;

    let mut updated = Vec::with_capacity(tr.clips.len() + 2);
    for mut old in tr.clips.drain(..) {
        let old_start = old.timeline_start;
        let old_end = old.timeline_end()?;
        if old_end <= new_start || old_start >= new_end {
            updated.push(old);
            continue;
        }
        // Left remainder
        if old_start < new_start {
            let left_dur = new_start.checked_sub(old_start)?;
            let mut left = old.clone();
            left.timeline_duration = left_dur;
            let src_delta = left.speed_curve.timeline_to_source_offset(left_dur)?;
            left.source_out = left.source_in.checked_add(src_delta)?;
            updated.push(left);
        }
        // Right remainder
        if old_end > new_end {
            let offset_into_old = new_end.checked_sub(old_start)?;
            let right_dur = old_end.checked_sub(new_end)?;
            let src_skip = old.speed_curve.timeline_to_source_offset(offset_into_old)?;
            old.id = ClipId::new();
            old.timeline_start = new_end;
            old.timeline_duration = right_dur;
            old.source_in = old.source_in.checked_add(src_skip)?;
            updated.push(old);
        }
    }
    updated.push(clip);
    tr.clips = updated;
    tr.sort_clips();
    Ok(())
}

/// Removes a clip leaving a gap (Lift).
pub fn lift_clip(seq: &mut Sequence, track_id: TrackId, clip_id: ClipId) -> Result<Clip> {
    let tr = seq.track_mut(track_id)?;
    let idx = find_clip_index(&tr.clips, clip_id)?;
    Ok(tr.clips.remove(idx))
}

/// Removes a clip and closes the gap by shifting downstream clips left (Extract).
pub fn extract_clip(seq: &mut Sequence, track_id: TrackId, clip_id: ClipId) -> Result<Clip> {
    let tr = seq.track_mut(track_id)?;
    let idx = find_clip_index(&tr.clips, clip_id)?;
    let removed = tr.clips.remove(idx);
    let end = removed.timeline_end()?;
    let gap = removed.timeline_duration;
    for c in &mut tr.clips {
        if c.timeline_start >= end {
            c.timeline_start = c.timeline_start.checked_sub(gap)?;
        }
    }
    tr.sort_clips();
    Ok(removed)
}

/// Splits a clip at timeline position `split_at` (Razor / Blade tool).
pub fn razor_split(
    seq: &mut Sequence,
    track_id: TrackId,
    clip_id: ClipId,
    split_at: Rational64,
) -> Result<(ClipId, ClipId)> {
    let tr = seq.track_mut(track_id)?;
    let idx = find_clip_index(&tr.clips, clip_id)?;
    let orig = tr.clips[idx].clone();
    let orig_end = orig.timeline_end()?;
    if split_at <= orig.timeline_start || split_at >= orig_end {
        return Err(CutlineError::InvalidConfig {
            reason: format!(
                "split point {split_at} must fall strictly inside [{}, {orig_end})",
                orig.timeline_start
            ),
        });
    }

    let left_dur = split_at.checked_sub(orig.timeline_start)?;
    let right_dur = orig_end.checked_sub(split_at)?;
    let src_mid_offset = orig.speed_curve.timeline_to_source_offset(left_dur)?;
    let src_mid = orig.source_in.checked_add(src_mid_offset)?;

    let mut left = orig.clone();
    left.timeline_duration = left_dur;
    left.source_out = src_mid;

    let mut right = orig;
    right.id = ClipId::new();
    right.timeline_start = split_at;
    right.timeline_duration = right_dur;
    right.source_in = src_mid;

    let right_id = right.id;
    tr.clips[idx] = left;
    tr.clips.push(right);
    tr.sort_clips();
    Ok((clip_id, right_id))
}

/// Ripple-trims the in-point of `clip_id` by `delta` (`>0` trims inward/shorter, `<0` extends earlier),
/// shifting downstream clips to preserve contiguity. Rejects negative source trim!
pub fn ripple_trim_in(
    seq: &mut Sequence,
    track_id: TrackId,
    clip_id: ClipId,
    delta: Rational64,
) -> Result<()> {
    let tr = seq.track_mut(track_id)?;
    let idx = find_clip_index(&tr.clips, clip_id)?;
    let mut clip = tr.clips[idx].clone();
    let new_dur = clip.timeline_duration.checked_sub(delta)?;
    if !new_dur.is_positive() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: clip_id.to_string(),
            reason: "ripple_trim_in would reduce duration <= 0".into(),
        });
    }
    let src_shift = if delta.is_negative() {
        let abs_shift = clip.speed_curve.timeline_to_source_offset(delta.abs()?)?;
        abs_shift.checked_mul(Rational64::from_int(-1))?
    } else {
        clip.speed_curve.timeline_to_source_offset(delta)?
    };
    let new_src_in = clip.source_in.checked_add(src_shift)?;
    if new_src_in.is_negative() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: clip_id.to_string(),
            reason: format!("negative trim rejected: source_in would become {new_src_in}"),
        });
    }

    let orig_end = clip.timeline_end()?;
    clip.source_in = new_src_in;
    clip.timeline_duration = new_dur;
    tr.clips[idx] = clip;

    // Ripple downstream clips by -delta
    for (i, c) in tr.clips.iter_mut().enumerate() {
        if i != idx && c.timeline_start >= orig_end {
            let shifted = c.timeline_start.checked_sub(delta)?;
            if shifted.is_negative() {
                return Err(CutlineError::NegativeTrimOutOfBounds {
                    clip_id: c.id.to_string(),
                    reason: "downstream clip would move before 0".into(),
                });
            }
            c.timeline_start = shifted;
        }
    }
    tr.sort_clips();
    Ok(())
}

/// Ripple-trims the out-point of `clip_id` by `delta` (`>0` extends longer, `<0` trims shorter).
pub fn ripple_trim_out(
    seq: &mut Sequence,
    track_id: TrackId,
    clip_id: ClipId,
    delta: Rational64,
) -> Result<()> {
    let tr = seq.track_mut(track_id)?;
    let idx = find_clip_index(&tr.clips, clip_id)?;
    let mut clip = tr.clips[idx].clone();
    let orig_end = clip.timeline_end()?;
    let new_dur = clip.timeline_duration.checked_add(delta)?;
    if !new_dur.is_positive() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: clip_id.to_string(),
            reason: "ripple_trim_out would reduce duration <= 0".into(),
        });
    }
    let new_src_span = clip.speed_curve.timeline_to_source_offset(new_dur)?;
    clip.timeline_duration = new_dur;
    clip.source_out = clip.source_in.checked_add(new_src_span)?;
    tr.clips[idx] = clip;

    for (i, c) in tr.clips.iter_mut().enumerate() {
        if i != idx && c.timeline_start >= orig_end {
            let shifted = c.timeline_start.checked_add(delta)?;
            if shifted.is_negative() {
                return Err(CutlineError::NegativeTrimOutOfBounds {
                    clip_id: c.id.to_string(),
                    reason: "downstream clip would move before 0".into(),
                });
            }
            c.timeline_start = shifted;
        }
    }
    tr.sort_clips();
    Ok(())
}

/// Roll trim adjusts the edit boundary between adjacent `left_clip` and `right_clip` by `delta`.
pub fn roll_trim(
    seq: &mut Sequence,
    track_id: TrackId,
    left_clip_id: ClipId,
    right_clip_id: ClipId,
    delta: Rational64,
) -> Result<()> {
    let tr = seq.track_mut(track_id)?;
    let li = find_clip_index(&tr.clips, left_clip_id)?;
    let ri = find_clip_index(&tr.clips, right_clip_id)?;
    let mut left = tr.clips[li].clone();
    let mut right = tr.clips[ri].clone();

    let new_left_dur = left.timeline_duration.checked_add(delta)?;
    let new_right_dur = right.timeline_duration.checked_sub(delta)?;
    if !new_left_dur.is_positive() || !new_right_dur.is_positive() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: left_clip_id.to_string(),
            reason: "roll_trim would collapse adjacent clip".into(),
        });
    }

    let new_boundary = left.timeline_start.checked_add(new_left_dur)?;
    let right_src_shift = if delta.is_negative() {
        let a = right.speed_curve.timeline_to_source_offset(delta.abs()?)?;
        a.checked_mul(Rational64::from_int(-1))?
    } else {
        right.speed_curve.timeline_to_source_offset(delta)?
    };
    let new_right_src_in = right.source_in.checked_add(right_src_shift)?;
    if new_right_src_in.is_negative() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: right_clip_id.to_string(),
            reason: "roll_trim would produce negative source_in".into(),
        });
    }

    left.timeline_duration = new_left_dur;
    left.source_out = left
        .source_in
        .checked_add(left.speed_curve.timeline_to_source_offset(new_left_dur)?)?;

    right.timeline_start = new_boundary;
    right.timeline_duration = new_right_dur;
    right.source_in = new_right_src_in;

    tr.clips[li] = left;
    tr.clips[ri] = right;
    tr.sort_clips();
    Ok(())
}

/// Slips source in/out within a fixed timeline window.
pub fn slip_clip(
    seq: &mut Sequence,
    track_id: TrackId,
    clip_id: ClipId,
    source_delta: Rational64,
) -> Result<()> {
    let tr = seq.track_mut(track_id)?;
    let idx = find_clip_index(&tr.clips, clip_id)?;
    let new_in = tr.clips[idx].source_in.checked_add(source_delta)?;
    let new_out = tr.clips[idx].source_out.checked_add(source_delta)?;
    if new_in.is_negative() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: clip_id.to_string(),
            reason: format!("slip_clip rejected negative source_in {new_in}"),
        });
    }
    tr.clips[idx].source_in = new_in;
    tr.clips[idx].source_out = new_out;
    Ok(())
}

/// Slides a clip along the timeline while adjusting adjacent left/right clips' durations.
pub fn slide_clip(
    seq: &mut Sequence,
    track_id: TrackId,
    clip_id: ClipId,
    delta: Rational64,
) -> Result<()> {
    let tr = seq.track_mut(track_id)?;
    tr.sort_clips();
    let idx = find_clip_index(&tr.clips, clip_id)?;
    let cur_start = tr.clips[idx].timeline_start;
    let cur_end = tr.clips[idx].timeline_end()?;
    let new_start = cur_start.checked_add(delta)?;
    if new_start.is_negative() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: clip_id.to_string(),
            reason: "slide_clip cannot move clip before 0".into(),
        });
    }
    if idx > 0 {
        let prev = &mut tr.clips[idx - 1];
        if prev.timeline_end()? == cur_start {
            let new_prev_dur = prev.timeline_duration.checked_add(delta)?;
            if !new_prev_dur.is_positive() {
                return Err(CutlineError::NegativeTrimOutOfBounds {
                    clip_id: prev.id.to_string(),
                    reason: "slide_clip would collapse preceding clip".into(),
                });
            }
            prev.timeline_duration = new_prev_dur;
        }
    }
    if idx + 1 < tr.clips.len() {
        let next_start_old = tr.clips[idx + 1].timeline_start;
        if next_start_old == cur_end {
            let new_next_dur = tr.clips[idx + 1].timeline_duration.checked_sub(delta)?;
            if !new_next_dur.is_positive() {
                return Err(CutlineError::NegativeTrimOutOfBounds {
                    clip_id: tr.clips[idx + 1].id.to_string(),
                    reason: "slide_clip would collapse following clip".into(),
                });
            }
            tr.clips[idx + 1].timeline_start = next_start_old.checked_add(delta)?;
            tr.clips[idx + 1].timeline_duration = new_next_dur;
        }
    }
    tr.clips[idx].timeline_start = new_start;
    tr.sort_clips();
    Ok(())
}

/// Applies a J-cut (`offset < 0`, audio starts before video) or L-cut (`offset > 0`, audio extends past video)
/// on an audio clip linked to a video partner.
pub fn apply_jl_cut(
    seq: &mut Sequence,
    audio_track_id: TrackId,
    audio_clip_id: ClipId,
    offset: Rational64,
) -> Result<()> {
    let tr = seq.track_mut(audio_track_id)?;
    if tr.kind != TrackKind::Audio {
        return Err(CutlineError::InvalidConfig {
            reason: "J/L cut offset must target an audio track clip".into(),
        });
    }
    let idx = find_clip_index(&tr.clips, audio_clip_id)?;
    let mut clip = tr.clips[idx].clone();
    let new_start = clip.timeline_start.checked_add(offset)?;
    if new_start.is_negative() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: audio_clip_id.to_string(),
            reason: "J-cut cannot start audio before timeline 0".into(),
        });
    }
    let new_dur = clip.timeline_duration.checked_sub(offset)?;
    if !new_dur.is_positive() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: audio_clip_id.to_string(),
            reason: "J/L cut would make audio duration <= 0".into(),
        });
    }
    let new_src_in = clip.source_in.checked_add(offset)?;
    if new_src_in.is_negative() {
        return Err(CutlineError::NegativeTrimOutOfBounds {
            clip_id: audio_clip_id.to_string(),
            reason: "J-cut cannot shift audio source_in < 0".into(),
        });
    }
    clip.timeline_start = new_start;
    clip.timeline_duration = new_dur;
    clip.source_in = new_src_in;
    clip.jl_audio_offset = clip.jl_audio_offset.checked_add(offset)?;
    tr.clips[idx] = clip;
    tr.sort_clips();
    Ok(())
}

/// Inserts a nested sequence reference into `parent_seq_id` after verifying acyclic topology.
pub fn create_nested_sequence(
    project: &mut Project,
    parent_seq_id: SequenceId,
    track_id: TrackId,
    nested_seq_id: SequenceId,
    timeline_start: Rational64,
    name: impl Into<String>,
) -> Result<ClipId> {
    if !project.sequences.contains_key(&nested_seq_id) {
        return Err(CutlineError::NotFound {
            entity: "Sequence".into(),
            id: nested_seq_id.to_string(),
        });
    }
    let nested_dur = project
        .sequences
        .get(&nested_seq_id)
        .expect("checked")
        .duration()?
        .max(Rational64::ONE);

    let clip_id = ClipId::new();
    let clip = Clip {
        id: clip_id,
        name: name.into(),
        kind: ClipKind::NestedSequence {
            sequence_id: nested_seq_id,
        },
        timeline_start,
        timeline_duration: nested_dur,
        source_in: Rational64::ZERO,
        source_out: nested_dur,
        link_group_id: None,
        jl_audio_offset: Rational64::ZERO,
        speed_curve: crate::speed::SpeedCurve::default(),
        transform: crate::keyframes::ClipTransform::default(),
        photo_stack: cs_photo::PhotoEditStack::default(),
        masks: Vec::new(),
        blend_mode: cs_color::BlendMode::Normal,
        alpha_mode: cs_core::AlphaMode::Premultiplied,
        gain_db: 0.0,
        pan: 0.0,
        enabled: true,
    };

    {
        let parent = project
            .sequences
            .get_mut(&parent_seq_id)
            .ok_or_else(|| CutlineError::NotFound {
                entity: "Sequence".into(),
                id: parent_seq_id.to_string(),
            })?;
        overwrite_clip(parent, track_id, clip)?;
    }

    // Verify no cycles were introduced; rollback if cycle detected
    if let Err(err) = project.check_nested_cycles(parent_seq_id) {
        if let Some(parent) = project.sequences.get_mut(&parent_seq_id) {
            let _ = lift_clip(parent, track_id, clip_id);
        }
        return Err(err);
    }

    Ok(clip_id)
}
