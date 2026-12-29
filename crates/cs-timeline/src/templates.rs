//! Broadcast safe-title/action-safe guides and lower-third title templates.

use crate::subtitles::SubtitleCue;
use cs_core::{Dimensions, Rational64};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SafeGuides {
    /// Outer action-safe box normalized `[x0, y0, x1, y1]` (93% SMPTE RP 2046).
    pub action_safe: [f32; 4],
    /// Inner title-safe box normalized `[x0, y0, x1, y1]` (90% SMPTE RP 2046).
    pub title_safe: [f32; 4],
}

impl Default for SafeGuides {
    fn default() -> Self {
        Self {
            action_safe: [0.035, 0.035, 0.965, 0.965],
            title_safe: [0.05, 0.05, 0.95, 0.95],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LowerThirdTemplate {
    pub id: String,
    pub primary_text: String,
    pub secondary_text: String,
    pub accent_rgba: [u8; 4],
    pub duration: Rational64,
}

impl LowerThirdTemplate {
    pub fn to_subtitle_cues(&self, start: Rational64, dims: Dimensions) -> Vec<SubtitleCue> {
        let scale_ref = (dims.height as f32 / 1080.0).max(0.5);
        vec![
            SubtitleCue {
                id: format!("{}-title", self.id),
                start,
                end: start + self.duration,
                text: self.primary_text.clone(),
                font_family: "CutlineSans".into(),
                font_size: 32.0 * scale_ref,
                color_rgba: [255, 255, 255, 255],
                position_y: 0.78,
            },
            SubtitleCue {
                id: format!("{}-sub", self.id),
                start,
                end: start + self.duration,
                text: self.secondary_text.clone(),
                font_family: "CutlineSans".into(),
                font_size: 20.0 * scale_ref,
                color_rgba: self.accent_rgba,
                position_y: 0.86,
            },
        ]
    }
}
