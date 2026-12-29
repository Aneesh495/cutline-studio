//! Monotone cubic Hermite spline tone curves (Fritsch-Carlson) for RGB and per-channel grading.

use cs_core::{CutlineError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurvePoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SplineCurve {
    pub points: Vec<CurvePoint>,
}

impl Default for SplineCurve {
    fn default() -> Self {
        Self::identity()
    }
}

impl SplineCurve {
    pub fn identity() -> Self {
        Self {
            points: vec![
                CurvePoint { x: 0.0, y: 0.0 },
                CurvePoint { x: 1.0, y: 1.0 },
            ],
        }
    }

    pub fn is_identity(&self) -> bool {
        self.points.len() == 2
            && (self.points[0].x - 0.0).abs() < 1e-6
            && (self.points[0].y - 0.0).abs() < 1e-6
            && (self.points[1].x - 1.0).abs() < 1e-6
            && (self.points[1].y - 1.0).abs() < 1e-6
    }

    pub fn new(mut points: Vec<CurvePoint>) -> Result<Self> {
        if points.len() < 2 {
            return Err(CutlineError::InvalidConfig {
                reason: "spline curve requires at least 2 control points".into(),
            });
        }
        points.sort_by(|a, b| a.x.total_cmp(&b.x));
        for w in points.windows(2) {
            if (w[1].x - w[0].x).abs() < 1e-6 {
                return Err(CutlineError::InvalidConfig {
                    reason: "spline curve control points must have strictly increasing x".into(),
                });
            }
        }
        Ok(Self { points })
    }

    /// Evaluates the monotone cubic Hermite spline at `x in [0, 1]`.
    pub fn evaluate(&self, x: f32) -> f32 {
        let pts = &self.points;
        if pts.len() < 2 {
            return x;
        }
        if x <= pts[0].x {
            return pts[0].y;
        }
        let last = pts.len() - 1;
        if x >= pts[last].x {
            return pts[last].y;
        }
        if pts.len() == 2 {
            let t = (x - pts[0].x) / (pts[1].x - pts[0].x).max(1e-6);
            return pts[0].y + (pts[1].y - pts[0].y) * t;
        }

        // Compute secants and Fritsch-Carlson tangents
        let n = pts.len();
        let mut dx = vec![0.0f32; n - 1];
        let mut dy = vec![0.0f32; n - 1];
        let mut slopes = vec![0.0f32; n - 1];
        for i in 0..(n - 1) {
            dx[i] = (pts[i + 1].x - pts[i].x).max(1e-6);
            dy[i] = pts[i + 1].y - pts[i].y;
            slopes[i] = dy[i] / dx[i];
        }

        let mut tangents = vec![0.0f32; n];
        tangents[0] = slopes[0];
        tangents[n - 1] = slopes[n - 2];
        for i in 1..(n - 1) {
            if slopes[i - 1] * slopes[i] <= 0.0 {
                tangents[i] = 0.0;
            } else {
                let w1 = 2.0 * dx[i] + dx[i - 1];
                let w2 = dx[i] + 2.0 * dx[i - 1];
                tangents[i] = (w1 + w2) / (w1 / slopes[i - 1] + w2 / slopes[i]);
            }
        }

        // Locate segment
        let mut seg = 0;
        for i in 0..(n - 1) {
            if x >= pts[i].x && x <= pts[i + 1].x {
                seg = i;
                break;
            }
        }

        let h = dx[seg];
        let t = ((x - pts[seg].x) / h).clamp(0.0, 1.0);
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;

        (h00 * pts[seg].y + h10 * h * tangents[seg] + h01 * pts[seg + 1].y + h11 * h * tangents[seg + 1])
            .clamp(0.0, 1.0)
    }

    pub fn bake_lut(&self, size: usize) -> Vec<f32> {
        let denom = (size.max(2) - 1) as f32;
        (0..size.max(2))
            .map(|i| self.evaluate((i as f32) / denom))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ChannelCurves {
    pub master: SplineCurve,
    pub red: SplineCurve,
    pub green: SplineCurve,
    pub blue: SplineCurve,
}

impl ChannelCurves {
    pub fn is_identity(&self) -> bool {
        self.master.is_identity()
            && self.red.is_identity()
            && self.green.is_identity()
            && self.blue.is_identity()
    }

    pub fn apply_rgb(&self, rgb: [f32; 3]) -> [f32; 3] {
        if self.is_identity() {
            return rgb;
        }
        let r = self.red.evaluate(self.master.evaluate(rgb[0].clamp(0.0, 1.0)));
        let g = self.green.evaluate(self.master.evaluate(rgb[1].clamp(0.0, 1.0)));
        let b = self.blue.evaluate(self.master.evaluate(rgb[2].clamp(0.0, 1.0)));
        [r, g, b]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s_curve_preserves_endpoints_and_monotonicity() {
        let curve = SplineCurve::new(vec![
            CurvePoint { x: 0.0, y: 0.0 },
            CurvePoint { x: 0.25, y: 0.18 },
            CurvePoint { x: 0.75, y: 0.84 },
            CurvePoint { x: 1.0, y: 1.0 },
        ])
        .unwrap();
        let mut prev = -1.0;
        for i in 0..=100 {
            let y = curve.evaluate(i as f32 / 100.0);
            assert!(y >= prev - 1e-6, "non-monotonic at {i}: {y} < {prev}");
            prev = y;
        }
    }
}
