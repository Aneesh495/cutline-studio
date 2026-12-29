//! Cross-platform filesystem headroom inspector and project archive collector
//! ("Collect Files & Relink") for portable studio handoff bundles.

use cs_core::{CutlineError, Result};
use cs_timeline::Project;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskHeadroomReport {
    pub target_path: String,
    pub available_bytes: u64,
    pub required_bytes: u64,
    pub sufficient: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectBundleSummary {
    pub output_dir: PathBuf,
    pub copied_files: usize,
    pub copied_bytes: u64,
    pub project_json_path: PathBuf,
}

/// Probe available filesystem bytes on macOS/Linux via POSIX `df -Pk` without unsafe FFI,
/// returning `OutOfDiskSpace` if available space falls below `required_bytes`.
pub fn check_disk_headroom(target_dir: &Path, required_bytes: u64) -> Result<DiskHeadroomReport> {
    let check_path = if target_dir.exists() {
        target_dir
    } else {
        target_dir.parent().unwrap_or(Path::new("."))
    };
    let out = Command::new("df")
        .arg("-Pk")
        .arg(check_path)
        .output()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut avail_bytes = 0u64;
    for line in stdout.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 4 {
            if let Ok(avail_kb) = cols[3].parse::<u64>() {
                avail_bytes = avail_kb.saturating_mul(1024);
                break;
            }
        }
    }
    if avail_bytes > 0 && avail_bytes < required_bytes {
        return Err(CutlineError::OutOfDiskSpace {
            required_bytes,
            available_bytes: avail_bytes,
        });
    }
    Ok(DiskHeadroomReport {
        target_path: check_path.display().to_string(),
        available_bytes: avail_bytes,
        required_bytes,
        sufficient: avail_bytes == 0 || avail_bytes >= required_bytes,
    })
}

/// Copy all online master assets into `<bundle_dir>/media/` and rewrite a portable project manifest.
pub fn collect_project_bundle(project: &Project, bundle_dir: &Path) -> Result<CollectBundleSummary> {
    let media_dir = bundle_dir.join("media");
    fs::create_dir_all(&media_dir)?;
    let mut copied_project = project.clone();
    let mut copied_files = 0usize;
    let mut copied_bytes = 0u64;

    for entry in copied_project.media.values_mut() {
        let src = Path::new(&entry.master_path);
        if src.exists() && src.is_file() {
            let file_name = src
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("{}.bin", entry.id));
            let dst = media_dir.join(&file_name);
            let bytes = fs::copy(src, &dst)?;
            entry.master_path = format!("media/{file_name}");
            copied_files += 1;
            copied_bytes += bytes;
        }
    }

    let proj_path = bundle_dir.join("project.cutline.json");
    fs::write(&proj_path, serde_json::to_vec_pretty(&copied_project)?)?;
    Ok(CollectBundleSummary {
        output_dir: bundle_dir.to_path_buf(),
        copied_files,
        copied_bytes,
        project_json_path: proj_path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{Dimensions, Timebase};
    use cs_timeline::Sequence;

    #[test]
    fn disk_headroom_and_collect_bundle_succeed_on_local_tempdir() {
        let tmp = std::env::temp_dir().join(format!("cutline_collect_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let rep = check_disk_headroom(&tmp, 1024).unwrap();
        assert!(rep.sufficient);

        let seq = Sequence::new("Main", Timebase::Fps24, Dimensions { width: 640, height: 360 }).unwrap();
        let proj = Project::new("BundleTest", seq).unwrap();
        let summary = collect_project_bundle(&proj, &tmp.join("bundle")).unwrap();
        assert!(summary.project_json_path.exists());
        let _ = fs::remove_dir_all(&tmp);
    }
}
