//! Exact rational frame-grid snapping, drop-frame cadence arithmetic, and
//! polyphase sample-step accumulators for glitch-free audio/video synchronization.

use crate::error::Result;
use crate::rational::Rational64;
use crate::timecode::Timebase;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioCadencePattern {
    pub cycle_frames: Vec<u32>,
    pub exact_samples_per_frame: Rational64,
}

/// Snap an arbitrary rational timestamp to the nearest frame boundary of `timebase`.
pub fn snap_to_frame_grid(t: Rational64, timebase: Timebase) -> Result<Rational64> {
    let fps = timebase.fps();
    let frame_num_r = t.checked_mul(fps)?;
    let frame_idx = (frame_num_r.to_f64()).round() as i64;
    let clamped = frame_idx.max(0);
    Rational64::new(clamped * fps.den, fps.num)
}

/// Compute the exact repeating integer audio samples-per-frame cycle for NTSC/PAL rates
/// (e.g., 29.97 fps @ 48 kHz = `[1602, 1601, 1602, 1601, 1602]` = 8008 samples / 5 frames).
pub fn compute_audio_cadence_pattern(sample_rate_hz: u32, timebase: Timebase) -> Result<AudioCadencePattern> {
    let fps = timebase.fps();
    let sr = Rational64::from_int(sample_rate_hz as i64);
    let exact_spf = sr.checked_div(fps)?;

    let cycle_len = (exact_spf.den as usize).clamp(1, 120);
    let mut cycle = Vec::with_capacity(cycle_len);
    let mut accum_num: i128 = 0;
    let target_num = exact_spf.num as i128;
    let den = exact_spf.den as i128;

    for _ in 0..cycle_len {
        let next = accum_num + target_num;
        let samples_here = ((next + den / 2) / den) - ((accum_num + den / 2) / den);
        cycle.push(samples_here.max(1) as u32);
        accum_num = next;
    }

    Ok(AudioCadencePattern {
        cycle_frames: cycle,
        exact_samples_per_frame: exact_spf,
    })
}

/// Split a duration deterministically into contiguous slice intervals bounded by `max_chunk_sec`.
pub fn partition_duration_chunks(
    total_dur: Rational64,
    max_chunk_sec: i64,
) -> Result<Vec<(Rational64, Rational64)>> {
    if !total_dur.is_positive() {
        return Ok(Vec::new());
    }
    let step = Rational64::from_int(max_chunk_sec.max(1));
    let mut out = Vec::new();
    let mut cur = Rational64::ZERO;
    while cur < total_dur {
        let rem = total_dur.checked_sub(cur)?;
        let span = if rem < step { rem } else { step };
        out.push((cur, span));
        cur = cur.checked_add(span)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ntsc_48khz_cadence_yields_exact_5_frame_8008_sample_cycle() {
        let cad = compute_audio_cadence_pattern(48_000, Timebase::Fps29_97 { drop_frame: true }).unwrap();
        assert_eq!(cad.cycle_frames.len(), 5);
        let sum: u32 = cad.cycle_frames.iter().sum();
        assert_eq!(sum, 8008);
        let snapped = snap_to_frame_grid(Rational64::new(1002, 24000).unwrap(), Timebase::Fps24).unwrap();
        assert_eq!(snapped, Rational64::new(1, 24).unwrap());
    }
}
