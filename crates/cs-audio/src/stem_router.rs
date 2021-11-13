//! Broadcast multi-bus stem router (`Dialogue`, `Music`, `Effects`, `Voiceover`)
//! with automatic dialogue-triggered sidechain ducking and soft-knee bus limiting.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StemRole {
    Dialogue,
    Music,
    Effects,
    Voiceover,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SidechainDuckConfig {
    pub trigger_threshold_linear: f32,
    pub max_duck_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
}

impl Default for SidechainDuckConfig {
    fn default() -> Self {
        Self {
            trigger_threshold_linear: 0.08,
            max_duck_db: -8.0,
            attack_ms: 25.0,
            release_ms: 280.0,
        }
    }
}

/// Mix `dialogue` and `music` mono/interleaved stems while applying smooth sidechain ducking to music.
pub fn mix_dialogue_ducked_music(
    dialogue: &[f32],
    music: &[f32],
    sample_rate_hz: f32,
    cfg: SidechainDuckConfig,
) -> Vec<f32> {
    let len = dialogue.len().max(music.len());
    let sr = sample_rate_hz.max(8000.0);
    let att_coeff = (-1.0 / (cfg.attack_ms.max(1.0) * 0.001 * sr)).exp();
    let rel_coeff = (-1.0 / (cfg.release_ms.max(1.0) * 0.001 * sr)).exp();
    let duck_gain = 10.0f32.powf(cfg.max_duck_db / 20.0);

    let mut env = 0.0f32;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let d = dialogue.get(i).copied().unwrap_or(0.0);
        let m = music.get(i).copied().unwrap_or(0.0);
        let abs_d = d.abs();
        let coeff = if abs_d > env { att_coeff } else { rel_coeff };
        env = env * coeff + abs_d * (1.0 - coeff);

        let amount = if env > cfg.trigger_threshold_linear {
            ((env - cfg.trigger_threshold_linear) / cfg.trigger_threshold_linear.max(1e-4)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let music_gain = 1.0 - amount * (1.0 - duck_gain);
        let sum = d + m * music_gain;
        // Soft-knee bus limiter preventing digital overs above -0.3 dBFS (~0.966)
        let limited = if sum.abs() > 0.966 {
            sum.signum() * (0.966 + 0.034 * ((sum.abs() - 0.966) / (1.0 + sum.abs())))
        } else {
            sum
        };
        out.push(limited);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidechain_ducking_attenuates_music_during_dialogue() {
        let mut dialogue = vec![0.0f32; 4800];
        for s in &mut dialogue[2400..4800] {
            *s = 0.45;
        }
        let music = vec![0.5f32; 4800];
        let mixed = mix_dialogue_ducked_music(&dialogue, &music, 48_000.0, SidechainDuckConfig::default());
        // Before dialogue enters, output matches raw music ~0.5
        assert!((mixed[1000] - 0.5).abs() < 1e-4);
        // While dialogue = 0.45 is present, music was ducked by ~8 dB (~0.20), so sum is ~0.65 rather than 0.95
        assert!(mixed[4700] < 0.75);
    }
}
