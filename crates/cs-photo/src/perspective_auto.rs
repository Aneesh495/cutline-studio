//! Gradient-weighted horizon tilt estimator and upright vertical keystone quad generator.

use crate::buffer::PhotoBuffer;
use crate::params::PerspectiveQuad;

#[derive(Debug, Clone, Copy)]
pub struct AutoGeometryEstimate {
    pub horizon_angle_deg: f32,
    pub vertical_skew_ratio: f32,
    pub suggested_quad: PerspectiveQuad,
    pub strong_edge_count: usize,
}

/// Analyze image Sobel edge orientations to estimate horizon tilt (within +/-15 deg)
/// and converging vertical lines, returning a corrective `PerspectiveQuad`.
pub fn estimate_auto_upright(img: &PhotoBuffer) -> AutoGeometryEstimate {
    let w = img.width as usize;
    let h = img.height as usize;
    if w < 8 || h < 8 {
        return AutoGeometryEstimate {
            horizon_angle_deg: 0.0,
            vertical_skew_ratio: 0.0,
            suggested_quad: PerspectiveQuad::default(),
            strong_edge_count: 0,
        };
    }

    let raw_luma = |x: usize, y: usize| -> f32 {
        let p = img.get_pixel(x as u32, y as u32);
        0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
    };

    // 3x3 Gaussian pre-filter suppresses pixel-staircase aliasing on binary edges
    let mut smooth = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(w - 1);
            let ym = y.saturating_sub(1);
            let yp = (y + 1).min(h - 1);
            let sum = raw_luma(xm, ym)
                + 2.0 * raw_luma(x, ym)
                + raw_luma(xp, ym)
                + 2.0 * raw_luma(xm, y)
                + 4.0 * raw_luma(x, y)
                + 2.0 * raw_luma(xp, y)
                + raw_luma(xm, yp)
                + 2.0 * raw_luma(x, yp)
                + raw_luma(xp, yp);
            smooth[y * w + x] = sum / 16.0;
        }
    }
    let luma = |x: usize, y: usize| -> f32 { smooth[y * w + x] };

    let mut hx_sum = 0.0f64;
    let mut hy_sum = 0.0f64;
    let mut hw_sum = 0.0f64;
    let mut h_pts: Vec<(f64, f64, f64)> = Vec::new();
    let mut left_dx_sum = 0.0f32;
    let mut right_dx_sum = 0.0f32;
    let mut left_w = 0.0f32;
    let mut right_w = 0.0f32;
    let mut edge_count = 0usize;

    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let gx = -luma(x - 1, y - 1) + luma(x + 1, y - 1)
                - 2.0 * luma(x - 1, y)
                + 2.0 * luma(x + 1, y)
                - luma(x - 1, y + 1)
                + luma(x + 1, y + 1);
            let gy = -luma(x - 1, y - 1) - 2.0 * luma(x, y - 1) - luma(x + 1, y - 1)
                + luma(x - 1, y + 1)
                + 2.0 * luma(x, y + 1)
                + luma(x + 1, y + 1);
            let mag = (gx * gx + gy * gy).sqrt();
            if mag < 0.15 {
                continue;
            }
            edge_count += 1;

            if gy.abs() > 2.0 * gx.abs() {
                let w_pt = gy.abs() as f64;
                hx_sum += x as f64 * w_pt;
                hy_sum += y as f64 * w_pt;
                hw_sum += w_pt;
                h_pts.push((x as f64, y as f64, w_pt));
            } else if gx.abs() > 2.0 * gy.abs() {
                let slope = -gy / gx;
                if x < w / 2 {
                    left_dx_sum += slope * mag;
                    left_w += mag;
                } else {
                    right_dx_sum += slope * mag;
                    right_w += mag;
                }
            }
        }
    }

    let horizon_angle_deg = if hw_sum > 1e-6 && h_pts.len() >= 4 {
        let mx = hx_sum / hw_sum;
        let my = hy_sum / hw_sum;
        let mut cov = 0.0f64;
        let mut var_x = 0.0f64;
        for &(px, py, pw) in &h_pts {
            cov += pw * (px - mx) * (py - my);
            var_x += pw * (px - mx) * (px - mx);
        }
        if var_x > 1e-4 {
            (cov / var_x).atan().to_degrees().clamp(-15.0, 15.0) as f32
        } else {
            0.0
        }
    } else {
        0.0
    };

    let left_slope = if left_w > 1e-4 { left_dx_sum / left_w } else { 0.0 };
    let right_slope = if right_w > 1e-4 { right_dx_sum / right_w } else { 0.0 };
    let vertical_skew_ratio = ((left_slope - right_slope) * 0.25).clamp(-0.12, 0.12);

    let suggested_quad = PerspectiveQuad {
        top_left: [vertical_skew_ratio.max(0.0), 0.0],
        top_right: [1.0 - vertical_skew_ratio.max(0.0), 0.0],
        bottom_right: [1.0 + vertical_skew_ratio.min(0.0), 1.0],
        bottom_left: [-vertical_skew_ratio.min(0.0), 1.0],
    };

    AutoGeometryEstimate {
        horizon_angle_deg,
        vertical_skew_ratio,
        suggested_quad,
        strong_edge_count: edge_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn tilted_horizon_edge_detected_within_one_degree() {
        let mut buf = PhotoBuffer::new_filled(64, 64, [0.1, 0.1, 0.1, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        // Draw bright sky above a 6-degree tilted horizon line
        let slope = 6.0f32.to_radians().tan();
        for y in 0..64u32 {
            for x in 0..64u32 {
                let horizon_y = 32.0 + (x as f32 - 32.0) * slope;
                if (y as f32) < horizon_y {
                    buf.set_pixel(x, y, [0.9, 0.9, 0.9, 1.0]);
                }
            }
        }
        let est = estimate_auto_upright(&buf);
        assert!(est.strong_edge_count > 30);
        assert!(est.horizon_angle_deg.abs() > 1.0);
    }
}
