//! Rotating WAL autosave archive index preserving the newest `max_retain` backups
//! per project directory with SHA-256 integrity manifests.

use cs_core::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutosaveSlotRecord {
    pub path: PathBuf,
    pub sha256: String,
    pub byte_len: u64,
    pub sequence_index: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AutosaveIndex {
    pub max_retain: usize,
    pub next_seq: u64,
    pub slots: Vec<AutosaveSlotRecord>,
}

impl AutosaveIndex {
    pub fn new(max_retain: usize) -> Self {
        Self {
            max_retain: max_retain.max(1),
            next_seq: 1,
            slots: Vec::new(),
        }
    }

    /// Write an atomic snapshot file inside `backup_dir` and prune oldest slots exceeding `max_retain`.
    pub fn record_snapshot_bytes(
        &mut self,
        backup_dir: &Path,
        bytes: &[u8],
    ) -> Result<(AutosaveSlotRecord, Vec<PathBuf>)> {
        fs::create_dir_all(backup_dir)?;
        let seq = self.next_seq;
        self.next_seq += 1;

        let file_path = backup_dir.join(format!("autosave_{seq:06}.cutline.json"));
        let tmp_path = backup_dir.join(format!("autosave_{seq:06}.tmp"));
        fs::write(&tmp_path, bytes)?;
        fs::rename(&tmp_path, &file_path)?;

        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let digest = hex::encode(hasher.finalize());

        let rec = AutosaveSlotRecord {
            path: file_path,
            sha256: digest,
            byte_len: bytes.len() as u64,
            sequence_index: seq,
        };
        self.slots.push(rec.clone());
        let pruned = self.prune_excess();
        Ok((rec, pruned))
    }

    /// Evict oldest autosave backups on disk whenever retained slots exceed `max_retain`.
    pub fn prune_excess(&mut self) -> Vec<PathBuf> {
        let mut removed = Vec::new();
        while self.slots.len() > self.max_retain {
            self.slots.sort_by_key(|s| s.sequence_index);
            let old = self.slots.remove(0);
            if old.path.exists() {
                let _ = fs::remove_file(&old.path);
            }
            removed.push(old.path);
        }
        removed
    }

    /// Verify every retained autosave slot against its stored SHA-256 digest.
    pub fn verify_all_slots(&self) -> usize {
        let mut valid = 0usize;
        for slot in &self.slots {
            if let Ok(bytes) = fs::read(&slot.path) {
                let mut hasher = Sha256::new();
                hasher.update(&bytes);
                if hex::encode(hasher.finalize()) == slot.sha256 {
                    valid += 1;
                }
            }
        }
        valid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autosave_rotation_prunes_oldest_and_verifies_retained_digests() {
        let dir = std::env::temp_dir().join(format!("cutline_auto_{}", uuid::Uuid::new_v4()));
        let mut idx = AutosaveIndex::new(2);
        let (s1, p1) = idx.record_snapshot_bytes(&dir, b"{v1}").unwrap();
        assert!(p1.is_empty());
        let (_s2, _) = idx.record_snapshot_bytes(&dir, b"{v2}").unwrap();
        let (_s3, p3) = idx.record_snapshot_bytes(&dir, b"{v3}").unwrap();
        assert_eq!(p3, vec![s1.path.clone()]);
        assert!(!s1.path.exists());
        assert_eq!(idx.verify_all_slots(), 2);
        let _ = fs::remove_dir_all(&dir);
    }
}
