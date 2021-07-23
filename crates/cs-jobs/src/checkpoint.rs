//! Persistent export job checkpoint state for mid-flight cancellation and crash resumption.

use cs_core::{Diagnostic, Result, SequenceId};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running,
    Cancelled,
    Failed,
    Completed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportJobCheckpoint {
    pub job_id: String,
    pub sequence_id: SequenceId,
    pub status: JobStatus,
    pub total_frames: u64,
    pub completed_frames: u64,
    pub chunk_size: u64,
    pub output_video_path: String,
    pub output_audio_path: String,
    pub staging_dir: String,
    pub frame_hashes: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub updated_utc: String,
}

impl ExportJobCheckpoint {
    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("ckpt.tmp");
        let bytes = serde_json::to_vec_pretty(self)?;
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}
