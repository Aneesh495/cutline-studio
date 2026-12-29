//! Animated keyframe tracks with step, linear, and cubic Bezier easing, plus clip transforms.

use cs_core::Rational64;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Easing {
    Step,
    #[default]
    Linear,
    CubicBezier {
        p1: [f32; 2],
        p2: [f32; 2],
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    pub time: Rational64,
    pub value: f64,
    pub easing: Easing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct KeyframeTrack {
    pub default_value: f64,
    pub keyframes: Vec<Keyframe>,
}

impl KeyframeTrack {
    pub fn constant(value: f64) -> Self {
        Self {
            default_value: value,
            keyframes: Vec::new(),
        }
    }

    pub fn insert(&mut self, kf: Keyframe) {
        self.keyframes.retain(|k| k.time != kf.time);
        self.keyframes.push(kf);
        self.keyframes.sort_by(|a, b| a.time.cmp(&b.time));
    }

    pub fn evaluate(&self, t: Rational64) -> f64 {
        if self.keyframes.is_empty() {
            return self.default_value;
        }
        if t <= self.keyframes[0].time {
            return self.keyframes[0].value;
        }
        let last = self.keyframes.len() - 1;
        if t >= self.keyframes[last].time {
            return self.keyframes[last].value;
        }

        let idx = match self.keyframes.binary_search_by(|k| k.time.cmp(&t)) {
            Ok(i) => return self.keyframes[i].value,
            Err(pos) => pos - 1,
        };

        let a = &self.keyframes[idx];
        let b = &self.keyframes[idx + 1];
        let span = (b.time - a.time).to_f64();
        if span <= 1e-12 {
            return b.value;
        }
        let u = ((t - a.time).to_f64() / span).clamp(0.0, 1.0);
        let alpha = match a.easing {
            Easing::Step => 0.0,
            Easing::Linear => u,
            Easing::CubicBezier { p1, p2 } => solve_cubic_bezier_y(u, p1, p2),
        };
        a.value + (b.value - a.value) * alpha
    }
}

fn solve_cubic_bezier_y(target_x: f64, p1: [f32; 2], p2: [f32; 2]) -> f64 {
    let (x1, y1) = (p1[0] as f64, p1[1] as f64);
    let (x2, y2) = (p2[0] as f64, p2[1] as f64);
    let bezier = |t: f64, c1: f64, c2: f64| -> f64 {
        let u = 1.0 - t;
        3.0 * u * u * t * c1 + 3.0 * u * t * t * c2 + t * t * t
    };
    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        if bezier(mid, x1, x2) < target_x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bezier(0.5 * (lo + hi), y1, y2)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipTransform {
    pub pos_x: f32,
    pub pos_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation_deg: f32,
    pub opacity: f32,
    pub animated: BTreeMap<String, KeyframeTrack>,
}

impl Default for ClipTransform {
    fn default() -> Self {
        Self {
            pos_x: 0.0,
            pos_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
            opacity: 1.0,
            animated: BTreeMap::new(),
        }
    }
}

impl ClipTransform {
    pub fn opacity_at(&self, local_t: Rational64) -> f32 {
        self.animated
            .get("opacity")
            .map(|tr| tr.evaluate(local_t) as f32)
            .unwrap_or(self.opacity)
            .clamp(0.0, 1.0)
    }

    pub fn pos_x_at(&self, local_t: Rational64) -> f32 {
        self.animated
            .get("pos_x")
            .map(|tr| tr.evaluate(local_t) as f32)
            .unwrap_or(self.pos_x)
    }

    pub fn pos_y_at(&self, local_t: Rational64) -> f32 {
        self.animated
            .get("pos_y")
            .map(|tr| tr.evaluate(local_t) as f32)
            .unwrap_or(self.pos_y)
    }

    pub fn scale_x_at(&self, local_t: Rational64) -> f32 {
        self.animated
            .get("scale_x")
            .map(|tr| tr.evaluate(local_t) as f32)
            .unwrap_or(self.scale_x)
    }

    pub fn scale_y_at(&self, local_t: Rational64) -> f32 {
        self.animated
            .get("scale_y")
            .map(|tr| tr.evaluate(local_t) as f32)
            .unwrap_or(self.scale_y)
    }

    pub fn rotation_at(&self, local_t: Rational64) -> f32 {
        self.animated
            .get("rotation_deg")
            .map(|tr| tr.evaluate(local_t) as f32)
            .unwrap_or(self.rotation_deg)
    }
}
