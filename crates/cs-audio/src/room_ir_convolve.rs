//! Synthetic parametric acoustic room impulse response (IR) generator and
//! time-domain convolution reverb processor with pre-delay and wet/dry blend.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RoomIrConfig {
    pub rt60_sec: f32,
    pub pre_delay_ms: f32,
    pub wet_mix: f32,
    pub damping: f32,
}

impl Default for RoomIrConfig {
    fn default() -> Self {
        Self {
            rt60_sec: 0.45,
            pre_delay_ms: 12.0,
            wet_mix: 0.25,
            damping: 0.35,
        }
    }
}

/// Build a deterministic energy-normalized parametric room impulse response kernel.
pub fn synthesize_room_impulse_response(sample_rate_hz: f32, cfg: RoomIrConfig) -> Vec<f32> {
    let ir_len = ((sample_rate_hz * cfg.rt60_sec.clamp(0.05, 1.5)) as usize).clamp(128, 16_384);
    let pre_samples = ((sample_rate_hz * cfg.pre_delay_ms.max(0.0) * 0.001) as usize).min(ir_len / 4);
    let mut ir = vec![0.0f32; ir_len];
    let decay_rate = 6.91 / (ir_len.saturating_sub(pre_samples).max(1) as f32);

    let mut seed = 0x517cc1b727220a95u64;
    let mut lp = 0.0f32;
    let damp_k = (1.0 - cfg.damping.clamp(0.0, 0.9)).max(0.1);
    for (i, sample) in ir.iter_mut().enumerate().skip(pre_samples) {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let white = ((seed >> 33) as f32 / (u32::MAX as f32)) * 2.0 - 1.0;
        let env = (-((i - pre_samples) as f32) * decay_rate).exp();
        lp = lp * (1.0 - damp_k) + white * damp_k;
        *sample = lp * env;
    }

    // Add distinct early reflection taps
    for tap_ms in [14usize, 23, 37, 51] {
        let tap = pre_samples + ((sample_rate_hz as usize * tap_ms) / 1000);
        if tap < ir.len() {
            ir[tap] += 0.35;
        }
    }

    let norm = ir.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-5);
    for s in &mut ir {
        *s /= norm;
    }
    ir
}

/// Convolve mono input buffer against `ir` kernel and return wet/dry mixed output.
pub fn convolve_room_reverb(dry: &[f32], ir: &[f32], wet_mix: f32) -> Vec<f32> {
    if dry.is_empty() || ir.is_empty() {
        return dry.to_vec();
    }
    let mix = wet_mix.clamp(0.0, 1.0);
    let mut wet = vec![0.0f32; dry.len()];
    let max_taps = ir.len().min(2048);

    for (n, dst) in wet.iter_mut().enumerate() {
        let mut acc = 0.0f32;
        let limit = (n + 1).min(max_taps);
        for k in 0..limit {
            acc += dry[n - k] * ir[k];
        }
        *dst = acc;
    }

    dry.iter()
        .zip(&wet)
        .map(|(&d, &w)| (d * (1.0 - mix) + w * mix).clamp(-1.0, 1.0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convolution_reverb_creates_reverberant_decay_tail_after_impulse() {
        let ir = synthesize_room_impulse_response(16_000.0, RoomIrConfig { rt60_sec: 0.1, pre_delay_ms: 5.0, wet_mix: 0.5, damping: 0.2 });
        let mut dry = vec![0.0f32; 800];
        dry[10] = 0.9;
        let out = convolve_room_reverb(&dry, &ir, 0.5);
        assert!(out[300].abs() > 1e-4);
    }
}
