//! Auto-ingest watch folder scanner with extension filtering, deduplication by SHA-256,
//! and batch preset scheduling descriptors.

use cs_core::Result;
use cs_media::sha256_file;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchFolderCandidate {
    pub path: PathBuf,
    pub sha256: String,
    pub byte_size: u64,
    pub extension: String,
}

const SUPPORTED_MEDIA_EXTS: &[&str] = &[
    "mp4", "mov", "mxf", "ivf", "y4m", "wav", "png", "jpg", "jpeg", "tif", "tiff", "webp", "exr",
];

/// Scan a directory non-recursively for newly arrived supported media files not already in `seen_hashes`.
pub fn scan_watch_folder(
    folder: &Path,
    seen_hashes: &HashSet<String>,
) -> Result<Vec<WatchFolderCandidate>> {
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !SUPPORTED_MEDIA_EXTS.contains(&ext.as_str()) {
            continue;
        }
        let meta = entry.metadata()?;
        let hash = sha256_file(&path)?;
        if !seen_hashes.contains(&hash) {
            found.push(WatchFolderCandidate {
                path,
                sha256: hash,
                byte_size: meta.len(),
                extension: ext,
            });
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_folder_filters_supported_media_and_deduplicates_hashes() {
        let dir = std::env::temp_dir().join(format!("cutline_watch_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let img = dir.join("clip.png");
        let txt = dir.join("ignore.txt");
        fs::write(&img, b"fake-png-bytes").unwrap();
        fs::write(&txt, b"notes").unwrap();

        let first = scan_watch_folder(&dir, &HashSet::new()).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].extension, "png");

        let mut seen = HashSet::new();
        seen.insert(first[0].sha256.clone());
        let second = scan_watch_folder(&dir, &seen).unwrap();
        assert!(second.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
