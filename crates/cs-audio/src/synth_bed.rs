//! Deterministic audio bed generators (pink/brown noise) and SMPTE Linear Timecode (LTC)
//! biphase-mark audio track encoder.

use cs_core::{AudioChannelLayout, SampleRate, Timecode};
use cs_media::AudioBuffer;

/// Generates deterministic Voss-McCartney pink noise (`1/f` spectrum) for room tone & audio testing.
pub fn generate_pink_noise(
    duration_sec: f64,
    sample_rate: SampleRate,
    amplitude: f32,
    seed: u64,
) -> AudioBuffer {
    let frames = (duration_sec * sample_rate.hz() as f64).round().max(1.0) as usize;
    let mut samples = Vec::with_capacity(frames * 2);
    let mut b = [0.0f32; 7];
    let mut rng = seed ^ 0x517c_c1b7_2722_0a95;

    for _ in 0..frames {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let white = (((rng >> 33) as f32) / (u32::MAX as f32) * 2.0 - 1.0) * 0.25;
        b[0] = 0.99886 * b[0] + white * 0.0555179;
        b[1] = 0.99332 * b[1] + white * 0.0750759;
        b[2] = 0.96900 * b[2] + white * 0.1538520;
        b[3] = 0.86650 * b[3] + white * 0.3104856;
        b[4] = 0.55000 * b[4] + white * 0.5329522;
        b[5] = -0.7616 * b[5] - white * 0.0168980;
        let pink = (b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + white * 0.5362)
            * 0.15
            * amplitude;
        b[6] = white * 0.115926;
        let s = pink.clamp(-1.0, 1.0);
        samples.push(s);
        samples.push(s);
    }

    AudioBuffer {
        sample_rate,
        layout: AudioChannelLayout::Stereo,
        samples,
    }
}

/// Encodes an 80-bit SMPTE Linear Timecode (LTC) biphase-mark frame into an audio waveform buffer.
pub fn encode_smpte_ltc_frame(tc: Timecode, fps: f64, sample_rate: SampleRate) -> AudioBuffer {
    let mut bits = [false; 80];
    let set_bcd = |bits: &mut [bool; 80], val: u32, units_start: usize, tens_start: usize| {
        let u = val % 10;
        let t = val / 10;
        for i in 0..4 {
            bits[units_start + i] = ((u >> i) & 1) == 1;
        }
        for i in 0..2 {
            bits[tens_start + i] = ((t >> i) & 1) == 1;
        }
    };
    set_bcd(&mut bits, tc.frames, 0, 8);
    bits[10] = tc.drop_frame;
    set_bcd(&mut bits, tc.seconds, 16, 24);
    set_bcd(&mut bits, tc.minutes, 32, 40);
    set_bcd(&mut bits, tc.hours, 48, 56);
    // Standard 16-bit LTC sync word at bits 64..80: 0xBFFD
    let sync = 0xBFFDu16;
    for i in 0..16 {
        bits[64 + i] = ((sync >> i) & 1) == 1;
    }

    let samples_per_frame = ((sample_rate.hz() as f64) / fps.max(1.0)).round() as usize;
    let mut out = Vec::with_capacity(samples_per_frame);
    let mut level = 0.5f32;
    let mut last_bit = usize::MAX;

    for s in 0..samples_per_frame {
        let bit_pos = (s * 80) / samples_per_frame.max(1);
        let half = ((s * 160) / samples_per_frame.max(1)) % 2;
        if bit_pos != last_bit {
            level = -level; // transition at start of every bit cell
            last_bit = bit_pos;
        } else if half == 1 && bits[bit_pos.min(79)] {
            // Bi-phase mark: mid-cell transition when bit == 1
            level = -level;
        }
        out.push(level);
    }

    AudioBuffer {
        sample_rate,
        layout: AudioChannelLayout::Mono,
        samples: out,
    }
}
