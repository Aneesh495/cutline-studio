//! Extended server helpers for EDL, FCPXML, media probe, and waveform mipmaps.

use cs_core::Result;
use cs_media::{build_waveform_mipmap, mix_sequence_audio, probe_mp4_container};
use cs_otio::export_sequence_fcpxml;
use cs_timeline::{export_cmx3600_edl, Project};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

pub fn build_exchange_bundle_json(project: &Project) -> Result<Value> {
    let seq = project.root_sequence()?;
    let edl = export_cmx3600_edl(seq)?;
    let fcpxml = export_sequence_fcpxml(project, seq)?;
    Ok(json!({
        "edl": edl,
        "fcpxml": fcpxml,
    }))
}

pub fn build_media_diagnostics_json(
    project: &Project,
    audio_sources: &HashMap<cs_core::MediaId, cs_media::AudioBuffer>,
) -> Result<Value> {
    let mut probes = Vec::new();
    for m in project.media.values() {
        if !m.is_still && m.has_video && Path::new(&m.master_path).exists() {
            if let Ok((rep, _vfr)) = probe_mp4_container(Path::new(&m.master_path)) {
                probes.push(rep);
            }
        }
    }
    let mixed = mix_sequence_audio(project, project.root_sequence_id, audio_sources)?;
    let mipmap = build_waveform_mipmap(&mixed, 480);
    Ok(json!({
        "probes": probes,
        "waveform_buckets": mipmap.buckets.len(),
        "waveform": mipmap,
    }))
}
