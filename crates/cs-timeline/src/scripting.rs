//! Safe deterministic Cutline Edit Macro script parser and executor for batch timeline automation.

use crate::keyframes::ClipTransform;
use crate::model::{Clip, ClipKind, GeneratorKind, Marker, Project};
use crate::ops::{overwrite_clip, razor_split};
use crate::speed::{SpeedCurve, SpeedKeyframe, SpeedRampMode};
use cs_color::BlendMode;
use cs_core::{AlphaMode, ClipId, CutlineError, MarkerId, Rational64, Result};
use cs_photo::PhotoEditStack;

#[derive(Debug, Clone, PartialEq)]
pub enum MacroCommand {
    AddGenerator {
        name: String,
        start_sec: Rational64,
        dur_sec: Rational64,
    },
    SplitAt {
        clip_name: String,
        at_sec: Rational64,
    },
    SetSpeed {
        clip_name: String,
        speed: Rational64,
    },
    SetExposure {
        clip_name: String,
        ev: f32,
    },
    AddMarker {
        at_sec: Rational64,
        label: String,
    },
}

fn parse_rat(tok: &str) -> Result<Rational64> {
    if let Some((n, d)) = tok.split_once('/') {
        Rational64::new(
            n.parse().map_err(|_| bad_macro(tok))?,
            d.parse().map_err(|_| bad_macro(tok))?,
        )
    } else if tok.contains('.') {
        let f: f64 = tok.parse().map_err(|_| bad_macro(tok))?;
        Rational64::from_f64_quantized(f, 1000)
    } else {
        Ok(Rational64::from_int(tok.parse().map_err(|_| bad_macro(tok))?))
    }
}

fn bad_macro(s: &str) -> CutlineError {
    CutlineError::InvalidConfig {
        reason: format!("invalid edit macro token '{s}'"),
    }
}

pub fn parse_edit_macro(script: &str) -> Result<Vec<MacroCommand>> {
    let mut cmds = Vec::new();
    for (lineno, raw) in script.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts[0].to_ascii_uppercase().as_str() {
            "GENERATOR" if parts.len() >= 4 => cmds.push(MacroCommand::AddGenerator {
                name: parts[1].to_string(),
                start_sec: parse_rat(parts[2])?,
                dur_sec: parse_rat(parts[3])?,
            }),
            "RAZOR" if parts.len() >= 3 => cmds.push(MacroCommand::SplitAt {
                clip_name: parts[1].to_string(),
                at_sec: parse_rat(parts[2])?,
            }),
            "SPEED" if parts.len() >= 3 => cmds.push(MacroCommand::SetSpeed {
                clip_name: parts[1].to_string(),
                speed: parse_rat(parts[2])?,
            }),
            "EXPOSURE" if parts.len() >= 3 => cmds.push(MacroCommand::SetExposure {
                clip_name: parts[1].to_string(),
                ev: parts[2].parse().map_err(|_| bad_macro(parts[2]))?,
            }),
            "MARKER" if parts.len() >= 3 => cmds.push(MacroCommand::AddMarker {
                at_sec: parse_rat(parts[1])?,
                label: parts[2..].join(" "),
            }),
            _ => {
                return Err(CutlineError::InvalidConfig {
                    reason: format!("unsupported macro command at line {}: '{line}'", lineno + 1),
                });
            }
        }
    }
    Ok(cmds)
}

pub fn execute_edit_macro(project: &mut Project, script: &str) -> Result<usize> {
    let cmds = parse_edit_macro(script)?;
    let count = cmds.len();
    let seq = project.root_sequence_mut()?;
    let v1 = seq.tracks[0].id;

    for cmd in cmds {
        match cmd {
            MacroCommand::AddGenerator {
                name,
                start_sec,
                dur_sec,
            } => {
                overwrite_clip(
                    seq,
                    v1,
                    Clip {
                        id: ClipId::new(),
                        name,
                        kind: ClipKind::Generator {
                            generator: GeneratorKind::ColorBars,
                        },
                        timeline_start: start_sec,
                        timeline_duration: dur_sec,
                        source_in: Rational64::ZERO,
                        source_out: dur_sec,
                        link_group_id: None,
                        jl_audio_offset: Rational64::ZERO,
                        speed_curve: SpeedCurve::default(),
                        transform: ClipTransform::default(),
                        photo_stack: PhotoEditStack::default(),
                        masks: Vec::new(),
                        blend_mode: BlendMode::Normal,
                        alpha_mode: AlphaMode::Opaque,
                        gain_db: 0.0,
                        pan: 0.0,
                        enabled: true,
                    },
                )?;
            }
            MacroCommand::SplitAt { clip_name, at_sec } => {
                let cid = seq.track(v1)?.clips.iter().find(|c| c.name == clip_name).map(|c| c.id).ok_or_else(|| {
                    CutlineError::NotFound {
                        entity: "Clip".into(),
                        id: clip_name,
                    }
                })?;
                razor_split(seq, v1, cid, at_sec)?;
            }
            MacroCommand::SetSpeed { clip_name, speed } => {
                let tr = seq.track_mut(v1)?;
                let clip = tr.clips.iter_mut().find(|c| c.name == clip_name).ok_or_else(|| {
                    CutlineError::NotFound {
                        entity: "Clip".into(),
                        id: clip_name,
                    }
                })?;
                clip.speed_curve = SpeedCurve::new(vec![SpeedKeyframe {
                    timeline_offset: Rational64::ZERO,
                    speed,
                    mode: SpeedRampMode::Linear,
                }])?;
            }
            MacroCommand::SetExposure { clip_name, ev } => {
                let tr = seq.track_mut(v1)?;
                let clip = tr.clips.iter_mut().find(|c| c.name == clip_name).ok_or_else(|| {
                    CutlineError::NotFound {
                        entity: "Clip".into(),
                        id: clip_name,
                    }
                })?;
                clip.photo_stack.exposure_ev = ev;
            }
            MacroCommand::AddMarker { at_sec, label } => {
                seq.markers.push(Marker {
                    id: MarkerId::new(),
                    time: at_sec,
                    duration: Rational64::ZERO,
                    label,
                    note: "Created by macro".into(),
                    color: "YELLOW".into(),
                });
            }
        }
    }
    Ok(count)
}
