//! Premiere / DaVinci Resolve XMEML v5 (`<xmeml version="5">`) interchange exporter and parser.

use cs_core::{ClipId, CutlineError, Dimensions, Rational64, Result, Timebase};
use cs_timeline::{Clip, ClipKind, GeneratorKind, Sequence, Track, TrackKind};

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn extract_tag_text(src: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let a = src.find(&open)? + open.len();
    let b = src[a..].find(&close)? + a;
    Some(src[a..b].trim().to_string())
}

/// Serialize a Cutline `Sequence` into XMEML v5 XML compatible with NLE conform workflows.
pub fn export_sequence_xmeml_v5(seq: &Sequence) -> Result<String> {
    let fps_r = seq.timebase.fps();
    let rate = fps_r.num.max(1);
    let ntsc = matches!(
        seq.timebase,
        Timebase::Fps23_976 | Timebase::Fps29_97 { .. } | Timebase::Fps59_94 { .. }
    );
    let timebase_int = match seq.timebase {
        Timebase::Fps23_976 | Timebase::Fps24 => 24,
        Timebase::Fps25 => 25,
        Timebase::Fps29_97 { .. } | Timebase::Fps30 => 30,
        Timebase::Fps50 => 50,
        Timebase::Fps59_94 { .. } | Timebase::Fps60 => 60,
        Timebase::Custom { .. } => ((rate as f64 / fps_r.den.max(1) as f64).round() as i64).max(1),
    };
    let seq_dur_frames = (seq.duration()?.to_f64() * fps_r.to_f64()).round() as i64;

    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<xmeml version=\"5\">\n");
    xml.push_str(&format!("  <sequence id=\"{}\">\n", seq.id));
    xml.push_str(&format!("    <name>{}</name>\n", xml_escape(&seq.name)));
    xml.push_str(&format!("    <duration>{seq_dur_frames}</duration>\n"));
    xml.push_str(&format!(
        "    <rate><timebase>{timebase_int}</timebase><ntsc>{}</ntsc></rate>\n",
        if ntsc { "TRUE" } else { "FALSE" }
    ));
    xml.push_str("    <media>\n      <video>\n");
    xml.push_str(&format!(
        "        <format><samplecharacteristics><width>{}</width><height>{}</height></samplecharacteristics></format>\n",
        seq.dimensions.width, seq.dimensions.height
    ));

    for tr in seq.tracks.iter().filter(|t| t.kind == TrackKind::Video) {
        xml.push_str("        <track>\n");
        for clip in &tr.clips {
            let start_f = (clip.timeline_start.to_f64() * fps_r.to_f64()).round() as i64;
            let end_f = (clip.timeline_end()?.to_f64() * fps_r.to_f64()).round() as i64;
            let in_f = (clip.source_in.to_f64() * fps_r.to_f64()).round() as i64;
            let out_f = (clip.source_out.to_f64() * fps_r.to_f64()).round() as i64;
            xml.push_str(&format!("          <clipitem id=\"{}\">\n", clip.id));
            xml.push_str(&format!("            <name>{}</name>\n", xml_escape(&clip.name)));
            xml.push_str(&format!("            <start>{start_f}</start>\n"));
            xml.push_str(&format!("            <end>{end_f}</end>\n"));
            xml.push_str(&format!("            <in>{in_f}</in>\n"));
            xml.push_str(&format!("            <out>{out_f}</out>\n"));
            xml.push_str(&format!("            <enabled>{}</enabled>\n", if clip.enabled { "TRUE" } else { "FALSE" }));
            xml.push_str("          </clipitem>\n");
        }
        xml.push_str("        </track>\n");
    }
    xml.push_str("      </video>\n    </media>\n  </sequence>\n</xmeml>\n");
    Ok(xml)
}

/// Parse XMEML v5 video tracks and clipitems back into a Cutline `Sequence`.
pub fn import_sequence_xmeml_v5(xml: &str) -> Result<Sequence> {
    if !xml.contains("<xmeml") || !xml.contains("<sequence") {
        return Err(CutlineError::InvalidConfig {
            reason: "input is not a valid XMEML v5 sequence document".into(),
        });
    }
    let name = extract_tag_text(xml, "name").unwrap_or_else(|| "Imported XMEML".into());
    let tb_num: i64 = extract_tag_text(xml, "timebase")
        .and_then(|s| s.parse().ok())
        .unwrap_or(24);
    let ntsc = extract_tag_text(xml, "ntsc").as_deref() == Some("TRUE");
    let width: u32 = extract_tag_text(xml, "width").and_then(|s| s.parse().ok()).unwrap_or(1920);
    let height: u32 = extract_tag_text(xml, "height").and_then(|s| s.parse().ok()).unwrap_or(1080);

    let timebase = match (tb_num, ntsc) {
        (24, true) => Timebase::Fps23_976,
        (24, false) => Timebase::Fps24,
        (25, _) => Timebase::Fps25,
        (30, true) => Timebase::Fps29_97 { drop_frame: true },
        (30, false) => Timebase::Fps30,
        (50, _) => Timebase::Fps50,
        (60, true) => Timebase::Fps59_94 { drop_frame: true },
        (60, false) => Timebase::Fps60,
        _ => Timebase::Fps24,
    };
    let mut seq = Sequence::new(name, timebase, Dimensions { width, height })?;
    let fps_r = timebase.fps();
    let mut v_track = Track::new("V1", TrackKind::Video);

    let mut pos = 0usize;
    while let Some(c_rel) = xml[pos..].find("<clipitem") {
        let c_start = pos + c_rel;
        let Some(c_end_rel) = xml[c_start..].find("</clipitem>") else {
            break;
        };
        let block = &xml[c_start..c_start + c_end_rel + 11];
        let clip_name = extract_tag_text(block, "name").unwrap_or_else(|| "Clip".into());
        let sf: i64 = extract_tag_text(block, "start").and_then(|s| s.parse().ok()).unwrap_or(0);
        let ef: i64 = extract_tag_text(block, "end").and_then(|s| s.parse().ok()).unwrap_or(sf + tb_num);
        let inf: i64 = extract_tag_text(block, "in").and_then(|s| s.parse().ok()).unwrap_or(0);
        let outf: i64 = extract_tag_text(block, "out").and_then(|s| s.parse().ok()).unwrap_or((ef - sf).max(1));

        let to_rat = |frames: i64| Rational64::new(frames * fps_r.den, fps_r.num);
        let tl_start = to_rat(sf.max(0))?;
        let tl_dur = to_rat((ef - sf).max(1))?;
        let src_in = to_rat(inf.max(0))?;
        let src_out = to_rat(outf.max(inf + 1))?;

        v_track.clips.push(Clip {
            id: ClipId::new(),
            name: clip_name,
            kind: ClipKind::Generator {
                generator: GeneratorKind::ColorBars,
            },
            timeline_start: tl_start,
            timeline_duration: tl_dur,
            source_in: src_in,
            source_out: src_out,
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: Default::default(),
            transform: Default::default(),
            photo_stack: Default::default(),
            masks: Vec::new(),
            blend_mode: cs_color::BlendMode::Normal,
            alpha_mode: cs_core::AlphaMode::Straight,
            gain_db: 0.0,
            pan: 0.0,
            enabled: extract_tag_text(block, "enabled").as_deref() != Some("FALSE"),
        });
        pos = c_start + c_end_rel + 11;
    }

    if !v_track.clips.is_empty() {
        seq.tracks[0] = v_track;
    }
    Ok(seq)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xmeml_v5_roundtrip_preserves_clips_and_timebase() {
        let mut seq = Sequence::new("ConformTest", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        seq.tracks[0].clips.push(Clip {
            id: ClipId::new(),
            name: "Shot_01".into(),
            kind: ClipKind::Generator { generator: GeneratorKind::ColorBars },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::from_int(3),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(3),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: Default::default(),
            transform: Default::default(),
            photo_stack: Default::default(),
            masks: Vec::new(),
            blend_mode: cs_color::BlendMode::Normal,
            alpha_mode: cs_core::AlphaMode::Straight,
            gain_db: 0.0,
            pan: 0.0,
            enabled: true,
        });
        let xml = export_sequence_xmeml_v5(&seq).unwrap();
        let back = import_sequence_xmeml_v5(&xml).unwrap();
        assert_eq!(back.timebase, Timebase::Fps24);
        assert_eq!(back.tracks[0].clips.len(), 1);
        assert_eq!(back.tracks[0].clips[0].name, "Shot_01");
    }
}
