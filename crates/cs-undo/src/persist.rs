//! Atomic project saving, schema version checking, and WAL autosave crash recovery.

use crate::command::project_state_hash;
use crate::stack::{apply_action_raw, UndoStack};
use crate::EditAction;
use cs_core::{CutlineError, Result};
use cs_timeline::Project;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct WalRecord {
    seq_no: u64,
    expected_after_hash: String,
    action: EditAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalRecoveryReport {
    pub replayed_records: usize,
    pub truncated_corrupt_tail: bool,
    pub recovered_project_hash: String,
}

/// Saves `project` atomically using temp file + sync + rename.
pub fn save_project_atomic(project: &Project, path: &Path) -> Result<()> {
    project.validate()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension("cutline.json.tmp");
    let json = serde_json::to_vec_pretty(project)?;
    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(&json)?;
        f.sync_all()?;
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
}

/// Loads and validates `project` before returning it. Rejects incompatible schema versions.
pub fn load_project(path: &Path) -> Result<Project> {
    let bytes = fs::read(path)?;
    let project: Project = serde_json::from_slice(&bytes)?;
    project.validate()?;
    Ok(project)
}

/// Write-Ahead Log manager for crash-safe autosave checkpoints.
pub struct AutosaveWal {
    project_path: PathBuf,
    wal_path: PathBuf,
    next_seq: u64,
}

impl AutosaveWal {
    pub fn new(project_path: impl Into<PathBuf>) -> Self {
        let project_path = project_path.into();
        let wal_path = project_path.with_extension("wal.jsonl");
        Self {
            project_path,
            wal_path,
            next_seq: 1,
        }
    }

    pub fn wal_path(&self) -> &Path {
        &self.wal_path
    }

    pub fn append_action(&mut self, action: &EditAction, resulting_project: &Project) -> Result<()> {
        if let Some(parent) = self.wal_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let rec = WalRecord {
            seq_no: self.next_seq,
            expected_after_hash: project_state_hash(resulting_project),
            action: action.clone(),
        };
        self.next_seq += 1;
        let line = serde_json::to_string(&rec)?;
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.wal_path)?;
        writeln!(f, "{line}")?;
        f.sync_all()?;
        Ok(())
    }

    /// Commits a full checkpoint to the primary project file and clears the WAL.
    pub fn checkpoint(&mut self, project: &Project) -> Result<()> {
        save_project_atomic(project, &self.project_path)?;
        if self.wal_path.exists() {
            fs::remove_file(&self.wal_path)?;
        }
        self.next_seq = 1;
        Ok(())
    }

    /// Recovers the project from the last atomic save plus any valid WAL tail records,
    /// safely discarding an incomplete/corrupt trailing line from a mid-write crash.
    pub fn recover(&self) -> Result<(Project, UndoStack, WalRecoveryReport)> {
        let mut project = load_project(&self.project_path)?;
        let mut stack = UndoStack::default();
        let mut replayed = 0usize;
        let mut truncated_corrupt_tail = false;

        if self.wal_path.exists() {
            let f = File::open(&self.wal_path)?;
            let reader = BufReader::new(f);
            let lines: Vec<std::io::Result<String>> = reader.lines().collect();
            for (idx, line_res) in lines.iter().enumerate() {
                let line = match line_res {
                    Ok(l) => l,
                    Err(e) => return Err(CutlineError::IoError { message: e.to_string() }),
                };
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<WalRecord>(line) {
                    Ok(rec) => {
                        stack.apply(&mut project, rec.action)?;
                        let actual_hash = project_state_hash(&project);
                        if actual_hash != rec.expected_after_hash {
                            return Err(CutlineError::VerificationFailed {
                                reason: format!(
                                    "WAL replay hash mismatch at seq {}: expected {}, got {}",
                                    rec.seq_no, rec.expected_after_hash, actual_hash
                                ),
                            });
                        }
                        replayed += 1;
                    }
                    Err(_) if idx + 1 == lines.len() => {
                        // Partial trailing line from power loss during write
                        truncated_corrupt_tail = true;
                    }
                    Err(e) => {
                        return Err(CutlineError::SerializationError {
                            message: format!("corrupt WAL record at line {}: {e}", idx + 1),
                        });
                    }
                }
            }
        }

        let recovered_hash = project_state_hash(&project);
        let _ = apply_action_raw; // keep linkage visible
        Ok((
            project,
            stack,
            WalRecoveryReport {
                replayed_records: replayed,
                truncated_corrupt_tail,
                recovered_project_hash: recovered_hash,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{Dimensions, MediaId, Rational64, Timebase};
    use cs_timeline::{Clip, ClipKind, ClipTransform, Sequence, SpeedCurve};
    use cs_color::BlendMode;
    use cs_photo::PhotoEditStack;

    #[test]
    fn undo_redo_and_wal_crash_recovery() {
        let dir = std::env::temp_dir().join(format!("cutline_wal_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let proj_path = dir.join("demo.cutline.json");

        let seq = Sequence::new("Main", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let seq_id = seq.id;
        let v1 = seq.tracks[0].id;
        let mut proj = Project::new("WAL Test", seq).unwrap();
        save_project_atomic(&proj, &proj_path).unwrap();

        let mut wal = AutosaveWal::new(&proj_path);
        let mut stack = UndoStack::default();

        let clip = Clip {
            id: cs_core::ClipId::new(),
            name: "Clip 1".into(),
            kind: ClipKind::Media {
                media_id: MediaId::new(),
                is_still: false,
            },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::from_int(5),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(5),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: SpeedCurve::default(),
            transform: ClipTransform::default(),
            photo_stack: PhotoEditStack::default(),
            masks: Vec::new(),
            blend_mode: BlendMode::Normal,
            alpha_mode: cs_core::AlphaMode::Premultiplied,
            gain_db: 0.0,
            pan: 0.0,
            enabled: true,
        };

        let act1 = EditAction::OverwriteClip {
            sequence_id: seq_id,
            track_id: v1,
            clip,
        };
        stack.apply(&mut proj, act1.clone()).unwrap();
        wal.append_action(&act1, &proj).unwrap();
        let expected_hash = project_state_hash(&proj);

        // Simulate partial corrupt WAL line at tail
        let mut wf = OpenOptions::new().append(true).open(wal.wal_path()).unwrap();
        write!(wf, "{{\"seq_no\":99,\"corrupt_trunc").unwrap();

        let (recovered, mut rec_stack, report) = wal.recover().unwrap();
        assert_eq!(report.replayed_records, 1);
        assert!(report.truncated_corrupt_tail);
        assert_eq!(report.recovered_project_hash, expected_hash);

        let mut rec_mut = recovered;
        rec_stack.undo(&mut rec_mut).unwrap();
        assert_eq!(rec_mut.root_sequence().unwrap().tracks[0].clips.len(), 0);
        rec_stack.redo(&mut rec_mut).unwrap();
        assert_eq!(rec_mut.root_sequence().unwrap().tracks[0].clips.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
