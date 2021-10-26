//! Proxy batch scheduler, quota-bounded LRU proxy cache eviction, and manifest reconciliation.

use cs_core::{Dimensions, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProxyScaleTier {
    Quarter,
    Half,
    Fixed720p,
}

impl ProxyScaleTier {
    pub fn compute_dimensions(self, src: Dimensions) -> Dimensions {
        let (w, h) = match self {
            Self::Quarter => (src.width / 4, src.height / 4),
            Self::Half => (src.width / 2, src.height / 2),
            Self::Fixed720p => {
                if src.height <= 720 {
                    (src.width, src.height)
                } else {
                    let nw = (src.width as u64 * 720 / src.height as u64) as u32;
                    (nw, 720)
                }
            }
        };
        Dimensions {
            width: (w.max(64) / 2) * 2,
            height: (h.max(64) / 2) * 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyCacheEntry {
    pub media_id: String,
    pub proxy_path: PathBuf,
    pub bytes: u64,
    pub last_accessed_epoch: u64,
    pub dimensions: Dimensions,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProxyCacheManifest {
    pub max_quota_bytes: u64,
    pub entries: Vec<ProxyCacheEntry>,
}

impl ProxyCacheManifest {
    pub fn new(max_quota_bytes: u64) -> Self {
        Self {
            max_quota_bytes,
            entries: Vec::new(),
        }
    }

    pub fn total_bytes(&self) -> u64 {
        self.entries.iter().map(|e| e.bytes).sum()
    }

    pub fn record_entry(&mut self, entry: ProxyCacheEntry) -> Vec<PathBuf> {
        self.entries.retain(|e| e.media_id != entry.media_id);
        self.entries.push(entry);
        self.evict_over_quota()
    }

    /// Evict oldest-accessed proxy files from disk until total size is within quota.
    pub fn evict_over_quota(&mut self) -> Vec<PathBuf> {
        let mut evicted = Vec::new();
        while self.total_bytes() > self.max_quota_bytes && self.entries.len() > 1 {
            self.entries.sort_by_key(|e| e.last_accessed_epoch);
            let victim = self.entries.remove(0);
            if victim.proxy_path.exists() {
                let _ = fs::remove_file(&victim.proxy_path);
            }
            evicted.push(victim.proxy_path);
        }
        evicted
    }

    /// Drop stale entries whose files no longer exist on disk.
    pub fn reconcile_disk(&mut self) -> usize {
        let before = self.entries.len();
        self.entries.retain(|e| e.proxy_path.exists());
        before - self.entries.len()
    }

    pub fn save_json(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_quota_evicts_least_recently_used_entry() {
        let mut manifest = ProxyCacheManifest::new(1000);
        let p1 = std::env::temp_dir().join("p_old.mp4");
        let p2 = std::env::temp_dir().join("p_mid.mp4");
        let p3 = std::env::temp_dir().join("p_new.mp4");
        let _ = fs::write(&p1, vec![0u8; 400]);
        let _ = fs::write(&p2, vec![0u8; 400]);
        let _ = fs::write(&p3, vec![0u8; 400]);

        manifest.record_entry(ProxyCacheEntry {
            media_id: "m1".into(),
            proxy_path: p1.clone(),
            bytes: 400,
            last_accessed_epoch: 10,
            dimensions: Dimensions { width: 960, height: 540 },
        });
        manifest.record_entry(ProxyCacheEntry {
            media_id: "m2".into(),
            proxy_path: p2.clone(),
            bytes: 400,
            last_accessed_epoch: 20,
            dimensions: Dimensions { width: 960, height: 540 },
        });
        let evicted = manifest.record_entry(ProxyCacheEntry {
            media_id: "m3".into(),
            proxy_path: p3.clone(),
            bytes: 400,
            last_accessed_epoch: 30,
            dimensions: Dimensions { width: 960, height: 540 },
        });
        let _ = fs::remove_file(&p2);
        let _ = fs::remove_file(&p3);
        assert_eq!(evicted, vec![p1]);
        assert_eq!(manifest.total_bytes(), 800);
    }
}
