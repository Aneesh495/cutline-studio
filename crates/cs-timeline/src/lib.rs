//! Multi-track NLE timeline model, nested sequences, J/L cuts, ripple/roll edits,
//! speed curves, masks, subtitles, keyframes, markers, and the slow rational oracle.

pub mod analytics;
pub mod audio_ducking_plan;
pub mod auto_captions;
pub mod batch_operations;
pub mod captions_burn;
pub mod conform;
pub mod edl_reconform;
pub mod effects;
pub mod keyframes;
pub mod loudness_track_plan;
pub mod markers_io;
pub mod masks;
pub mod model;
pub mod motion_path;
pub mod multicam;
pub mod multicam_sync;
pub mod nested_flatten;
pub mod ops;
pub mod oracle;
pub mod project_migrate;
pub mod relink_match;
pub mod ripple_solver;
pub mod scripting;
pub mod search;
pub mod sequence_compare;
pub mod shot_detect;
pub mod snap;
pub mod speed;
pub mod subtitles;
pub mod templates;

pub use analytics::{analyze_sequence, summarize_project_footprint, SequenceAnalytics};
pub use audio_ducking_plan::{plan_timeline_music_ducking, DuckingWindow};
pub use auto_captions::{align_lines_to_speech_cues, detect_speech_segments_ms, VadConfig};
pub use batch_operations::{
    batch_apply_preset_to_video_track, prune_disabled_clips, shift_markers_in_range,
    BatchSequenceOpSummary,
};
pub use captions_burn::{export_ass_subtitles, parse_ass_subtitles, wrap_caption_lines};
pub use conform::{export_cmx3600_edl, parse_cmx3600_edl, EdlEvent};
pub use edl_reconform::{reconform_sequence, ReconformAction, ReconformDelta, ReconformReport};
pub use effects::{AudioEffectKind, EffectInstance, VideoEffectKind};
pub use keyframes::{ClipTransform, Easing, Keyframe, KeyframeTrack};
pub use loudness_track_plan::{normalize_sequence_clip_gains, ClipGainTrimSuggestion, LoudnessStandard};
pub use markers_io::{export_markers_csv, import_markers_csv};
pub use masks::{evaluate_clip_mask, ClipMask, ClipMaskShape};
pub use model::{
    Clip, ClipKind, GeneratorKind, Marker, MediaEntry, MediaRole, Project, Sequence, Track,
    TrackKind, Transition, TransitionKind,
};
pub use motion_path::{BezierControlPoint, MotionPose, SpatialMotionPath};
pub use multicam::{AngleCut, MulticamAngle, MulticamBank};
pub use multicam_sync::{build_synced_multicam_bank, CameraSlateSpec};
pub use nested_flatten::{flatten_root_sequence, FlattenedSpan};
pub use ops::{
    apply_jl_cut, create_nested_sequence, extract_clip, insert_clip, lift_clip, overwrite_clip,
    razor_split, ripple_trim_in, ripple_trim_out, roll_trim, slide_clip, slip_clip,
};
pub use oracle::{OracleClipEval, OracleFrameEval, OracleTimelineEvaluator};
pub use project_migrate::{migrate_project_json, MigrationReport};
pub use relink_match::{match_relink_candidates, RelinkCandidate};
pub use ripple_solver::{close_all_track_gaps, ripple_shift_sequence, RippleShiftResult};
pub use scripting::{execute_edit_macro, parse_edit_macro, MacroCommand};
pub use search::{find_track_gaps, find_unused_media, search_sequence_clips, ClipMatch, TimelineGap};
pub use sequence_compare::{
    build_editorial_change_list, format_change_list_csv, ChangeEventKind, EditorialChangeEntry,
};
pub use shot_detect::{
    extract_sequence_chapters, format_webvtt_chapters, format_youtube_chapters, SequenceChapter,
};
pub use snap::{collect_snap_targets, propagate_sync_lock_ripple, snap_time, SnapTarget, TrackPatchMap};
pub use speed::{SpeedCurve, SpeedKeyframe, SpeedRampMode};
pub use subtitles::{parse_srt, parse_vtt, serialize_srt, serialize_vtt, SubtitleCue};
pub use templates::{LowerThirdTemplate, SafeGuides};
