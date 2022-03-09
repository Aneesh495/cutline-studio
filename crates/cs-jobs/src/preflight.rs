//! Pre-export Preflight Validator verifying sequence invariants, online masters,
//! color space tags, finite speed curves, and output disk headroom before encoding starts.

use crate::disk_monitor::check_disk_headroom;
use cs_core::Result;
use cs_timeline::Project;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightCheckResult {
    pub project_valid: bool,
    pub offline_media_ids: Vec<String>,
    pub empty_root_sequence: bool,
    pub available_disk_bytes: u64,
    pub ready_for_export: bool,
    pub warnings: Vec<String>,
}

/// Run comprehensive non-mutating preflight checks prior to spawning an export render job.
pub fn run_export_preflight(
    project: &Project,
    out_dir: &Path,
    min_free_bytes: u64,
) -> Result<PreflightCheckResult> {
    let project_valid = project.validate().is_ok();
    let seq = project.root_sequence()?;
    let empty_root_sequence = !seq.tracks.iter().any(|t| !t.clips.is_empty());

    let mut offline_media_ids = Vec::new();
    let mut warnings = Vec::new();
    for entry in project.media.values() {
        if !entry.is_online {
            offline_media_ids.push(entry.id.to_string());
        }
    }
    if !offline_media_ids.is_empty() {
        warnings.push(format!(
            "{} media entries marked offline",
            offline_media_ids.len()
        ));
    }
    if empty_root_sequence {
        warnings.push("root sequence has zero clips".into());
    }

    let disk = check_disk_headroom(out_dir, min_free_bytes)?;
    let ready = project_valid && offline_media_ids.is_empty() && !empty_root_sequence && disk.sufficient;
    Ok(PreflightCheckResult {
        project_valid,
        offline_media_ids,
        empty_root_sequence,
        available_disk_bytes: disk.available_bytes,
        ready_for_export: ready,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{Dimensions, Timebase};
    use cs_timeline::Sequence;

    #[test]
    fn preflight_detects_empty_sequence_and_validates_project_invariants() {
        let seq = Sequence::new("Empty", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let proj = Project::new("Pre", seq).unwrap();
        let res = run_export_preflight(&proj, &std::env::temp_dir(), 1024).unwrap();
        assert!(res.project_valid);
        assert!(res.empty_root_sequence);
        assert!(!res.ready_for_export);
    }
}
