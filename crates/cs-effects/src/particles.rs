//! Deterministic time-indexed particle overlay (dust motes, snow, warm embers).

use cs_core::{Rational64, Result};
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticlePreset {
    Snowfall,
    DustMotes,
    WarmEmbers,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParticleConfig {
    pub preset: ParticlePreset,
    pub count: usize,
    pub seed: u64,
    pub opacity: f32,
}

impl Default for ParticleConfig {
    fn default() -> Self {
        Self {
            preset: ParticlePreset::DustMotes,
            count: 64,
            seed: 777,
            opacity: 0.7,
        }
    }
}

#[inline]
fn det_rand(idx: usize, salt: u64) -> f32 {
    let mut x = (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Renders particles deterministically at timeline time `t` (independent of scrub direction).
pub fn render_particles_overlay(
    src: &PhotoBuffer,
    t: Rational64,
    cfg: ParticleConfig,
) -> Result<PhotoBuffer> {
    let mut out = src.clone();
    let time_s = t.to_f64() as f32;
    let w = src.width as f32;
    let h = src.height as f32;

    let color = match cfg.preset {
        ParticlePreset::Snowfall => [0.95, 0.97, 1.0],
        ParticlePreset::DustMotes => [0.92, 0.88, 0.75],
        ParticlePreset::WarmEmbers => [1.0, 0.45, 0.12],
    };
    let vy_dir = match cfg.preset {
        ParticlePreset::Snowfall => 0.18,
        ParticlePreset::DustMotes => 0.03,
        ParticlePreset::WarmEmbers => -0.25,
    };

    for i in 0..cfg.count.min(512) {
        let x0 = det_rand(i, cfg.seed);
        let y0 = det_rand(i, cfg.seed + 11);
        let vx = (det_rand(i, cfg.seed + 23) - 0.5) * 0.08;
        let vy = vy_dir * (0.6 + 0.8 * det_rand(i, cfg.seed + 37));
        let radius = 1.2 + 2.5 * det_rand(i, cfg.seed + 53);

        let px = ((x0 + vx * time_s).rem_euclid(1.0)) * w;
        let py = ((y0 + vy * time_s).rem_euclid(1.0)) * h;

        let min_x = ((px - radius - 1.0).floor() as i32).max(0) as u32;
        let max_x = ((px + radius + 1.0).ceil() as u32).min(src.width);
        let min_y = ((py - radius - 1.0).floor() as i32).max(0) as u32;
        let max_y = ((py + radius + 1.0).ceil() as u32).min(src.height);

        for y in min_y..max_y {
            for x in min_x..max_x {
                let d = (x as f32 + 0.5 - px).hypot(y as f32 + 0.5 - py);
                if d < radius {
                    let a = (1.0 - d / radius).powi(2) * cfg.opacity.clamp(0.0, 1.0);
                    let bg = out.get_pixel(x, y);
                    out.set_pixel(
                        x,
                        y,
                        [
                            (bg[0] + color[0] * a).clamp(0.0, 1.0),
                            (bg[1] + color[1] * a).clamp(0.0, 1.0),
                            (bg[2] + color[2] * a).clamp(0.0, 1.0),
                            bg[3],
                        ],
                    );
                }
            }
        }
    }
    Ok(out)
}
