//! Multi-job priority render queue with pause/resume/cancel, exponential retry backoff,
//! and persisted queue manifest state.

use crate::checkpoint::JobStatus;
use cs_core::{CutlineError, Result, SequenceId};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueuePriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Urgent = 3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedRenderJob {
    pub job_id: String,
    pub sequence_id: SequenceId,
    pub preset_name: String,
    pub output_path: String,
    pub priority: QueuePriority,
    pub status: JobStatus,
    pub attempts: u32,
    pub max_attempts: u32,
    pub backoff_secs: u64,
    pub progress_ratio: f32,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RenderQueueState {
    pub jobs: Vec<QueuedRenderJob>,
    pub paused: bool,
}

impl RenderQueueState {
    pub fn enqueue(
        &mut self,
        job_id: impl Into<String>,
        sequence_id: SequenceId,
        preset_name: impl Into<String>,
        output_path: impl Into<String>,
        priority: QueuePriority,
    ) {
        self.jobs.push(QueuedRenderJob {
            job_id: job_id.into(),
            sequence_id,
            preset_name: preset_name.into(),
            output_path: output_path.into(),
            priority,
            status: JobStatus::Queued,
            attempts: 0,
            max_attempts: 3,
            backoff_secs: 1,
            progress_ratio: 0.0,
            last_error: None,
        });
    }

    /// Select the highest-priority runnable job index without violating queue pause state.
    pub fn next_runnable_index(&self) -> Option<usize> {
        if self.paused {
            return None;
        }
        self.jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| j.status == JobStatus::Queued)
            .max_by_key(|(_, j)| j.priority)
            .map(|(idx, _)| idx)
    }

    /// Record a transient fault, re-queuing with exponential backoff up to `max_attempts`.
    pub fn record_failure(&mut self, job_id: &str, reason: impl Into<String>) -> Result<JobStatus> {
        let msg = reason.into();
        let job = self
            .jobs
            .iter_mut()
            .find(|j| j.job_id == job_id)
            .ok_or_else(|| CutlineError::NotFound {
                entity: "QueuedRenderJob".into(),
                id: job_id.into(),
            })?;
        job.attempts += 1;
        job.last_error = Some(msg);
        if job.attempts < job.max_attempts {
            job.status = JobStatus::Queued;
            job.backoff_secs = (job.backoff_secs.saturating_mul(2)).clamp(2, 60);
        } else {
            job.status = JobStatus::Failed;
        }
        Ok(job.status)
    }

    pub fn cancel_job(&mut self, job_id: &str) -> Result<()> {
        let job = self
            .jobs
            .iter_mut()
            .find(|j| j.job_id == job_id)
            .ok_or_else(|| CutlineError::NotFound {
                entity: "QueuedRenderJob".into(),
                id: job_id.into(),
            })?;
        job.status = JobStatus::Cancelled;
        Ok(())
    }

    pub fn save_json(&self, path: &Path) -> Result<()> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p)?;
        }
        fs::write(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_schedules_highest_priority_and_applies_backoff_on_failure() {
        let mut q = RenderQueueState::default();
        let seq = SequenceId::new();
        q.enqueue("j_low", seq, "Web720p", "/tmp/a.mp4", QueuePriority::Low);
        q.enqueue("j_urgent", seq, "Master1080p", "/tmp/b.mp4", QueuePriority::Urgent);

        let next = q.next_runnable_index().unwrap();
        assert_eq!(q.jobs[next].job_id, "j_urgent");

        assert_eq!(q.record_failure("j_urgent", "transient io").unwrap(), JobStatus::Queued);
        assert_eq!(q.jobs[next].backoff_secs, 2);
        assert_eq!(q.record_failure("j_urgent", "transient io").unwrap(), JobStatus::Queued);
        assert_eq!(q.record_failure("j_urgent", "fatal").unwrap(), JobStatus::Failed);
    }
}
