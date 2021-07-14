//! Local adjustment mask rasterization and masked healing / retouching.

use crate::buffer::PhotoBuffer;
use crate::geometry::resample_bilinear;
use crate::params::{HealStroke, LocalMaskShape};

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Evaluates mask strength in `[0.0, 1.0]` at normalized coordinates `(nx, ny)`.
pub fn evaluate_local_mask(mask: &LocalMaskShape, nx: f32, ny: f32) -> f32 {
    match mask {
        LocalMaskShape::Radial {
            center_x,
            center_y,
            radius_x,
            radius_y,
            feather,
            invert,
        } => {
            let dx = (nx - center_x) / radius_x.max(1e-4);
            let dy = (ny - center_y) / radius_y.max(1e-4);
            let d = (dx * dx + dy * dy).sqrt();
            let f = feather.clamp(0.01, 1.0);
            let raw = 1.0 - smoothstep(1.0 - f, 1.0 + f * 0.5, d);
            if *invert { 1.0 - raw } else { raw }
        }
        LocalMaskShape::LinearGradient {
            start_x,
            start_y,
            end_x,
            end_y,
        } => {
            let vx = end_x - start_x;
            let vy = end_y - start_y;
            let len2 = vx * vx + vy * vy;
            if len2 < 1e-8 {
                return 0.0;
            }
            let t = ((nx - start_x) * vx + (ny - start_y) * vy) / len2;
            1.0 - smoothstep(0.0, 1.0, t)
        }
        LocalMaskShape::Brush {
            points,
            radius,
            feather,
        } => {
            if points.is_empty() {
                return 0.0;
            }
            let r = radius.max(1e-4);
            let inner = r * (1.0 - feather.clamp(0.0, 0.99));
            let mut max_w = 0.0f32;
            for pt in points {
                let d = ((nx - pt[0]).powi(2) + (ny - pt[1]).powi(2)).sqrt();
                if d <= r {
                    let w = 1.0 - smoothstep(inner, r, d);
                    if w > max_w {
                        max_w = w;
                    }
                }
            }
            max_w
        }
    }
}

/// Applies masked healing retouch strokes by blending seamless neighborhood color
/// estimation with frequency-matched patch samples from `source_offset`.
pub fn apply_heal_strokes(buf: &mut PhotoBuffer, strokes: &[HealStroke]) {
    let active: Vec<&HealStroke> = strokes
        .iter()
        .filter(|s| s.enabled && !s.points.is_empty())
        .collect();
    if active.is_empty() {
        return;
    }

    let snapshot = buf.clone();
    let w = buf.width as f32;
    let h = buf.height as f32;

    for y in 0..buf.height {
        let ny = (y as f32 + 0.5) / h;
        for x in 0..buf.width {
            let nx = (x as f32 + 0.5) / w;
            let mut cur = snapshot.get_pixel(x, y);

            for stroke in &active {
                let r = stroke.radius.max(1e-4);
                let inner = r * (1.0 - stroke.feather.clamp(0.0, 0.98));
                let mut weight = 0.0f32;
                for pt in &stroke.points {
                    let d = ((nx - pt[0]).powi(2) + (ny - pt[1]).powi(2)).sqrt();
                    if d <= r {
                        let w_pt = 1.0 - smoothstep(inner, r, d);
                        weight = weight.max(w_pt);
                    }
                }
                if weight <= 1e-4 {
                    continue;
                }

                // Sample texture patch from source_offset
                let sx = (nx + stroke.source_offset[0]) * w - 0.5;
                let sy = (ny + stroke.source_offset[1]) * h - 0.5;
                let patch = resample_bilinear(&snapshot, sx, sy);

                // Smooth ring boundary estimate for seamless color matching
                let ring_r_px = (r * w.min(h) * 1.35).max(2.0);
                let mut ring_dst = [0.0f32; 4];
                let mut ring_src = [0.0f32; 4];
                let dirs = [
                    (1.0, 0.0),
                    (-1.0, 0.0),
                    (0.0, 1.0),
                    (0.0, -1.0),
                    (0.707, 0.707),
                    (-0.707, -0.707),
                ];
                for &(dx, dy) in &dirs {
                    let bx = (x as f32) + dx * ring_r_px;
                    let by = (y as f32) + dy * ring_r_px;
                    let dp = resample_bilinear(&snapshot, bx, by);
                    let sp = resample_bilinear(
                        &snapshot,
                        bx + stroke.source_offset[0] * w,
                        by + stroke.source_offset[1] * h,
                    );
                    for c in 0..4 {
                        ring_dst[c] += dp[c] / 6.0;
                        ring_src[c] += sp[c] / 6.0;
                    }
                }

                let t_blend = stroke.texture_blend.clamp(0.0, 1.0);
                for c in 0..3 {
                    // Frequency-separated healing: target low-freq + source high-freq detail
                    let detail = patch[c] - ring_src[c];
                    let healed = ring_dst[c] + detail * t_blend;
                    cur[c] = cur[c] * (1.0 - weight) + healed.max(0.0) * weight;
                }
            }
            buf.set_pixel(x, y, cur);
        }
    }
}
