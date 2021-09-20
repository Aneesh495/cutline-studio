//! Sample-accurate audio automation envelopes and clip fade-in/fade-out curves.

use cs_core::{Rational64, Result};
use cs_media::AudioBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FadeCurve {
    Linear,
    Exponential,
    #[default]
    EqualPower,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnvelopePoint {
    pub time: Rational64,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AudioEnvelope {
    pub default_value: f32,
    pub points: Vec<EnvelopePoint>,
}

impl AudioEnvelope {
    pub fn evaluate(&self, t: Rational64) -> f32 {
        if self.points.is_empty() {
            return self.default_value;
        }
        if t <= self.points[0].time {
            return self.points[0].value;
        }
        let last = self.points.len() - 1;
        if t >= self.points[last].time {
            return self.points[last].value;
        }
        for i in 0..last {
            let a = self.points[i];
            let b = self.points[i + 1];
            if t >= a.time && t < b.time {
                let span = (b.time - a.time).to_f64();
                let u = if span > 1e-12 {
                    ((t - a.time).to_f64() / span).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                return a.value + (b.value - a.value) * u;
            }
        }
        self.points[last].value
    }
}

#[inline]
pub fn evaluate_fade(curve: FadeCurve, progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    match curve {
        FadeCurve::Linear => p,
        FadeCurve::Exponential => p * p,
        FadeCurve::EqualPower => (p * std::f32::consts::FRAC_PI_2).sin(),
        FadeCurve::SCurve => p * p * (3.0 - 2.0 * p),
    }
}

/// Applies fade-in and fade-out ramps cleanly across all channels of `buf`.
pub fn apply_clip_fades(
    buf: &mut AudioBuffer,
    fade_in_sec: f64,
    fade_out_sec: f64,
    curve: FadeCurve,
) -> Result<()> {
    let ch = buf.layout.channel_count().max(1);
    let total = buf.frame_count();
    let sr = buf.sample_rate.hz() as f64;
    let in_samples = ((fade_in_sec.max(0.0) * sr).round() as usize).min(total);
    let out_samples = ((fade_out_sec.max(0.0) * sr).round() as usize).min(total);

    for f in 0..in_samples {
        let g = evaluate_fade(curve, (f as f32) / (in_samples.max(1) as f32));
        for c in 0..ch {
            buf.samples[f * ch + c] *= g;
        }
    }
    let out_start = total.saturating_sub(out_samples);
    for f in out_start..total {
        let rem = total - 1 - f;
        let g = evaluate_fade(curve, (rem as f32) / (out_samples.max(1) as f32));
        for c in 0..ch {
            buf.samples[f * ch + c] *= g;
        }
    }
    Ok(())
}
