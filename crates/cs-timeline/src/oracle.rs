//! Independent Slow Rational Oracle for Gate G01 timeline verification.
//!
//! Computes exact frame numbers, audio sample clocks, drop-frame SMPTE labels,
//! speed-curved source media offsets, VFR frame indices, and nested sequence
//! flattening from first principles using `i128` rational arithmetic without any
//! caching or incremental state.

use crate::model::{Clip, ClipKind, Project, Sequence, TrackKind};
use cs_core::{
    ClipId, CutlineError, Rational64, Result, RoundingMode, SampleTime, SequenceId,
    TimelineTick, VfrSamplingMode,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OracleClipEval {
    pub clip_id: ClipId,
    pub track_kind: TrackKind,
    pub source_time: Rational64,
    pub vfr_frame: Option<u64>,
    pub depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OracleFrameEval {
    pub frame_index: u64,
    pub timeline_time: Rational64,
    pub timecode_label: String,
    pub audio_sample_index: i64,
    pub active_clips: Vec<OracleClipEval>,
}

pub struct OracleTimelineEvaluator<'a> {
    pub project: &'a Project,
}

impl<'a> OracleTimelineEvaluator<'a> {
    pub fn new(project: &'a Project) -> Self {
        Self { project }
    }

    /// Evaluates frame `frame_index` of `sequence_id` slowly and deterministically.
    pub fn evaluate_frame(
        &self,
        sequence_id: SequenceId,
        frame_index: u64,
    ) -> Result<OracleFrameEval> {
        let seq = self
            .project
            .sequences
            .get(&sequence_id)
            .ok_or_else(|| CutlineError::NotFound {
                entity: "Sequence".into(),
                id: sequence_id.to_string(),
            })?;
        seq.timebase.validate()?;

        let tick = TimelineTick::from_frames(frame_index as i64, seq.timebase.fps())?;
        let timeline_time = tick.as_rational();
        let timecode_label = seq.timebase.frame_to_timecode(frame_index)?.to_string();
        let audio_sample =
            SampleTime::from_seconds(timeline_time, seq.sample_rate, RoundingMode::NearestEven)?;

        let mut active_clips = Vec::new();
        self.collect_clips_at(seq, timeline_time, 0, &mut active_clips)?;

        Ok(OracleFrameEval {
            frame_index,
            timeline_time,
            timecode_label,
            audio_sample_index: audio_sample.sample_index,
            active_clips,
        })
    }

    fn collect_clips_at(
        &self,
        seq: &Sequence,
        t: Rational64,
        depth: usize,
        out: &mut Vec<OracleClipEval>,
    ) -> Result<()> {
        if depth > 32 {
            return Err(CutlineError::CycleDetected {
                sequence_id: seq.id.to_string(),
            });
        }
        for track in &seq.tracks {
            if track.muted {
                continue;
            }
            for clip in &track.clips {
                if !clip.enabled {
                    continue;
                }
                let end = clip.timeline_end()?;
                if t >= clip.timeline_start && t < end {
                    self.eval_clip(clip, track.kind, t, depth, out)?;
                }
            }
        }
        Ok(())
    }

    fn eval_clip(
        &self,
        clip: &Clip,
        track_kind: TrackKind,
        t: Rational64,
        depth: usize,
        out: &mut Vec<OracleClipEval>,
    ) -> Result<()> {
        let local_t = t.checked_sub(clip.timeline_start)?;
        let warped_offset = clip.speed_curve.timeline_to_source_offset(local_t)?;
        let source_time = clip.source_in.checked_add(warped_offset)?;

        match &clip.kind {
            ClipKind::Media { media_id, is_still } => {
                let vfr_frame = if *is_still {
                    Some(0)
                } else if let Some(media) = self.project.media.get(media_id) {
                    if let Some(vfr) = &media.vfr_table {
                        Some(
                            vfr.sample_at(source_time, VfrSamplingMode::Hold)?
                                .primary_frame,
                        )
                    } else {
                        let f = source_time
                            .checked_mul(media.timebase.fps())?
                            .to_scaled_i64(1, RoundingMode::Floor)?
                            .max(0) as u64;
                        Some(f)
                    }
                } else {
                    None
                };

                out.push(OracleClipEval {
                    clip_id: clip.id,
                    track_kind,
                    source_time,
                    vfr_frame,
                    depth,
                });
            }
            ClipKind::NestedSequence { sequence_id } => {
                let nested = self.project.sequences.get(sequence_id).ok_or_else(|| {
                    CutlineError::NotFound {
                        entity: "NestedSequence".into(),
                        id: sequence_id.to_string(),
                    }
                })?;
                self.collect_clips_at(nested, source_time, depth + 1, out)?;
            }
            ClipKind::Generator { .. } => {
                out.push(OracleClipEval {
                    clip_id: clip.id,
                    track_kind,
                    source_time,
                    vfr_frame: None,
                    depth,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyframes::ClipTransform;
    use crate::ops::{apply_jl_cut, create_nested_sequence, razor_split, ripple_trim_in};
    use crate::speed::{SpeedCurve, SpeedKeyframe, SpeedRampMode};
    use cs_color::BlendMode;
    use cs_core::{AlphaMode, Dimensions, MediaId, Timebase};
    use cs_photo::PhotoEditStack;

    #[test]
    fn nested_jl_cut_and_negative_trim_guard() {
        let mut child = Sequence::new(
            "Child",
            Timebase::Fps29_97 { drop_frame: true },
            Dimensions::HD_1080P,
        )
        .unwrap();
        let v_track = child.tracks[0].id;
        let a_track = child.tracks[1].id;
        let clip_id = ClipId::new();
        let clip = Clip {
            id: clip_id,
            name: "Shot A".into(),
            kind: ClipKind::Media {
                media_id: MediaId::new(),
                is_still: false,
            },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::from_int(10),
            source_in: Rational64::from_int(2),
            source_out: Rational64::from_int(12),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: SpeedCurve::new(vec![SpeedKeyframe {
                timeline_offset: Rational64::ZERO,
                speed: Rational64::from_int(2),
                mode: SpeedRampMode::Linear,
            }])
            .unwrap(),
            transform: ClipTransform::default(),
            photo_stack: PhotoEditStack::default(),
            masks: Vec::new(),
            blend_mode: BlendMode::Normal,
            alpha_mode: AlphaMode::Premultiplied,
            gain_db: 0.0,
            pan: 0.0,
            enabled: true,
        };
        let mut audio_clip = clip.clone();
        audio_clip.id = ClipId::new();
        audio_clip.source_in = Rational64::from_int(1);
        child.track_mut(v_track).unwrap().clips.push(clip);
        child.track_mut(a_track).unwrap().clips.push(audio_clip.clone());

        // Negative trim exceeding source_in must fail
        assert!(ripple_trim_in(&mut child, v_track, clip_id, Rational64::from_int(-5)).is_err());

        // Razor split and L-cut
        razor_split(&mut child, v_track, clip_id, Rational64::from_int(4)).unwrap();
        apply_jl_cut(&mut child, a_track, audio_clip.id, Rational64::ONE).unwrap();

        let root = Sequence::new(
            "Root",
            Timebase::Fps29_97 { drop_frame: true },
            Dimensions::HD_1080P,
        )
        .unwrap();
        let root_v = root.tracks[0].id;
        let child_id = child.id;
        let mut proj = Project::new("Test", root).unwrap();
        let root_id = proj.root_sequence_id;
        proj.sequences.insert(child_id, child);
        create_nested_sequence(&mut proj, root_id, root_v, child_id, Rational64::ZERO, "Nested")
            .unwrap();

        let oracle = OracleTimelineEvaluator::new(&proj);
        let eval = oracle.evaluate_frame(root_id, 60).unwrap();
        assert!(!eval.active_clips.is_empty());
        assert_eq!(eval.timecode_label, "00:00:02;00");
    }
}
