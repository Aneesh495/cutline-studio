//! Content-addressable media fingerprint auditor verifying master and proxy
//! SHA-256 digests across every entry in a Cutline Project.

use cs_core::{MediaId, Result};
use cs_media::sha256_file;
use cs_timeline::Project;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetFingerprintAuditEntry {
    pub media_id: MediaId,
    pub name: String,
    pub master_exists: bool,
    pub master_hash_verified: bool,
    pub proxy_exists: bool,
    pub proxy_hash_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMediaIntegrityReport {
    pub total_assets: usize,
    pub verified_masters: usize,
    pub missing_masters: usize,
    pub mismatched_masters: usize,
    pub entries: Vec<AssetFingerprintAuditEntry>,
}

/// Inspect every `MediaEntry` in `project`, hashing on-disk master/proxy files against stored SHA-256 digests.
pub fn verify_project_media_digests(project: &Project) -> Result<ProjectMediaIntegrityReport> {
    let mut verified_masters = 0usize;
    let mut missing_masters = 0usize;
    let mut mismatched_masters = 0usize;
    let mut entries = Vec::with_capacity(project.media.len());

    for entry in project.media.values() {
        let master_p = Path::new(&entry.master_path);
        let master_exists = master_p.exists() && master_p.is_file();
        let master_hash_verified = if master_exists {
            sha256_file(master_p)
                .map(|h| h == entry.sha256)
                .unwrap_or(false)
        } else {
            false
        };
        if !master_exists {
            missing_masters += 1;
        } else if master_hash_verified {
            verified_masters += 1;
        } else {
            mismatched_masters += 1;
        }

        let (proxy_exists, proxy_hash_verified) = match (&entry.proxy_path, &entry.proxy_sha256) {
            (Some(pp), Some(expected)) => {
                let p = Path::new(pp);
                let ex = p.exists() && p.is_file();
                let ok = ex && sha256_file(p).map(|h| h == *expected).unwrap_or(false);
                (ex, ok)
            }
            (Some(pp), None) => (Path::new(pp).exists(), false),
            _ => (false, false),
        };

        entries.push(AssetFingerprintAuditEntry {
            media_id: entry.id,
            name: entry.name.clone(),
            master_exists,
            master_hash_verified,
            proxy_exists,
            proxy_hash_verified,
        });
    }

    Ok(ProjectMediaIntegrityReport {
        total_assets: entries.len(),
        verified_masters,
        missing_masters,
        mismatched_masters,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{Dimensions, Timebase};
    use cs_timeline::Sequence;

    #[test]
    fn empty_project_integrity_audit_passes_cleanly() {
        let seq = Sequence::new("Empty", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let proj = Project::new("CleanProj", seq).unwrap();
        let rep = verify_project_media_digests(&proj).unwrap();
        assert_eq!(rep.total_assets, 0);
        assert_eq!(rep.mismatched_masters, 0);
    }
}
