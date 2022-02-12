//! Broadcast Rec.709 EBU R103 gamut/luminance safety audit & percentile exposure profiler.

use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BroadcastSafetyReport {
    pub p05_luma: f32,
    pub p50_luma: f32,
    pub p95_luma: f32,
    pub p99_luma: f32,
    pub super_white_pixels: usize,
    pub sub_black_pixels: usize,
    pub out_of_range_pct: f64,
    pub ebu_r103_compliant: bool,
}

/// Evaluate EBU R103 (16..235 / 0..100 IRE clamped tolerance `[-0.01, +1.05]`) safety compliance.
pub fn inspect_broadcast_safety(frame: &PhotoBuffer) -> BroadcastSafetyReport {
    let mut lumas = Vec::with_capacity((frame.width * frame.height) as usize);
    let mut super_white = 0usize;
    let mut sub_black = 0usize;

    for y in 0..frame.height {
        for x in 0..frame.width {
            let p = frame.get_pixel(x, y);
            let y709 = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
            lumas.push(y709);
            if p[0] > 1.05 || p[1] > 1.05 || p[2] > 1.05 {
                super_white += 1;
            }
            if p[0] < -0.01 || p[1] < -0.01 || p[2] < -0.01 {
                sub_black += 1;
            }
        }
    }

    lumas.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = lumas.len().max(1);
    let pct = |q: f32| lumas[((n - 1) as f32 * q).round() as usize];
    let oor = super_white + sub_black;
    let oor_pct = (oor as f64 / n as f64) * 100.0;

    BroadcastSafetyReport {
        p05_luma: pct(0.05),
        p50_luma: pct(0.50),
        p95_luma: pct(0.95),
        p99_luma: pct(0.99),
        super_white_pixels: super_white,
        sub_black_pixels: sub_black,
        out_of_range_pct: oor_pct,
        ebu_r103_compliant: oor_pct <= 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn broadcast_safety_flags_super_white_spikes_and_passes_legal_frames() {
        let mut frame = PhotoBuffer::new_filled(10, 10, [0.5, 0.5, 0.5, 1.0], ColorSpace::Rec709, AlphaMode::Straight);
        assert!(inspect_broadcast_safety(&frame).ebu_r103_compliant);
        for x in 0..10 {
            frame.set_pixel(x, 0, [1.4, 1.4, 1.4, 1.0]);
        }
        let rep = inspect_broadcast_safety(&frame);
        assert!(!rep.ebu_r103_compliant);
        assert_eq!(rep.super_white_pixels, 10);
    }
}
