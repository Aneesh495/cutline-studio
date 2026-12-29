//! Structural project diffing across sequences, tracks, clips, markers, and media assets.

use cs_timeline::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDiff {
    pub added_media: usize,
    pub removed_media: usize,
    pub modified_media: usize,
    pub added_clips: usize,
    pub removed_clips: usize,
    pub modified_clips: usize,
    pub marker_delta: isize,
    pub summary: Vec<String>,
}

impl ProjectDiff {
    pub fn is_empty(&self) -> bool {
        self.added_media == 0
            && self.removed_media == 0
            && self.modified_media == 0
            && self.added_clips == 0
            && self.removed_clips == 0
            && self.modified_clips == 0
            && self.marker_delta == 0
    }
}

pub fn diff_projects(before: &Project, after: &Project) -> ProjectDiff {
    let mut summary = Vec::new();
    let before_media: BTreeSet<_> = before.media.keys().copied().collect();
    let after_media: BTreeSet<_> = after.media.keys().copied().collect();
    let added_media = after_media.difference(&before_media).count();
    let removed_media = before_media.difference(&after_media).count();
    let mut modified_media = 0usize;
    for id in before_media.intersection(&after_media) {
        if before.media.get(id) != after.media.get(id) {
            modified_media += 1;
            summary.push(format!("Modified media asset {id}"));
        }
    }

    let mut b_clips = std::collections::BTreeMap::new();
    let mut a_clips = std::collections::BTreeMap::new();
    for seq in before.sequences.values() {
        for tr in &seq.tracks {
            for c in &tr.clips {
                b_clips.insert(c.id, c);
            }
        }
    }
    for seq in after.sequences.values() {
        for tr in &seq.tracks {
            for c in &tr.clips {
                a_clips.insert(c.id, c);
            }
        }
    }

    let added_clips = a_clips.keys().filter(|k| !b_clips.contains_key(k)).count();
    let removed_clips = b_clips.keys().filter(|k| !a_clips.contains_key(k)).count();
    let mut modified_clips = 0usize;
    for (id, ac) in &a_clips {
        if let Some(bc) = b_clips.get(id) {
            if ac != bc {
                modified_clips += 1;
                summary.push(format!("Modified clip '{}' ({id})", ac.name));
            }
        }
    }

    let b_markers: usize = before.sequences.values().map(|s| s.markers.len()).sum();
    let a_markers: usize = after.sequences.values().map(|s| s.markers.len()).sum();
    let marker_delta = (a_markers as isize) - (b_markers as isize);

    ProjectDiff {
        added_media,
        removed_media,
        modified_media,
        added_clips,
        removed_clips,
        modified_clips,
        marker_delta,
        summary,
    }
}
