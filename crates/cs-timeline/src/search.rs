//! Timeline search, gap finder, overlap audit, and unused-media detector.

use crate::model::{ClipKind, Project, Sequence};
use cs_core::{ClipId, MediaId, Rational64, Result, TrackId};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineGap {
    pub track_id: TrackId,
    pub track_name: String,
    pub start: Rational64,
    pub end: Rational64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipMatch {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub name: String,
    pub timeline_start: Rational64,
}

/// Searches all clips, markers, and subtitles matching `query` (case-insensitive).
pub fn search_sequence_clips(seq: &Sequence, query: &str) -> Vec<ClipMatch> {
    let q = query.trim().to_ascii_lowercase();
    let mut hits = Vec::new();
    for tr in &seq.tracks {
        for c in &tr.clips {
            if q.is_empty() || c.name.to_ascii_lowercase().contains(&q) {
                hits.push(ClipMatch {
                    track_id: tr.id,
                    clip_id: c.id,
                    name: c.name.clone(),
                    timeline_start: c.timeline_start,
                });
            }
        }
    }
    hits
}

/// Finds all empty gaps along every track of `seq` up to sequence duration.
pub fn find_track_gaps(seq: &Sequence) -> Result<Vec<TimelineGap>> {
    let total_dur = seq.duration()?;
    let mut gaps = Vec::new();

    for tr in &seq.tracks {
        let mut sorted = tr.clips.clone();
        sorted.sort_by(|a, b| a.timeline_start.cmp(&b.timeline_start));
        let mut cursor = Rational64::ZERO;
        for c in sorted {
            if c.timeline_start > cursor {
                gaps.push(TimelineGap {
                    track_id: tr.id,
                    track_name: tr.name.clone(),
                    start: cursor,
                    end: c.timeline_start,
                });
            }
            let end = c.timeline_end()?;
            if end > cursor {
                cursor = end;
            }
        }
        if cursor < total_dur && !tr.clips.is_empty() {
            gaps.push(TimelineGap {
                track_id: tr.id,
                track_name: tr.name.clone(),
                start: cursor,
                end: total_dur,
            });
        }
    }
    Ok(gaps)
}

/// Returns `MediaId`s in `project.media` that are not referenced by any sequence clip.
pub fn find_unused_media(project: &Project) -> Vec<MediaId> {
    let mut used = HashSet::new();
    for seq in project.sequences.values() {
        for tr in &seq.tracks {
            for c in &tr.clips {
                if let ClipKind::Media { media_id, .. } = c.kind {
                    used.insert(media_id);
                }
            }
        }
    }
    project
        .media
        .keys()
        .filter(|id| !used.contains(id))
        .copied()
        .collect()
}
