//! Broadcast 5-band parametric mastering EQ cascade + dual delay-line pitch shifter.

use cs_render::BiquadFilter;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MasteringEqParams {
    pub sub_hp_hz: f64,
    pub low_gain_db: f64,
    pub mid_hz: f64,
    pub mid_gain_db: f64,
    pub high_gain_db: f64,
}

impl Default for MasteringEqParams {
    fn default() -> Self {
        Self {
            sub_hp_hz: 60.0,
            low_gain_db: 1.5,
            mid_hz: 2400.0,
            mid_gain_db: 1.0,
            high_gain_db: 2.0,
        }
    }
}

/// Apply cascaded subsonic HPF + low/mid/air biquad mastering EQ to mono or interleaved samples.
pub fn apply_mastering_eq(samples: &mut [f32], channels: usize, sample_rate_hz: f64, eq: MasteringEqParams) {
    let chs = channels.max(1);
    for ch in 0..chs {
        let mut hp = BiquadFilter::high_pass(sample_rate_hz, eq.sub_hp_hz.max(20.0), 0.707);
        let mut low = BiquadFilter::low_shelf(sample_rate_hz, 120.0, 0.707, eq.low_gain_db);
        let mut mid = BiquadFilter::peaking_eq(sample_rate_hz, eq.mid_hz, 1.1, eq.mid_gain_db);
        let mut air = BiquadFilter::high_shelf(sample_rate_hz, 9500.0, 0.707, eq.high_gain_db);
        let mut i = ch;
        while i < samples.len() {
            let mut s = samples[i] as f64;
            s = hp.process_sample(s);
            s = low.process_sample(s);
            s = mid.process_sample(s);
            s = air.process_sample(s);
            samples[i] = s as f32;
            i += chs;
        }
    }
}

/// Shift audio pitch cleanly by `semitones` (`-12.0..=+12.0`) via Hann-windowed dual rotating tap delay.
pub fn shift_pitch_semitones(input: &[f32], sample_rate_hz: f64, semitones: f64) -> Vec<f32> {
    if input.is_empty() || semitones.abs() < 1e-4 {
        return input.to_vec();
    }
    let ratio = 2.0f64.powf(semitones.clamp(-12.0, 12.0) / 12.0);
    let win_len = ((sample_rate_hz * 0.045) as usize).max(256);
    let mut ring = vec![0.0f32; win_len];
    let mut out = Vec::with_capacity(input.len());
    let mut phase = 0.0f64;
    let delta = (1.0 - ratio) / win_len as f64;

    for (idx, &x) in input.iter().enumerate() {
        let wpos = idx % win_len;
        ring[wpos] = x;

        let p1 = phase.rem_euclid(1.0);
        let p2 = (phase + 0.5).rem_euclid(1.0);

        let read_tap = |p: f64| -> f32 {
            let delay = p * (win_len - 2) as f64;
            let f_pos = (wpos as f64 - delay).rem_euclid(win_len as f64);
            let i0 = (f_pos.floor() as usize) % win_len;
            let i1 = (i0 + 1) % win_len;
            let frac = (f_pos - f_pos.floor()) as f32;
            let w = (1.0 - (2.0 * std::f64::consts::PI * p).cos()) * 0.5;
            let interp = ring[i0] * (1.0 - frac) + ring[i1] * frac;
            interp * w as f32
        };

        out.push(read_tap(p1) + read_tap(p2));
        phase += delta;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mastering_eq_attenuates_dc_rumble_cleanly() {
        let mut dc_rumble = vec![0.5f32; 4096];
        apply_mastering_eq(&mut dc_rumble, 1, 48_000.0, MasteringEqParams::default());
        assert!(dc_rumble[4000].abs() < 0.05);
    }

    #[test]
    fn pitch_shifter_preserves_length_and_energy() {
        let tone: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.1).sin() * 0.5).collect();
        let up = shift_pitch_semitones(&tone, 48_000.0, 5.0);
        assert_eq!(up.len(), tone.len());
        let rms: f32 = (up.iter().map(|s| s * s).sum::<f32>() / up.len() as f32).sqrt();
        assert!(rms > 0.05);
    }
}
