//! Timeline chapter extractor converting markers and major cut points into
//! YouTube/Podcast chapter lists and WebVTT chapter metadata tracks.

use crate::model::{Sequence, TrackKind};
use cs_core::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequenceChapter {
    pub index: usize,
    pub timestamp_sec: f64,
    pub end_sec: f64,
    pub label: String,
    pub formatted_hms: String,
}

fn format_hms_mm_ss(sec: f64) -> String {
    let total = sec.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Extract ordered chapters from sequence markers (falling back to V1 clip boundaries if un-marked).
pub fn extract_sequence_chapters(seq: &Sequence) -> Result<Vec<SequenceChapter>> {
    let total_dur = seq.duration()?.to_f64();
    let mut points: Vec<(f64, String)> = Vec::new();
    for m in &seq.markers {
        points.push((m.time.to_f64(), m.label.clone()));
    }
    if points.is_empty() {
        if let Some(v1) = seq.tracks.iter().find(|t| t.kind == TrackKind::Video) {
            for c in &v1.clips {
                points.push((c.timeline_start.to_f64(), c.name.clone()));
            }
        }
    }
    points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut chapters = Vec::with_capacity(points.len());
    for (idx, (t, label)) in points.iter().enumerate() {
        let end = points
            .get(idx + 1)
            .map(|x| x.0)
            .unwrap_or(total_dur.max(*t + 1.0));
        chapters.push(SequenceChapter {
            index: idx + 1,
            timestamp_sec: *t,
            end_sec: end,
            label: label.clone(),
            formatted_hms: format_hms_mm_ss(*t),
        });
    }
    Ok(chapters)
}

pub fn format_youtube_chapters(chapters: &[SequenceChapter]) -> String {
    chapters
        .iter()
        .map(|c| format!("{} {}", c.formatted_hms, c.label))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn format_webvtt_chapters(chapters: &[SequenceChapter]) -> String {
    let fmt_vtt = |s: f64| -> String {
        let ms = (s * 1000.0).round() as u64;
        let h = ms / 3_600_000;
        let m = (ms % 3_600_000) / 60_000;
        let sec = (ms % 60_000) / 1000;
        let rem = ms % 1000;
        format!("{h:02}:{m:02}:{sec:02}.{rem:03}")
    };
    let mut out = String::from("WEBVTT\n\n");
    for c in chapters {
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            fmt_vtt(c.timestamp_sec),
            fmt_vtt(c.end_sec),
            c.label
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Marker;
    use cs_core::{Dimensions, MarkerId, Rational64, Timebase};

    #[test]
    fn chapters_format_youtube_and_webvtt_cleanly() {
        let mut seq = Sequence::new("Ch", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        seq.markers.push(Marker {
            id: MarkerId::new(),
            time: Rational64::ZERO,
            duration: Rational64::ZERO,
            label: "Cold Open".into(),
            note: "".into(),
            color: "AMBER".into(),
        });
        seq.markers.push(Marker {
            id: MarkerId::new(),
            time: Rational64::from_int(75),
            duration: Rational64::ZERO,
            label: "Act Two".into(),
            note: "".into(),
            color: "CYAN".into(),
        });
        let chs = extract_sequence_chapters(&seq).unwrap();
        assert_eq!(chs.len(), 2);
        let yt = format_youtube_chapters(&chs);
        assert!(yt.contains("00:00 Cold Open"));
        assert!(yt.contains("01:15 Act Two"));
        let vtt = format_webvtt_chapters(&chs);
        assert!(vtt.starts_with("WEBVTT"));
    }
}
