//! Final Cut Pro XML (FCPXML v1.10) basic timeline interchange subset.

use cs_color::BlendMode;
use cs_core::{AlphaMode, ClipId, CutlineError, Dimensions, MediaId, Rational64, Result, Timebase};
use cs_photo::PhotoEditStack;
use cs_timeline::{Clip, ClipKind, ClipTransform, Project, Sequence, SpeedCurve, TrackKind};

fn rational_fcpxml(r: Rational64) -> String {
    if r.is_zero() {
        "0s".to_string()
    } else if r.den == 1 {
        format!("{}/1s", r.num)
    } else {
        format!("{}/{}s", r.num, r.den)
    }
}

fn parse_fcpxml_time(s: &str) -> Result<Rational64> {
    let clean = s.trim().trim_end_matches('s');
    if let Some((n, d)) = clean.split_once('/') {
        let num: i64 = n.parse().map_err(|_| CutlineError::OtioError {
            reason: format!("invalid FCPXML rational num '{s}'"),
        })?;
        let den: i64 = d.parse().map_err(|_| CutlineError::OtioError {
            reason: format!("invalid FCPXML rational den '{s}'"),
        })?;
        Rational64::new(num, den)
    } else {
        let num: i64 = clean.parse().map_err(|_| CutlineError::OtioError {
            reason: format!("invalid FCPXML int '{s}'"),
        })?;
        Ok(Rational64::from_int(num))
    }
}

/// Exports the primary video spine of `seq` to an FCPXML v1.10 document.
pub fn export_sequence_fcpxml(project: &Project, seq: &Sequence) -> Result<String> {
    let frame_dur = seq.timebase.frame_duration()?;
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<!DOCTYPE fcpxml>\n");
    xml.push_str("<fcpxml version=\"1.10\">\n");
    xml.push_str("  <resources>\n");
    xml.push_str(&format!(
        "    <format id=\"r1\" name=\"FFVideoFormat{}p\" frameDuration=\"{}\" width=\"{}\" height=\"{}\"/>\n",
        seq.dimensions.height,
        rational_fcpxml(frame_dur),
        seq.dimensions.width,
        seq.dimensions.height
    ));
    for (idx, m) in project.media.values().enumerate() {
        xml.push_str(&format!(
            "    <asset id=\"a{}\" name=\"{}\" src=\"file://{}\" duration=\"{}\"/>\n",
            idx + 1,
            escape_xml(&m.name),
            escape_xml(&m.master_path),
            rational_fcpxml(m.duration)
        ));
    }
    xml.push_str("  </resources>\n");
    xml.push_str("  <library>\n    <event name=\"Cutline Export\">\n");
    xml.push_str(&format!("      <project name=\"{}\">\n", escape_xml(&seq.name)));
    xml.push_str(&format!(
        "        <sequence format=\"r1\" duration=\"{}\">\n          <spine>\n",
        rational_fcpxml(seq.duration()?)
    ));

    if let Some(v1) = seq.tracks.iter().find(|t| t.kind == TrackKind::Video) {
        let mut sorted = v1.clips.clone();
        sorted.sort_by(|a, b| a.timeline_start.cmp(&b.timeline_start));
        for clip in sorted {
            xml.push_str(&format!(
                "            <asset-clip name=\"{}\" offset=\"{}\" start=\"{}\" duration=\"{}\"/>\n",
                escape_xml(&clip.name),
                rational_fcpxml(clip.timeline_start),
                rational_fcpxml(clip.source_in),
                rational_fcpxml(clip.timeline_duration)
            ));
        }
    }

    xml.push_str("          </spine>\n        </sequence>\n      </project>\n    </event>\n  </library>\n</fcpxml>\n");
    Ok(xml)
}

/// Parses `<asset-clip .../>` elements from FCPXML into a Cutline `Sequence`.
pub fn import_fcpxml_sequence(xml: &str) -> Result<Sequence> {
    if !xml.contains("<fcpxml") {
        return Err(CutlineError::OtioError {
            reason: "missing <fcpxml> root tag".into(),
        });
    }
    let mut seq = Sequence::new("Imported FCPXML", Timebase::Fps24, Dimensions::HD_1080P)?;
    let v1 = seq.tracks[0].id;
    for line in xml.lines() {
        let t = line.trim();
        if t.starts_with("<asset-clip") {
            let name = extract_attr(t, "name").unwrap_or_else(|| "Clip".into());
            let offset = extract_attr(t, "offset")
                .map(|s| parse_fcpxml_time(&s))
                .transpose()?
                .unwrap_or(Rational64::ZERO);
            let start = extract_attr(t, "start")
                .map(|s| parse_fcpxml_time(&s))
                .transpose()?
                .unwrap_or(Rational64::ZERO);
            let dur = extract_attr(t, "duration")
                .map(|s| parse_fcpxml_time(&s))
                .transpose()?
                .unwrap_or(Rational64::ONE);
            seq.track_mut(v1)?.clips.push(Clip {
                id: ClipId::new(),
                name: name.clone(),
                kind: ClipKind::Media {
                    media_id: MediaId::deterministic("fcpxml", &name),
                    is_still: false,
                },
                timeline_start: offset,
                timeline_duration: dur,
                source_in: start,
                source_out: start.checked_add(dur)?,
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
    }
    Ok(seq)
}

fn extract_attr(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = line.find(&needle)? + needle.len();
    let end = line[start..].find('"')? + start;
    Some(line[start..end].to_string())
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
