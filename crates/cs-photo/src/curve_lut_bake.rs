//! Bake any non-destructive `PhotoEditStack` (exposure, WB, contrast, tone sliders,
//! saturation, vibrance, spline curves, and chained 3D LUT) into a portable `.cube` 3D LUT.

use crate::buffer::PhotoBuffer;
use crate::params::PhotoEditStack;
use crate::pipeline::apply_photo_stack;
use cs_color::{CubeLut, LutKind};
use cs_core::{AlphaMode, ColorSpace, Result};

/// Sample a `PhotoEditStack`'s global color transform over an `N x N x N` lattice into a `CubeLut`.
/// Note: spatial crop, perspective, and local spatial masks are intentionally excluded from global 3D LUTs.
pub fn bake_photo_stack_to_cube_lut(
    stack: &PhotoEditStack,
    title: impl Into<String>,
    size: usize,
) -> Result<CubeLut> {
    let mut lut = CubeLut::identity_3d(size)?;
    lut.kind = LutKind::Lut3D;
    lut.title = title.into();

    let mut global_only = stack.clone();
    global_only.crop = Default::default();
    global_only.perspective = Default::default();
    global_only.local_adjustments.clear();
    global_only.heal_strokes.clear();
    global_only.sharpen_amount = 0.0;

    let count = lut.table.len() as u32;
    let mut strip = PhotoBuffer::new(count, 1, ColorSpace::Srgb, AlphaMode::Straight)?;
    for (idx, rgb) in lut.table.iter().enumerate() {
        strip.set_pixel(idx as u32, 0, [rgb[0], rgb[1], rgb[2], 1.0]);
    }
    let graded = apply_photo_stack(&strip, &global_only, true)?;
    for idx in 0..lut.table.len() {
        let px = graded.get_pixel(idx as u32, 0);
        lut.table[idx] = [
            px[0].clamp(0.0, 1.0),
            px[1].clamp(0.0, 1.0),
            px[2].clamp(0.0, 1.0),
        ];
    }
    Ok(lut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bake_photo_stack_to_cube_lut_captures_warm_exposure_shift() {
        let mut stack = PhotoEditStack::default();
        stack.exposure_ev = 0.75;
        stack.temperature_kelvin = 8000.0;
        let lut = bake_photo_stack_to_cube_lut(&stack, "WarmFilm", 9).unwrap();
        let mid = lut.apply([0.4, 0.4, 0.4]);
        assert!(mid[0] > 0.42 && mid[0] > mid[2]);
    }
}
