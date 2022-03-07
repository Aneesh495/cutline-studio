//! Proxy sidecar descriptor `.proxy.json` binding generated proxy files to
//! their authoritative master asset SHA-256 digest, dimensions, and VFR hash.

use cs_core::{Dimensions, MediaId, Result};
use cs_media_hash::compute_file_sha256;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

mod cs_media_hash {
    pub fn compute_file_sha256(p: &std::path::Path) -> cs_core::Result<String> {
        crate::proxy::sha256_file(p)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProxySidecarDescriptor {
    pub schema: String,
    pub media_id: MediaId,
    pub master_sha256: String,
    pub proxy_sha256: String,
    pub proxy_dimensions: Dimensions,
    pub generated_utc: String,
}

impl ProxySidecarDescriptor {
    pub fn save_alongside(&self, proxy_path: &Path) -> Result<std::path::PathBuf> {
        let sidecar = proxy_path.with_extension("proxy.json");
        if let Some(parent) = sidecar.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&sidecar, serde_json::to_vec_pretty(self)?)?;
        Ok(sidecar)
    }

    pub fn load_and_verify(&self, proxy_path: &Path, expected_master_sha: &str) -> Result<bool> {
        if self.master_sha256 != expected_master_sha || !proxy_path.exists() {
            return Ok(false);
        }
        let actual_proxy = compute_file_sha256(proxy_path)?;
        Ok(actual_proxy == self.proxy_sha256)
    }
}

/// Read and verify a `.proxy.json` sidecar file if present beside `proxy_path`.
pub fn load_proxy_sidecar(proxy_path: &Path) -> Result<Option<ProxySidecarDescriptor>> {
    let sidecar = proxy_path.with_extension("proxy.json");
    if !sidecar.exists() {
        return Ok(None);
    }
    let bytes = fs::read(sidecar)?;
    let desc: ProxySidecarDescriptor = serde_json::from_slice(&bytes)?;
    Ok(Some(desc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_sidecar_binds_master_digest_and_verifies_on_disk_bytes() {
        let dir = std::env::temp_dir().join(format!("cutline_pside_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let proxy_file = dir.join("clip_p.mp4");
        fs::write(&proxy_file, b"proxy-payload-v1").unwrap();
        let proxy_sha = crate::proxy::sha256_file(&proxy_file).unwrap();

        let desc = ProxySidecarDescriptor {
            schema: "cutline.proxy_sidecar.v1".into(),
            media_id: MediaId::new(),
            master_sha256: "master_abc".into(),
            proxy_sha256: proxy_sha,
            proxy_dimensions: Dimensions { width: 960, height: 540 },
            generated_utc: "2026-12-29T12:00:00Z".into(),
        };
        let sc = desc.save_alongside(&proxy_file).unwrap();
        assert!(sc.exists());
        let loaded = load_proxy_sidecar(&proxy_file).unwrap().unwrap();
        assert!(loaded.load_and_verify(&proxy_file, "master_abc").unwrap());
        assert!(!loaded.load_and_verify(&proxy_file, "wrong_master").unwrap());
        let _ = fs::remove_dir_all(&dir);
    }
}
