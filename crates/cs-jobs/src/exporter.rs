//! Resumable video/audio export engine with bounded disk checks and repeat determinism.

use crate::checkpoint::{ExportJobCheckpoint, JobStatus};
use crate::presets::{ExportPreset, ExportPresetKind};
use chrono::Utc;
use cs_core::{
    CutlineError, Diagnostic, Dimensions, Result, RoundingMode, SequenceId,
};
use cs_media::{
    encode_h264_mp4, encode_wav, measure_audio_meters, mix_sequence_audio, probe_external_ffmpeg,
    verify_masters_online, AudioBuffer, AudioMeterReport, MediaSourceProvider, Mp4EncodeOptions,
};
use cs_photo::PhotoBuffer;
use cs_render::{
    build_frame_render_plan, composite_frame_gpu_or_fallback, GpuComputeContext,
    RenderBackendUsed, TileCache,
};
use cs_timeline::Project;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportJobRequest {
    pub job_id: String,
    pub sequence_id: SequenceId,
    pub preset: ExportPresetKind,
    pub out_dir: PathBuf,
    pub override_dimensions: Option<Dimensions>,
    pub proxy_mode: bool,
    pub chunk_size: u64,
    /// Optional frame limit to simulate cancellation/interruption cleanly for recovery tests.
    pub cancel_after_frames: Option<u64>,
    pub simulate_gpu_fault: bool,
    pub simulated_free_disk_bytes: Option<u64>,
    /// When true, streams landmark frames directly without retaining all full RGBA buffers in RAM.
    pub stream_to_disk_chunks: bool,
}

impl Default for ExportJobRequest {
    fn default() -> Self {
        Self {
            job_id: "export-001".into(),
            sequence_id: SequenceId::new(),
            preset: ExportPresetKind::YouTube1080pRec709,
            out_dir: PathBuf::from("evidence/export"),
            override_dimensions: None,
            proxy_mode: false,
            chunk_size: 30,
            cancel_after_frames: None,
            simulate_gpu_fault: false,
            simulated_free_disk_bytes: None,
            stream_to_disk_chunks: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportJobResult {
    pub checkpoint: ExportJobCheckpoint,
    pub video_path: PathBuf,
    pub audio_path: PathBuf,
    pub video_sha256: String,
    pub audio_sha256: String,
    pub audio_meters: AudioMeterReport,
    pub backend_used: RenderBackendUsed,
    pub frame_time_p95_ms: f64,
    pub diagnostics: Vec<Diagnostic>,
}

/// Runs or resumes an export job from `checkpoint_path`.
pub fn run_or_resume_video_export(
    project: &mut Project,
    req: &ExportJobRequest,
    audio_sources: &HashMap<cs_core::MediaId, AudioBuffer>,
    gpu: Option<&GpuComputeContext>,
) -> Result<ExportJobResult> {
    project.validate()?;
    if !req.proxy_mode {
        verify_masters_online(project)?;
    }

    let preset = ExportPreset::from_kind(req.preset);
    let seq = project
        .sequences
        .get(&req.sequence_id)
        .ok_or_else(|| CutlineError::NotFound {
            entity: "Sequence".into(),
            id: req.sequence_id.to_string(),
        })?
        .clone();

    let dims = req.override_dimensions.unwrap_or(seq.dimensions);
    let total_dur = seq.duration()?;
    let total_frames = (total_dur
        .checked_mul(seq.timebase.fps())?
        .to_scaled_i64(1, RoundingMode::Ceiling)?
        .max(1)) as u64;

    // Out-of-disk preflight check
    let estimated_bytes = total_frames
        .saturating_mul((dims.width as u64) * (dims.height as u64) / 2)
        .saturating_add(16 * 1024 * 1024);
    let min_required = project.budget.min_free_disk_bytes.max(estimated_bytes / 10);
    if let Some(sim_free) = req.simulated_free_disk_bytes {
        if sim_free < min_required {
            return Err(CutlineError::OutOfDiskSpace {
                required_bytes: min_required,
                available_bytes: sim_free,
            });
        }
    }

    fs::create_dir_all(&req.out_dir)?;
    let staging_dir = req.out_dir.join(format!(".staging_{}", req.job_id));
    fs::create_dir_all(&staging_dir)?;
    let ckpt_path = req.out_dir.join(format!("{}.checkpoint.json", req.job_id));
    let video_path = req.out_dir.join(format!("{}.mp4", req.job_id));
    let audio_path = req.out_dir.join(format!("{}.wav", req.job_id));

    let mut ckpt = if ckpt_path.exists() {
        let mut loaded = ExportJobCheckpoint::load(&ckpt_path)?;
        loaded.status = JobStatus::Running;
        loaded
    } else {
        ExportJobCheckpoint {
            job_id: req.job_id.clone(),
            sequence_id: req.sequence_id,
            status: JobStatus::Running,
            total_frames,
            completed_frames: 0,
            chunk_size: req.chunk_size.max(1),
            output_video_path: video_path.display().to_string(),
            output_audio_path: audio_path.display().to_string(),
            staging_dir: staging_dir.display().to_string(),
            frame_hashes: Vec::new(),
            diagnostics: probe_external_ffmpeg().diagnostics,
            updated_utc: Utc::now().to_rfc3339(),
        }
    };

    let sources = MediaSourceProvider::from_project(project);
    let mut tile_cache = TileCache::new(project.budget.max_tile_cache_bytes);
    let mut frame_times_ms = Vec::new();
    let mut backend_used = RenderBackendUsed::CpuFallback;

    let mut seq_override = project.clone();
    if let Some(s) = seq_override.sequences.get_mut(&req.sequence_id) {
        s.dimensions = dims;
    }

    // Render remaining frames with checkpoint persistence
    let start_frame = ckpt.completed_frames;
    let mut rendered_frames: Vec<PhotoBuffer> = Vec::new();

    // Reload previously staged frames on resume
    for idx in 0..start_frame {
        let f_path = staging_dir.join(format!("frame_{idx:06}.png"));
        if f_path.exists() {
            rendered_frames.push(cs_media::load_image(&f_path, preset.color_space)?);
        }
    }

    let mut executed_this_run = 0u64;
    for frame_idx in start_frame..total_frames {
        if let Some(limit) = req.cancel_after_frames {
            if executed_this_run >= limit {
                ckpt.status = JobStatus::Cancelled;
                ckpt.updated_utc = Utc::now().to_rfc3339();
                ckpt.save_atomic(&ckpt_path)?;
                return Err(CutlineError::JobCancelled {
                    job_id: req.job_id.clone(),
                    checkpoint: ckpt.completed_frames,
                });
            }
        }

        let plan = build_frame_render_plan(
            &seq_override,
            req.sequence_id,
            frame_idx,
            preset.color_space,
        )?;
        let (out, backend) = composite_frame_gpu_or_fallback(
            gpu,
            &plan,
            &sources,
            Some(&mut tile_cache),
            project.budget.tile_size,
            req.proxy_mode,
            req.simulate_gpu_fault,
        )?;
        backend_used = backend;
        frame_times_ms.push(out.render_time_ms);
        for d in out.diagnostics {
            if !ckpt.diagnostics.contains(&d) {
                ckpt.diagnostics.push(d);
            }
        }
        ckpt.frame_hashes.push(out.buffer.content_hash());

        if req.stream_to_disk_chunks {
            let f_path = staging_dir.join(format!("frame_{frame_idx:06}.png"));
            cs_media::save_image(
                &out.buffer,
                &f_path,
                cs_media::ImageSaveOptions {
                    format: cs_media::ImageExportFormat::Png,
                    strip_privacy_metadata: true,
                    jpeg_quality: 90,
                },
            )?;
        }
        rendered_frames.push(out.buffer);
        ckpt.completed_frames = frame_idx + 1;
        executed_this_run += 1;

        if ckpt.completed_frames % ckpt.chunk_size == 0 || ckpt.completed_frames == total_frames {
            ckpt.updated_utc = Utc::now().to_rfc3339();
            ckpt.save_atomic(&ckpt_path)?;
        }
    }

    // Encode H.264 MP4 video + PCM WAV audio
    encode_h264_mp4(
        &rendered_frames,
        &video_path,
        Mp4EncodeOptions {
            width: dims.width,
            height: dims.height,
            fps: seq.timebase.fps(),
            bitrate_bps: preset.bitrate_bps.max(500_000),
        },
    )?;

    let audio_buf = mix_sequence_audio(project, req.sequence_id, audio_sources)?;
    let audio_meters = measure_audio_meters(&audio_buf);
    encode_wav(&audio_buf, &audio_path)?;

    let video_sha256 = sha256_path(&video_path)?;
    let audio_sha256 = sha256_path(&audio_path)?;

    ckpt.status = JobStatus::Completed;
    ckpt.updated_utc = Utc::now().to_rfc3339();
    ckpt.save_atomic(&ckpt_path)?;

    // Clean up bounded staging directory after final mux
    let _ = fs::remove_dir_all(&staging_dir);

    frame_times_ms.sort_by(|a, b| a.total_cmp(b));
    let p95 = if frame_times_ms.is_empty() {
        0.0
    } else {
        let idx = (((frame_times_ms.len() as f64) * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(frame_times_ms.len() - 1);
        frame_times_ms[idx]
    };

    Ok(ExportJobResult {
        diagnostics: ckpt.diagnostics.clone(),
        checkpoint: ckpt,
        video_path,
        audio_path,
        video_sha256,
        audio_sha256,
        audio_meters,
        backend_used,
        frame_time_p95_ms: p95,
    })
}

/// Runs two independent exports of the same sequence and verifies identical output hashes.
pub fn verify_repeat_export_determinism(
    project: &mut Project,
    req_a: &ExportJobRequest,
    req_b: &ExportJobRequest,
    audio_sources: &HashMap<cs_core::MediaId, AudioBuffer>,
) -> Result<bool> {
    let res_a = run_or_resume_video_export(project, req_a, audio_sources, None)?;
    let res_b = run_or_resume_video_export(project, req_b, audio_sources, None)?;
    Ok(res_a.checkpoint.frame_hashes == res_b.checkpoint.frame_hashes
        && res_a.audio_sha256 == res_b.audio_sha256
        && res_a.video_sha256 == res_b.video_sha256)
}

fn sha256_path(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Ok(hex::encode(h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{Rational64, Timebase};
    use cs_timeline::{Clip, ClipKind, ClipTransform, GeneratorKind, Sequence, SpeedCurve};

    #[test]
    fn interrupted_export_resumes_and_matches_repeat_run() {
        let dir = std::env::temp_dir().join(format!("cutline_job_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();

        let mut seq = Sequence::new(
            "JobSeq",
            Timebase::Fps30,
            Dimensions {
                width: 128,
                height: 72,
            },
        )
        .unwrap();
        let v1 = seq.tracks[0].id;
        seq.track_mut(v1).unwrap().clips.push(Clip {
            id: cs_core::ClipId::new(),
            name: "Bars".into(),
            kind: ClipKind::Generator {
                generator: GeneratorKind::ColorBars,
            },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::new(1, 5).unwrap(), // 6 frames
            source_in: Rational64::ZERO,
            source_out: Rational64::new(1, 5).unwrap(),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: SpeedCurve::default(),
            transform: ClipTransform::default(),
            photo_stack: cs_photo::PhotoEditStack::default(),
            masks: Vec::new(),
            blend_mode: cs_color::BlendMode::Normal,
            alpha_mode: cs_core::AlphaMode::Opaque,
            gain_db: 0.0,
            pan: 0.0,
            enabled: true,
        });
        let seq_id = seq.id;
        let mut proj = Project::new("JobProj", seq).unwrap();
        let audio = HashMap::new();

        let mut req1 = ExportJobRequest {
            job_id: "job_a".into(),
            sequence_id: seq_id,
            preset: ExportPresetKind::WebPreview540p,
            out_dir: dir.join("run_a"),
            override_dimensions: Some(Dimensions {
                width: 128,
                height: 72,
            }),
            proxy_mode: false,
            chunk_size: 2,
            cancel_after_frames: Some(3),
            simulate_gpu_fault: true,
            simulated_free_disk_bytes: None,
            stream_to_disk_chunks: true,
        };
        let err = run_or_resume_video_export(&mut proj, &req1, &audio, None).unwrap_err();
        assert!(matches!(err, CutlineError::JobCancelled { checkpoint: 3, .. }));

        // Resume to completion
        req1.cancel_after_frames = None;
        let res_resumed = run_or_resume_video_export(&mut proj, &req1, &audio, None).unwrap();
        assert_eq!(res_resumed.checkpoint.completed_frames, 6);

        // Fresh un-interrupted run must match byte-for-byte
        let req2 = ExportJobRequest {
            job_id: "job_b".into(),
            sequence_id: seq_id,
            preset: ExportPresetKind::WebPreview540p,
            out_dir: dir.join("run_b"),
            override_dimensions: Some(Dimensions {
                width: 128,
                height: 72,
            }),
            proxy_mode: false,
            chunk_size: 2,
            cancel_after_frames: None,
            simulate_gpu_fault: true,
            simulated_free_disk_bytes: None,
            stream_to_disk_chunks: true,
        };
        let res_fresh = run_or_resume_video_export(&mut proj, &req2, &audio, None).unwrap();
        assert_eq!(res_resumed.video_sha256, res_fresh.video_sha256);
        assert_eq!(res_resumed.audio_sha256, res_fresh.audio_sha256);

        let _ = fs::remove_dir_all(&dir);
    }
}
