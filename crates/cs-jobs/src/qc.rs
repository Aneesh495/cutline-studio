//! Automated Broadcast & Delivery QC analyzer for rendered video and audio streams.

use cs_media::AudioMeterReport;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliveryQcReport {
    pub frames_inspected: usize,
    pub black_frame_indices: Vec<usize>,
    pub duplicate_freeze_frames: Vec<usize>,
    pub audio_clipped_samples: u64,
    pub audio_lufs: f32,
    pub qc_passed: bool,
    pub warnings: Vec<String>,
}

/// Inspects decoded video frames and audio meters against broadcast delivery thresholds.
pub fn run_delivery_qc(
    frames: &[PhotoBuffer],
    audio_meters: &AudioMeterReport,
    max_allowed_lufs: f32,
) -> DeliveryQcReport {
    let mut black_frames = Vec::new();
    let mut freeze_frames = Vec::new();
    let mut warnings = Vec::new();

    let mut prev_hash: Option<String> = None;
    for (idx, frame) in frames.iter().enumerate() {
        let mean = frame.mean_rect_normalized(0.0, 0.0, 1.0, 1.0);
        let luma = 0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2];
        if luma < 0.005 {
            black_frames.push(idx);
        }
        let h = frame.content_hash();
        if let Some(ref ph) = prev_hash {
            if &h == ph {
                freeze_frames.push(idx);
            }
        }
        prev_hash = Some(h);
    }

    if !black_frames.is_empty() {
        warnings.push(format!("Detected {} near-black frames", black_frames.len()));
    }
    if audio_meters.clipped_samples > 0 {
        warnings.push(format!(
            "Detected {} clipped audio samples",
            audio_meters.clipped_samples
        ));
    }
    if audio_meters.integrated_lufs > max_allowed_lufs {
        warnings.push(format!(
            "Audio loudness {:.1} LUFS exceeds ceiling {:.1} LUFS",
            audio_meters.integrated_lufs, max_allowed_lufs
        ));
    }

    let qc_passed = black_frames.is_empty()
        && audio_meters.clipped_samples == 0
        && audio_meters.integrated_lufs <= max_allowed_lufs;

    DeliveryQcReport {
        frames_inspected: frames.len(),
        black_frame_indices: black_frames,
        duplicate_freeze_frames: freeze_frames,
        audio_clipped_samples: audio_meters.clipped_samples,
        audio_lufs: audio_meters.integrated_lufs,
        qc_passed,
        warnings,
    }
}
