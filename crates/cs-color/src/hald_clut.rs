//! Hald CLUT generator/evaluator and 3D `.cube` LUT baking from color grades.

use crate::grading::{AscCdl, HslSixVectors, ThreeWayWheels};
use crate::lut::{CubeLut, LutKind};
use cs_core::Result;

/// Bakes a multi-stage color grade (`ThreeWayWheels` + `AscCdl` + `HslSixVectors` + optional LUT)
/// into a single portable 3D `.cube` LUT of size `cube_size` (typically 17 or 33).
pub fn bake_grade_to_cube_lut(
    title: impl Into<String>,
    cube_size: usize,
    wheels: &ThreeWayWheels,
    cdl: &AscCdl,
    hsl: &HslSixVectors,
    base_lut: Option<&CubeLut>,
) -> Result<CubeLut> {
    let mut lut = CubeLut::identity_3d(cube_size)?;
    lut.title = title.into();
    lut.kind = LutKind::Lut3D;

    for entry in &mut lut.table {
        let mut rgb = *entry;
        rgb = wheels.apply(rgb);
        rgb = cdl.apply(rgb);
        rgb = hsl.apply(rgb);
        if let Some(b) = base_lut {
            rgb = b.apply(rgb);
        }
        *entry = [
            rgb[0].clamp(0.0, 1.0),
            rgb[1].clamp(0.0, 1.0),
            rgb[2].clamp(0.0, 1.0),
        ];
    }

    Ok(lut)
}

/// Generates an identity Hald CLUT image buffer of `level^3` width/height (`level = 4` -> `64x64`).
pub fn generate_hald_clut_identity(level: usize) -> (u32, u32, Vec<[f32; 4]>) {
    let l = level.clamp(2, 8);
    let side = (l * l * l) as u32;
    let total = (side as usize) * (side as usize);
    let cube_len = l * l;
    let denom = (cube_len - 1) as f32;
    let mut pixels = Vec::with_capacity(total);

    for i in 0..total {
        let r = (i % cube_len) as f32 / denom;
        let g = ((i / cube_len) % cube_len) as f32 / denom;
        let b = ((i / (cube_len * cube_len)) % cube_len) as f32 / denom;
        pixels.push([r, g, b, 1.0]);
    }
    (side, side, pixels)
}
