//! Independent bundle verifier and >= 4 semantic negative controls.
//!
//! Negative controls mutate semantic evidence (timebase, colorspace, ignored crop,
//! skipped frames, and leaked EXIF GPS metadata) and recompute ordinary SHA-256
//! manifests so hash-only verification would pass while semantic verification rejects.

use crate::gates::{write_sha256_manifest, AcceptanceReport};
use cs_color::{ciede2000, rgb_to_lab};
use cs_core::{ColorSpace, CutlineError, Result};
use cs_media::{
    decode_mp4_h264_frames, decode_wav, inject_synthetic_exif_tags, inspect_privacy_metadata,
    load_image, save_image, sha256_file, ImageSaveOptions,
};
use cs_timeline::Project;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationCheck {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationReport {
    pub bundle_dir: String,
    pub verified: bool,
    pub checks: Vec<VerificationCheck>,
    pub failures: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegativeControlCase {
    pub id: String,
    pub description: String,
    pub ordinary_hashes_recomputed: bool,
    pub verifier_rejected: bool,
    pub rejection_reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegativeControlsReport {
    pub bundle_dir: String,
    pub all_controls_rejected: bool,
    pub cases: Vec<NegativeControlCase>,
}

/// Independently verifies an acceptance/demo evidence bundle without trusting summary flags.
pub fn verify_bundle(bundle_dir: &Path) -> Result<VerificationReport> {
    let mut checks = Vec::new();
    let mut failures = Vec::new();

    let report_path = bundle_dir.join("acceptance_report.json");
    if !report_path.exists() {
        return Err(CutlineError::NotFound {
            entity: "acceptance_report.json".into(),
            id: report_path.display().to_string(),
        });
    }
    let report: AcceptanceReport = serde_json::from_slice(&fs::read(&report_path)?)?;

    // 1. Check SHA256SUMS.txt integrity
    let manifest_path = bundle_dir.join("SHA256SUMS.txt");
    let manifest_text = fs::read_to_string(&manifest_path)?;
    let mut hash_ok = true;
    let mut checked_files = 0usize;
    for line in manifest_text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, "  ");
        let expected = parts.next().unwrap_or("").trim();
        let rel = parts.next().unwrap_or("").trim();
        let full = bundle_dir.join(rel);
        if !full.exists() {
            hash_ok = false;
            failures.push(format!("missing manifest file: {rel}"));
        } else {
            let actual = sha256_file(&full)?;
            if actual != expected {
                hash_ok = false;
                failures.push(format!("SHA-256 mismatch for {rel}"));
            }
            checked_files += 1;
        }
    }
    checks.push(VerificationCheck {
        name: "sha256_manifest".into(),
        passed: hash_ok && checked_files > 0,
        detail: format!("verified {checked_files} files in SHA256SUMS.txt"),
    });

    // 2. Independently inspect project timebase
    let proj: Project =
        serde_json::from_slice(&fs::read(&resolve_path(bundle_dir, &report.artifacts.project_json))?)?;
    let root_seq = proj.root_sequence()?;
    let fps = root_seq.timebase.fps();
    let tb_ok = fps.num == report.artifacts.expected_timebase_num
        && fps.den == report.artifacts.expected_timebase_den;
    if !tb_ok {
        failures.push(format!(
            "altered timebase detected: expected {}/{}, got {}/{}",
            report.artifacts.expected_timebase_num,
            report.artifacts.expected_timebase_den,
            fps.num,
            fps.den
        ));
    }
    checks.push(VerificationCheck {
        name: "timebase_consistency".into(),
        passed: tb_ok,
        detail: format!("root sequence fps = {}/{}", fps.num, fps.den),
    });

    // 3. Independently verify asset colorspace tag
    let still_entry = proj
        .media
        .values()
        .find(|m| m.is_still)
        .ok_or_else(|| CutlineError::NotFound {
            entity: "StillMedia".into(),
            id: "root".into(),
        })?;
    let cs_ok = still_entry.color_space == report.artifacts.expected_photo_colorspace;
    if !cs_ok {
        failures.push(format!(
            "altered asset colorspace detected: expected {:?}, found {:?}",
            report.artifacts.expected_photo_colorspace, still_entry.color_space
        ));
    }
    checks.push(VerificationCheck {
        name: "asset_colorspace".into(),
        passed: cs_ok,
        detail: format!("still asset color_space = {:?}", still_entry.color_space),
    });

    // 4. Independently decode edited photo, verify cropped dimensions, color patch math, and privacy scrub
    let edited_photo_path = resolve_path(bundle_dir, &report.artifacts.edited_photo_png);
    let edited_buf = load_image(&edited_photo_path, still_entry.color_space)?;
    let crop_ok = edited_buf.width == report.artifacts.expected_cropped_width
        && edited_buf.height == report.artifacts.expected_cropped_height;
    if !crop_ok {
        failures.push(format!(
            "ignored crop adjustment detected: expected {}x{}, decoded {}x{}",
            report.artifacts.expected_cropped_width,
            report.artifacts.expected_cropped_height,
            edited_buf.width,
            edited_buf.height
        ));
    }
    let patch_mean = edited_buf.mean_rect_normalized(0.05, 0.05, 0.25, 0.35);
    let patch_lab = rgb_to_lab([patch_mean[0], patch_mean[1], patch_mean[2]], still_entry.color_space);
    let de = ciede2000(patch_lab, report.artifacts.expected_color_patch_lab);
    let color_math_ok = de < 1.5;
    if !color_math_ok {
        failures.push(format!("photo color patch CIEDE2000 drift detected: {de:.3}"));
    }
    let priv_audit = inspect_privacy_metadata(&edited_photo_path)?;
    if !priv_audit.clean_for_export {
        failures.push(format!(
            "privacy metadata leak detected in export: {:?}",
            priv_audit.detected_tags
        ));
    }
    checks.push(VerificationCheck {
        name: "crop_color_and_privacy".into(),
        passed: crop_ok && color_math_ok && priv_audit.clean_for_export,
        detail: format!(
            "dims={}x{}, CIEDE2000={de:.3}, clean_privacy={}",
            edited_buf.width, edited_buf.height, priv_audit.clean_for_export
        ),
    });

    // 5. Independently decode long MP4 video and verify frame count (detect skipped frames!)
    let long_mp4_path = resolve_path(bundle_dir, &report.artifacts.long_10min_video_mp4);
    let decoded_long = decode_mp4_h264_frames(&long_mp4_path, ColorSpace::Rec709)?;
    let frames_ok = decoded_long.len() == report.artifacts.expected_long_frame_count;
    if !frames_ok {
        failures.push(format!(
            "skipped or altered frames detected in {}: expected {}, decoded {}",
            long_mp4_path.display(),
            report.artifacts.expected_long_frame_count,
            decoded_long.len()
        ));
    }
    let long_wav_path = resolve_path(bundle_dir, &report.artifacts.long_10min_audio_wav);
    let decoded_wav = decode_wav(&long_wav_path)?;
    let audio_ok = decoded_wav.frame_count() > 0;
    checks.push(VerificationCheck {
        name: "decoded_video_frame_count_and_audio".into(),
        passed: frames_ok && audio_ok,
        detail: format!(
            "decoded {}/{} frames, wav frames={}",
            decoded_long.len(),
            report.artifacts.expected_long_frame_count,
            decoded_wav.frame_count()
        ),
    });

    let verified = failures.is_empty() && report.all_gates_passed;
    Ok(VerificationReport {
        bundle_dir: bundle_dir.display().to_string(),
        verified,
        checks,
        failures,
    })
}

/// Runs 5 semantic negative controls against a verified acceptance bundle, mutating
/// real artifacts and recomputing SHA-256 manifests so only semantic verification catches them.
pub fn run_negative_controls(bundle_dir: &Path) -> Result<NegativeControlsReport> {
    let tmp_root = std::env::temp_dir().join(format!("cutline_neg_{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&tmp_root)?;

    let mut cases = Vec::new();

    // NC1: Altered timebase (29.97 -> 30/1) with recomputed hashes
    cases.push(run_single_neg_control(
        bundle_dir,
        &tmp_root.join("nc1_timebase"),
        "NC01_altered_timebase",
        "Mutate project root sequence timebase from 30000/1001 to 30/1 and recompute SHA256SUMS.txt",
        |clone_dir, report| {
            let p_path = resolve_path(clone_dir, &report.artifacts.project_json);
            let mut proj: Project = serde_json::from_slice(&fs::read(&p_path)?)?;
            proj.root_sequence_mut()?.timebase = cs_core::Timebase::Fps30;
            fs::write(&p_path, serde_json::to_vec_pretty(&proj)?)?;
            Ok(())
        },
    )?);

    // NC2: Altered asset colorspace (Srgb -> Rec2100Pq) with recomputed hashes
    cases.push(run_single_neg_control(
        bundle_dir,
        &tmp_root.join("nc2_colorspace"),
        "NC02_altered_colorspace",
        "Mutate still asset color_space from Srgb to Rec2100Pq and recompute SHA256SUMS.txt",
        |clone_dir, report| {
            let p_path = resolve_path(clone_dir, &report.artifacts.project_json);
            let mut proj: Project = serde_json::from_slice(&fs::read(&p_path)?)?;
            if let Some(m) = proj.media.values_mut().find(|m| m.is_still) {
                m.color_space = ColorSpace::Rec2100Pq;
            }
            fs::write(&p_path, serde_json::to_vec_pretty(&proj)?)?;
            Ok(())
        },
    )?);

    // NC3: Ignored crop adjustment (write uncropped 320x180 photo over cropped 288x162 output) + recomputed hashes
    cases.push(run_single_neg_control(
        bundle_dir,
        &tmp_root.join("nc3_ignored_crop"),
        "NC03_ignored_crop",
        "Replace cropped exported photo with uncropped 320x180 buffer and recompute SHA256SUMS.txt",
        |clone_dir, report| {
            let out_png = resolve_path(clone_dir, &report.artifacts.edited_photo_png);
            let uncropped = crate::fixtures::synthesize_color_patch_still(320, 180)?;
            save_image(&uncropped, &out_png, ImageSaveOptions::default())?;
            Ok(())
        },
    )?);

    // NC4: Skipped frames in exported MP4 (drop 2 frames and re-mux) + recomputed hashes
    cases.push(run_single_neg_control(
        bundle_dir,
        &tmp_root.join("nc4_skipped_frames"),
        "NC04_skipped_frames",
        "Drop frames from exported MP4 stream, re-encode, and recompute SHA256SUMS.txt",
        |clone_dir, report| {
            let mp4_path = resolve_path(clone_dir, &report.artifacts.long_10min_video_mp4);
            let mut frames = decode_mp4_h264_frames(&mp4_path, ColorSpace::Rec709)?;
            if frames.len() > 4 {
                frames.truncate(frames.len() - 2);
            }
            cs_media::encode_h264_mp4(
                &frames,
                &mp4_path,
                cs_media::Mp4EncodeOptions {
                    width: frames[0].width,
                    height: frames[0].height,
                    fps: cs_core::Timebase::Fps29_97 { drop_frame: true }.fps(),
                    bitrate_bps: 350_000,
                },
            )?;
            Ok(())
        },
    )?);

    // NC5: Leaked privacy metadata (GPS & serial tags injected into exported PNG) + recomputed hashes
    cases.push(run_single_neg_control(
        bundle_dir,
        &tmp_root.join("nc5_privacy_leak"),
        "NC05_leaked_privacy_gps",
        "Inject EXIF GPSLatitude/BodySerialNumber tags into exported photo and recompute SHA256SUMS.txt",
        |clone_dir, report| {
            let out_png = resolve_path(clone_dir, &report.artifacts.edited_photo_png);
            inject_synthetic_exif_tags(&out_png, "40.4259N,86.9081W", "LEAKED-SN-01", "Leak")?;
            Ok(())
        },
    )?);

    let _ = fs::remove_dir_all(&tmp_root);
    let all_rejected = cases.iter().all(|c| c.verifier_rejected);

    Ok(NegativeControlsReport {
        bundle_dir: bundle_dir.display().to_string(),
        all_controls_rejected: all_rejected,
        cases,
    })
}

fn run_single_neg_control<F>(
    src_bundle: &Path,
    dst_bundle: &Path,
    id: &str,
    description: &str,
    mutate: F,
) -> Result<NegativeControlCase>
where
    F: FnOnce(&Path, &AcceptanceReport) -> Result<()>,
{
    copy_dir_recursive(src_bundle, dst_bundle)?;
    let report_path = dst_bundle.join("acceptance_report.json");
    let mut report: AcceptanceReport = serde_json::from_slice(&fs::read(&report_path)?)?;

    // Rewrite artifact paths to point inside dst_bundle so verify_bundle inspects mutated copies
    rewrite_paths(src_bundle, dst_bundle, &mut report);
    fs::write(&report_path, serde_json::to_vec_pretty(&report)?)?;

    mutate(dst_bundle, &report)?;
    write_sha256_manifest(dst_bundle)?;

    let vrep = verify_bundle(dst_bundle)?;
    Ok(NegativeControlCase {
        id: id.to_string(),
        description: description.to_string(),
        ordinary_hashes_recomputed: true,
        verifier_rejected: !vrep.verified,
        rejection_reasons: vrep.failures,
    })
}

fn rewrite_paths(src_base: &Path, dst_base: &Path, report: &mut AcceptanceReport) {
    let map_one = |s: &mut String| {
        let p = Path::new(s.as_str());
        if let Ok(rel) = p.strip_prefix(src_base) {
            *s = dst_base.join(rel).display().to_string();
        }
    };
    map_one(&mut report.artifacts.demo_video_mp4);
    map_one(&mut report.artifacts.demo_audio_wav);
    map_one(&mut report.artifacts.edited_photo_png);
    map_one(&mut report.artifacts.long_10min_video_mp4);
    map_one(&mut report.artifacts.long_10min_audio_wav);
    map_one(&mut report.artifacts.project_json);
    map_one(&mut report.artifacts.otio_json);
}

fn resolve_path(bundle_dir: &Path, recorded: &str) -> PathBuf {
    let p = Path::new(recorded);
    if p.exists() {
        p.to_path_buf()
    } else if let Some(name) = p.file_name() {
        bundle_dir.join(name)
    } else {
        p.to_path_buf()
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let p = entry.path();
        let target = dst.join(entry.file_name());
        if p.is_dir() {
            copy_dir_recursive(&p, &target)?;
        } else {
            fs::copy(&p, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gates::run_demo_workflow;

    #[test]
    fn demo_verify_and_all_five_negative_controls_reject() {
        let dir = std::env::temp_dir().join(format!("cutline_ver_{}", uuid::Uuid::new_v4()));
        let rep = run_demo_workflow(&dir, "unit-test").unwrap();
        assert!(rep.all_gates_passed, "gates failed: {:?}", rep.gates);

        let vrep = verify_bundle(&dir).unwrap();
        assert!(vrep.verified, "verify failed: {:?}", vrep.failures);

        let neg = run_negative_controls(&dir).unwrap();
        assert!(neg.all_controls_rejected, "neg controls: {:?}", neg.cases);
        assert_eq!(neg.cases.len(), 5);

        let _ = fs::remove_dir_all(&dir);
    }
}
