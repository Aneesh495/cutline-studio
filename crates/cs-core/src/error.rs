//! Typed error and diagnostic taxonomy for Cutline Studio.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Unified result type for Cutline Studio domain operations.
pub type Result<T> = std::result::Result<T, CutlineError>;

/// Domain error variants surfaced consistently across CLI, server, and UI.
#[derive(Debug, Error, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail")]
pub enum CutlineError {
    #[error("invalid rational value: denominator cannot be zero")]
    ZeroDenominator,

    #[error("rational arithmetic overflow during {op}")]
    ClockOverflow { op: String },

    #[error("invalid timebase {num}/{den}: {reason}")]
    InvalidTimebase {
        num: i64,
        den: i64,
        reason: String,
    },

    #[error("invalid timecode '{input}': {reason}")]
    InvalidTimecode { input: String, reason: String },

    #[error("invalid time range: start {start} > end {end}")]
    InvalidTimeRange { start: String, end: String },

    #[error("incompatible config schema version {found} (supported {min}..={max})")]
    IncompatibleConfigVersion { found: u32, min: u32, max: u32 },

    #[error("invalid configuration: {reason}")]
    InvalidConfig { reason: String },

    #[error("negative trim out of bounds for clip {clip_id}: {reason}")]
    NegativeTrimOutOfBounds { clip_id: String, reason: String },

    #[error("nested sequence cycle detected involving sequence {sequence_id}")]
    CycleDetected { sequence_id: String },

    #[error("entity not found: {entity} ({id})")]
    NotFound { entity: String, id: String },

    #[error("media asset offline: {media_id} ({path})")]
    MediaOffline { media_id: String, path: String },

    #[error("media asset identity mismatch for {media_id}: expected {expected}, found {actual}")]
    MediaIdentityMismatch {
        media_id: String,
        expected: String,
        actual: String,
    },

    #[error("missing font '{font_name}': {reason}")]
    MissingFont { font_name: String, reason: String },

    #[error("unsupported or unavailable codec '{codec}': {reason}")]
    UnsupportedCodec { codec: String, reason: String },

    #[error("GPU compute device unavailable: {reason}")]
    GpuUnavailable { reason: String },

    #[error("insufficient disk space: required {required_bytes} bytes, available {available_bytes} bytes")]
    OutOfDiskSpace {
        required_bytes: u64,
        available_bytes: u64,
    },

    #[error("resource budget exceeded for {resource}: limit {limit}, requested {requested}")]
    BudgetExceeded {
        resource: String,
        limit: u64,
        requested: u64,
    },

    #[error("export job {job_id} cancelled at checkpoint {checkpoint}")]
    JobCancelled { job_id: String, checkpoint: u64 },

    #[error("color pipeline error: {reason}")]
    ColorError { reason: String },

    #[error("OTIO exchange error: {reason}")]
    OtioError { reason: String },

    #[error("verification failure: {reason}")]
    VerificationFailed { reason: String },

    #[error("I/O error: {message}")]
    IoError { message: String },

    #[error("serialization error: {message}")]
    SerializationError { message: String },
}

impl From<std::io::Error> for CutlineError {
    fn from(err: std::io::Error) -> Self {
        Self::IoError {
            message: err.to_string(),
        }
    }
}

impl From<serde_json::Error> for CutlineError {
    fn from(err: serde_json::Error) -> Self {
        Self::SerializationError {
            message: err.to_string(),
        }
    }
}

/// Severity level for non-fatal degraded-mode diagnostics and warnings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// Stable diagnostic codes for UI badges, CLI reports, and evidence bundles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCode {
    GpuFallbackToCpu,
    CodecFallbackUsed,
    FontFallbackUsed,
    ProxySubstitutedForPreview,
    MasterRequiredForExport,
    UnsupportedOtioEffect,
    MetadataScrubApplied,
    DiskHeadroomLow,
    AutosaveRecovered,
    VfrTimingIrregular,
}

/// Structured diagnostic entry emitted during rendering, import, or export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub message: String,
    pub recovery_hint: Option<String>,
}

impl Diagnostic {
    pub fn new(
        code: DiagnosticCode,
        severity: Severity,
        message: impl Into<String>,
        recovery_hint: Option<String>,
    ) -> Self {
        Self {
            code,
            severity,
            message: message.into(),
            recovery_hint,
        }
    }
}
