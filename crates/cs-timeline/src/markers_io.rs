//! CSV Marker import/export (Resolve / Frame.io style) preserving timecode,
//! color tag, label, and review notes across editorial roundtrips.

use crate::model::Marker;
use cs_core::{CutlineError, MarkerId, Rational64, Result, Timebase, Timecode};

/// Export sequence markers into portable RFC-4180 CSV with SMPTE timecode strings.
pub fn export_markers_csv(markers: &[Marker], timebase: Timebase) -> Result<String> {
    let mut csv = String::from("timecode,duration_sec,color,label,note\n");
    for m in markers {
        let tc = timebase.format_time(m.time)?;
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        csv.push_str(&format!(
            "{},{:.3},{},{},{}\n",
            tc,
            m.duration.to_f64(),
            esc(&m.color),
            esc(&m.label),
            esc(&m.note),
        ));
    }
    Ok(csv)
}

fn unquote_csv_field(s: &str) -> String {
    let t = s.trim();
    if t.starts_with('"') && t.ends_with('"') && t.len() >= 2 {
        t[1..t.len() - 1].replace("\"\"", "\"")
    } else {
        t.to_string()
    }
}

/// Import client/assistant CSV review markers into sequence `Marker` entries.
pub fn import_markers_csv(csv_text: &str, timebase: Timebase) -> Result<Vec<Marker>> {
    let mut out = Vec::new();
    for (idx, line) in csv_text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || (idx == 0 && trimmed.starts_with("timecode,")) {
            continue;
        }
        let cols: Vec<&str> = trimmed.splitn(5, ',').collect();
        if cols.len() < 4 {
            return Err(CutlineError::InvalidConfig {
                reason: format!("malformed CSV marker row at line {}", idx + 1),
            });
        }
        let tc = Timecode::parse(cols[0].trim())?;
        let frame_idx = timebase.timecode_to_frame(tc)? as i64;
        let fps = timebase.fps();
        let time = Rational64::new(frame_idx * fps.den, fps.num)?;
        let dur_ms = (cols[1].trim().parse::<f64>().unwrap_or(0.0) * 1000.0).round() as i64;
        let color = unquote_csv_field(cols[2]);
        let label = unquote_csv_field(cols[3]);
        let note = cols.get(4).map(|s| unquote_csv_field(s)).unwrap_or_default();

        out.push(Marker {
            id: MarkerId::new(),
            time,
            duration: Rational64::new(dur_ms.max(0), 1000)?,
            label,
            note,
            color,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_csv_roundtrips_timecode_and_escaped_quotes() {
        let markers = vec![Marker {
            id: MarkerId::new(),
            time: Rational64::from_int(12),
            duration: Rational64::from_int(1),
            label: "VFX Check".into(),
            note: "Tighten \"edge\" feather".into(),
            color: "AMBER".into(),
        }];
        let csv = export_markers_csv(&markers, Timebase::Fps24).unwrap();
        let parsed = import_markers_csv(&csv, Timebase::Fps24).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].time, Rational64::from_int(12));
        assert_eq!(parsed[0].note, "Tighten \"edge\" feather");
    }
}
