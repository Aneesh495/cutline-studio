//! Multi-preset batch export queue and post-export QC validator.

use crate::exporter::{run_or_resume_video_export, ExportJobRequest, ExportJobResult};
use crate::presets::{ExportPreset, ExportPresetKind};
use cs_core::Result;
use cs_media::{
    inspect_privacy_metadata, load_image, save_image, AudioBuffer, ImageSaveOptions,
};
use cs_photo::apply_photo_stack;
use cs_render::GpuComputeContext;
use cs_timeline::Project;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoBatchExportItem {
    pub media_id: cs_core::MediaId,
    pub output_path: PathBuf,
    pub privacy_clean: bool,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchExportSummary {
    pub video_exports: Vec<ExportJobResult>,
    pub photo_exports: Vec<PhotoBatchExportItem>,
    pub all_qc_passed: bool,
}

/// Runs batch photo exports (applying each still's `PhotoEditStack` + privacy scrub)
/// followed by one or more video export presets.
pub fn run_batch_export(
    project: &mut Project,
    presets: &[ExportPresetKind],
    out_dir: &Path,
    audio_sources: &HashMap<cs_core::MediaId, AudioBuffer>,
    gpu: Option<&GpuComputeContext>,
) -> Result<BatchExportSummary> {
    let mut photo_exports = Vec::new();
    let mut video_exports = Vec::new();

    let stills: Vec<_> = project
        .media
        .values()
        .filter(|m| m.is_still && m.is_online)
        .cloned()
        .collect();

    let photo_dir = out_dir.join("photos");
    for (idx, m) in stills.iter().enumerate() {
        let p = Path::new(&m.master_path);
        if !p.exists() {
            continue;
        }
        let raw = load_image(p, m.color_space)?;
        let edited = apply_photo_stack(&raw, &m.photo_stack, true)?;
        let out_path = photo_dir.join(format!("still_{idx:03}_{}.png", m.id));
        save_image(
            &edited,
            &out_path,
            ImageSaveOptions {
                format: cs_media::ImageExportFormat::Png,
                strip_privacy_metadata: true,
                jpeg_quality: 95,
            },
        )?;
        let priv_rep = inspect_privacy_metadata(&out_path)?;
        photo_exports.push(PhotoBatchExportItem {
            media_id: m.id,
            output_path: out_path,
            privacy_clean: priv_rep.clean_for_export,
            width: edited.width,
            height: edited.height,
        });
    }

    let root_id = project.root_sequence_id;
    let seq_dims = project.root_sequence()?.dimensions;
    for (idx, &preset_kind) in presets.iter().enumerate() {
        let p = ExportPreset::from_kind(preset_kind);
        if p.bitrate_bps == 0 {
            continue;
        }
        let req = ExportJobRequest {
            job_id: format!("batch_{idx}_{:?}", preset_kind).to_lowercase(),
            sequence_id: root_id,
            preset: preset_kind,
            out_dir: out_dir.join("video"),
            override_dimensions: Some(seq_dims),
            proxy_mode: false,
            chunk_size: 30,
            cancel_after_frames: None,
            simulate_gpu_fault: false,
            simulated_free_disk_bytes: None,
            stream_to_disk_chunks: false,
        };
        let res = run_or_resume_video_export(project, &req, audio_sources, gpu)?;
        video_exports.push(res);
    }

    let all_qc_passed = photo_exports.iter().all(|p| p.privacy_clean)
        && video_exports
            .iter()
            .all(|v| v.checkpoint.completed_frames == v.checkpoint.total_frames);

    Ok(BatchExportSummary {
        video_exports,
        photo_exports,
        all_qc_passed,
    })
}
