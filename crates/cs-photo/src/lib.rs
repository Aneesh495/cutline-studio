//! Non-destructive photo editing stack, tone curves, perspective warp,
//! local adjustment masks, masked healing retouch, and batch presets.

pub mod buffer;
pub mod clarity_detail;
pub mod color_balance_match;
pub mod curve_lut_bake;
pub mod curves;
pub mod curves_lab;
pub mod curves_preset_lut;
pub mod demosaic;
pub mod denoise;
pub mod dodge_burn_mask;
pub mod geometry;
pub mod hdr_merge_align;
pub mod hdr_tonemap;
pub mod heal;
pub mod lens_profile_db;
pub mod morphology;
pub mod optics;
pub mod panorama;
pub mod params;
pub mod perspective_auto;
pub mod pipeline;
pub mod presets_builtin;
pub mod raw_develop;
pub mod red_eye;
pub mod retouch;
pub mod skin_tone_preserve;
pub mod spot_heal_patch;
pub mod stitch_hdr;
pub mod tone_eq;
pub mod vignette_grain;

pub use buffer::PhotoBuffer;
pub use clarity_detail::{apply_clarity_and_halation, ClarityAndOrtonParams};
pub use color_balance_match::{compute_channel_stats, match_shot_color_statistics, ChannelStats};
pub use curve_lut_bake::bake_photo_stack_to_cube_lut;
pub use curves::{ChannelCurves, CurvePoint, SplineCurve};
pub use curves_lab::{adjust_oklch_pixel, linear_srgb_to_oklab, oklab_to_linear_srgb};
pub use curves_preset_lut::{compute_mertens_weights, fuse_mertens_brackets};
pub use demosaic::{demosaic_bayer_malvar, BayerPattern, RawSensorFrame};
pub use denoise::{apply_bilateral_denoise, DenoiseParams};
pub use dodge_burn_mask::{apply_chromatic_defringe, DefringeParams};
pub use geometry::{
    compute_homography, invert_3x3, resample_bilinear, resample_lanczos3, warp_crop_perspective,
};
pub use hdr_merge_align::{estimate_bracket_translation, shift_buffer_clamped, BracketShiftOffset};
pub use hdr_tonemap::durand_local_tonemap;
pub use heal::{apply_heal_strokes, evaluate_local_mask};
pub use lens_profile_db::{builtin_lens_profiles, find_closest_lens_profile, CinemaLensProfile};
pub use morphology::{apply_clahe_luma, guided_refine_mask};
pub use optics::{apply_lens_correction, LensCorrectionParams};
pub use panorama::stitch_horizontal_panorama;
pub use params::{
    CropRect, HealStroke, LocalAdjustment, LocalMaskShape, PerspectiveQuad, PhotoEditStack,
    PhotoPreset,
};
pub use perspective_auto::{estimate_auto_upright, AutoGeometryEstimate};
pub use pipeline::{apply_photo_stack, apply_photo_stack_tile, compute_affected_tiles};
pub use presets_builtin::builtin_photo_presets;
pub use raw_develop::{
    apply_dehaze, apply_split_toning, recover_clipped_highlights, SplitToneParams,
};
pub use red_eye::{apply_red_eye_correction, RedEyeTarget};
pub use retouch::{
    apply_dodge_and_burn, decompose_frequency_separation, recombine_frequency_separation,
    DodgeBurnStroke,
};
pub use skin_tone_preserve::{apply_skin_tone_protection, skin_hue_weight, SkinProtectionParams};
pub use spot_heal_patch::find_best_heal_source_offset;
pub use stitch_hdr::merge_exposure_brackets;
pub use tone_eq::{apply_zone_tone_equalizer, ZoneToneEqualizer};
pub use vignette_grain::{apply_vignette_and_grain, VignetteGrainParams};
