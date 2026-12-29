//! Studio API helper handlers for timeline analytics, clip search, gap detection,
//! macro execution, built-in photo presets, and magnetic gap packing.

use cs_core::{ClipId, Rational64, Result};
use cs_photo::builtin_photo_presets;
use cs_timeline::{
    analyze_sequence, close_all_track_gaps, execute_edit_macro, find_track_gaps,
    find_unused_media, flatten_root_sequence, parse_edit_macro, search_sequence_clips,
    summarize_project_footprint, Project,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Deserialize)]
pub struct MacroRequest {
    pub script: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SearchRequest {
    pub query: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApplyPresetRequest {
    pub clip_id: Option<ClipId>,
    pub preset_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresetCatalogItem {
    pub name: String,
    pub description: String,
    pub exposure_ev: f32,
    pub contrast: f32,
    pub temperature_kelvin: f32,
}

pub fn build_analytics_json(project: &Project) -> Result<Value> {
    let seq = project.root_sequence()?;
    let analytics = analyze_sequence(seq)?;
    let footprint = summarize_project_footprint(project)?;
    let gaps = find_track_gaps(seq)?;
    let unused = find_unused_media(project);
    let spans = flatten_root_sequence(project)?;
    Ok(json!({
        "sequence": analytics,
        "footprint": footprint,
        "gaps": gaps,
        "unused_media_count": unused.len(),
        "flattened_span_count": spans.len(),
    }))
}

pub fn execute_search_json(project: &Project, query: &str) -> Result<Value> {
    let seq = project.root_sequence()?;
    let matches = search_sequence_clips(seq, query);
    Ok(json!({
        "query": query,
        "matches": matches,
    }))
}

pub fn list_builtin_presets_json() -> Value {
    let items: Vec<PresetCatalogItem> = builtin_photo_presets()
        .into_iter()
        .map(|p| PresetCatalogItem {
            name: p.name,
            description: p.description,
            exposure_ev: p.stack.exposure_ev,
            contrast: p.stack.contrast,
            temperature_kelvin: p.stack.temperature_kelvin,
        })
        .collect();
    json!({ "presets": items })
}

pub fn apply_macro_script_to_project(project: &mut Project, script: &str) -> Result<Value> {
    let cmds = parse_edit_macro(script)?;
    let exec_count = execute_edit_macro(project, script)?;
    Ok(json!({
        "parsed_commands": cmds.len(),
        "executed_commands": exec_count,
    }))
}

pub fn close_root_gaps_in_project(project: &mut Project) -> Result<Rational64> {
    let seq = project.root_sequence_mut()?;
    let mut total = Rational64::ZERO;
    for tr in &mut seq.tracks {
        if !tr.locked {
            let delta = close_all_track_gaps(tr)?;
            total = total.checked_add(delta)?;
        }
    }
    Ok(total)
}
