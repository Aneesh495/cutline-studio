//! OpenTimelineIO (`.otio`) JSON exchange subset and FCPXML v1.10 interchange
//! with explicit reporting of unsupported effects.

pub mod fcpxml;
pub mod otio_validator;
pub mod resolve_xml;
pub use fcpxml::{export_sequence_fcpxml, import_fcpxml_sequence};
pub use otio_validator::{validate_otio_document, OtioValidationIssue, OtioValidationResult};
pub use resolve_xml::{export_sequence_xmeml_v5, import_sequence_xmeml_v5};

use cs_color::BlendMode;
use cs_core::{
    AlphaMode, ClipId, CutlineError, Dimensions, MarkerId, MediaId, Rational64, Result,
    RoundingMode, Timebase,
};
use cs_photo::PhotoEditStack;
use cs_timeline::{
    Clip, ClipKind, ClipTransform, Marker, MediaEntry, Project, Sequence, SpeedCurve,
    SpeedKeyframe, SpeedRampMode, Track, TrackKind, Transition, TransitionKind,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnsupportedEffectEntry {
    pub item_name: String,
    pub item_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtioExchangeReport {
    pub sequence_name: String,
    pub exported_clips: usize,
    pub exported_gaps: usize,
    pub exported_transitions: usize,
    pub exported_markers: usize,
    pub unsupported_effects: Vec<UnsupportedEffectEntry>,
}

fn rational_to_otio_time(t: Rational64, fps: Rational64) -> Value {
    let rate = fps.to_f64();
    let value = t.to_f64() * rate;
    json!({
        "OTIO_SCHEMA": "RationalTime.1",
        "value": value,
        "rate": rate
    })
}

fn otio_time_to_rational(val: &Value) -> Result<Rational64> {
    let v = val["value"].as_f64().unwrap_or(0.0);
    let r = val["rate"].as_f64().unwrap_or(24.0);
    if r <= 0.0 || !v.is_finite() || !r.is_finite() {
        return Err(CutlineError::OtioError {
            reason: format!("invalid RationalTime: {val}"),
        });
    }
    // Quantize exact rational frames at common NTSC or integer rates
    let fps = match r {
        x if (x - 23.976).abs() < 0.01 => Rational64::new(24_000, 1001)?,
        x if (x - 29.97).abs() < 0.01 => Rational64::new(30_000, 1001)?,
        x if (x - 59.94).abs() < 0.01 => Rational64::new(60_000, 1001)?,
        _ => Rational64::from_f64_quantized(r, 1000)?,
    };
    let ticks = Rational64::from_f64_quantized(v, 1000)?;
    ticks.checked_div(fps)
}

fn time_range_json(start: Rational64, dur: Rational64, fps: Rational64) -> Value {
    json!({
        "OTIO_SCHEMA": "TimeRange.1",
        "start_time": rational_to_otio_time(start, fps),
        "duration": rational_to_otio_time(dur, fps),
    })
}

/// Exports a sequence from `project` into an OpenTimelineIO `.otio` JSON document.
pub fn export_sequence_to_otio(
    project: &Project,
    seq: &Sequence,
) -> Result<(Value, OtioExchangeReport)> {
    let fps = seq.timebase.fps();
    let mut unsupported = Vec::new();
    let mut exported_clips = 0usize;
    let mut exported_gaps = 0usize;
    let mut exported_transitions = 0usize;

    let mut otio_tracks = Vec::new();
    for track in &seq.tracks {
        if track.kind == TrackKind::Subtitle || track.kind == TrackKind::Adjustment {
            unsupported.push(UnsupportedEffectEntry {
                item_name: track.name.clone(),
                item_id: track.id.to_string(),
                reason: format!("OTIO exchange subset omits {:?} tracks", track.kind),
            });
            continue;
        }

        let kind_str = match track.kind {
            TrackKind::Video => "Video",
            TrackKind::Audio => "Audio",
            _ => "Video",
        };

        let mut sorted = track.clips.clone();
        sorted.sort_by(|a, b| a.timeline_start.cmp(&b.timeline_start));

        let mut children = Vec::new();
        let mut cursor = Rational64::ZERO;
        for clip in &sorted {
            if clip.timeline_start > cursor {
                let gap_dur = clip.timeline_start.checked_sub(cursor)?;
                children.push(json!({
                    "OTIO_SCHEMA": "Gap.1",
                    "name": "Gap",
                    "source_range": time_range_json(Rational64::ZERO, gap_dur, fps),
                }));
                exported_gaps += 1;
            }

            let mut effects = Vec::new();
            if !clip.speed_curve.is_unity() {
                if clip.speed_curve.keyframes.len() == 1 {
                    effects.push(json!({
                        "OTIO_SCHEMA": "LinearTimeWarp.1",
                        "name": "Speed",
                        "effect_name": "LinearTimeWarp",
                        "time_scalar": clip.speed_curve.keyframes[0].speed.to_f64(),
                    }));
                } else {
                    unsupported.push(UnsupportedEffectEntry {
                        item_name: clip.name.clone(),
                        item_id: clip.id.to_string(),
                        reason: "Piecewise speed ramp flattened to average scalar in OTIO LinearTimeWarp.1".into(),
                    });
                    let total_src = clip
                        .speed_curve
                        .timeline_to_source_offset(clip.timeline_duration)?;
                    let avg = total_src.checked_div(clip.timeline_duration)?.to_f64();
                    effects.push(json!({
                        "OTIO_SCHEMA": "LinearTimeWarp.1",
                        "name": "SpeedRampApprox",
                        "effect_name": "LinearTimeWarp",
                        "time_scalar": avg,
                    }));
                }
            }

            if !clip.masks.is_empty() {
                unsupported.push(UnsupportedEffectEntry {
                    item_name: clip.name.clone(),
                    item_id: clip.id.to_string(),
                    reason: format!("{} vector/feather clip masks not represented in OTIO core", clip.masks.len()),
                });
            }
            if clip.photo_stack != PhotoEditStack::default() {
                unsupported.push(UnsupportedEffectEntry {
                    item_name: clip.name.clone(),
                    item_id: clip.id.to_string(),
                    reason: "Cutline PhotoEditStack (curves/WB/local masks/heal) stored in metadata only".into(),
                });
            }

            let media_ref = match &clip.kind {
                ClipKind::Media { media_id, .. } => {
                    if let Some(m) = project.media.get(media_id) {
                        json!({
                            "OTIO_SCHEMA": "ExternalReference.1",
                            "target_url": format!("file://{}", m.master_path),
                            "available_range": time_range_json(Rational64::ZERO, m.duration, fps),
                            "metadata": {
                                "cutline_media_id": media_id.to_string(),
                                "color_space": m.color_space,
                            }
                        })
                    } else {
                        json!({ "OTIO_SCHEMA": "MissingReference.1" })
                    }
                }
                ClipKind::NestedSequence { sequence_id } => {
                    unsupported.push(UnsupportedEffectEntry {
                        item_name: clip.name.clone(),
                        item_id: clip.id.to_string(),
                        reason: format!("NestedSequence {sequence_id} flattened as MissingReference.1"),
                    });
                    json!({ "OTIO_SCHEMA": "MissingReference.1" })
                }
                ClipKind::Generator { generator } => {
                    json!({
                        "OTIO_SCHEMA": "GeneratorReference.1",
                        "generator_kind": format!("{generator:?}"),
                    })
                }
            };

            let src_dur = clip.source_out.checked_sub(clip.source_in)?;
            children.push(json!({
                "OTIO_SCHEMA": "Clip.1",
                "name": clip.name,
                "source_range": time_range_json(clip.source_in, src_dur, fps),
                "media_reference": media_ref,
                "effects": effects,
                "metadata": {
                    "cutline_clip_id": clip.id.to_string(),
                    "jl_audio_offset_sec": clip.jl_audio_offset.to_f64(),
                }
            }));
            exported_clips += 1;
            cursor = clip.timeline_end()?;
        }

        for tr in &track.transitions {
            exported_transitions += 1;
            children.push(json!({
                "OTIO_SCHEMA": "Transition.1",
                "name": format!("{:?}", tr.kind),
                "transition_type": "SMPTE_Dissolve",
                "in_offset": rational_to_otio_time(tr.duration / Rational64::from_int(2), fps),
                "out_offset": rational_to_otio_time(tr.duration / Rational64::from_int(2), fps),
            }));
        }

        otio_tracks.push(json!({
            "OTIO_SCHEMA": "Track.1",
            "name": track.name,
            "kind": kind_str,
            "children": children,
        }));
    }

    let otio_markers: Vec<Value> = seq
        .markers
        .iter()
        .map(|m| {
            json!({
                "OTIO_SCHEMA": "Marker.2",
                "name": m.label,
                "color": m.color,
                "comment": m.note,
                "marked_range": time_range_json(m.time, m.duration, fps),
            })
        })
        .collect();

    let report = OtioExchangeReport {
        sequence_name: seq.name.clone(),
        exported_clips,
        exported_gaps,
        exported_transitions,
        exported_markers: otio_markers.len(),
        unsupported_effects: unsupported.clone(),
    };

    let doc = json!({
        "OTIO_SCHEMA": "Timeline.1",
        "name": seq.name,
        "global_start_time": rational_to_otio_time(Rational64::ZERO, fps),
        "tracks": {
            "OTIO_SCHEMA": "Stack.1",
            "name": "tracks",
            "children": otio_tracks,
            "markers": otio_markers,
        },
        "metadata": {
            "cutline_studio_schema_version": project.schema_version.major,
            "cutline_unsupported_effects": unsupported,
        }
    });

    Ok((doc, report))
}

/// Imports an OpenTimelineIO `.otio` JSON document into a Cutline `Project`.
pub fn import_otio_to_project(doc: &Value) -> Result<(Project, OtioExchangeReport)> {
    let schema = doc["OTIO_SCHEMA"].as_str().unwrap_or("");
    if !schema.starts_with("Timeline.") {
        return Err(CutlineError::OtioError {
            reason: format!("expected Timeline.1 OTIO root schema, found '{schema}'"),
        });
    }

    let seq_name = doc["name"].as_str().unwrap_or("Imported OTIO").to_string();
    let rate = doc["global_start_time"]["rate"].as_f64().unwrap_or(24.0);
    let timebase = if (rate - 29.97).abs() < 0.01 {
        Timebase::Fps29_97 { drop_frame: true }
    } else if (rate - 23.976).abs() < 0.01 {
        Timebase::Fps23_976
    } else {
        Timebase::Fps24
    };

    let mut seq = Sequence::new(&seq_name, timebase, Dimensions::HD_1080P)?;
    seq.tracks.clear();

    let mut media_map: BTreeMap<MediaId, MediaEntry> = BTreeMap::new();
    let mut unsupported = Vec::new();
    let mut imported_clips = 0usize;
    let mut imported_gaps = 0usize;
    let mut imported_transitions = 0usize;

    if let Some(markers) = doc["tracks"]["markers"].as_array() {
        for m in markers {
            let start = otio_time_to_rational(&m["marked_range"]["start_time"])
                .unwrap_or(Rational64::ZERO);
            let dur = otio_time_to_rational(&m["marked_range"]["duration"])
                .unwrap_or(Rational64::ZERO);
            seq.markers.push(Marker {
                id: MarkerId::new(),
                time: start,
                duration: dur,
                label: m["name"].as_str().unwrap_or("Marker").to_string(),
                note: m["comment"].as_str().unwrap_or("").to_string(),
                color: m["color"].as_str().unwrap_or("GREEN").to_string(),
            });
        }
    }

    if let Some(tracks) = doc["tracks"]["children"].as_array() {
        for tr_val in tracks {
            let kind = match tr_val["kind"].as_str().unwrap_or("Video") {
                "Audio" => TrackKind::Audio,
                _ => TrackKind::Video,
            };
            let mut tr = Track::new(tr_val["name"].as_str().unwrap_or("Track"), kind);
            let mut cursor = Rational64::ZERO;

            if let Some(children) = tr_val["children"].as_array() {
                for child in children {
                    let child_schema = child["OTIO_SCHEMA"].as_str().unwrap_or("");
                    if child_schema.starts_with("Gap.") {
                        let dur = otio_time_to_rational(&child["source_range"]["duration"])?;
                        cursor = cursor.checked_add(dur)?;
                        imported_gaps += 1;
                    } else if child_schema.starts_with("Clip.") {
                        let name = child["name"].as_str().unwrap_or("Clip").to_string();
                        let src_in = otio_time_to_rational(&child["source_range"]["start_time"])?;
                        let src_dur = otio_time_to_rational(&child["source_range"]["duration"])?;
                        let src_out = src_in.checked_add(src_dur)?;

                        let mut speed = Rational64::ONE;
                        if let Some(effects) = child["effects"].as_array() {
                            for eff in effects {
                                let es = eff["OTIO_SCHEMA"].as_str().unwrap_or("");
                                if es.starts_with("LinearTimeWarp.") {
                                    let s = eff["time_scalar"].as_f64().unwrap_or(1.0).max(0.05);
                                    speed = Rational64::from_f64_quantized(s, 1000)?;
                                } else {
                                    unsupported.push(UnsupportedEffectEntry {
                                        item_name: name.clone(),
                                        item_id: es.to_string(),
                                        reason: format!("Unsupported OTIO effect schema '{es}' skipped"),
                                    });
                                }
                            }
                        }

                        let target_url = child["media_reference"]["target_url"]
                            .as_str()
                            .unwrap_or("")
                            .strip_prefix("file://")
                            .unwrap_or("")
                            .to_string();
                        let media_id = MediaId::deterministic("otio-import", &format!("{name}:{target_url}"));
                        media_map.entry(media_id).or_insert_with(|| MediaEntry {
                            id: media_id,
                            name: name.clone(),
                            master_path: target_url,
                            proxy_path: None,
                            sha256: "otio-unverified".into(),
                            proxy_sha256: None,
                            is_still: false,
                            has_video: kind == TrackKind::Video,
                            has_audio: kind == TrackKind::Audio,
                            dimensions: Dimensions::HD_1080P,
                            timebase,
                            duration: src_out,
                            sample_rate: cs_core::SampleRate::HZ_48000,
                            channel_layout: cs_core::AudioChannelLayout::Stereo,
                            color_space: cs_core::ColorSpace::Rec709,
                            alpha_mode: AlphaMode::Premultiplied,
                            vfr_table: None,
                            is_online: false,
                            use_proxy: false,
                            photo_stack: PhotoEditStack::default(),
                            metadata: BTreeMap::new(),
                        });

                        let tl_dur = src_dur.checked_div(speed)?;
                        let clip = Clip {
                            id: ClipId::new(),
                            name,
                            kind: ClipKind::Media {
                                media_id,
                                is_still: false,
                            },
                            timeline_start: cursor,
                            timeline_duration: tl_dur,
                            source_in: src_in,
                            source_out: src_out,
                            link_group_id: None,
                            jl_audio_offset: Rational64::ZERO,
                            speed_curve: SpeedCurve::new(vec![SpeedKeyframe {
                                timeline_offset: Rational64::ZERO,
                                speed,
                                mode: SpeedRampMode::Linear,
                            }])?,
                            transform: ClipTransform::default(),
                            photo_stack: PhotoEditStack::default(),
                            masks: Vec::new(),
                            blend_mode: BlendMode::Normal,
                            alpha_mode: AlphaMode::Premultiplied,
                            gain_db: 0.0,
                            pan: 0.0,
                            enabled: true,
                        };
                        cursor = cursor.checked_add(tl_dur)?;
                        tr.clips.push(clip);
                        imported_clips += 1;
                    } else if child_schema.starts_with("Transition.") {
                        let in_off = otio_time_to_rational(&child["in_offset"])
                            .unwrap_or(Rational64::new(1, 2)?);
                        let out_off = otio_time_to_rational(&child["out_offset"])
                            .unwrap_or(Rational64::new(1, 2)?);
                        tr.transitions.push(Transition {
                            id: cs_core::TransitionId::new(),
                            kind: TransitionKind::CrossDissolve,
                            start: cursor.checked_sub(in_off).unwrap_or(Rational64::ZERO),
                            duration: in_off.checked_add(out_off)?,
                            from_clip: ClipId::new(),
                            to_clip: ClipId::new(),
                        });
                        imported_transitions += 1;
                    }
                }
            }
            seq.tracks.push(tr);
        }
    }

    let report = OtioExchangeReport {
        sequence_name: seq.name.clone(),
        exported_clips: imported_clips,
        exported_gaps: imported_gaps,
        exported_transitions: imported_transitions,
        exported_markers: seq.markers.len(),
        unsupported_effects: unsupported,
    };

    let mut project = Project::new(&seq_name, seq)?;
    project.media = media_map;
    let _ = RoundingMode::NearestEven;
    Ok((project, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn otio_roundtrip_documents_unsupported_effects() {
        let mut seq = Sequence::new("Edit 1", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let v1 = seq.tracks[0].id;
        let media_id = MediaId::new();
        let mut photo = PhotoEditStack::default();
        photo.exposure_ev = 0.75;
        seq.track_mut(v1).unwrap().clips.push(Clip {
            id: ClipId::new(),
            name: "Graded Shot".into(),
            kind: ClipKind::Media {
                media_id,
                is_still: false,
            },
            timeline_start: Rational64::from_int(1),
            timeline_duration: Rational64::from_int(4),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(4),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: SpeedCurve::default(),
            transform: ClipTransform::default(),
            photo_stack: photo,
            masks: Vec::new(),
            blend_mode: BlendMode::Normal,
            alpha_mode: AlphaMode::Premultiplied,
            gain_db: 0.0,
            pan: 0.0,
            enabled: true,
        });
        let project = Project::new("OTIO Test", seq).unwrap();
        let (doc, rep) = export_sequence_to_otio(&project, project.root_sequence().unwrap()).unwrap();
        assert_eq!(rep.exported_clips, 1);
        assert_eq!(rep.exported_gaps, 1);
        assert!(!rep.unsupported_effects.is_empty());

        let (reimported, rep2) = import_otio_to_project(&doc).unwrap();
        assert_eq!(rep2.exported_clips, 1);
        assert_eq!(reimported.root_sequence().unwrap().tracks[0].clips[0].timeline_start, Rational64::from_int(1));
    }
}
