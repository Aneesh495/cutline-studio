//! Additional studio HTTP handlers exposing change-list comparisons,
//! lens calibration profiles, and NTSC/audio cadence tables.

use cs_core::{compute_audio_cadence_pattern, Result};
use cs_photo::builtin_lens_profiles;
use cs_timeline::{build_editorial_change_list, format_change_list_csv, Project};
use serde_json::{json, Value};

pub fn build_lens_profiles_json() -> Value {
    let profiles = builtin_lens_profiles();
    json!({ "profiles": profiles })
}

pub fn build_audio_cadence_json(project: &Project) -> Result<Value> {
    let seq = project.root_sequence()?;
    let pattern = compute_audio_cadence_pattern(seq.sample_rate.0, seq.timebase)?;
    Ok(json!({
        "sample_rate_hz": seq.sample_rate.0,
        "timebase": seq.timebase,
        "cadence": pattern,
    }))
}

pub fn build_self_changelist_json(project: &Project) -> Result<Value> {
    let seq = project.root_sequence()?;
    let entries = build_editorial_change_list(seq, seq);
    let csv = format_change_list_csv(&entries);
    Ok(json!({
        "entry_count": entries.len(),
        "csv": csv,
    }))
}
