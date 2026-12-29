//! Transactional undo/redo stack with nested edit support and hash verification.

use crate::command::{project_state_hash, EditAction, UndoEntry};
use chrono::Utc;
use cs_core::{CutlineError, Result};
use cs_timeline::{
    apply_jl_cut, extract_clip, insert_clip, lift_clip, overwrite_clip, razor_split,
    ripple_trim_in, ripple_trim_out, roll_trim, Project,
};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct UndoStack {
    undo_entries: Vec<UndoEntry>,
    redo_entries: Vec<UndoEntry>,
    max_entries: usize,
    active_group: Option<(String, Project, Vec<EditAction>)>,
}

impl Default for UndoStack {
    fn default() -> Self {
        Self::new(500)
    }
}

impl UndoStack {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_entries: Vec::new(),
            redo_entries: Vec::new(),
            max_entries: max_entries.max(1),
            active_group: None,
        }
    }

    pub fn undo_len(&self) -> usize {
        self.undo_entries.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_entries.len()
    }

    pub fn history_labels(&self) -> Vec<String> {
        self.undo_entries.iter().map(|e| e.label.clone()).collect()
    }

    pub fn begin_group(&mut self, project: &Project, label: impl Into<String>) -> Result<()> {
        if self.active_group.is_some() {
            return Err(CutlineError::InvalidConfig {
                reason: "nested undo group already active".into(),
            });
        }
        self.active_group = Some((label.into(), project.clone(), Vec::new()));
        Ok(())
    }

    pub fn commit_group(&mut self, project: &Project) -> Result<Option<UndoEntry>> {
        let Some((label, before, actions)) = self.active_group.take() else {
            return Err(CutlineError::InvalidConfig {
                reason: "no active undo group to commit".into(),
            });
        };
        if actions.is_empty() {
            return Ok(None);
        }
        let entry = UndoEntry {
            id: Uuid::new_v4().to_string(),
            label: label.clone(),
            timestamp_utc: Utc::now().to_rfc3339(),
            action: EditAction::Compound { label, actions },
            before_hash: project_state_hash(&before),
            after_hash: project_state_hash(project),
            before_snapshot: before,
            after_snapshot: project.clone(),
        };
        self.push_entry(entry.clone());
        Ok(Some(entry))
    }

    pub fn abort_group(&mut self, project: &mut Project) -> Result<()> {
        if let Some((_, before, _)) = self.active_group.take() {
            *project = before;
        }
        Ok(())
    }

    /// Applies `action` transactionally to `project`; on any domain error, `project` is
    /// untouched. Records undo entry and clears redo stack.
    pub fn apply(&mut self, project: &mut Project, action: EditAction) -> Result<UndoEntry> {
        let before = project.clone();
        let before_hash = project_state_hash(&before);

        let mut candidate = project.clone();
        apply_action_raw(&mut candidate, &action)?;
        candidate.validate()?;

        let after_hash = project_state_hash(&candidate);
        *project = candidate;

        if let Some((_, _, ref mut actions)) = self.active_group {
            actions.push(action.clone());
            return Ok(UndoEntry {
                id: Uuid::new_v4().to_string(),
                label: action.label(),
                timestamp_utc: Utc::now().to_rfc3339(),
                action,
                before_hash,
                after_hash,
                before_snapshot: before,
                after_snapshot: project.clone(),
            });
        }

        let entry = UndoEntry {
            id: Uuid::new_v4().to_string(),
            label: action.label(),
            timestamp_utc: Utc::now().to_rfc3339(),
            action,
            before_hash,
            after_hash,
            before_snapshot: before,
            after_snapshot: project.clone(),
        };
        self.push_entry(entry.clone());
        Ok(entry)
    }

    fn push_entry(&mut self, entry: UndoEntry) {
        self.redo_entries.clear();
        if self.undo_entries.len() >= self.max_entries {
            self.undo_entries.remove(0);
        }
        self.undo_entries.push(entry);
    }

    pub fn undo(&mut self, project: &mut Project) -> Result<String> {
        let entry = self.undo_entries.pop().ok_or_else(|| CutlineError::NotFound {
            entity: "UndoEntry".into(),
            id: "empty".into(),
        })?;
        let label = entry.label.clone();
        *project = entry.before_snapshot.clone();
        self.redo_entries.push(entry);
        Ok(label)
    }

    pub fn redo(&mut self, project: &mut Project) -> Result<String> {
        let entry = self.redo_entries.pop().ok_or_else(|| CutlineError::NotFound {
            entity: "RedoEntry".into(),
            id: "empty".into(),
        })?;
        let label = entry.label.clone();
        *project = entry.after_snapshot.clone();
        self.undo_entries.push(entry);
        Ok(label)
    }
}

pub fn apply_action_raw(project: &mut Project, action: &EditAction) -> Result<()> {
    match action {
        EditAction::InsertClip {
            sequence_id,
            track_id,
            clip,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            insert_clip(seq, *track_id, clip.clone())
        }
        EditAction::OverwriteClip {
            sequence_id,
            track_id,
            clip,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            overwrite_clip(seq, *track_id, clip.clone())
        }
        EditAction::LiftClip {
            sequence_id,
            track_id,
            clip_id,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            lift_clip(seq, *track_id, *clip_id).map(|_| ())
        }
        EditAction::ExtractClip {
            sequence_id,
            track_id,
            clip_id,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            extract_clip(seq, *track_id, *clip_id).map(|_| ())
        }
        EditAction::RazorSplit {
            sequence_id,
            track_id,
            clip_id,
            split_at,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            razor_split(seq, *track_id, *clip_id, *split_at).map(|_| ())
        }
        EditAction::RippleTrimIn {
            sequence_id,
            track_id,
            clip_id,
            delta,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            ripple_trim_in(seq, *track_id, *clip_id, *delta)
        }
        EditAction::RippleTrimOut {
            sequence_id,
            track_id,
            clip_id,
            delta,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            ripple_trim_out(seq, *track_id, *clip_id, *delta)
        }
        EditAction::RollTrim {
            sequence_id,
            track_id,
            left_clip_id,
            right_clip_id,
            delta,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            roll_trim(seq, *track_id, *left_clip_id, *right_clip_id, *delta)
        }
        EditAction::ApplyJlCut {
            sequence_id,
            track_id,
            audio_clip_id,
            offset,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            apply_jl_cut(seq, *track_id, *audio_clip_id, *offset)
        }
        EditAction::SetClipPhotoStack {
            sequence_id,
            track_id,
            clip_id,
            stack,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            let tr = seq.track_mut(*track_id)?;
            let clip = tr.clips.iter_mut().find(|c| c.id == *clip_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Clip".into(),
                    id: clip_id.to_string(),
                }
            })?;
            clip.photo_stack = stack.clone();
            Ok(())
        }
        EditAction::SetMediaPhotoStack { media_id, stack } => {
            let entry = project.media.get_mut(media_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Media".into(),
                    id: media_id.to_string(),
                }
            })?;
            entry.photo_stack = stack.clone();
            Ok(())
        }
        EditAction::SetClipTransform {
            sequence_id,
            track_id,
            clip_id,
            transform,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            let tr = seq.track_mut(*track_id)?;
            let clip = tr.clips.iter_mut().find(|c| c.id == *clip_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Clip".into(),
                    id: clip_id.to_string(),
                }
            })?;
            clip.transform = transform.clone();
            Ok(())
        }
        EditAction::SetClipSpeedCurve {
            sequence_id,
            track_id,
            clip_id,
            speed_curve,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            let tr = seq.track_mut(*track_id)?;
            let clip = tr.clips.iter_mut().find(|c| c.id == *clip_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Clip".into(),
                    id: clip_id.to_string(),
                }
            })?;
            clip.speed_curve = speed_curve.clone();
            Ok(())
        }
        EditAction::AddMarker {
            sequence_id,
            marker,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            seq.markers.push(marker.clone());
            Ok(())
        }
        EditAction::AddSubtitleCue {
            sequence_id,
            track_id,
            cue,
        } => {
            let seq = project.sequences.get_mut(sequence_id).ok_or_else(|| {
                CutlineError::NotFound {
                    entity: "Sequence".into(),
                    id: sequence_id.to_string(),
                }
            })?;
            let tr = seq.track_mut(*track_id)?;
            tr.subtitle_cues.push(cue.clone());
            Ok(())
        }
        EditAction::Compound { actions, .. } => {
            for sub in actions {
                apply_action_raw(project, sub)?;
            }
            Ok(())
        }
    }
}
