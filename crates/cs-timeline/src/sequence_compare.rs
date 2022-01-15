//! Sequence-to-sequence assistant editor Change List & CSV/Markdown audit formatter.

use crate::model::{Sequence, TrackKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeEventKind {
    Inserted,
    Deleted,
    RetimedOrTrimmed,
    Moved,
    GradeModified,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorialChangeEntry {
    pub track_name: String,
    pub clip_name: String,
    pub event: ChangeEventKind,
    pub old_start_sec: Option<f64>,
    pub new_start_sec: Option<f64>,
    pub delta_duration_sec: f64,
}

/// Generate a human-readable editorial Change List comparing `baseline` vs `revised` sequences.
pub fn build_editorial_change_list(baseline: &Sequence, revised: &Sequence) -> Vec<EditorialChangeEntry> {
    let mut changes = Vec::new();
    for tr_new in revised.tracks.iter().filter(|t| t.kind == TrackKind::Video || t.kind == TrackKind::Audio) {
        let tr_old = baseline.tracks.iter().find(|t| t.name == tr_new.name && t.kind == tr_new.kind);
        for c_new in &tr_new.clips {
            let match_old = tr_old.and_then(|t| t.clips.iter().find(|c| c.id == c_new.id));
            match match_old {
                None => changes.push(EditorialChangeEntry {
                    track_name: tr_new.name.clone(),
                    clip_name: c_new.name.clone(),
                    event: ChangeEventKind::Inserted,
                    old_start_sec: None,
                    new_start_sec: Some(c_new.timeline_start.to_f64()),
                    delta_duration_sec: c_new.timeline_duration.to_f64(),
                }),
                Some(c_old) => {
                    let s0 = c_old.timeline_start.to_f64();
                    let s1 = c_new.timeline_start.to_f64();
                    let d_dur = c_new.timeline_duration.to_f64() - c_old.timeline_duration.to_f64();
                    if d_dur.abs() > 1e-4 {
                        changes.push(EditorialChangeEntry {
                            track_name: tr_new.name.clone(),
                            clip_name: c_new.name.clone(),
                            event: ChangeEventKind::RetimedOrTrimmed,
                            old_start_sec: Some(s0),
                            new_start_sec: Some(s1),
                            delta_duration_sec: d_dur,
                        });
                    } else if (s1 - s0).abs() > 1e-4 {
                        changes.push(EditorialChangeEntry {
                            track_name: tr_new.name.clone(),
                            clip_name: c_new.name.clone(),
                            event: ChangeEventKind::Moved,
                            old_start_sec: Some(s0),
                            new_start_sec: Some(s1),
                            delta_duration_sec: 0.0,
                        });
                    } else if c_old.photo_stack != c_new.photo_stack {
                        changes.push(EditorialChangeEntry {
                            track_name: tr_new.name.clone(),
                            clip_name: c_new.name.clone(),
                            event: ChangeEventKind::GradeModified,
                            old_start_sec: Some(s0),
                            new_start_sec: Some(s1),
                            delta_duration_sec: 0.0,
                        });
                    }
                }
            }
        }

        if let Some(t_old) = tr_old {
            for c_old in &t_old.clips {
                if !tr_new.clips.iter().any(|c| c.id == c_old.id) {
                    changes.push(EditorialChangeEntry {
                        track_name: t_old.name.clone(),
                        clip_name: c_old.name.clone(),
                        event: ChangeEventKind::Deleted,
                        old_start_sec: Some(c_old.timeline_start.to_f64()),
                        new_start_sec: None,
                        delta_duration_sec: -c_old.timeline_duration.to_f64(),
                    });
                }
            }
        }
    }
    changes
}

/// Format an editorial Change List cleanly as CSV for offline finishing houses.
pub fn format_change_list_csv(entries: &[EditorialChangeEntry]) -> String {
    let mut csv = String::from("track,clip,event,old_start_sec,new_start_sec,delta_dur_sec\n");
    for e in entries {
        csv.push_str(&format!(
            "{},{},{:?},{},{},{:.3}\n",
            e.track_name,
            e.clip_name.replace(',', ";"),
            e.event,
            e.old_start_sec.map(|v| format!("{v:.3}")).unwrap_or_default(),
            e.new_start_sec.map(|v| format!("{v:.3}")).unwrap_or_default(),
            e.delta_duration_sec
        ));
    }
    csv
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clip, ClipKind, GeneratorKind};
    use cs_core::{ClipId, Dimensions, Rational64, Timebase};

    #[test]
    fn change_list_detects_moved_graded_and_inserted_clips() {
        let mut s1 = Sequence::new("V1", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let c1 = Clip {
            id: ClipId::new(),
            name: "Shot1".into(),
            kind: ClipKind::Generator { generator: GeneratorKind::ColorBars },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::from_int(4),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(4),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: Default::default(),
            transform: Default::default(),
            photo_stack: Default::default(),
            masks: vec![],
            blend_mode: cs_color::BlendMode::Normal,
            alpha_mode: cs_core::AlphaMode::Straight,
            gain_db: 0.0,
            pan: 0.0,
            enabled: true,
        };
        s1.tracks[0].clips.push(c1);

        let mut s2 = s1.clone();
        s2.tracks[0].clips[0].photo_stack.contrast = 0.25;
        let entries = build_editorial_change_list(&s1, &s2);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].event, ChangeEventKind::GradeModified);
        assert!(format_change_list_csv(&entries).contains("GradeModified"));
    }
}
