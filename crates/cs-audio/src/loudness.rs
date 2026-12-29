//! EBU R128 loudness normalization and 4x oversampled True-Peak detector.

use cs_media::AudioBuffer;
use cs_render::measure_bs1770_lufs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoudnessNormalizationReport {
    pub before_lufs: f32,
    pub after_lufs: f32,
    pub applied_gain_db: f32,
    pub true_peak_dbtp: f32,
}

/// Estimates inter-sample true peak in dBTP using 4x cubic Catmull-Rom oversampling.
pub fn measure_true_peak_4x(buf: &AudioBuffer) -> f32 {
    let ch = buf.layout.channel_count();
    let frames = buf.frame_count();
    if frames < 4 {
        let max_s = buf
            .samples
            .iter()
            .fold(0.0f32, |m, &s| m.max(s.abs()));
        return if max_s > 1e-6 { 20.0 * max_s.log10() } else { -120.0 };
    }

    let mut max_tp = 0.0f32;
    for c in 0..ch {
        for f in 1..(frames - 2) {
            let y0 = buf.samples[(f - 1) * ch + c];
            let y1 = buf.samples[f * ch + c];
            let y2 = buf.samples[(f + 1) * ch + c];
            let y3 = buf.samples[(f + 2) * ch + c];
            for sub in 0..4 {
                let t = (sub as f32) * 0.25;
                let t2 = t * t;
                let t3 = t2 * t;
                let v = 0.5
                    * ((2.0 * y1)
                        + (-y0 + y2) * t
                        + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
                        + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3);
                max_tp = max_tp.max(v.abs());
            }
        }
    }
    if max_tp > 1e-6 {
        20.0 * max_tp.log10()
    } else {
        -120.0
    }
}

/// Normalizes `buf` to `target_lufs` (e.g. `-14.0` LUFS) while clamping gain so true peak
/// never exceeds `max_true_peak_dbtp` (e.g. `-1.0` dBTP).
pub fn normalize_to_lufs(
    buf: &mut AudioBuffer,
    target_lufs: f32,
    max_true_peak_dbtp: f32,
) -> LoudnessNormalizationReport {
    let ch = buf.layout.channel_count();
    let before_lufs = measure_bs1770_lufs(&buf.samples, ch, buf.sample_rate.hz() as f64);
    let current_tp = measure_true_peak_4x(buf);
    let desired_gain_db = (target_lufs - before_lufs).clamp(-24.0, 24.0);
    let max_safe_gain_db = max_true_peak_dbtp - current_tp;
    let applied_gain_db = desired_gain_db.min(max_safe_gain_db);
    let linear_gain = 10.0f32.powf(applied_gain_db / 20.0);

    for s in &mut buf.samples {
        *s = (*s * linear_gain).clamp(-1.0, 1.0);
    }

    let after_lufs = measure_bs1770_lufs(&buf.samples, ch, buf.sample_rate.hz() as f64);
    let true_peak_dbtp = measure_true_peak_4x(buf);
    LoudnessNormalizationReport {
        before_lufs,
        after_lufs,
        applied_gain_db,
        true_peak_dbtp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AudioChannelLayout, SampleRate};

    #[test]
    fn normalize_respects_true_peak_ceiling() {
        let sr = SampleRate::HZ_48000;
        let samples: Vec<f32> = (0..4800)
            .map(|i| 0.25 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48_000.0).sin())
            .collect();
        let mut buf = AudioBuffer {
            sample_rate: sr,
            layout: AudioChannelLayout::Mono,
            samples,
        };
        let rep = normalize_to_lufs(&mut buf, -14.0, -1.0);
        assert!(rep.true_peak_dbtp <= -0.9);
    }
}
