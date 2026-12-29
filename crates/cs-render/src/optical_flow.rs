//! Block-matching motion vector estimator and optical-flow frame interpolation for retiming.

use cs_core::Result;
use cs_photo::{resample_bilinear, PhotoBuffer};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionVector {
    pub dx: f32,
    pub dy: f32,
}

/// Estimates coarse block motion vectors from `frame_a` to `frame_b` using SAD block matching.
pub fn estimate_block_motion(
    frame_a: &PhotoBuffer,
    frame_b: &PhotoBuffer,
    block_size: u32,
    search_radius: i32,
) -> (u32, u32, Vec<MotionVector>) {
    let bs = block_size.max(4);
    let cols = frame_a.width.div_ceil(bs);
    let rows = frame_a.height.div_ceil(bs);
    let mut vectors = Vec::with_capacity((cols * rows) as usize);

    for by in 0..rows {
        for bx in 0..cols {
            let x0 = (bx * bs) as i32;
            let y0 = (by * bs) as i32;
            let mut best_sad = f32::MAX;
            let mut best_dx = 0i32;
            let mut best_dy = 0i32;

            for dy in -search_radius..=search_radius {
                for dx in -search_radius..=search_radius {
                    let mut sad = 0.0f32;
                    for py in (0..bs as i32).step_by(2) {
                        let ay = (y0 + py).clamp(0, frame_a.height as i32 - 1) as u32;
                        let cy = (y0 + py + dy).clamp(0, frame_b.height as i32 - 1) as u32;
                        for px in (0..bs as i32).step_by(2) {
                            let ax = (x0 + px).clamp(0, frame_a.width as i32 - 1) as u32;
                            let cx = (x0 + px + dx).clamp(0, frame_b.width as i32 - 1) as u32;
                            let pa = frame_a.get_pixel(ax, ay);
                            let pb = frame_b.get_pixel(cx, cy);
                            sad += (pa[0] - pb[0]).abs() + (pa[1] - pb[1]).abs() + (pa[2] - pb[2]).abs();
                        }
                    }
                    if sad < best_sad {
                        best_sad = sad;
                        best_dx = dx;
                        best_dy = dy;
                    }
                }
            }
            vectors.push(MotionVector {
                dx: best_dx as f32,
                dy: best_dy as f32,
            });
        }
    }

    (cols, rows, vectors)
}

/// Synthesizes an intermediate frame at `alpha in [0, 1]` via bidirectional motion-compensated warp.
pub fn interpolate_frame_optical_flow(
    frame_a: &PhotoBuffer,
    frame_b: &PhotoBuffer,
    alpha: f32,
    block_size: u32,
) -> Result<PhotoBuffer> {
    let t = alpha.clamp(0.0, 1.0);
    let w = frame_a.width.min(frame_b.width);
    let h = frame_a.height.min(frame_b.height);
    let bs = block_size.max(4);
    let (cols, _rows, vectors) = estimate_block_motion(frame_a, frame_b, bs, 6);

    let mut out = PhotoBuffer::new(w, h, frame_a.color_space, frame_a.alpha_mode)?;
    for y in 0..h {
        let by = y / bs;
        for x in 0..w {
            let bx = x / bs;
            let mv = vectors[(by * cols + bx) as usize];
            let pa = resample_bilinear(
                frame_a,
                (x as f32) - mv.dx * t,
                (y as f32) - mv.dy * t,
            );
            let pb = resample_bilinear(
                frame_b,
                (x as f32) + mv.dx * (1.0 - t),
                (y as f32) + mv.dy * (1.0 - t),
            );
            out.set_pixel(
                x,
                y,
                [
                    pa[0] * (1.0 - t) + pb[0] * t,
                    pa[1] * (1.0 - t) + pb[1] * t,
                    pa[2] * (1.0 - t) + pb[2] * t,
                    pa[3] * (1.0 - t) + pb[3] * t,
                ],
            );
        }
    }
    Ok(out)
}
