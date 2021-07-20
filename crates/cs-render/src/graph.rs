//! Render graph compilation for a frame plus exact spatial tile invalidation planning.

use cs_color::BlendMode;
use cs_core::{
    AlphaMode, ClipId, ColorSpace, CutlineError, Dimensions, MediaId, Rational64, Result,
    RoundingMode, SequenceId, TimelineTick, VfrSamplingMode,
};
use cs_photo::{compute_affected_tiles, PhotoEditStack};
use cs_timeline::{
    Clip, ClipKind, ClipMask, GeneratorKind, Project, Sequence, SubtitleCue, TrackKind,
    TransitionKind,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerOp {
    pub clip_id: ClipId,
    pub track_index: usize,
    pub kind: ClipKind,
    pub source_time: Rational64,
    pub source_frame: Option<u64>,
    pub source_color_space: ColorSpace,
    pub alpha_mode: AlphaMode,
    pub blend_mode: BlendMode,
    pub opacity: f32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation_deg: f32,
    pub photo_stack: PhotoEditStack,
    pub masks: Vec<ClipMask>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionOp {
    pub kind: TransitionKind,
    /// Progress in `[0, 1]`.
    pub progress: f32,
    pub from_clip: ClipId,
    pub to_clip: ClipId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameRenderPlan {
    pub sequence_id: SequenceId,
    pub frame_index: u64,
    pub timeline_time: Rational64,
    pub dimensions: Dimensions,
    pub working_space: ColorSpace,
    pub output_space: ColorSpace,
    pub layers: Vec<LayerOp>,
    pub active_transitions: Vec<TransitionOp>,
    pub active_subtitles: Vec<SubtitleCue>,
    pub graph_hash: String,
}

pub fn build_frame_render_plan(
    project: &Project,
    sequence_id: SequenceId,
    frame_index: u64,
    output_space: ColorSpace,
) -> Result<FrameRenderPlan> {
    let seq = project
        .sequences
        .get(&sequence_id)
        .ok_or_else(|| CutlineError::NotFound {
            entity: "Sequence".into(),
            id: sequence_id.to_string(),
        })?;
    let t = TimelineTick::from_frames(frame_index as i64, seq.timebase.fps())?.as_rational();

    let mut layers = Vec::new();
    let mut transitions = Vec::new();
    let mut subtitles = Vec::new();

    collect_sequence_layers(project, seq, t, 0, &mut layers, &mut transitions, &mut subtitles)?;

    let mut hasher = Sha256::new();
    hasher.update(sequence_id.to_string().as_bytes());
    hasher.update(frame_index.to_le_bytes());
    hasher.update(format!("{output_space:?}").as_bytes());
    if let Ok(json) = serde_json::to_vec(&layers) {
        hasher.update(&json);
    }
    if let Ok(json) = serde_json::to_vec(&subtitles) {
        hasher.update(&json);
    }
    let graph_hash = hex::encode(hasher.finalize());

    Ok(FrameRenderPlan {
        sequence_id,
        frame_index,
        timeline_time: t,
        dimensions: seq.dimensions,
        working_space: seq.working_space,
        output_space,
        layers,
        active_transitions: transitions,
        active_subtitles: subtitles,
        graph_hash,
    })
}

fn collect_sequence_layers(
    project: &Project,
    seq: &Sequence,
    t: Rational64,
    depth: usize,
    layers: &mut Vec<LayerOp>,
    transitions: &mut Vec<TransitionOp>,
    subtitles: &mut Vec<SubtitleCue>,
) -> Result<()> {
    if depth > 16 {
        return Err(CutlineError::CycleDetected {
            sequence_id: seq.id.to_string(),
        });
    }
    for (tr_idx, track) in seq.tracks.iter().enumerate() {
        if track.muted {
            continue;
        }
        match track.kind {
            TrackKind::Video | TrackKind::Adjustment => {
                for tr in &track.transitions {
                    let tr_end = tr.start.checked_add(tr.duration)?;
                    if t >= tr.start && t < tr_end && tr.duration.is_positive() {
                        let p = (t.checked_sub(tr.start)?).checked_div(tr.duration)?.to_f64() as f32;
                        transitions.push(TransitionOp {
                            kind: tr.kind,
                            progress: p.clamp(0.0, 1.0),
                            from_clip: tr.from_clip,
                            to_clip: tr.to_clip,
                        });
                    }
                }
                for clip in &track.clips {
                    if !clip.enabled {
                        continue;
                    }
                    let end = clip.timeline_end()?;
                    if t < clip.timeline_start || t >= end {
                        continue;
                    }
                    let local_t = t.checked_sub(clip.timeline_start)?;
                    let src_offset = clip.speed_curve.timeline_to_source_offset(local_t)?;
                    let source_time = clip.source_in.checked_add(src_offset)?;

                    match &clip.kind {
                        ClipKind::NestedSequence { sequence_id } => {
                            let nested = project.sequences.get(sequence_id).ok_or_else(|| {
                                CutlineError::NotFound {
                                    entity: "NestedSequence".into(),
                                    id: sequence_id.to_string(),
                                }
                            })?;
                            collect_sequence_layers(
                                project,
                                nested,
                                source_time,
                                depth + 1,
                                layers,
                                transitions,
                                subtitles,
                            )?;
                        }
                        ClipKind::Media { media_id, is_still } => {
                            let (src_space, alpha_mode, src_frame) =
                                resolve_media_source(project, *media_id, *is_still, source_time)?;
                            layers.push(layer_from_clip(
                                clip,
                                tr_idx,
                                local_t,
                                source_time,
                                src_frame,
                                src_space,
                                alpha_mode,
                            ));
                        }
                        ClipKind::Generator {
                            generator: GeneratorKind::ColorBars | GeneratorKind::SolidColor { .. } | GeneratorKind::TimecodeBurnIn,
                        } => {
                            layers.push(layer_from_clip(
                                clip,
                                tr_idx,
                                local_t,
                                source_time,
                                None,
                                ColorSpace::Srgb,
                                AlphaMode::Opaque,
                            ));
                        }
                    }
                }
            }
            TrackKind::Subtitle => {
                for cue in &track.subtitle_cues {
                    if cue.is_active_at(t) {
                        subtitles.push(cue.clone());
                    }
                }
            }
            TrackKind::Audio => {}
        }
    }
    Ok(())
}

fn resolve_media_source(
    project: &Project,
    media_id: MediaId,
    is_still: bool,
    source_time: Rational64,
) -> Result<(ColorSpace, AlphaMode, Option<u64>)> {
    if let Some(m) = project.media.get(&media_id) {
        let frame = if is_still {
            Some(0)
        } else if let Some(vfr) = &m.vfr_table {
            Some(
                vfr.sample_at(source_time, VfrSamplingMode::Hold)?
                    .primary_frame,
            )
        } else {
            let f = source_time
                .checked_mul(m.timebase.fps())?
                .to_scaled_i64(1, RoundingMode::Floor)?
                .max(0) as u64;
            Some(f)
        };
        Ok((m.color_space, m.alpha_mode, frame))
    } else {
        Ok((ColorSpace::Srgb, AlphaMode::Premultiplied, Some(0)))
    }
}

fn layer_from_clip(
    clip: &Clip,
    track_index: usize,
    local_t: Rational64,
    source_time: Rational64,
    source_frame: Option<u64>,
    source_color_space: ColorSpace,
    alpha_mode: AlphaMode,
) -> LayerOp {
    LayerOp {
        clip_id: clip.id,
        track_index,
        kind: clip.kind.clone(),
        source_time,
        source_frame,
        source_color_space,
        alpha_mode,
        blend_mode: clip.blend_mode,
        opacity: clip.transform.opacity_at(local_t),
        pos_x: clip.transform.pos_x_at(local_t),
        pos_y: clip.transform.pos_y_at(local_t),
        scale_x: clip.transform.scale_x_at(local_t),
        scale_y: clip.transform.scale_y_at(local_t),
        rotation_deg: clip.transform.rotation_at(local_t),
        photo_stack: clip.photo_stack.clone(),
        masks: clip.masks.clone(),
    }
}

/// Computes exact `(tx, ty)` tile coordinates affected by modifying a clip or local photo mask.
pub fn compute_dirty_tiles_for_clip_edit(
    dims: Dimensions,
    tile_size: u32,
    clip: &Clip,
    local_mask_only: Option<&cs_photo::LocalMaskShape>,
) -> Vec<(u32, u32)> {
    if let Some(mask) = local_mask_only {
        return compute_affected_tiles(dims.width, dims.height, tile_size, Some(mask));
    }
    // Transform bounding box in normalized [0, 1] space
    let half_w = 0.5 * clip.transform.scale_x.abs().max(0.05);
    let half_h = 0.5 * clip.transform.scale_y.abs().max(0.05);
    let cx = 0.5 + clip.transform.pos_x;
    let cy = 0.5 + clip.transform.pos_y;
    let x0 = ((cx - half_w).clamp(0.0, 1.0) * (dims.width as f32)).floor() as u32;
    let y0 = ((cy - half_h).clamp(0.0, 1.0) * (dims.height as f32)).floor() as u32;
    let x1 = ((cx + half_w).clamp(0.0, 1.0) * (dims.width as f32)).ceil() as u32;
    let y1 = ((cy + half_h).clamp(0.0, 1.0) * (dims.height as f32)).ceil() as u32;

    let tx0 = x0 / tile_size;
    let ty0 = y0 / tile_size;
    let tx1 = x1.saturating_sub(1) / tile_size;
    let ty1 = y1.saturating_sub(1) / tile_size;

    let mut out = Vec::new();
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            out.push((tx, ty));
        }
    }
    out
}
