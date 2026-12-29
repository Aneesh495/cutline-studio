//! Video and photo finishing effects: separable Gaussian/directional/radial/bokeh blur,
//! film grain & halation bloom, chroma/luma keying with spill suppression, and 2D stabilization.

pub mod blur;
pub mod keying;
pub mod stabilize;
pub mod stylize;

pub use blur::{
    apply_bokeh_blur, apply_directional_motion_blur, apply_gaussian_blur, apply_radial_zoom_blur,
    BokehParams,
};
pub use keying::{apply_chroma_key, apply_luma_key, ChromaKeyParams, LumaKeyParams};
pub use stabilize::{
    estimate_frame_motion_2d, smooth_trajectory_2d, stabilize_sequence, Motion2D, StabilizeConfig,
};
pub use stylize::{
    apply_chromatic_aberration, apply_clarity_highpass, apply_film_grain_and_halation,
    FilmGrainParams,
};
