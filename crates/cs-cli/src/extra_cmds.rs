//! Extended CLI diagnostic and exchange subcommand implementations.

use cs_core::Result;
use cs_media::{probe_external_ffmpeg, probe_mp4_container};
use cs_otio::export_sequence_fcpxml;
use cs_render::GpuComputeContext;
use cs_timeline::export_cmx3600_edl;
use cs_undo::load_project;
use std::fs;
use std::path::Path;

pub fn run_doctor() -> Result<()> {
    let gpu = GpuComputeContext::try_new();
    let codec = probe_external_ffmpeg();
    let info = serde_json::json!({
        "gpu_available": gpu.is_some(),
        "gpu_adapter": gpu.as_ref().map(|g| g.adapter_name.clone()),
        "gpu_backend": gpu.as_ref().map(|g| g.backend_name.clone()),
        "builtin_openh264": codec.builtin_openh264,
        "builtin_symphonia": codec.builtin_symphonia,
        "builtin_image_rs": codec.builtin_image_rs,
        "external_ffmpeg_healthy": codec.external_ffmpeg_healthy,
        "diagnostics": codec.diagnostics,
    });
    println!("{}", serde_json::to_string_pretty(&info)?);
    Ok(())
}

pub fn run_edl_export(project_path: &Path, out_path: &Path) -> Result<()> {
    let proj = load_project(project_path)?;
    let edl = export_cmx3600_edl(proj.root_sequence()?)?;
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(out_path, edl)?;
    println!("Exported CMX 3600 EDL to {}", out_path.display());
    Ok(())
}

pub fn run_fcpxml_export(project_path: &Path, out_path: &Path) -> Result<()> {
    let proj = load_project(project_path)?;
    let xml = export_sequence_fcpxml(&proj, proj.root_sequence()?)?;
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(out_path, xml)?;
    println!("Exported FCPXML v1.10 to {}", out_path.display());
    Ok(())
}

pub fn run_probe_media(media_path: &Path) -> Result<()> {
    let (rep, _vfr) = probe_mp4_container(media_path)?;
    println!("{}", serde_json::to_string_pretty(&rep)?);
    Ok(())
}
