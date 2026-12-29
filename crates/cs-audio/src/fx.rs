//! Audio FX processors: Stereo Delay, Schroeder Reverb, M/S Width, Noise Gate, and De-esser.

use cs_core::AudioChannelLayout;
use cs_media::AudioBuffer;
use cs_render::BiquadFilter;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StereoDelayParams {
    pub delay_left_ms: f32,
    pub delay_right_ms: f32,
    pub feedback: f32,
    pub wet_mix: f32,
}

impl Default for StereoDelayParams {
    fn default() -> Self {
        Self {
            delay_left_ms: 180.0,
            delay_right_ms: 260.0,
            feedback: 0.35,
            wet_mix: 0.25,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReverbParams {
    pub room_size: f32,
    pub damping: f32,
    pub wet_mix: f32,
}

impl Default for ReverbParams {
    fn default() -> Self {
        Self {
            room_size: 0.65,
            damping: 0.4,
            wet_mix: 0.22,
        }
    }
}

pub fn apply_stereo_delay(buf: &mut AudioBuffer, params: StereoDelayParams) {
    if buf.layout != AudioChannelLayout::Stereo || params.wet_mix <= 1e-4 {
        return;
    }
    let sr = buf.sample_rate.hz() as f32;
    let dl = ((params.delay_left_ms.max(1.0) * 0.001) * sr).round() as usize;
    let dr = ((params.delay_right_ms.max(1.0) * 0.001) * sr).round() as usize;
    let mut ring_l = vec![0.0f32; dl.max(1)];
    let mut ring_r = vec![0.0f32; dr.max(1)];
    let mut idx_l = 0usize;
    let mut idx_r = 0usize;
    let fb = params.feedback.clamp(0.0, 0.92);
    let wet = params.wet_mix.clamp(0.0, 1.0);
    let dry = 1.0 - wet;

    for frame in buf.samples.chunks_exact_mut(2) {
        let in_l = frame[0];
        let in_r = frame[1];
        let tap_l = ring_l[idx_l];
        let tap_r = ring_r[idx_r];
        ring_l[idx_l] = in_l + tap_r * fb;
        ring_r[idx_r] = in_r + tap_l * fb;
        idx_l = (idx_l + 1) % ring_l.len();
        idx_r = (idx_r + 1) % ring_r.len();
        frame[0] = (in_l * dry + tap_l * wet).clamp(-1.0, 1.0);
        frame[1] = (in_r * dry + tap_r * wet).clamp(-1.0, 1.0);
    }
}

/// Schroeder/Moorer algorithmic reverb using 4 parallel damped comb filters + 2 series allpass filters.
pub fn apply_schroeder_reverb(buf: &mut AudioBuffer, params: ReverbParams) {
    let ch = buf.layout.channel_count();
    let frames = buf.frame_count();
    if frames == 0 || params.wet_mix <= 1e-4 {
        return;
    }
    let scale = (buf.sample_rate.hz() as f32) / 44_100.0;
    let comb_lens = [1557, 1617, 1491, 1422]
        .map(|l| ((l as f32 * scale).round() as usize).max(16));
    let ap_lens = [225, 556].map(|l| ((l as f32 * scale).round() as usize).max(8));

    let fb = 0.70 + 0.24 * params.room_size.clamp(0.0, 1.0);
    let damp = params.damping.clamp(0.0, 0.9);
    let wet = params.wet_mix.clamp(0.0, 1.0);
    let dry = 1.0 - wet;

    let mut combs: Vec<Vec<f32>> = comb_lens.iter().map(|&l| vec![0.0; l]).collect();
    let mut comb_idx = [0usize; 4];
    let mut comb_lp = [0.0f32; 4];
    let mut aps: Vec<Vec<f32>> = ap_lens.iter().map(|&l| vec![0.0; l]).collect();
    let mut ap_idx = [0usize; 2];

    for f in 0..frames {
        let mut mono_in = 0.0f32;
        for c in 0..ch {
            mono_in += buf.samples[f * ch + c];
        }
        mono_in /= ch as f32;

        let mut acc = 0.0f32;
        for i in 0..4 {
            let len = combs[i].len();
            let y = combs[i][comb_idx[i]];
            comb_lp[i] = y * (1.0 - damp) + comb_lp[i] * damp;
            combs[i][comb_idx[i]] = mono_in * 0.25 + comb_lp[i] * fb;
            comb_idx[i] = (comb_idx[i] + 1) % len;
            acc += y;
        }
        for i in 0..2 {
            let len = aps[i].len();
            let buf_out = aps[i][ap_idx[i]];
            let out = -acc + buf_out;
            aps[i][ap_idx[i]] = acc + buf_out * 0.5;
            ap_idx[i] = (ap_idx[i] + 1) % len;
            acc = out;
        }
        for c in 0..ch {
            let s = buf.samples[f * ch + c];
            buf.samples[f * ch + c] = (s * dry + acc * wet).clamp(-1.0, 1.0);
        }
    }
}

pub fn apply_stereo_width(buf: &mut AudioBuffer, width: f32) {
    if buf.layout != AudioChannelLayout::Stereo {
        return;
    }
    let w = width.clamp(0.0, 2.5);
    for frame in buf.samples.chunks_exact_mut(2) {
        let mid = 0.5 * (frame[0] + frame[1]);
        let side = 0.5 * (frame[0] - frame[1]) * w;
        frame[0] = (mid + side).clamp(-1.0, 1.0);
        frame[1] = (mid - side).clamp(-1.0, 1.0);
    }
}

pub fn apply_noise_gate(buf: &mut AudioBuffer, threshold_db: f32, release_ms: f32) {
    let thresh = 10.0f32.powf(threshold_db / 20.0);
    let rel = (-1.0 / ((release_ms.max(2.0) * 0.001) * (buf.sample_rate.hz() as f32))).exp();
    let mut env = 0.0f32;
    let mut gain = 1.0f32;
    let ch = buf.layout.channel_count();
    for f in 0..buf.frame_count() {
        let mut peak = 0.0f32;
        for c in 0..ch {
            peak = peak.max(buf.samples[f * ch + c].abs());
        }
        env = if peak > env { peak } else { env * rel + peak * (1.0 - rel) };
        let target_g = if env < thresh { 0.0 } else { 1.0 };
        gain = gain * 0.99 + target_g * 0.01;
        for c in 0..ch {
            buf.samples[f * ch + c] *= gain;
        }
    }
}

pub fn apply_deesser(buf: &mut AudioBuffer, freq_hz: f32, threshold_db: f32, max_reduction_db: f32) {
    let sr = buf.sample_rate.hz() as f64;
    let ch = buf.layout.channel_count();
    let thresh = 10.0f32.powf(threshold_db / 20.0);
    let min_gain = 10.0f32.powf(-max_reduction_db.abs() / 20.0);
    let mut hpfs = vec![BiquadFilter::high_pass(sr, freq_hz as f64, 0.707); ch];
    let mut env = 0.0f32;

    for f in 0..buf.frame_count() {
        let mut sib = 0.0f32;
        for c in 0..ch {
            let s = buf.samples[f * ch + c] as f64;
            sib = sib.max((hpfs[c].process_sample(s) as f32).abs());
        }
        env = 0.98 * env + 0.02 * sib;
        let g = if env > thresh {
            (thresh / env.max(1e-6)).max(min_gain)
        } else {
            1.0
        };
        for c in 0..ch {
            buf.samples[f * ch + c] *= g;
        }
    }
}
