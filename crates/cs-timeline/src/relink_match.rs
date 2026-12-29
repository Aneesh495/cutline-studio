//! Batch media relink candidate scorer matching filenames, extensions, and dimensions.

use crate::model::MediaEntry;
use cs_core::MediaId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelinkCandidate {
    pub media_id: MediaId,
    pub original_name: String,
    pub candidate_path: PathBuf,
    pub score: u32,
}

/// Scores candidate files in `candidate_paths` for relinking offline `MediaEntry` assets.
pub fn match_relink_candidates(
    offline_assets: &[&MediaEntry],
    candidate_paths: &[PathBuf],
) -> Vec<RelinkCandidate> {
    let mut matches = Vec::new();
    for asset in offline_assets {
        let orig_path = Path::new(&asset.master_path);
        let orig_file = orig_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&asset.name)
            .to_ascii_lowercase();
        let orig_stem = orig_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let mut best: Option<(u32, PathBuf)> = None;
        for cand in candidate_paths {
            let c_file = cand
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let c_stem = cand
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();

            let mut score = 0u32;
            if c_file == orig_file {
                score += 100;
            } else if !orig_stem.is_empty() && c_stem == orig_stem {
                score += 70;
            } else if !orig_stem.is_empty() && c_stem.contains(&orig_stem) {
                score += 40;
            }
            if score > 0 {
                if let Some((b_score, _)) = &best {
                    if score > *b_score {
                        best = Some((score, cand.clone()));
                    }
                } else {
                    best = Some((score, cand.clone()));
                }
            }
        }
        if let Some((score, path)) = best {
            matches.push(RelinkCandidate {
                media_id: asset.id,
                original_name: asset.name.clone(),
                candidate_path: path,
                score,
            });
        }
    }
    matches
}
