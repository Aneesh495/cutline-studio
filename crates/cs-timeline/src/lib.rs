//! Multi-track NLE timeline model, nested sequences, J/L cuts, ripple/roll edits,
//! speed curves, masks, subtitles, keyframes, markers, and the slow rational oracle.

pub mod keyframes;
pub mod masks;
pub mod model;
pub mod ops;
pub mod oracle;
pub mod speed;
pub mod subtitles;

pub use keyframes::{ClipTransform, Easing, Keyframe, KeyframeTrack};
pub use masks::{evaluate_clip_mask, ClipMask, ClipMaskShape};
pub use model::{
    Clip, ClipKind, GeneratorKind, Marker, MediaEntry, MediaRole, Project, Sequence, Track,
    TrackKind, Transition, TransitionKind,
};
pub use ops::{
    apply_jl_cut, create_nested_sequence, extract_clip, insert_clip, lift_clip, overwrite_clip,
    razor_split, ripple_trim_in, ripple_trim_out, roll_trim, slide_clip, slip_clip,
};
pub use oracle::{OracleClipEval, OracleFrameEval, OracleTimelineEvaluator};
pub use speed::{SpeedKeyframe, SpeedRampMode, SpeedCurve};
pub use subtitles::{parse_srt, parse_vtt, serialize_srt, serialize_vtt, SubtitleCue};
