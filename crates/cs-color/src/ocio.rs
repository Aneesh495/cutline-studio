//! OpenColorIO-compatible view/display/working-space pipeline configuration.

use crate::lut::CubeLut;
use crate::matrices::{color_space_matrix, Mat3};
use crate::tonemap::{tone_map_rgb, ToneMapper};
use crate::transfer::{eotf_rgb, oetf_rgb};
use cs_core::{ColorSpace, CutlineError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcioViewTransform {
    pub name: String,
    pub display_space: ColorSpace,
    pub tone_mapper: ToneMapper,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcioConfig {
    pub config_version: u32,
    pub working_space: ColorSpace,
    pub default_view: OcioViewTransform,
    pub export_space: ColorSpace,
    pub export_tone_mapper: ToneMapper,
}

impl Default for OcioConfig {
    fn default() -> Self {
        Self {
            config_version: 2,
            working_space: ColorSpace::LinearRec709,
            default_view: OcioViewTransform {
                name: "sRGB View".to_string(),
                display_space: ColorSpace::Srgb,
                tone_mapper: ToneMapper::AcesFilmic,
            },
            export_space: ColorSpace::Rec709,
            export_tone_mapper: ToneMapper::AcesFilmic,
        }
    }
}

impl OcioConfig {
    pub fn validate(&self) -> Result<()> {
        if self.config_version == 0 || self.config_version > 2 {
            return Err(CutlineError::ColorError {
                reason: format!("unsupported OCIO config version {}", self.config_version),
            });
        }
        if !self.working_space.is_linear() {
            return Err(CutlineError::ColorError {
                reason: format!(
                    "working space must be linear, got {:?}",
                    self.working_space
                ),
            });
        }
        Ok(())
    }
}

/// Resolved transform chain from an input asset space through linear working space
/// and optional look LUT to an output display or export space.
#[derive(Debug, Clone)]
pub struct ColorPipeline {
    pub input_space: ColorSpace,
    pub working_space: ColorSpace,
    pub output_space: ColorSpace,
    pub idt_matrix: Mat3,
    pub odt_matrix: Mat3,
    pub tone_mapper: ToneMapper,
    pub look_lut: Option<CubeLut>,
}

impl ColorPipeline {
    pub fn new(
        input_space: ColorSpace,
        working_space: ColorSpace,
        output_space: ColorSpace,
        tone_mapper: ToneMapper,
        look_lut: Option<CubeLut>,
    ) -> Result<Self> {
        if !working_space.is_linear() {
            return Err(CutlineError::ColorError {
                reason: "working space must be linear".into(),
            });
        }
        Ok(Self {
            input_space,
            working_space,
            output_space,
            idt_matrix: color_space_matrix(input_space, working_space),
            odt_matrix: color_space_matrix(working_space, output_space),
            tone_mapper,
            look_lut,
        })
    }

    pub fn input_to_working(&self, rgb: [f32; 3]) -> [f32; 3] {
        let lin = eotf_rgb(rgb, self.input_space);
        self.idt_matrix.mul_vec(lin)
    }

    pub fn working_to_output(&self, working_rgb: [f32; 3]) -> [f32; 3] {
        let graded = if let Some(lut) = &self.look_lut {
            // Creative LUTs operate in display-encoded [0,1] domain when domain_max <= 1
            let enc = oetf_rgb(working_rgb, ColorSpace::Srgb);
            let mapped = lut.apply(enc);
            eotf_rgb(mapped, ColorSpace::Srgb)
        } else {
            working_rgb
        };
        let mapped = if self.output_space.is_hdr() {
            graded
        } else {
            tone_map_rgb(graded, self.tone_mapper, 4.0)
        };
        let dst_lin = self.odt_matrix.mul_vec(mapped);
        oetf_rgb(dst_lin, self.output_space)
    }
}
