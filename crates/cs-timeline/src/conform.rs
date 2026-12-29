//! CMX 3600 EDL importer/exporter and conform reconciliation audit.

use crate::keyframes::ClipTransform;
use crate::model::{Clip, ClipKind, Project, Sequence, TrackKind};
use crate::speed::SpeedCurve;
use cs_color::BlendMode;
use cs_core::{AlphaMode, ClipId, CutlineError, Dimensions, MediaId, Rational64, Result, Timebase, Timecode};
use cs_photo::PhotoEditStack;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdlEvent {
    pub event_num: u32,
    pub reel: String,
    pub channels: String,
    pub edit_type: String,
    pub src_in: String,
    pub src_out: String,
    pub rec_in: String,
    pub rec_out: String,
    pub clip_name: String,
}

/// Exports the primary video and audio tracks of `seq` to CMX 3600 EDL text.
pub fn export_cmx3600_edl(seq: &Sequence) -> Result<String> {
    let mut out = String::new();
    out.push_str(&format!("TITLE: {}\n", seq.name));
    out.push_str(if seq.timebase.is_drop_frame() {
        "FCM: DROP FRAME\n\n"
    } else {
        "FCM: NON-DROP FRAME\n\n"
    });

    let fps = seq.timebase.fps();
    let mut event_idx = 1u32;
    for tr in &seq.tracks {
        let ch = match tr.kind {
            TrackKind::Video => "V",
            TrackKind::Audio => "AA",
            _ => continue,
        };
        let mut sorted = tr.clips.clone();
        sorted.sort_by(|a, b| a.timeline_start.cmp(&b.timeline_start));
        for clip in sorted {
            let src_in_tc = seq.timebase.format_time(clip.source_in)?;
            let src_out_tc = seq.timebase.format_time(clip.source_out)?;
            let rec_in_tc = seq.timebase.format_time(clip.timeline_start)?;
            let rec_out_tc = seq.timebase.format_time(clip.timeline_end()?)?;
            let reel = clip
                .name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(8)
                .collect::<String>()
                .to_uppercase();
            let reel_pad = if reel.is_empty() { "AX" } else { &reel };
            out.push_str(&format!(
                "{:03}  {:<8} {:<4} C        {} {} {} {}\n* FROM CLIP NAME: {}\n",
                event_idx, reel_pad, ch, src_in_tc, src_out_tc, rec_in_tc, rec_out_tc, clip.name
            ));
            let _ = fps;
            event_idx += 1;
        }
    }
    Ok(out)
}

/// Parses CMX 3600 EDL text into `EdlEvent`s and constructs a Cutline `Sequence`.
pub fn parse_cmx3600_edl(text: &str, timebase: Timebase) -> Result<(Sequence, Vec<EdlEvent>)> {
    let mut title = "Imported EDL".to_string();
    let mut events: Vec<EdlEvent> = Vec::new();
    let mut last_idx: Option<usize> = None;

    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("TITLE:") {
            title = rest.trim().to_string();
            continue;
        }
        if let Some(rest) = t.strip_prefix("* FROM CLIP NAME:") {
            if let Some(idx) = last_idx {
                events[idx].clip_name = rest.trim().to_string();
            }
            continue;
        }
        let parts: Vec<&str> = t.split_whitespace().collect();
        if parts.len() >= 8 {
            if let Ok(num) = parts[0].parse::<u32>() {
                events.push(EdlEvent {
                    event_num: num,
                    reel: parts[1].to_string(),
                    channels: parts[2].to_string(),
                    edit_type: parts[3].to_string(),
                    src_in: parts[4].to_string(),
                    src_out: parts[5].to_string(),
                    rec_in: parts[6].to_string(),
                    rec_out: parts[7].to_string(),
                    clip_name: parts[1].to_string(),
                });
                last_idx = Some(events.len() - 1);
            }
        }
    }

    let mut seq = Sequence::new(&title, timebase, Dimensions::HD_1080P)?;
    let v1 = seq.tracks[0].id;
    let a1 = seq.tracks[1].id;
    let frame_dur = timebase.frame_duration()?;

    for ev in &events {
        let si = Rational64::from_int(timebase.timecode_to_frame(Timecode::parse(&ev.src_in)?)? as i64)
            .checked_mul(frame_dur)?;
        let so = Rational64::from_int(timebase.timecode_to_frame(Timecode::parse(&ev.src_out)?)? as i64)
            .checked_mul(frame_dur)?;
        let ri = Rational64::from_int(timebase.timecode_to_frame(Timecode::parse(&ev.rec_in)?)? as i64)
            .checked_mul(frame_dur)?;
        let ro = Rational64::from_int(timebase.timecode_to_frame(Timecode::parse(&ev.rec_out)?)? as i64)
            .checked_mul(frame_dur)?;
        let dur = ro.checked_sub(ri)?;
        if !dur.is_positive() || so <= si {
            return Err(CutlineError::InvalidConfig {
                reason: format!("EDL event {:03} has non-positive duration", ev.event_num),
            });
        }
        let target_track = if ev.channels.contains('A') { a1 } else { v1 };
        seq.track_mut(target_track)?.clips.push(Clip {
            id: ClipId::new(),
            name: ev.clip_name.clone(),
            kind: ClipKind::Media {
                media_id: MediaId::deterministic("edl", &ev.reel),
                is_still: false,
            },
            timeline_start: ri,
            timeline_duration: dur,
            source_in: si,
            source_out: so,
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
        });
    }

    let _ = Project::new(&title, seq.clone());
    Ok((seq, events))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmx3600_edl_roundtrip() {
        let mut seq = Sequence::new("Conform", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let v1 = seq.tracks[0].id;
        seq.track_mut(v1).unwrap().clips.push(Clip {
            id: ClipId::new(),
            name: "ReelA_Shot01".into(),
            kind: ClipKind::Media {
                media_id: MediaId::new(),
                is_still: false,
            },
            timeline_start: Rational64::from_int(1),
            timeline_duration: Rational64::from_int(3),
            source_in: Rational64::from_int(2),
            source_out: Rational64::from_int(5),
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
        });
        let edl = export_cmx3600_edl(&seq).unwrap();
        let (parsed, events) = parse_cmx3600_edl(&edl, Timebase::Fps24).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(parsed.tracks[0].clips[0].timeline_duration, Rational64::from_int(3));
    }
}
