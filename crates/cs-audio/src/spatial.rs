//! Surround 5.1 Vector Base Amplitude Panning (VBAP) and Haas-effect stereo widener.

use cs_core::{AudioChannelLayout, Result};
use cs_media::AudioBuffer;

/// Pans a mono `AudioBuffer` into 5.1 surround `(L, R, C, LFE, Ls, Rs)` using azimuth angle
/// in degrees (`0` = Center, `-30` = L, `+30` = R, `-110` = Ls, `+110` = Rs).
pub fn pan_mono_to_surround_51(
    mono: &AudioBuffer,
    azimuth_deg: f32,
    lfe_send: f32,
) -> Result<AudioBuffer> {
    let frames = mono.frame_count();
    let src_ch = mono.layout.channel_count().max(1);
    let mut out = vec![0.0f32; frames * 6];
    let ang = azimuth_deg.clamp(-180.0, 180.0);

    // 5 speaker azimuths: L(-30), R(30), C(0), Ls(-110), Rs(110)
    let gains = compute_vbap_50_gains(ang);
    let lfe_g = lfe_send.clamp(0.0, 1.0);

    for f in 0..frames {
        let s = mono.samples[f * src_ch];
        let base = f * 6;
        out[base] = s * gains[0]; // L
        out[base + 1] = s * gains[1]; // R
        out[base + 2] = s * gains[2]; // C
        out[base + 3] = s * lfe_g; // LFE
        out[base + 4] = s * gains[3]; // Ls
        out[base + 5] = s * gains[4]; // Rs
    }

    Ok(AudioBuffer {
        sample_rate: mono.sample_rate,
        layout: AudioChannelLayout::Surround51,
        samples: out,
    })
}

fn compute_vbap_50_gains(az: f32) -> [f32; 5] {
    // Pairwise tangent law across adjacent ITU 5.1 speaker pairs
    let mut g = [0.0f32; 5]; // [L, R, C, Ls, Rs]
    if (-30.0..=0.0).contains(&az) {
        let t = (az + 30.0) / 30.0;
        let p = t * std::f32::consts::FRAC_PI_2;
        g[0] = p.cos();
        g[2] = p.sin();
    } else if (0.0..=30.0).contains(&az) {
        let t = az / 30.0;
        let p = t * std::f32::consts::FRAC_PI_2;
        g[2] = p.cos();
        g[1] = p.sin();
    } else if (30.0..=110.0).contains(&az) {
        let t = (az - 30.0) / 80.0;
        let p = t * std::f32::consts::FRAC_PI_2;
        g[1] = p.cos();
        g[4] = p.sin();
    } else if (-110.0..=-30.0).contains(&az) {
        let t = (-az - 30.0) / 80.0;
        let p = t * std::f32::consts::FRAC_PI_2;
        g[0] = p.cos();
        g[3] = p.sin();
    } else if az > 110.0 {
        let t = (az - 110.0) / 70.0;
        g[4] = (1.0 - 0.5 * t).max(0.0);
        g[3] = 0.5 * t;
    } else {
        let t = (-az - 110.0) / 70.0;
        g[3] = (1.0 - 0.5 * t).max(0.0);
        g[4] = 0.5 * t;
    }
    g
}

/// Applies subtle Haas-effect inter-channel micro-delay (`delay_ms <= 25 ms`) to widen stereo beds.
pub fn apply_haas_widener(buf: &mut AudioBuffer, delay_ms: f32) {
    if buf.layout != AudioChannelLayout::Stereo || delay_ms <= 0.1 {
        return;
    }
    let d_samples = ((delay_ms.clamp(0.1, 25.0) * 0.001) * (buf.sample_rate.hz() as f32))
        .round() as usize;
    let frames = buf.frame_count();
    let orig = buf.samples.clone();
    for f in d_samples..frames {
        buf.samples[f * 2 + 1] = orig[(f - d_samples) * 2 + 1];
    }
}
