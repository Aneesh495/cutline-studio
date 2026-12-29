//! Studio server handlers for sequence chapters, transcode ladder planning,
//! built-in color palette extraction, and strict OTIO document validation.

use cs_color::{extract_dominant_palette, generate_builtin_lut, BuiltinLutPreset};
use cs_core::{AlphaMode, ColorSpace, Result};
use cs_jobs::{plan_delivery_ladder, ExportPresetKind};
use cs_otio::{export_sequence_to_otio, validate_otio_document};
use cs_photo::PhotoBuffer;
use cs_render::{
    build_frame_render_plan, composite_frame_gpu_or_fallback, GpuComputeContext, TileCache,
};
use cs_timeline::{
    extract_sequence_chapters, format_webvtt_chapters, format_youtube_chapters, Project,
};
use serde_json::{json, Value};

pub fn build_chapters_json(project: &Project) -> Result<Value> {
    let seq = project.root_sequence()?;
    let chapters = extract_sequence_chapters(seq)?;
    let youtube = format_youtube_chapters(&chapters);
    let webvtt = format_webvtt_chapters(&chapters);
    Ok(json!({
        "chapters": chapters,
        "youtube": youtube,
        "webvtt": webvtt,
    }))
}

pub fn build_delivery_ladder_json(project: &Project) -> Result<Value> {
    let plan = plan_delivery_ladder(
        project,
        &[
            ExportPresetKind::WebPreview540p,
            ExportPresetKind::YouTube1080pRec709,
        ],
    )?;
    Ok(json!({ "ladder": plan }))
}

pub fn build_otio_validation_json(project: &Project) -> Result<Value> {
    let seq = project.root_sequence()?;
    let (doc, _rep) = export_sequence_to_otio(project, seq)?;
    let validation = validate_otio_document(&doc);
    Ok(json!({ "validation": validation }))
}

pub fn extract_frame_palette_json(
    project: &Project,
    frame_idx: u64,
    gpu: Option<&GpuComputeContext>,
    tile_cache: &mut TileCache,
) -> Result<Value> {
    let plan = build_frame_render_plan(project, project.root_sequence_id, frame_idx, ColorSpace::Srgb)?;
    let sources = cs_media::MediaSourceProvider::from_project(project);
    let tile_sz = project.budget.tile_size;
    let buf: PhotoBuffer = composite_frame_gpu_or_fallback(
        gpu,
        &plan,
        &sources,
        Some(tile_cache),
        tile_sz,
        true,
        false,
    )?
    .0
    .buffer;
    let step = (buf.width.max(1) / 48).max(1);
    let mut samples = Vec::new();
    for y in (0..buf.height).step_by(step as usize) {
        for x in (0..buf.width).step_by(step as usize) {
            let p = buf.get_pixel(x, y);
            samples.push([p[0], p[1], p[2]]);
        }
    }
    let swatches = extract_dominant_palette(&samples, 5, 10.0);
    let _lut = generate_builtin_lut(BuiltinLutPreset::Kodak2383Print, 17)?;
    let _fallback = PhotoBuffer::new_filled(4, 4, [0.0; 4], ColorSpace::Srgb, AlphaMode::Straight);
    Ok(json!({ "frame": frame_idx, "swatches": swatches }))
}
