//! Delivery bitrate/resolution ladder planner and multi-preset export byte budget estimator.

use crate::presets::{ExportPreset, ExportPresetKind};
use cs_core::Result;
use cs_timeline::Project;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscodeLadderRung {
    pub preset: ExportPresetKind,
    pub width: u32,
    pub height: u32,
    pub target_video_kbps: u32,
    pub audio_kbps: u32,
    pub estimated_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchTranscodePlan {
    pub sequence_duration_sec: f64,
    pub total_estimated_bytes: u64,
    pub rungs: Vec<TranscodeLadderRung>,
}

/// Build an adaptive multi-preset delivery plan calculating bitrates and disk headroom needs.
pub fn plan_delivery_ladder(
    project: &Project,
    kinds: &[ExportPresetKind],
) -> Result<BatchTranscodePlan> {
    let seq = project.root_sequence()?;
    let dur_sec = seq.duration()?.to_f64().max(0.1);
    let mut rungs = Vec::with_capacity(kinds.len());
    let mut total_bytes = 0u64;

    for &kind in kinds {
        let preset = ExportPreset::from_kind(kind);
        let dims = preset.dimensions;
        let mpix: f64 = (dims.width as f64 * dims.height as f64) / (1920.0 * 1080.0);
        let video_kbps = if preset.bitrate_bps > 0 {
            preset.bitrate_bps / 1000
        } else {
            (12_000.0 * mpix).clamp(1800.0, 45_000.0) as u32
        };
        let audio_kbps = 320u32;
        let est_bytes = (((video_kbps + audio_kbps) as f64 * 1000.0 / 8.0) * dur_sec).round() as u64;
        total_bytes = total_bytes.saturating_add(est_bytes);
        rungs.push(TranscodeLadderRung {
            preset: kind,
            width: dims.width,
            height: dims.height,
            target_video_kbps: video_kbps,
            audio_kbps,
            estimated_bytes: est_bytes,
        });
    }

    Ok(BatchTranscodePlan {
        sequence_duration_sec: dur_sec,
        total_estimated_bytes: total_bytes,
        rungs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{Dimensions, Rational64, Timebase};
    use cs_timeline::{Clip, ClipKind, GeneratorKind, Sequence};

    #[test]
    fn transcode_ladder_scales_bitrate_across_resolutions() {
        let mut seq = Sequence::new("Ladder", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        seq.tracks[0].clips.push(Clip {
            id: cs_core::ClipId::new(),
            name: "G".into(),
            kind: ClipKind::Generator { generator: GeneratorKind::ColorBars },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::from_int(10),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(10),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: Default::default(),
            transform: Default::default(),
            photo_stack: Default::default(),
            masks: vec![],
            blend_mode: cs_color::BlendMode::Normal,
            alpha_mode: cs_core::AlphaMode::Straight,
            gain_db: 0.0,
            pan: 0.0,
            enabled: true,
        });
        let proj = Project::new("LadderProj", seq).unwrap();
        let plan = plan_delivery_ladder(&proj, &[ExportPresetKind::WebPreview540p, ExportPresetKind::YouTube1080pRec709]).unwrap();
        assert_eq!(plan.rungs.len(), 2);
        assert!(plan.rungs[1].estimated_bytes > plan.rungs[0].estimated_bytes);
    }
}
