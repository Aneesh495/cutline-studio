//! 2D video stabilization: block translation estimation, Gaussian trajectory smoothing,
//! and adaptive zoom-crop border compensation.

use cs_core::Result;
use cs_photo::{resample_bilinear, PhotoBuffer};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Motion2D {
    pub dx: f32,
    pub dy: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StabilizeConfig {
    pub smoothing_radius: usize,
    pub max_crop_zoom: f32,
    pub search_radius_px: i32,
}

impl Default for StabilizeConfig {
    fn default() -> Self {
        Self {
            smoothing_radius: 4,
            max_crop_zoom: 1.15,
            search_radius_px: 8,
        }
    }
}

/// Estimates global 2D translation `(dx, dy)` between `prev` and `curr` via multi-patch SAD.
pub fn estimate_frame_motion_2d(
    prev: &PhotoBuffer,
    curr: &PhotoBuffer,
    search_radius: i32,
) -> Motion2D {
    let w = prev.width.min(curr.width) as i32;
    let h = prev.height.min(curr.height) as i32;
    if w < 16 || h < 16 {
        return Motion2D::default();
    }
    let rad = search_radius.clamp(2, 24);
    let mut best_sad = f32::MAX;
    let mut best = Motion2D::default();

    for dy in -rad..=rad {
        for dx in -rad..=rad {
            let mut sad = 0.0f32;
            let mut cnt = 0.0f32;
            for y in (rad..(h - rad)).step_by(4) {
                for x in (rad..(w - rad)).step_by(4) {
                    let pa = prev.get_pixel(x as u32, y as u32);
                    let pb = curr.get_pixel((x + dx) as u32, (y + dy) as u32);
                    sad += (pa[0] - pb[0]).abs() + (pa[1] - pb[1]).abs() + (pa[2] - pb[2]).abs();
                    cnt += 1.0;
                }
            }
            let mean_sad = sad / cnt.max(1.0);
            if mean_sad < best_sad {
                best_sad = mean_sad;
                best = Motion2D {
                    dx: dx as f32,
                    dy: dy as f32,
                };
            }
        }
    }
    best
}

/// Smooths cumulative camera trajectory and returns per-frame corrective shifts.
pub fn smooth_trajectory_2d(deltas: &[Motion2D], radius: usize) -> Vec<Motion2D> {
    if deltas.is_empty() {
        return Vec::new();
    }
    let n = deltas.len();
    let mut path = Vec::with_capacity(n);
    let mut ax = 0.0f32;
    let mut ay = 0.0f32;
    for d in deltas {
        ax += d.dx;
        ay += d.dy;
        path.push(Motion2D { dx: ax, dy: ay });
    }

    let r = radius.max(1);
    let mut corrections = Vec::with_capacity(n);
    for i in 0..n {
        let lo = i.saturating_sub(r);
        let hi = (i + r).min(n - 1);
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        let cnt = (hi - lo + 1) as f32;
        for pt in &path[lo..=hi] {
            sx += pt.dx;
            sy += pt.dy;
        }
        let smooth_x = sx / cnt;
        let smooth_y = sy / cnt;
        corrections.push(Motion2D {
            dx: smooth_x - path[i].dx,
            dy: smooth_y - path[i].dy,
        });
    }
    corrections
}

/// Stabilizes a sequence of frames with smooth trajectory filtering and adaptive crop zoom.
pub fn stabilize_sequence(
    frames: &[PhotoBuffer],
    cfg: StabilizeConfig,
) -> Result<Vec<PhotoBuffer>> {
    if frames.len() <= 1 {
        return Ok(frames.to_vec());
    }
    let mut deltas = vec![Motion2D::default()];
    for i in 1..frames.len() {
        deltas.push(estimate_frame_motion_2d(
            &frames[i - 1],
            &frames[i],
            cfg.search_radius_px,
        ));
    }
    let corrections = smooth_trajectory_2d(&deltas, cfg.smoothing_radius);
    let max_shift = corrections
        .iter()
        .map(|c| c.dx.abs().max(c.dy.abs()))
        .fold(0.0f32, f32::max);
    let w = frames[0].width as f32;
    let h = frames[0].height as f32;
    let needed_zoom = (1.0 + (2.0 * max_shift) / w.min(h)).min(cfg.max_crop_zoom.max(1.0));

    let mut out = Vec::with_capacity(frames.len());
    for (i, frame) in frames.iter().enumerate() {
        let corr = corrections[i];
        let mut dst = PhotoBuffer::new(
            frame.width,
            frame.height,
            frame.color_space,
            frame.alpha_mode,
        )?;
        let cx = w * 0.5;
        let cy = h * 0.5;
        for y in 0..frame.height {
            for x in 0..frame.width {
                let sx = cx + (x as f32 - cx) / needed_zoom - corr.dx;
                let sy = cy + (y as f32 - cy) / needed_zoom - corr.dy;
                dst.set_pixel(x, y, resample_bilinear(frame, sx, sy));
            }
        }
        out.push(dst);
    }
    Ok(out)
}
