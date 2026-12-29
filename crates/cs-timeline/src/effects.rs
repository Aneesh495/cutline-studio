//! Built-in video and audio effect descriptors with keyframeable parameters.

use crate::keyframes::KeyframeTrack;
use cs_core::Rational64;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "effect", rename_all = "snake_case")]
pub enum VideoEffectKind {
    GaussianBlur { radius_px: f32 },
    FilmGrain { amount: f32, size: f32 },
    DropShadow { offset_x: f32, offset_y: f32, blur: f32, opacity: f32 },
    ChromaticAberration { shift_px: f32 },
    Vignette { intensity: f32, radius: f32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "effect", rename_all = "snake_case")]
pub enum AudioEffectKind {
    ParametricEq4Band {
        low_shelf_db: f32,
        low_mid_db: f32,
        high_mid_db: f32,
        high_shelf_db: f32,
    },
    DynamicsCompressor {
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        makeup_db: f32,
    },
    LoudnessLimiter {
        ceiling_dbtp: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectInstance {
    pub id: String,
    pub enabled: bool,
    pub mix: f32,
    pub video_effect: Option<VideoEffectKind>,
    pub audio_effect: Option<AudioEffectKind>,
    pub animated_params: BTreeMap<String, KeyframeTrack>,
}

impl EffectInstance {
    pub fn param_at(&self, name: &str, local_t: Rational64, fallback: f32) -> f32 {
        self.animated_params
            .get(name)
            .map(|tr| tr.evaluate(local_t) as f32)
            .unwrap_or(fallback)
    }
}
