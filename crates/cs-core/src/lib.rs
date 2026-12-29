//! Core domain primitives for Cutline Studio.
//!
//! Provides exact rational arithmetic, cross-clock video/audio sample mapping,
//! SMPTE non-drop-frame and 29.97/59.94 drop-frame timecode conversion,
//! variable frame rate (VFR) presentation tables, color space tags, versioned
//! configuration envelopes, resource budgets, and typed diagnostics.

pub mod error;
pub mod preset_validator;
pub mod rational;
pub mod rational_math;
pub mod rational_matrix;
pub mod timecode;
pub mod types;
pub mod vfr;

pub use error::{CutlineError, Diagnostic, DiagnosticCode, Result, Severity};
pub use preset_validator::{validate_delivery_profile, ProfileSanityReport};
pub use rational::{Rational64, RoundingMode, SampleRate, SampleTime, TimeRange, TimelineTick};
pub use rational_math::{
    compute_audio_cadence_pattern, partition_duration_chunks, snap_to_frame_grid,
    AudioCadencePattern,
};
pub use rational_matrix::{rational_lerp, RationalMat3};
pub use timecode::{Timebase, Timecode};
pub use types::{
    AlphaMode, AudioChannelLayout, ClipId, ColorSpace, ConfigVersion, Dimensions, MarkerId,
    MediaId, PixelFormat, ResourceBudget, SequenceId, TrackId, TransitionId,
    CURRENT_PROJECT_SCHEMA_VERSION, MIN_SUPPORTED_PROJECT_SCHEMA_VERSION,
};
pub use vfr::{VfrFrameEntry, VfrFrameTable, VfrSampleMatch, VfrSamplingMode};
