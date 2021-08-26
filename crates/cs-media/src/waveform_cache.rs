//! Multi-resolution audio waveform peak cache and cross-correlation sync finder.

use crate::audio::AudioBuffer;
use cs_core::{Rational64, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeakBucket {
    pub min: f32,
    pub max: f32,
    pub rms: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaveformMipmap {
    pub sample_rate_hz: u32,
    pub samples_per_bucket: usize,
    pub buckets: Vec<PeakBucket>,
}

/// Builds a min/max/RMS waveform mipmap for instant timeline zoom rendering.
pub fn build_waveform_mipmap(buf: &AudioBuffer, samples_per_bucket: usize) -> WaveformMipmap {
    let spb = samples_per_bucket.max(1);
    let ch = buf.layout.channel_count().max(1);
    let frames = buf.frame_count();
    let bucket_count = frames.div_ceil(spb);
    let mut buckets = Vec::with_capacity(bucket_count);

    for b in 0..bucket_count {
        let start = b * spb;
        let end = ((b + 1) * spb).min(frames);
        let mut min_v = f32::MAX;
        let mut max_v = f32::MIN;
        let mut sq_sum = 0.0f64;
        let mut count = 0usize;

        for f in start..end {
            let mut mono = 0.0f32;
            for c in 0..ch {
                mono += buf.samples[f * ch + c];
            }
            mono /= ch as f32;
            if mono < min_v {
                min_v = mono;
            }
            if mono > max_v {
                max_v = mono;
            }
            sq_sum += (mono as f64) * (mono as f64);
            count += 1;
        }
        let rms = if count > 0 {
            (sq_sum / count as f64).sqrt() as f32
        } else {
            0.0
        };
        buckets.push(PeakBucket {
            min: if count > 0 { min_v } else { 0.0 },
            max: if count > 0 { max_v } else { 0.0 },
            rms,
        });
    }

    WaveformMipmap {
        sample_rate_hz: buf.sample_rate.hz(),
        samples_per_bucket: spb,
        buckets,
    }
}

/// Estimates the exact sample lag between `reference` and `target` via normalized
/// cross-correlation over `[-max_lag_samples, +max_lag_samples]` for multicam audio sync.
pub fn estimate_audio_sync_offset(
    reference: &AudioBuffer,
    target: &AudioBuffer,
    max_lag_samples: usize,
) -> Result<(i64, Rational64)> {
    let ref_ch = reference.layout.channel_count().max(1);
    let tgt_ch = target.layout.channel_count().max(1);
    let n_ref = reference.frame_count();
    let n_tgt = target.frame_count();
    let len = n_ref.min(n_tgt);
    if len == 0 {
        return Ok((0, Rational64::ZERO));
    }

    let step = 4usize; // fast 4x decimated search refined locally
    let max_lag = (max_lag_samples as i64).min((len as i64) / 2);
    let mut best_lag = 0i64;
    let mut best_corr = f64::MIN;

    let sample_mono = |buf: &AudioBuffer, ch: usize, idx: usize| -> f64 {
        let mut s = 0.0f64;
        for c in 0..ch {
            s += buf.samples[idx * ch + c] as f64;
        }
        s / ch as f64
    };

    for lag in (-max_lag..=max_lag).step_by(step) {
        let mut corr = 0.0f64;
        for i in (0..len).step_by(step) {
            let j = i as i64 + lag;
            if j >= 0 && (j as usize) < n_tgt {
                corr += sample_mono(reference, ref_ch, i) * sample_mono(target, tgt_ch, j as usize);
            }
        }
        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }

    // Fine single-sample refinement around best_lag
    let mut fine_lag = best_lag;
    let mut fine_corr = f64::MIN;
    for lag in (best_lag - step as i64)..=(best_lag + step as i64) {
        let mut corr = 0.0f64;
        for i in 0..len.min(4800) {
            let j = i as i64 + lag;
            if j >= 0 && (j as usize) < n_tgt {
                corr += sample_mono(reference, ref_ch, i) * sample_mono(target, tgt_ch, j as usize);
            }
        }
        if corr > fine_corr {
            fine_corr = corr;
            fine_lag = lag;
        }
    }

    let sec = Rational64::new(fine_lag, reference.sample_rate.hz() as i64)?;
    Ok((fine_lag, sec))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AudioChannelLayout, SampleRate};

    #[test]
    fn audio_cross_correlation_recovers_known_shift() {
        let sr = SampleRate::HZ_48000;
        let n = 4800usize;
        let mut s_ref = vec![0.0f32; n];
        let mut s_tgt = vec![0.0f32; n];
        for i in 200..260 {
            let v = ((i - 200) as f32 * 0.25).sin();
            s_ref[i] = v;
            s_tgt[i + 45] = v;
        }
        let b_ref = AudioBuffer {
            sample_rate: sr,
            layout: AudioChannelLayout::Mono,
            samples: s_ref,
        };
        let b_tgt = AudioBuffer {
            sample_rate: sr,
            layout: AudioChannelLayout::Mono,
            samples: s_tgt,
        };
        let (lag, _sec) = estimate_audio_sync_offset(&b_ref, &b_tgt, 200).unwrap();
        assert_eq!(lag, 45);
    }
}
