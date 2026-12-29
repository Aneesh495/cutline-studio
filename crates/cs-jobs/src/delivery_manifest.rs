//! SMPTE IMF-style delivery package manifest (CPL/PKL-inspired JSON sidecar)
//! recording rendered asset digests, QC pass status, audio loudness, and color tags.

use crate::qc::DeliveryQcReport;
use cs_core::{ColorSpace, Dimensions, Result};
use cs_media::sha256_file;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryAssetRecord {
    pub role: String,
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryPackageManifest {
    pub schema: String,
    pub job_id: String,
    pub title: String,
    pub dimensions: Dimensions,
    pub color_space: ColorSpace,
    pub assets: Vec<DeliveryAssetRecord>,
    pub qc_passed: bool,
    pub integrated_lufs: f32,
}

/// Assemble and write a cryptographic delivery sidecar manifest alongside rendered media outputs.
pub fn write_delivery_manifest(
    out_path: &Path,
    job_id: &str,
    title: &str,
    dimensions: Dimensions,
    color_space: ColorSpace,
    video_path: Option<&Path>,
    audio_path: Option<&Path>,
    qc: &DeliveryQcReport,
) -> Result<DeliveryPackageManifest> {
    let mut assets = Vec::new();
    for (role, p_opt) in [("video_master", video_path), ("audio_master", audio_path)] {
        if let Some(p) = p_opt {
            if p.exists() {
                assets.push(DeliveryAssetRecord {
                    role: role.into(),
                    path: p.display().to_string(),
                    sha256: sha256_file(p)?,
                    bytes: fs::metadata(p)?.len(),
                });
            }
        }
    }

    let manifest = DeliveryPackageManifest {
        schema: "cutline.delivery_manifest.v1".into(),
        job_id: job_id.into(),
        title: title.into(),
        dimensions,
        color_space,
        assets,
        qc_passed: qc.qc_passed,
        integrated_lufs: qc.audio_lufs,
    };
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(out_path, serde_json::to_vec_pretty(&manifest)?)?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_manifest_hashes_rendered_assets_and_records_qc() {
        let dir = std::env::temp_dir().join(format!("cutline_dlv_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let vid = dir.join("out.mp4");
        fs::write(&vid, b"mp4-master-bytes").unwrap();
        let qc = DeliveryQcReport {
            frames_inspected: 24,
            black_frame_indices: vec![],
            duplicate_freeze_frames: vec![],
            audio_clipped_samples: 0,
            audio_lufs: -14.0,
            qc_passed: true,
            warnings: vec![],
        };
        let man_path = dir.join("manifest.json");
        let rep = write_delivery_manifest(
            &man_path,
            "job1",
            "Demo Delivery",
            Dimensions::HD_1080P,
            ColorSpace::Rec709,
            Some(&vid),
            None,
            &qc,
        )
        .unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert!(rep.qc_passed);
        assert_eq!(rep.assets.len(), 1);
    }
}
