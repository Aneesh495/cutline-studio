//! Audio DSP pipeline: Biquad parametric EQ, dynamic range compressor/limiter,
//! and ITU-R BS.1770-4 K-weighting loudness measurement.

use std::f64::consts::PI;

#[derive(Debug, Clone, Copy)]
pub struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn peaking_eq(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sample_rate * 0.45) / sample_rate;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn high_shelf(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sample_rate * 0.45) / sample_rate;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha)) / a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w)) / a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha)) / a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * cos_w)) / a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn high_pass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * freq_hz.clamp(10.0, sample_rate * 0.45) / sample_rate;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w) * 0.5) / a0,
            b1: (-(1.0 + cos_w)) / a0,
            b2: ((1.0 + cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn low_shelf(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(10.0, sample_rate * 0.45) / sample_rate;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha)) / a0,
            b1: (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w)) / a0,
            b2: (a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha)) / a0,
            a1: (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w)) / a0,
            a2: ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Dynamic range compressor with smooth attack/release envelope follower.
pub fn apply_compressor(
    samples: &mut [f32],
    sample_rate: f64,
    threshold_db: f32,
    ratio: f32,
    attack_ms: f32,
    release_ms: f32,
    makeup_db: f32,
) {
    let atk = (-1.0 / ((attack_ms.max(0.1) * 0.001) * sample_rate as f32)).exp();
    let rel = (-1.0 / ((release_ms.max(1.0) * 0.001) * sample_rate as f32)).exp();
    let makeup = 10.0f32.powf(makeup_db / 20.0);
    let ratio = ratio.max(1.0);
    let mut env = 0.0f32;

    for s in samples.iter_mut() {
        let mag = s.abs();
        let coeff = if mag > env { atk } else { rel };
        env = coeff * env + (1.0 - coeff) * mag;
        let env_db = if env > 1e-6 { 20.0 * env.log10() } else { -120.0 };
        let gain_db = if env_db > threshold_db {
            let over = env_db - threshold_db;
            -(over * (1.0 - 1.0 / ratio))
        } else {
            0.0
        };
        let gain = 10.0f32.powf(gain_db / 20.0) * makeup;
        *s = (*s * gain).clamp(-1.0, 1.0);
    }
}

/// Computes ITU-R BS.1770-4 K-weighted integrated loudness in LUFS for mono/stereo samples.
pub fn measure_bs1770_lufs(interleaved: &[f32], channels: usize, sample_rate: f64) -> f32 {
    if interleaved.is_empty() || channels == 0 {
        return -120.0;
    }
    let frames = interleaved.len() / channels;
    let mut shelf = vec![BiquadFilter::high_shelf(sample_rate, 1681.97, 0.7071, 4.0); channels];
    let mut hpf = vec![BiquadFilter::high_pass(sample_rate, 38.13, 0.5003); channels];

    let mut sum_energy = 0.0f64;
    for f in 0..frames {
        let mut frame_p = 0.0f64;
        for c in 0..channels {
            let x = interleaved[f * channels + c] as f64;
            let k = hpf[c].process_sample(shelf[c].process_sample(x));
            frame_p += k * k;
        }
        sum_energy += frame_p;
    }
    let mean_sq = sum_energy / (frames.max(1) as f64);
    if mean_sq <= 1e-12 {
        -120.0
    } else {
        (-0.691 + 10.0 * mean_sq.log10()) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bs1770_full_scale_sine_calibrated() {
        let sr = 48_000.0;
        let samples: Vec<f32> = (0..48_000)
            .map(|i| (2.0 * std::f32::consts::PI * 1000.0 * (i as f32) / 48_000.0).sin())
            .collect();
        let lufs = measure_bs1770_lufs(&samples, 1, sr);
        // 0 dBFS 1 kHz sine has RMS -3.01 dB, plus ~0.6 dB K-weighting at 1 kHz -> ~ -3.1 LUFS
        assert!((-4.5..=-2.0).contains(&lufs), "unexpected LUFS {lufs}");
    }
}
