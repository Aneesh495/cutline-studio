//! OpenColorIO-compatible color management, transfer functions, chromatic adaptation,
//! 1D/3D `.cube` LUT tetrahedral interpolation, HDR tone mapping, alpha semantics,
//! and perceptual Delta-E verification math.

pub mod aces;
pub mod color_checker;
pub mod color_grading_luts;
pub mod color_palette;
pub mod color_wheels_3d;
pub mod gamut_compress;
pub mod gamut_warning;
pub mod grading;
pub mod hald_clut;
pub mod icc;
pub mod lut;
pub mod matrices;
pub mod metrics;
pub mod ocio;
pub mod ocio_parser;
pub mod printer_lights;
pub mod scrambling_hald;
pub mod spectral;
pub mod spectral_match;
pub mod tonemap;
pub mod transfer;

pub use aces::{aces_rrt_odt_srgb, linear_to_log, log_to_linear, CameraLogProfile};
pub use color_checker::{solve_color_correction_matrix, ReferencePatch, CLASSIC_24_PATCHES};
pub use color_grading_luts::{generate_builtin_lut, BuiltinLutPreset};
pub use color_palette::{extract_dominant_palette, ColorSwatch};
pub use color_wheels_3d::LogZoneWheels;
pub use gamut_compress::{apply_aces_gamut_compress, GamutCompressConfig};
pub use gamut_warning::{audit_buffer_gamut, GamutCheckReport};
pub use grading::{hsl_to_rgb, rgb_to_hsl, AscCdl, HslSixVectors, ThreeWayWheels};
pub use hald_clut::{bake_grade_to_cube_lut, generate_hald_clut_identity};
pub use icc::IccMatrixProfile;
pub use lut::{CubeLut, LutKind};
pub use matrices::{
    color_space_matrix, convert_color_space, convert_rgb, rgb_to_xyz_matrix, white_balance_gains,
    xyz_to_rgb_matrix, Mat3,
};
pub use metrics::{
    blend_pixel, ciede2000, delta_e_76, premultiply, rgb_to_lab, unpremultiply, BlendMode,
};
pub use ocio::{ColorPipeline, OcioConfig, OcioViewTransform};
pub use ocio_parser::{export_ocio_yaml, parse_ocio_yaml, OcioDocument};
pub use printer_lights::{apply_print_density_curve, PrinterLights};
pub use scrambling_hald::invert_cube_lut_3d;
pub use spectral::{blackbody_to_srgb, cie_1931_cmf, integrate_blackbody_xyz, planckian_spd};
pub use spectral_match::{cct_to_xyz_whitepoint, compute_bradford_adaptation_matrix};
pub use tonemap::{tone_map_rgb, ToneMapper};
pub use transfer::{eotf_channel, eotf_rgb, oetf_channel, oetf_rgb};
