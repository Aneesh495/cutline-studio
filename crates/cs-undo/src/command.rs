//! Reversible NLE & Photo edit actions with exact before/after state verification.

use cs_core::{ClipId, MediaId, Rational64, SequenceId, TrackId};
use cs_photo::PhotoEditStack;
use cs_timeline::{Clip, ClipTransform, Marker, Project, SpeedCurve, SubtitleCue};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum EditAction {
    InsertClip {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip: Clip,
    },
    OverwriteClip {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip: Clip,
    },
    LiftClip {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
    },
    ExtractClip {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
    },
    RazorSplit {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        split_at: Rational64,
    },
    RippleTrimIn {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        delta: Rational64,
    },
    RippleTrimOut {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        delta: Rational64,
    },
    RollTrim {
        sequence_id: SequenceId,
        track_id: TrackId,
        left_clip_id: ClipId,
        right_clip_id: ClipId,
        delta: Rational64,
    },
    ApplyJlCut {
        sequence_id: SequenceId,
        track_id: TrackId,
        audio_clip_id: ClipId,
        offset: Rational64,
    },
    SetClipPhotoStack {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        stack: PhotoEditStack,
    },
    SetMediaPhotoStack {
        media_id: MediaId,
        stack: PhotoEditStack,
    },
    SetClipTransform {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        transform: ClipTransform,
    },
    SetClipSpeedCurve {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        speed_curve: SpeedCurve,
    },
    AddMarker {
        sequence_id: SequenceId,
        marker: Marker,
    },
    AddSubtitleCue {
        sequence_id: SequenceId,
        track_id: TrackId,
        cue: SubtitleCue,
    },
    Compound {
        label: String,
        actions: Vec<EditAction>,
    },
}

impl EditAction {
    pub fn label(&self) -> String {
        match self {
            Self::InsertClip { .. } => "Insert Clip".into(),
            Self::OverwriteClip { .. } => "Overwrite Clip".into(),
            Self::LiftClip { .. } => "Lift Clip".into(),
            Self::ExtractClip { .. } => "Extract Clip".into(),
            Self::RazorSplit { .. } => "Razor Split".into(),
            Self::RippleTrimIn { .. } => "Ripple Trim In".into(),
            Self::RippleTrimOut { .. } => "Ripple Trim Out".into(),
            Self::RollTrim { .. } => "Roll Trim".into(),
            Self::ApplyJlCut { .. } => "Apply J/L Cut".into(),
            Self::SetClipPhotoStack { .. } => "Adjust Clip Color/Photo".into(),
            Self::SetMediaPhotoStack { .. } => "Adjust Photo Stack".into(),
            Self::SetClipTransform { .. } => "Update Clip Transform".into(),
            Self::SetClipSpeedCurve { .. } => "Update Speed Curve".into(),
            Self::AddMarker { .. } => "Add Marker".into(),
            Self::AddSubtitleCue { .. } => "Add Subtitle Cue".into(),
            Self::Compound { label, .. } => label.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoEntry {
    pub id: String,
    pub label: String,
    pub timestamp_utc: String,
    pub action: EditAction,
    pub before_hash: String,
    pub after_hash: String,
    /// Full deterministic snapshot of the project prior to `action` for O(1) exact rollback
    /// across arbitrarily nested sequences and ripple operations.
    pub before_snapshot: Project,
    pub after_snapshot: Project,
}

pub fn project_state_hash(project: &Project) -> String {
    let bytes = serde_json::to_vec(project).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    hex::encode(hasher.finalize())
}
