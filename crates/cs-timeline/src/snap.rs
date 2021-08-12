//! Magnetic snapping grid, track source patching, and multi-track sync-lock propagation.

use crate::model::Sequence;
use cs_core::{Rational64, Result, TrackId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapTarget {
    pub time: Rational64,
    pub source_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackPatchMap {
    pub source_video: TrackId,
    pub source_audio: TrackId,
    pub sync_locked_tracks: BTreeSet<TrackId>,
}

/// Collects all edit points, clip boundaries, and markers as magnetic snap targets.
pub fn collect_snap_targets(seq: &Sequence) -> Result<Vec<SnapTarget>> {
    let mut targets = vec![SnapTarget {
        time: Rational64::ZERO,
        source_label: "Sequence Start".into(),
    }];
    for m in &seq.markers {
        targets.push(SnapTarget {
            time: m.time,
            source_label: format!("Marker: {}", m.label),
        });
    }
    for tr in &seq.tracks {
        for c in &tr.clips {
            targets.push(SnapTarget {
                time: c.timeline_start,
                source_label: format!("In: {}", c.name),
            });
            targets.push(SnapTarget {
                time: c.timeline_end()?,
                source_label: format!("Out: {}", c.name),
            });
        }
        for s in &tr.subtitle_cues {
            targets.push(SnapTarget {
                time: s.start,
                source_label: format!("Sub In: {}", s.id),
            });
            targets.push(SnapTarget {
                time: s.end,
                source_label: format!("Sub Out: {}", s.id),
            });
        }
    }
    targets.sort_by(|a, b| a.time.cmp(&b.time));
    Ok(targets)
}

/// Snaps `candidate` to the nearest target within `tolerance`, returning snapped time and label.
pub fn snap_time(
    seq: &Sequence,
    candidate: Rational64,
    tolerance: Rational64,
) -> Result<(Rational64, Option<String>)> {
    let targets = collect_snap_targets(seq)?;
    let mut best_dist = tolerance;
    let mut best: Option<SnapTarget> = None;

    for tgt in targets {
        let diff = if tgt.time >= candidate {
            tgt.time.checked_sub(candidate)?
        } else {
            candidate.checked_sub(tgt.time)?
        };
        if diff <= best_dist {
            best_dist = diff;
            best = Some(tgt);
        }
    }
    if let Some(b) = best {
        Ok((b.time, Some(b.source_label)))
    } else {
        Ok((candidate, None))
    }
}

/// Propagates a ripple delta across all sync-locked tracks at `edit_point`.
pub fn propagate_sync_lock_ripple(
    seq: &mut Sequence,
    patch: &TrackPatchMap,
    edit_point: Rational64,
    delta: Rational64,
) -> Result<usize> {
    let mut shifted = 0usize;
    for tr in &mut seq.tracks {
        if tr.locked || !patch.sync_locked_tracks.contains(&tr.id) {
            continue;
        }
        for clip in &mut tr.clips {
            if clip.timeline_start >= edit_point {
                let next = clip.timeline_start.checked_add(delta)?;
                if !next.is_negative() {
                    clip.timeline_start = next;
                    shifted += 1;
                }
            }
        }
        for cue in &mut tr.subtitle_cues {
            if cue.start >= edit_point {
                let ns = cue.start.checked_add(delta)?;
                let ne = cue.end.checked_add(delta)?;
                if !ns.is_negative() {
                    cue.start = ns;
                    cue.end = ne;
                    shifted += 1;
                }
            }
        }
        tr.sort_clips();
    }
    Ok(shifted)
}
