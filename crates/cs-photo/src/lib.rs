//! Non-destructive photo editing stack, tone curves, perspective warp,
//! local adjustment masks, masked healing retouch, and batch presets.

pub mod buffer;
pub mod curves;
pub mod geometry;
pub mod heal;
pub mod params;
pub mod pipeline;

pub use buffer::PhotoBuffer;
pub use curves::{ChannelCurves, CurvePoint, SplineCurve};
pub use geometry::{
    compute_homography, invert_3x3, resample_bilinear, resample_lanczos3, warp_crop_perspective,
};
pub use heal::{apply_heal_strokes, evaluate_local_mask};
pub use params::{
    CropRect, HealStroke, LocalAdjustment, LocalMaskShape, PerspectiveQuad, PhotoEditStack,
    PhotoPreset,
};
pub use pipeline::{apply_photo_stack, apply_photo_stack_tile, compute_affected_tiles};
