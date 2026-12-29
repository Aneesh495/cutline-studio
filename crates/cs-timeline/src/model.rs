//! Core NLE document structures: Project, Sequence, Track, Clip, Transition, Marker.

use crate::keyframes::ClipTransform;
use crate::masks::ClipMask;
use crate::speed::SpeedCurve;
use crate::subtitles::SubtitleCue;
use cs_color::{BlendMode, OcioConfig};
use cs_core::{
    AlphaMode, AudioChannelLayout, ClipId, ColorSpace, ConfigVersion, CutlineError, Dimensions,
    MarkerId, MediaId, Rational64, ResourceBudget, Result, SampleRate, SequenceId, Timebase,
    TrackId, TransitionId, VfrFrameTable,
};
use cs_photo::{PhotoEditStack, PhotoPreset};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaRole {
    Master,
    Proxy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaEntry {
    pub id: MediaId,
    pub name: String,
    pub master_path: String,
    pub proxy_path: Option<String>,
    pub sha256: String,
    pub proxy_sha256: Option<String>,
    pub is_still: bool,
    pub has_video: bool,
    pub has_audio: bool,
    pub dimensions: Dimensions,
    pub timebase: Timebase,
    pub duration: Rational64,
    pub sample_rate: SampleRate,
    pub channel_layout: AudioChannelLayout,
    pub color_space: ColorSpace,
    pub alpha_mode: AlphaMode,
    pub vfr_table: Option<VfrFrameTable>,
    pub is_online: bool,
    pub use_proxy: bool,
    pub photo_stack: PhotoEditStack,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Video,
    Audio,
    Subtitle,
    Adjustment,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GeneratorKind {
    ColorBars,
    SolidColor { rgba: [u8; 4] },
    TimecodeBurnIn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClipKind {
    Media {
        media_id: MediaId,
        is_still: bool,
    },
    NestedSequence {
        sequence_id: SequenceId,
    },
    Generator {
        generator: GeneratorKind,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub name: String,
    pub kind: ClipKind,
    pub timeline_start: Rational64,
    pub timeline_duration: Rational64,
    pub source_in: Rational64,
    pub source_out: Rational64,
    pub link_group_id: Option<Uuid>,
    /// J/L cut offset relative to linked video partner (positive = L-cut audio delay, negative = J-cut pre-lap).
    pub jl_audio_offset: Rational64,
    pub speed_curve: SpeedCurve,
    pub transform: ClipTransform,
    pub photo_stack: PhotoEditStack,
    pub masks: Vec<ClipMask>,
    pub blend_mode: BlendMode,
    pub alpha_mode: AlphaMode,
    pub gain_db: f32,
    pub pan: f32,
    pub enabled: bool,
}

impl Clip {
    pub fn timeline_end(&self) -> Result<Rational64> {
        self.timeline_start.checked_add(self.timeline_duration)
    }

    pub fn validate(&self) -> Result<()> {
        if self.timeline_start.is_negative() {
            return Err(CutlineError::InvalidConfig {
                reason: format!("clip {} has negative timeline_start", self.id),
            });
        }
        if !self.timeline_duration.is_positive() {
            return Err(CutlineError::InvalidConfig {
                reason: format!("clip {} must have positive duration", self.id),
            });
        }
        if self.source_in.is_negative() {
            return Err(CutlineError::NegativeTrimOutOfBounds {
                clip_id: self.id.to_string(),
                reason: format!("source_in {} cannot be negative", self.source_in),
            });
        }
        if self.source_out <= self.source_in {
            return Err(CutlineError::NegativeTrimOutOfBounds {
                clip_id: self.id.to_string(),
                reason: format!(
                    "source_out {} must exceed source_in {}",
                    self.source_out, self.source_in
                ),
            });
        }
        self.photo_stack.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    CrossDissolve,
    DipToColor,
    WipeLeftToRight,
    Slide,
    AudioEqualPower,
    AudioLinear,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub id: TransitionId,
    pub kind: TransitionKind,
    pub start: Rational64,
    pub duration: Rational64,
    pub from_clip: ClipId,
    pub to_clip: ClipId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    pub id: MarkerId,
    pub time: Rational64,
    pub duration: Rational64,
    pub label: String,
    pub note: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub locked: bool,
    pub muted: bool,
    pub soloed: bool,
    pub gain_db: f32,
    pub pan: f32,
    pub clips: Vec<Clip>,
    pub transitions: Vec<Transition>,
    pub subtitle_cues: Vec<SubtitleCue>,
}

impl Track {
    pub fn new(name: impl Into<String>, kind: TrackKind) -> Self {
        Self {
            id: TrackId::new(),
            name: name.into(),
            kind,
            locked: false,
            muted: false,
            soloed: false,
            gain_db: 0.0,
            pan: 0.0,
            clips: Vec::new(),
            transitions: Vec::new(),
            subtitle_cues: Vec::new(),
        }
    }

    pub fn sort_clips(&mut self) {
        self.clips.sort_by(|a, b| a.timeline_start.cmp(&b.timeline_start));
    }

    pub fn duration(&self) -> Result<Rational64> {
        let mut max_end = Rational64::ZERO;
        for c in &self.clips {
            let end = c.timeline_end()?;
            if end > max_end {
                max_end = end;
            }
        }
        for s in &self.subtitle_cues {
            if s.end > max_end {
                max_end = s.end;
            }
        }
        Ok(max_end)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: SequenceId,
    pub name: String,
    pub timebase: Timebase,
    pub dimensions: Dimensions,
    pub sample_rate: SampleRate,
    pub channel_layout: AudioChannelLayout,
    pub working_space: ColorSpace,
    pub tracks: Vec<Track>,
    pub markers: Vec<Marker>,
}

impl Sequence {
    pub fn new(
        name: impl Into<String>,
        timebase: Timebase,
        dimensions: Dimensions,
    ) -> Result<Self> {
        timebase.validate()?;
        dimensions.validate()?;
        Ok(Self {
            id: SequenceId::new(),
            name: name.into(),
            timebase,
            dimensions,
            sample_rate: SampleRate::HZ_48000,
            channel_layout: AudioChannelLayout::Stereo,
            working_space: ColorSpace::LinearRec709,
            tracks: vec![
                Track::new("V1", TrackKind::Video),
                Track::new("A1", TrackKind::Audio),
                Track::new("S1", TrackKind::Subtitle),
            ],
            markers: Vec::new(),
        })
    }

    pub fn duration(&self) -> Result<Rational64> {
        let mut max_end = Rational64::ZERO;
        for t in &self.tracks {
            let d = t.duration()?;
            if d > max_end {
                max_end = d;
            }
        }
        Ok(max_end)
    }

    pub fn track_mut(&mut self, track_id: TrackId) -> Result<&mut Track> {
        self.tracks
            .iter_mut()
            .find(|t| t.id == track_id)
            .ok_or_else(|| CutlineError::NotFound {
                entity: "Track".into(),
                id: track_id.to_string(),
            })
    }

    pub fn track(&self, track_id: TrackId) -> Result<&Track> {
        self.tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or_else(|| CutlineError::NotFound {
                entity: "Track".into(),
                id: track_id.to_string(),
            })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub schema_version: ConfigVersion,
    pub name: String,
    pub budget: ResourceBudget,
    pub ocio: OcioConfig,
    pub media: BTreeMap<MediaId, MediaEntry>,
    pub sequences: BTreeMap<SequenceId, Sequence>,
    pub root_sequence_id: SequenceId,
    pub photo_presets: Vec<PhotoPreset>,
}

impl Project {
    pub fn new(name: impl Into<String>, root_seq: Sequence) -> Result<Self> {
        let root_id = root_seq.id;
        let mut sequences = BTreeMap::new();
        sequences.insert(root_id, root_seq);
        Ok(Self {
            schema_version: ConfigVersion::CURRENT,
            name: name.into(),
            budget: ResourceBudget::default(),
            ocio: OcioConfig::default(),
            media: BTreeMap::new(),
            sequences,
            root_sequence_id: root_id,
            photo_presets: Vec::new(),
        })
    }

    pub fn validate(&self) -> Result<()> {
        self.schema_version.validate()?;
        self.budget.validate()?;
        self.ocio.validate()?;
        if !self.sequences.contains_key(&self.root_sequence_id) {
            return Err(CutlineError::NotFound {
                entity: "RootSequence".into(),
                id: self.root_sequence_id.to_string(),
            });
        }
        for seq in self.sequences.values() {
            seq.timebase.validate()?;
            seq.dimensions.validate()?;
            for tr in &seq.tracks {
                for clip in &tr.clips {
                    clip.validate()?;
                }
            }
            self.check_nested_cycles(seq.id)?;
        }
        Ok(())
    }

    pub fn check_nested_cycles(&self, start_seq: SequenceId) -> Result<()> {
        let mut visiting = HashSet::new();
        let mut visited = HashSet::new();
        self.dfs_cycles(start_seq, &mut visiting, &mut visited)
    }

    fn dfs_cycles(
        &self,
        seq_id: SequenceId,
        visiting: &mut HashSet<SequenceId>,
        visited: &mut HashSet<SequenceId>,
    ) -> Result<()> {
        if visited.contains(&seq_id) {
            return Ok(());
        }
        if !visiting.insert(seq_id) {
            return Err(CutlineError::CycleDetected {
                sequence_id: seq_id.to_string(),
            });
        }
        if let Some(seq) = self.sequences.get(&seq_id) {
            for tr in &seq.tracks {
                for clip in &tr.clips {
                    if let ClipKind::NestedSequence { sequence_id } = clip.kind {
                        self.dfs_cycles(sequence_id, visiting, visited)?;
                    }
                }
            }
        }
        visiting.remove(&seq_id);
        visited.insert(seq_id);
        Ok(())
    }

    pub fn root_sequence(&self) -> Result<&Sequence> {
        self.sequences
            .get(&self.root_sequence_id)
            .ok_or_else(|| CutlineError::NotFound {
                entity: "Sequence".into(),
                id: self.root_sequence_id.to_string(),
            })
    }

    pub fn root_sequence_mut(&mut self) -> Result<&mut Sequence> {
        let id = self.root_sequence_id;
        self.sequences
            .get_mut(&id)
            .ok_or_else(|| CutlineError::NotFound {
                entity: "Sequence".into(),
                id: id.to_string(),
            })
    }
}
