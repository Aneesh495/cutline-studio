//! CLI `inspect-assets` and `chapters` commands inspecting media digests,
//! BWF timecode tags, OpenEXR headers, and sequence chapter tables.

use cs_core::Result;
use cs_jobs::audit_export_staging_dir;
use cs_media::{inspect_exr_header, read_bwf_bext, sha256_file};
use cs_timeline::{extract_sequence_chapters, format_youtube_chapters};
use cs_undo::load_project;
use std::path::Path;

pub fn run_inspect_assets(project_path: &Path) -> Result<()> {
    let proj = load_project(project_path)?;
    let mut assets = Vec::new();
    for entry in proj.media.values() {
        let p = Path::new(&entry.master_path);
        let exists = p.exists();
        let disk_hash = if exists { sha256_file(p).ok() } else { None };
        let bwf = if exists && entry.master_path.ends_with(".wav") {
            read_bwf_bext(p).ok().flatten()
        } else {
            None
        };
        let exr = if exists && entry.master_path.ends_with(".exr") {
            inspect_exr_header(p).ok()
        } else {
            None
        };
        assets.push(serde_json::json!({
            "id": entry.id,
            "name": entry.name,
            "path": entry.master_path,
            "exists": exists,
            "hash_matches": disk_hash.as_deref() == Some(entry.sha256.as_str()),
            "bwf_bext": bwf,
            "exr_header": exr,
        }));
    }
    println!("{}", serde_json::to_string_pretty(&assets)?);
    Ok(())
}

pub fn run_chapters_export(project_path: &Path) -> Result<()> {
    let proj = load_project(project_path)?;
    let chs = extract_sequence_chapters(proj.root_sequence()?)?;
    println!("{}", format_youtube_chapters(&chs));
    Ok(())
}

pub fn run_audit_staging(staging_dir: &Path) -> Result<()> {
    let rep = audit_export_staging_dir(staging_dir)?;
    println!("{}", serde_json::to_string_pretty(&rep)?);
    Ok(())
}
