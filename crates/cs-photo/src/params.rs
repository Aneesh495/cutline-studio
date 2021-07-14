//! Non-destructive photo parameter stack, crop, perspective, local masks, heal strokes, and presets.

use crate::curves::ChannelCurves;
use cs_color::CubeLut;
use cs_core::{CutlineError, Result};
use serde::{Deserialize, Serialize};

/// Normalized `[0, 1]` crop rectangle with optional straighten rotation in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CropRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub straighten_deg: f32,
}

impl Default for CropRect {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
            straighten_deg: 0.0,
        }
    }
}

impl CropRect {
    pub fn is_identity(&self) -> bool {
        self.x.abs() < 1e-5
            && self.y.abs() < 1e-5
            && (self.width - 1.0).abs() < 1e-5
            && (self.height - 1.0).abs() < 1e-5
            && self.straighten_deg.abs() < 1e-5
    }

    pub fn validate(&self) -> Result<()> {
        if self.width <= 0.01
            || self.height <= 0.01
            || self.x < 0.0
            || self.y < 0.0
            || self.x + self.width > 1.0001
            || self.y + self.height > 1.0001
        {
            return Err(CutlineError::InvalidConfig {
                reason: format!(
                    "invalid crop rect ({}, {}, {}, {})",
                    self.x, self.y, self.width, self.height
                ),
            });
        }
        Ok(())
    }
}

/// Four normalized destination corners (TL, TR, BR, BL) for perspective keystone correction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PerspectiveQuad {
    pub top_left: [f32; 2],
    pub top_right: [f32; 2],
    pub bottom_right: [f32; 2],
    pub bottom_left: [f32; 2],
}

impl Default for PerspectiveQuad {
    fn default() -> Self {
        Self {
            top_left: [0.0, 0.0],
            top_right: [1.0, 0.0],
            bottom_right: [1.0, 1.0],
            bottom_left: [0.0, 1.0],
        }
    }
}

impl PerspectiveQuad {
    pub fn is_identity(&self) -> bool {
        let d = Self::default();
        dist2(self.top_left, d.top_left) < 1e-8
            && dist2(self.top_right, d.top_right) < 1e-8
            && dist2(self.bottom_right, d.bottom_right) < 1e-8
            && dist2(self.bottom_left, d.bottom_left) < 1e-8
    }
}

#[inline]
fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum LocalMaskShape {
    Radial {
        center_x: f32,
        center_y: f32,
        radius_x: f32,
        radius_y: f32,
        feather: f32,
        invert: bool,
    },
    LinearGradient {
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
    },
    Brush {
        points: Vec<[f32; 2]>,
        radius: f32,
        feather: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalAdjustment {
    pub id: String,
    pub enabled: bool,
    pub mask: LocalMaskShape,
    pub exposure_ev: f32,
    pub saturation: f32,
    pub temperature_shift: f32,
    pub clarity: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealStroke {
    pub id: String,
    pub enabled: bool,
    /// Target points along stroke in normalized `[0, 1]` coordinates.
    pub points: Vec<[f32; 2]>,
    pub radius: f32,
    pub feather: f32,
    /// Offset `(dx, dy)` in normalized coordinates to sample clone/heal texture from.
    pub source_offset: [f32; 2],
    /// `0.0` = pure smooth boundary infill, `1.0` = full frequency-matched patch clone.
    pub texture_blend: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotoEditStack {
    pub exposure_ev: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
    pub temperature_kelvin: f32,
    pub tint: f32,
    pub saturation: f32,
    pub vibrance: f32,
    pub sharpen_amount: f32,
    pub curves: ChannelCurves,
    pub crop: CropRect,
    pub perspective: PerspectiveQuad,
    pub local_adjustments: Vec<LocalAdjustment>,
    pub heal_strokes: Vec<HealStroke>,
    pub lut: Option<CubeLut>,
}

impl Default for PhotoEditStack {
    fn default() -> Self {
        Self {
            exposure_ev: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            temperature_kelvin: 6500.0,
            tint: 0.0,
            saturation: 1.0,
            vibrance: 0.0,
            sharpen_amount: 0.0,
            curves: ChannelCurves::default(),
            crop: CropRect::default(),
            perspective: PerspectiveQuad::default(),
            local_adjustments: Vec::new(),
            heal_strokes: Vec::new(),
            lut: None,
        }
    }
}

impl PhotoEditStack {
    pub fn validate(&self) -> Result<()> {
        self.crop.validate()?;
        if !(2000.0..=25000.0).contains(&self.temperature_kelvin) {
            return Err(CutlineError::InvalidConfig {
                reason: format!(
                    "temperature_kelvin must be 2000..=25000, got {}",
                    self.temperature_kelvin
                ),
            });
        }
        Ok(())
    }
}

/// Named batch preset applicable to multiple photos or timeline clips.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotoPreset {
    pub name: String,
    pub description: String,
    pub preserve_crop: bool,
    pub stack: PhotoEditStack,
}

impl PhotoPreset {
    pub fn apply_to(&self, target: &mut PhotoEditStack) {
        let saved_crop = target.crop;
        let saved_persp = target.perspective;
        let saved_heal = target.heal_strokes.clone();
        *target = self.stack.clone();
        if self.preserve_crop {
            target.crop = saved_crop;
            target.perspective = saved_persp;
            target.heal_strokes = saved_heal;
        }
    }
}
