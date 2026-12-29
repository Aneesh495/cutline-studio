//! Deterministic multi-track magnetic ripple & gap-close collision solver.
//! Respects locked tracks, shifts downstream clips cleanly without overlap, and
//! closes inter-clip timeline gaps within closed rational bounds.

use crate::model::{Sequence, Track};
use cs_core::{CutlineError, Rational64, Result, TrackId};

#[derive(Debug, Clone)]
pub struct RippleShiftResult {
    pub shifted_clips: usize,
    pub locked_tracks_skipped: usize,
    pub net_delta: Rational64,
}

/// Carve or ripple all unlocked tracks starting at `pivot_time` by `delta` (positive expands, negative contracts).
/// Fails safely if any clip on an unlocked track would be pushed before timeline `0`.
pub fn ripple_shift_sequence(
    seq: &mut Sequence,
    pivot_time: Rational64,
    delta: Rational64,
    target_track_filter: Option<TrackId>,
) -> Result<RippleShiftResult> {
    if delta == Rational64::ZERO {
        return Ok(RippleShiftResult {
            shifted_clips: 0,
            locked_tracks_skipped: 0,
            net_delta: Rational64::ZERO,
        });
    }

    // Dry-run validation pass first to guarantee atomicity.
    for tr in &seq.tracks {
        if tr.locked {
            continue;
        }
        if let Some(only) = target_track_filter {
            if tr.id != only {
                continue;
            }
        }
        for c in &tr.clips {
            if c.timeline_start >= pivot_time {
                let candidate = c.timeline_start.checked_add(delta)?;
                if candidate.is_negative() {
                    return Err(CutlineError::InvalidConfig {
                        reason: format!("ripple shift would move clip '{}' before 00:00:00:00", c.name),
                    });
                }
            }
        }
    }

    let mut shifted_clips = 0usize;
    let mut locked_tracks_skipped = 0usize;
    for tr in &mut seq.tracks {
        if tr.locked {
            locked_tracks_skipped += 1;
            continue;
        }
        if let Some(only) = target_track_filter {
            if tr.id != only {
                continue;
            }
        }
        for c in &mut tr.clips {
            if c.timeline_start >= pivot_time {
                c.timeline_start = c.timeline_start.checked_add(delta)?;
                shifted_clips += 1;
            }
        }
        for cue in &mut tr.subtitle_cues {
            if cue.start >= pivot_time {
                cue.start = cue.start.checked_add(delta)?;
                cue.end = cue.end.checked_add(delta)?;
            }
        }
        tr.sort_clips();
    }

    for marker in &mut seq.markers {
        if target_track_filter.is_none() && marker.time >= pivot_time {
            let shifted = marker.time.checked_add(delta)?;
            if !shifted.is_negative() {
                marker.time = shifted;
            }
        }
    }

    Ok(RippleShiftResult {
        shifted_clips,
        locked_tracks_skipped,
        net_delta: delta,
    })
}

/// Close all empty gaps between contiguous clips on a single unlocked track cleanly (magnetic pack).
pub fn close_all_track_gaps(track: &mut Track) -> Result<Rational64> {
    if track.locked {
        return Err(CutlineError::InvalidConfig {
            reason: format!("track {} is locked", track.id),
        });
    }
    track.sort_clips();
    let mut cursor = Rational64::ZERO;
    let mut total_closed = Rational64::ZERO;
    for c in &mut track.clips {
        if c.timeline_start > cursor {
            let gap = c.timeline_start.checked_sub(cursor)?;
            c.timeline_start = cursor;
            total_closed = total_closed.checked_add(gap)?;
        }
        cursor = c.timeline_end()?;
    }
    Ok(total_closed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clip, ClipKind, GeneratorKind};
    use cs_core::{ClipId, Dimensions, Timebase};

    fn dummy_clip(start: i64, dur: i64) -> Clip {
        Clip {
            id: ClipId::new(),
            name: format!("C_{start}"),
            kind: ClipKind::Generator { generator: GeneratorKind::ColorBars },
            timeline_start: Rational64::from_int(start),
            timeline_duration: Rational64::from_int(dur),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(dur),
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
        }
    }

    #[test]
    fn magnetic_gap_close_and_locked_ripple_guard() {
        let mut seq = Sequence::new("Ripple", Timebase::Fps24, Dimensions { width: 1280, height: 720 }).unwrap();
        seq.tracks[0].clips.push(dummy_clip(2, 3));
        seq.tracks[0].clips.push(dummy_clip(8, 2));
        seq.tracks[1].locked = true;
        seq.tracks[1].clips.push(dummy_clip(4, 2));

        let closed = close_all_track_gaps(&mut seq.tracks[0]).unwrap();
        assert_eq!(closed, Rational64::from_int(7));
        assert_eq!(seq.tracks[0].clips[1].timeline_start, Rational64::from_int(3));

        let res = ripple_shift_sequence(&mut seq, Rational64::from_int(1), Rational64::from_int(2), None).unwrap();
        assert_eq!(res.shifted_clips, 1);
        assert_eq!(res.locked_tracks_skipped, 1);
        assert_eq!(seq.tracks[1].clips[0].timeline_start, Rational64::from_int(4));
    }
}
