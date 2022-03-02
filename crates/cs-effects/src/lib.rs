//! Video and photo finishing effects: separable Gaussian/directional/radial/bokeh blur,
//! film grain & halation bloom, chroma/luma keying with spill suppression, and 2D stabilization.

pub mod blur;
pub mod displacement;
pub mod glitch_crt;
pub mod glow_bloom;
pub mod halation_pass;
pub mod keying;
pub mod lens_flare;
pub mod light_leaks;
pub mod lut_nodes;
pub mod mirror_tile;
pub mod noise_procedural;
pub mod particles;
pub mod split_tone_film;
pub mod stabilize;
pub mod stylize;
pub mod tilt_shift;
pub mod warp;

pub use blur::{
    apply_bokeh_blur, apply_directional_motion_blur, apply_gaussian_blur, apply_radial_zoom_blur,
    BokehParams,
};
pub use displacement::{apply_turbulence_displacement, DisplacementParams};
pub use glitch_crt::{apply_glitch_crt, GlitchCrtParams};
pub use glow_bloom::{apply_optical_bloom, BloomParams};
pub use halation_pass::{apply_emulsion_halation, HalationEmulsionParams};
pub use keying::{apply_chroma_key, apply_luma_key, ChromaKeyParams, LumaKeyParams};
pub use lens_flare::{apply_lens_flare, LensFlareParams};
pub use light_leaks::{apply_film_light_leak, apply_whip_pan_blur, LightLeakParams};
pub use lut_nodes::{GradeNode, GradeNodeGraph, GradeNodeOp};
pub use mirror_tile::{apply_kaleidoscope_mirror, KaleidoscopeParams};
pub use noise_procedural::{fbm_2d, render_fbm_cloud_layer, value_noise_2d, worley_cellular_2d};
pub use particles::{render_particles_overlay, ParticleConfig, ParticlePreset};
pub use split_tone_film::{apply_film_split_tone, SplitToneFilmParams};
pub use stabilize::{
    estimate_frame_motion_2d, smooth_trajectory_2d, stabilize_sequence, Motion2D, StabilizeConfig,
};
pub use stylize::{
    apply_chromatic_aberration, apply_clarity_highpass, apply_film_grain_and_halation,
    FilmGrainParams,
};
pub use tilt_shift::{apply_tilt_shift_blur, TiltShiftParams};
pub use warp::{
    apply_corner_pin, apply_track_matte, apply_wave_warp, CornerPinQuad, TrackMatteMode,
    WaveWarpParams,
};
