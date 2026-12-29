//! OpenColorIO-compatible color management, transfer functions, chromatic adaptation,
//! 1D/3D `.cube` LUT tetrahedral interpolation, HDR tone mapping, alpha semantics,
//! and perceptual Delta-E verification math.

pub mod lut;
pub mod matrices;
pub mod metrics;
pub mod ocio;
pub mod tonemap;
pub mod transfer;

pub use lut::{CubeLut, LutKind};
pub use matrices::{
    color_space_matrix, convert_color_space, convert_rgb, rgb_to_xyz_matrix, white_balance_gains,
    xyz_to_rgb_matrix, Mat3,
};
pub use metrics::{
    blend_pixel, ciede2000, delta_e_76, premultiply, rgb_to_lab, unpremultiply, BlendMode,
};
pub use ocio::{ColorPipeline, OcioConfig, OcioViewTransform};
pub use tonemap::{tone_map_rgb, ToneMapper};
pub use transfer::{eotf_channel, eotf_rgb, oetf_channel, oetf_rgb};
