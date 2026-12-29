//! Non-destructive photo editing stack, tone curves, perspective warp,
//! local adjustment masks, masked healing retouch, and batch presets.

pub mod buffer;
pub mod curves;
pub mod curves_lab;
pub mod demosaic;
pub mod denoise;
pub mod geometry;
pub mod hdr_tonemap;
pub mod heal;
pub mod morphology;
pub mod optics;
pub mod panorama;
pub mod params;
pub mod pipeline;
pub mod raw_develop;
pub mod retouch;
pub mod spot_heal_patch;
pub mod stitch_hdr;

pub use buffer::PhotoBuffer;
pub use curves::{ChannelCurves, CurvePoint, SplineCurve};
pub use curves_lab::{adjust_oklch_pixel, linear_srgb_to_oklab, oklab_to_linear_srgb};
pub use demosaic::{demosaic_bayer_malvar, BayerPattern, RawSensorFrame};
pub use denoise::{apply_bilateral_denoise, DenoiseParams};
pub use geometry::{
    compute_homography, invert_3x3, resample_bilinear, resample_lanczos3, warp_crop_perspective,
};
pub use hdr_tonemap::durand_local_tonemap;
pub use heal::{apply_heal_strokes, evaluate_local_mask};
pub use morphology::{apply_clahe_luma, guided_refine_mask};
pub use optics::{apply_lens_correction, LensCorrectionParams};
pub use panorama::stitch_horizontal_panorama;
pub use params::{
    CropRect, HealStroke, LocalAdjustment, LocalMaskShape, PerspectiveQuad, PhotoEditStack,
    PhotoPreset,
};
pub use pipeline::{apply_photo_stack, apply_photo_stack_tile, compute_affected_tiles};
pub use raw_develop::{
    apply_dehaze, apply_split_toning, recover_clipped_highlights, SplitToneParams,
};
pub use retouch::{
    apply_dodge_and_burn, decompose_frequency_separation, recombine_frequency_separation,
    DodgeBurnStroke,
};
pub use spot_heal_patch::find_best_heal_source_offset;
pub use stitch_hdr::merge_exposure_brackets;
