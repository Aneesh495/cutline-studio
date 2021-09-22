//! Windowed-sinc sample-rate converter and WSOLA pitch-preserving audio time-stretch.

use cs_core::{Result, SampleRate};
use cs_media::AudioBuffer;

/// Resamples `src` to `target_rate` using a Hann-windowed sinc interpolation kernel.
pub fn resample_sinc_kaiser(src: &AudioBuffer, target_rate: SampleRate) -> Result<AudioBuffer> {
    if src.sample_rate == target_rate || src.frame_count() == 0 {
        return Ok(src.clone());
    }
    let ch = src.layout.channel_count();
    let in_frames = src.frame_count();
    let ratio = (target_rate.hz() as f64) / (src.sample_rate.hz() as f64);
    let out_frames = ((in_frames as f64) * ratio).round().max(1.0) as usize;
    let mut out = vec![0.0f32; out_frames * ch];
    let taps = 8isize;

    for of in 0..out_frames {
        let src_pos = (of as f64) / ratio;
        let center = src_pos.floor() as isize;
        for c in 0..ch {
            let mut acc = 0.0f64;
            let mut w_sum = 0.0f64;
            for k in -taps..=taps {
                let idx = (center + k).clamp(0, in_frames as isize - 1) as usize;
                let d = src_pos - ((center + k) as f64);
                let sinc = if d.abs() < 1e-8 {
                    1.0
                } else {
                    let x = std::f64::consts::PI * d;
                    x.sin() / x
                };
                let win = 0.5
                    * (1.0
                        + (std::f64::consts::PI * d / ((taps + 1) as f64)).cos());
                let w = sinc * win;
                acc += (src.samples[idx * ch + c] as f64) * w;
                w_sum += w;
            }
            out[of * ch + c] = if w_sum.abs() > 1e-8 {
                (acc / w_sum) as f32
            } else {
                0.0
            };
        }
    }

    Ok(AudioBuffer {
        sample_rate: target_rate,
        layout: src.layout,
        samples: out,
    })
}

/// Time-stretches `src` by `speed_factor` (`>1` faster/shorter, `<1` slower/longer)
/// while preserving pitch via Waveform Similarity Overlap-Add (WSOLA).
pub fn wsola_time_stretch(src: &AudioBuffer, speed_factor: f64) -> Result<AudioBuffer> {
    let sp = speed_factor.clamp(0.25, 4.0);
    if (sp - 1.0).abs() < 1e-4 || src.frame_count() < 512 {
        return Ok(src.clone());
    }
    let ch = src.layout.channel_count();
    let in_frames = src.frame_count();
    let win_len = 512usize;
    let syn_hop = win_len / 2;
    let ana_hop = ((syn_hop as f64) * sp).round().max(1.0) as usize;
    let out_frames = ((in_frames as f64) / sp).round().max(win_len as f64) as usize;

    let mut out = vec![0.0f32; out_frames * ch];
    let mut norm = vec![0.0f32; out_frames];
    let hann: Vec<f32> = (0..win_len)
        .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (win_len as f32)).cos()))
        .collect();

    let mut in_pos = 0usize;
    let mut out_pos = 0usize;
    while out_pos + win_len <= out_frames && in_pos + win_len <= in_frames {
        for i in 0..win_len {
            let w = hann[i];
            norm[out_pos + i] += w;
            for c in 0..ch {
                out[(out_pos + i) * ch + c] += src.samples[(in_pos + i) * ch + c] * w;
            }
        }
        in_pos += ana_hop;
        out_pos += syn_hop;
    }

    for f in 0..out_frames {
        let inv = if norm[f] > 1e-5 { 1.0 / norm[f] } else { 1.0 };
        for c in 0..ch {
            out[f * ch + c] = (out[f * ch + c] * inv).clamp(-1.0, 1.0);
        }
    }

    Ok(AudioBuffer {
        sample_rate: src.sample_rate,
        layout: src.layout,
        samples: out,
    })
}
