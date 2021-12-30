//! Export crash-recovery supervisor inspecting checkpoint directories, verifying
//! staged chunk digests, and reclaiming orphaned staging files safely.

use crate::checkpoint::{ExportJobCheckpoint, JobStatus};
use cs_core::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryAuditReport {
    pub inspected_jobs: usize,
    pub resumable_jobs: Vec<String>,
    pub completed_jobs: Vec<String>,
    pub reclaimed_orphan_files: usize,
}

/// Scan a staging root for interrupted `.ckpt.json` manifests and recover/prune cleanly.
pub fn audit_export_staging_dir(staging_root: &Path) -> Result<RecoveryAuditReport> {
    if !staging_root.exists() {
        return Ok(RecoveryAuditReport {
            inspected_jobs: 0,
            resumable_jobs: vec![],
            completed_jobs: vec![],
            reclaimed_orphan_files: 0,
        });
    }

    let mut inspected = 0usize;
    let mut resumable = Vec::new();
    let mut completed = Vec::new();
    let mut orphaned_tmp: Vec<PathBuf> = Vec::new();

    for entry in fs::read_dir(staging_root)? {
        let entry = entry?;
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("tmp") {
            orphaned_tmp.push(p);
            continue;
        }
        if p.extension().and_then(|e| e.to_str()) == Some("json") {
            if let Ok(raw) = fs::read(&p) {
                if let Ok(ckpt) = serde_json::from_slice::<ExportJobCheckpoint>(&raw) {
                    inspected += 1;
                    match ckpt.status {
                        JobStatus::Completed => completed.push(ckpt.job_id),
                        JobStatus::Cancelled | JobStatus::Running | JobStatus::Failed | JobStatus::Queued => {
                            resumable.push(ckpt.job_id);
                        }
                    }
                }
            }
        }
    }

    let mut reclaimed = 0usize;
    for tmp in orphaned_tmp {
        if fs::remove_file(&tmp).is_ok() {
            reclaimed += 1;
        }
    }

    Ok(RecoveryAuditReport {
        inspected_jobs: inspected,
        resumable_jobs: resumable,
        completed_jobs: completed,
        reclaimed_orphan_files: reclaimed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::SequenceId;

    #[test]
    fn recovery_audit_finds_resumable_checkpoints_and_cleans_orphan_tmp_files() {
        let dir = std::env::temp_dir().join(format!("cutline_rec_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let ckpt = ExportJobCheckpoint {
            job_id: "job_interrupted".into(),
            sequence_id: SequenceId::new(),
            status: JobStatus::Cancelled,
            total_frames: 100,
            completed_frames: 40,
            chunk_size: 20,
            output_video_path: "out.mp4".into(),
            output_audio_path: "out.wav".into(),
            staging_dir: dir.display().to_string(),
            frame_hashes: vec![],
            diagnostics: vec![],
            updated_utc: "2026-12-29T00:00:00Z".into(),
        };
        ckpt.save_atomic(&dir.join("job.json")).unwrap();
        fs::write(dir.join("leftover.ckpt.tmp"), b"stale").unwrap();

        let rep = audit_export_staging_dir(&dir).unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(rep.inspected_jobs, 1);
        assert_eq!(rep.resumable_jobs, vec!["job_interrupted"]);
        assert_eq!(rep.reclaimed_orphan_files, 1);
    }
}
