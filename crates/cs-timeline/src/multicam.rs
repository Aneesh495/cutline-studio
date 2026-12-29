//! Multi-camera sync bank (timecode & waveform offset sync) and live angle switching.

use crate::model::{Clip, ClipKind};
use cs_core::{ClipId, CutlineError, MediaId, Rational64, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MulticamAngle {
    pub angle_index: usize,
    pub label: String,
    pub media_id: MediaId,
    /// Sync offset relative to master clock (`source_time = bank_time + sync_offset`).
    pub sync_offset: Rational64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AngleCut {
    pub timeline_time: Rational64,
    pub angle_index: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MulticamBank {
    pub name: String,
    pub angles: Vec<MulticamAngle>,
    pub cuts: Vec<AngleCut>,
}

impl MulticamBank {
    pub fn new(name: impl Into<String>, angles: Vec<MulticamAngle>) -> Result<Self> {
        if angles.is_empty() {
            return Err(CutlineError::InvalidConfig {
                reason: "MulticamBank requires at least one camera angle".into(),
            });
        }
        Ok(Self {
            name: name.into(),
            angles,
            cuts: vec![AngleCut {
                timeline_time: Rational64::ZERO,
                angle_index: 0,
            }],
        })
    }

    pub fn add_angle_switch(&mut self, timeline_time: Rational64, angle_index: usize) -> Result<()> {
        if angle_index >= self.angles.len() {
            return Err(CutlineError::InvalidConfig {
                reason: format!("angle_index {angle_index} out of bounds"),
            });
        }
        self.cuts.retain(|c| c.timeline_time != timeline_time);
        self.cuts.push(AngleCut {
            timeline_time,
            angle_index,
        });
        self.cuts.sort_by(|a, b| a.timeline_time.cmp(&b.timeline_time));
        Ok(())
    }

    /// Flattens multicam angle switches into concrete contiguous `Clip` edits for a video track.
    pub fn flatten_to_clips(&self, total_duration: Rational64) -> Result<Vec<Clip>> {
        let mut out = Vec::new();
        for i in 0..self.cuts.len() {
            let cur = &self.cuts[i];
            let next_t = if i + 1 < self.cuts.len() {
                self.cuts[i + 1].timeline_time.min(total_duration)
            } else {
                total_duration
            };
            if next_t <= cur.timeline_time {
                continue;
            }
            let dur = next_t.checked_sub(cur.timeline_time)?;
            let angle = &self.angles[cur.angle_index];
            let src_in = cur.timeline_time.checked_add(angle.sync_offset)?;
            if src_in.is_negative() {
                return Err(CutlineError::NegativeTrimOutOfBounds {
                    clip_id: angle.label.clone(),
                    reason: "multicam angle sync offset produces negative source_in".into(),
                });
            }
            out.push(Clip {
                id: ClipId::new(),
                name: format!("{} ({})", self.name, angle.label),
                kind: ClipKind::Media {
                    media_id: angle.media_id,
                    is_still: false,
                },
                timeline_start: cur.timeline_time,
                timeline_duration: dur,
                source_in: src_in,
                source_out: src_in.checked_add(dur)?,
                link_group_id: None,
                jl_audio_offset: Rational64::ZERO,
                speed_curve: crate::speed::SpeedCurve::default(),
                transform: crate::keyframes::ClipTransform::default(),
                photo_stack: cs_photo::PhotoEditStack::default(),
                masks: Vec::new(),
                blend_mode: cs_color::BlendMode::Normal,
                alpha_mode: cs_core::AlphaMode::Opaque,
                gain_db: 0.0,
                pan: 0.0,
                enabled: true,
            });
        }
        Ok(out)
    }
}
