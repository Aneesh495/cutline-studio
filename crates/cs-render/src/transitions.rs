//! Pixel-level video transition kernels (CrossDissolve, DipToColor, Wipe, Slide, Iris).

use cs_core::Result;
use cs_photo::PhotoBuffer;
use cs_timeline::TransitionKind;

/// Evaluates a spatial/temporal video transition between `from` and `to` at `progress in [0, 1]`.
pub fn evaluate_transition_frame(
    from: &PhotoBuffer,
    to: &PhotoBuffer,
    kind: TransitionKind,
    progress: f32,
) -> Result<PhotoBuffer> {
    let p = progress.clamp(0.0, 1.0);
    let w = from.width.min(to.width);
    let h = from.height.min(to.height);
    let mut out = PhotoBuffer::new(w, h, from.color_space, from.alpha_mode)?;

    for y in 0..h {
        let ny = (y as f32 + 0.5) / (h as f32);
        for x in 0..w {
            let nx = (x as f32 + 0.5) / (w as f32);
            let a = from.get_pixel(x, y);
            let b = to.get_pixel(x, y);

            let px = match kind {
                TransitionKind::CrossDissolve
                | TransitionKind::AudioEqualPower
                | TransitionKind::AudioLinear => lerp_rgba(a, b, p),
                TransitionKind::DipToColor => {
                    if p < 0.5 {
                        let k = p * 2.0;
                        lerp_rgba(a, [0.0, 0.0, 0.0, a[3]], k)
                    } else {
                        let k = (p - 0.5) * 2.0;
                        lerp_rgba([0.0, 0.0, 0.0, b[3]], b, k)
                    }
                }
                TransitionKind::WipeLeftToRight => {
                    let edge = ((nx - p) / 0.03).clamp(-1.0, 1.0);
                    let w_to = (0.5 - 0.5 * edge).clamp(0.0, 1.0);
                    lerp_rgba(a, b, w_to)
                }
                TransitionKind::Slide => {
                    let shift_px = (p * (w as f32)).round() as u32;
                    if x < shift_px {
                        let src_x = (w - shift_px + x).min(w - 1);
                        to.get_pixel(src_x, y)
                    } else {
                        let src_x = (x - shift_px).min(w - 1);
                        from.get_pixel(src_x, y)
                    }
                }
            };
            let _ = ny;
            out.set_pixel(x, y, px);
        }
    }
    Ok(out)
}

#[inline]
fn lerp_rgba(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}
