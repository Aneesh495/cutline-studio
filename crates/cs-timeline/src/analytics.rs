//! Sequence analytics: track layer density, speed-ramp inventory, and audio polyphony stats.

use crate::model::{Project, Sequence, TrackKind};
use cs_core::{Rational64, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SequenceAnalytics {
    pub sequence_name: String,
    pub total_duration_sec: f64,
    pub video_track_count: usize,
    pub audio_track_count: usize,
    pub subtitle_cue_count: usize,
    pub total_clips: usize,
    pub speed_ramped_clips: usize,
    pub jl_cut_clips: usize,
    pub max_simultaneous_video_layers: usize,
    pub max_simultaneous_audio_voices: usize,
}

pub fn analyze_sequence(seq: &Sequence) -> Result<SequenceAnalytics> {
    let dur = seq.duration()?;
    let mut events_v: Vec<(Rational64, i32)> = Vec::new();
    let mut events_a: Vec<(Rational64, i32)> = Vec::new();
    let mut total_clips = 0usize;
    let mut speed_ramped = 0usize;
    let mut jl_cuts = 0usize;
    let mut sub_cues = 0usize;

    for tr in &seq.tracks {
        sub_cues += tr.subtitle_cues.len();
        for c in &tr.clips {
            total_clips += 1;
            if c.speed_curve.keyframes.len() > 1 {
                speed_ramped += 1;
            }
            if !c.jl_audio_offset.is_zero() {
                jl_cuts += 1;
            }
            let end = c.timeline_end()?;
            match tr.kind {
                TrackKind::Video | TrackKind::Adjustment => {
                    events_v.push((c.timeline_start, 1));
                    events_v.push((end, -1));
                }
                TrackKind::Audio => {
                    events_a.push((c.timeline_start, 1));
                    events_a.push((end, -1));
                }
                TrackKind::Subtitle => {}
            }
        }
    }

    let max_v = sweep_max_overlap(events_v);
    let max_a = sweep_max_overlap(events_a);

    Ok(SequenceAnalytics {
        sequence_name: seq.name.clone(),
        total_duration_sec: dur.to_f64(),
        video_track_count: seq.tracks.iter().filter(|t| t.kind == TrackKind::Video).count(),
        audio_track_count: seq.tracks.iter().filter(|t| t.kind == TrackKind::Audio).count(),
        subtitle_cue_count: sub_cues,
        total_clips,
        speed_ramped_clips: speed_ramped,
        jl_cut_clips: jl_cuts,
        max_simultaneous_video_layers: max_v,
        max_simultaneous_audio_voices: max_a,
    })
}

fn sweep_max_overlap(mut events: Vec<(Rational64, i32)>) -> usize {
    events.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut cur = 0i32;
    let mut max_v = 0i32;
    for (_, d) in events {
        cur += d;
        if cur > max_v {
            max_v = cur;
        }
    }
    max_v.max(0) as usize
}

pub fn summarize_project_footprint(project: &Project) -> Result<Vec<SequenceAnalytics>> {
    project.sequences.values().map(analyze_sequence).collect()
}
