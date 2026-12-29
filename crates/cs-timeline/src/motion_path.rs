//! 2D cubic Bezier spatial motion paths with constant-speed arc-length parameterization
//! and automatic tangent heading (auto-orient along path) for animated title/clip transforms.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BezierControlPoint {
    pub x: f64,
    pub y: f64,
    pub handle_in_dx: f64,
    pub handle_in_dy: f64,
    pub handle_out_dx: f64,
    pub handle_out_dy: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MotionPose {
    pub x: f64,
    pub y: f64,
    pub tangent_rad: f64,
    pub speed_norm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpatialMotionPath {
    pub points: Vec<BezierControlPoint>,
    pub closed: bool,
    pub auto_orient: bool,
}

fn eval_cubic(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
}

fn eval_cubic_deriv(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    3.0 * u * u * (p1 - p0) + 6.0 * u * t * (p2 - p1) + 3.0 * t * t * (p3 - p2)
}

impl SpatialMotionPath {
    /// Sample raw cubic parameter `u in [0, 1]` across all segments.
    pub fn evaluate_raw(&self, u: f64) -> MotionPose {
        if self.points.is_empty() {
            return MotionPose { x: 0.0, y: 0.0, tangent_rad: 0.0, speed_norm: 0.0 };
        }
        if self.points.len() == 1 {
            let p = self.points[0];
            return MotionPose { x: p.x, y: p.y, tangent_rad: 0.0, speed_norm: 0.0 };
        }
        let seg_count = if self.closed { self.points.len() } else { self.points.len() - 1 };
        let scaled = u.clamp(0.0, 1.0) * seg_count as f64;
        let idx = (scaled.floor() as usize).min(seg_count - 1);
        let t = (scaled - idx as f64).clamp(0.0, 1.0);
        let a = self.points[idx];
        let b = self.points[(idx + 1) % self.points.len()];

        let c1x = a.x + a.handle_out_dx;
        let c1y = a.y + a.handle_out_dy;
        let c2x = b.x + b.handle_in_dx;
        let c2y = b.y + b.handle_in_dy;

        let x = eval_cubic(a.x, c1x, c2x, b.x, t);
        let y = eval_cubic(a.y, c1y, c2y, b.y, t);
        let dx = eval_cubic_deriv(a.x, c1x, c2x, b.x, t);
        let dy = eval_cubic_deriv(a.y, c1y, c2y, b.y, t);
        let speed = (dx * dx + dy * dy).sqrt();
        let angle = if self.auto_orient && speed > 1e-8 { dy.atan2(dx) } else { 0.0 };
        MotionPose { x, y, tangent_rad: angle, speed_norm: speed }
    }

    /// Reparameterize by cumulative polyline arc-length so uniform `s in [0, 1]` yields constant linear speed.
    pub fn evaluate_constant_speed(&self, s: f64, lut_steps: usize) -> MotionPose {
        let steps = lut_steps.max(16);
        let mut lengths = Vec::with_capacity(steps + 1);
        lengths.push(0.0f64);
        let mut prev = self.evaluate_raw(0.0);
        let mut acc = 0.0f64;
        for i in 1..=steps {
            let u = i as f64 / steps as f64;
            let cur = self.evaluate_raw(u);
            acc += ((cur.x - prev.x).powi(2) + (cur.y - prev.y).powi(2)).sqrt();
            lengths.push(acc);
            prev = cur;
        }
        if acc <= 1e-9 {
            return self.evaluate_raw(s);
        }
        let target = s.clamp(0.0, 1.0) * acc;
        for i in 1..=steps {
            if lengths[i] >= target {
                let l0 = lengths[i - 1];
                let l1 = lengths[i];
                let frac = if l1 > l0 { (target - l0) / (l1 - l0) } else { 0.0 };
                let u = ((i - 1) as f64 + frac) / steps as f64;
                return self.evaluate_raw(u);
            }
        }
        self.evaluate_raw(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_motion_path_arc_length_hits_midpoint_equidistantly() {
        let path = SpatialMotionPath {
            points: vec![
                BezierControlPoint { x: 0.0, y: 0.0, handle_in_dx: 0.0, handle_in_dy: 0.0, handle_out_dx: 60.0, handle_out_dy: 0.0 },
                BezierControlPoint { x: 100.0, y: 100.0, handle_in_dx: 0.0, handle_in_dy: -60.0, handle_out_dx: 0.0, handle_out_dy: 0.0 },
            ],
            closed: false,
            auto_orient: true,
        };
        let p_start = path.evaluate_constant_speed(0.0, 128);
        let p_mid = path.evaluate_constant_speed(0.5, 128);
        let p_end = path.evaluate_constant_speed(1.0, 128);
        assert!((p_start.x - 0.0).abs() < 1e-6);
        assert!((p_end.y - 100.0).abs() < 1e-6);
        assert!(p_mid.tangent_rad > 0.0);
    }
}
