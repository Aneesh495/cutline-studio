//! 3-band Linkwitz-Riley-style crossover multiband dynamics compressor and stereo correlation meter.

use cs_render::{apply_compressor, BiquadFilter};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MultibandCompConfig {
    pub low_mid_hz: f64,
    pub mid_high_hz: f64,
    pub threshold_db: f32,
    pub ratio: f32,
}

impl Default for MultibandCompConfig {
    fn default() -> Self {
        Self {
            low_mid_hz: 220.0,
            mid_high_hz: 3200.0,
            threshold_db: -16.0,
            ratio: 3.0,
        }
    }
}

/// Apply 3-band frequency-split dynamics compression cleanly across mono samples.
pub fn apply_multiband_compressor(samples: &mut [f32], sample_rate_hz: f64, cfg: MultibandCompConfig) {
    if samples.is_empty() {
        return;
    }
    let mut lp_low = BiquadFilter::peaking_eq(sample_rate_hz, 90.0, 0.707, 0.0);
    let _ = lp_low.process_sample(0.0);
    let mut hp_mid = BiquadFilter::high_pass(sample_rate_hz, cfg.low_mid_hz, 0.707);
    let mut hp_hi = BiquadFilter::high_pass(sample_rate_hz, cfg.mid_high_hz, 0.707);

    let mut lows = Vec::with_capacity(samples.len());
    let mut mids = Vec::with_capacity(samples.len());
    let mut highs = Vec::with_capacity(samples.len());

    for &s in samples.iter() {
        let xf = s as f64;
        let hi = hp_hi.process_sample(xf);
        let not_hi = xf - hi;
        let mid = hp_mid.process_sample(not_hi);
        let low = not_hi - mid;
        lows.push(low as f32);
        mids.push(mid as f32);
        highs.push(hi as f32);
    }

    apply_compressor(&mut lows, sample_rate_hz, cfg.threshold_db, cfg.ratio, 12.0, 120.0, 1.0);
    apply_compressor(&mut mids, sample_rate_hz, cfg.threshold_db, cfg.ratio, 6.0, 80.0, 1.0);
    apply_compressor(&mut highs, sample_rate_hz, cfg.threshold_db - 2.0, cfg.ratio, 2.0, 50.0, 1.0);

    for i in 0..samples.len() {
        samples[i] = lows[i] + mids[i] + highs[i];
    }
}

/// Compute Pearson stereo correlation coefficient in `[-1.0, +1.0]` (`+1` = mono compatible, `-1` = out-of-phase).
pub fn measure_stereo_correlation(interleaved_stereo: &[f32]) -> f32 {
    let pairs = interleaved_stereo.len() / 2;
    if pairs == 0 {
        return 1.0;
    }
    let mut sum_lr = 0.0f64;
    let mut sum_ll = 0.0f64;
    let mut sum_rr = 0.0f64;
    for ch in interleaved_stereo.chunks_exact(2) {
        let l = ch[0] as f64;
        let r = ch[1] as f64;
        sum_lr += l * r;
        sum_ll += l * l;
        sum_rr += r * r;
    }
    let denom = (sum_ll * sum_rr).sqrt();
    if denom <= 1e-12 {
        1.0
    } else {
        (sum_lr / denom).clamp(-1.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_correlation_distinguishes_mono_from_inverted_phase() {
        let mono_lr = vec![0.4f32, 0.4, -0.3, -0.3, 0.5, 0.5];
        let inv_lr = vec![0.4f32, -0.4, -0.3, 0.3, 0.5, -0.5];
        assert!((measure_stereo_correlation(&mono_lr) - 1.0).abs() < 1e-5);
        assert!((measure_stereo_correlation(&inv_lr) + 1.0).abs() < 1e-5);

        let mut buf: Vec<f32> = (0..1024).map(|i| (i as f32 * 0.05).sin() * 0.6).collect();
        apply_multiband_compressor(&mut buf, 48_000.0, MultibandCompConfig::default());
        assert!(buf.iter().all(|v| v.is_finite()));
    }
}
