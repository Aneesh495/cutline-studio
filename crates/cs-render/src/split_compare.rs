//! Split-screen Wipe Before/After comparator and pixel-difference heatmap renderer.

use cs_core::Result;
use cs_photo::PhotoBuffer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareViewMode {
    SplitWipe,
    DifferenceAmplified,
    SideBySide,
}

/// Renders a visual comparison frame between `before` (original) and `after` (graded/filtered).
pub fn render_comparison_view(
    before: &PhotoBuffer,
    after: &PhotoBuffer,
    mode: CompareViewMode,
    split_x_norm: f32,
) -> Result<PhotoBuffer> {
    let w = before.width.min(after.width);
    let h = before.height.min(after.height);
    let mut out = PhotoBuffer::new(w, h, after.color_space, after.alpha_mode)?;
    let split_px = (split_x_norm.clamp(0.0, 1.0) * (w as f32)).round() as u32;

    for y in 0..h {
        for x in 0..w {
            let a = before.get_pixel(x, y);
            let b = after.get_pixel(x, y);
            let px = match mode {
                CompareViewMode::SplitWipe => {
                    if x.abs_diff(split_px) <= 1 {
                        [0.98, 0.80, 0.15, 1.0]
                    } else if x < split_px {
                        a
                    } else {
                        b
                    }
                }
                CompareViewMode::DifferenceAmplified => [
                    ((a[0] - b[0]).abs() * 6.0).clamp(0.0, 1.0),
                    ((a[1] - b[1]).abs() * 6.0).clamp(0.0, 1.0),
                    ((a[2] - b[2]).abs() * 6.0).clamp(0.0, 1.0),
                    1.0,
                ],
                CompareViewMode::SideBySide => {
                    let sx = (x * 2) % w;
                    if x < w / 2 {
                        before.get_pixel(sx, y)
                    } else {
                        after.get_pixel(sx, y)
                    }
                }
            };
            out.set_pixel(x, y, px);
        }
    }
    Ok(out)
}
