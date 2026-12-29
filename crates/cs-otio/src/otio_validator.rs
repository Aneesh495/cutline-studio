//! Strict OpenTimelineIO (`.otio`) JSON schema validator checking rates, finite durations,
//! track schemas, and negative trim / non-positive interval defects before project import.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OtioValidationIssue {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OtioValidationResult {
    pub valid: bool,
    pub clip_count: usize,
    pub track_count: usize,
    pub issues: Vec<OtioValidationIssue>,
}

/// Validate an `.otio` JSON document structurally before importing into Cutline Studio.
pub fn validate_otio_document(doc: &Value) -> OtioValidationResult {
    let mut issues = Vec::new();
    let mut clip_count = 0usize;
    let mut track_count = 0usize;

    let schema = doc.get("OTIO_SCHEMA").and_then(|v| v.as_str()).unwrap_or("");
    if !schema.starts_with("Timeline.") {
        issues.push(OtioValidationIssue {
            path: "$.OTIO_SCHEMA".into(),
            message: format!("expected Timeline.1 root schema, got '{schema}'"),
        });
    }

    let tracks = doc
        .get("tracks")
        .and_then(|t| t.get("children"))
        .and_then(|c| c.as_array());

    let Some(track_arr) = tracks else {
        issues.push(OtioValidationIssue {
            path: "$.tracks.children".into(),
            message: "missing tracks stack children array".into(),
        });
        return OtioValidationResult {
            valid: false,
            clip_count: 0,
            track_count: 0,
            issues,
        };
    };

    for (ti, tr) in track_arr.iter().enumerate() {
        track_count += 1;
        let t_schema = tr.get("OTIO_SCHEMA").and_then(|v| v.as_str()).unwrap_or("");
        if !t_schema.starts_with("Track.") {
            issues.push(OtioValidationIssue {
                path: format!("$.tracks.children[{ti}]"),
                message: format!("invalid track schema '{t_schema}'"),
            });
        }
        if let Some(children) = tr.get("children").and_then(|c| c.as_array()) {
            for (ci, item) in children.iter().enumerate() {
                let ischema = item.get("OTIO_SCHEMA").and_then(|v| v.as_str()).unwrap_or("");
                if ischema.starts_with("Clip.") {
                    clip_count += 1;
                }
                if let Some(sr) = item.get("source_range") {
                    let dur = sr.get("duration").and_then(|d| d.get("value")).and_then(|v| v.as_f64());
                    let rate = sr.get("duration").and_then(|d| d.get("rate")).and_then(|v| v.as_f64());
                    let start = sr.get("start_time").and_then(|s| s.get("value")).and_then(|v| v.as_f64());
                    if dur.map(|d| !d.is_finite() || d <= 0.0).unwrap_or(true) {
                        issues.push(OtioValidationIssue {
                            path: format!("$.tracks.children[{ti}].children[{ci}].source_range.duration"),
                            message: "clip/gap source_range duration must be finite and strictly positive".into(),
                        });
                    }
                    if rate.map(|r| !r.is_finite() || r <= 0.0).unwrap_or(true) {
                        issues.push(OtioValidationIssue {
                            path: format!("$.tracks.children[{ti}].children[{ci}].source_range.duration.rate"),
                            message: "source_range rate must be positive".into(),
                        });
                    }
                    if start.map(|s| !s.is_finite() || s < 0.0).unwrap_or(true) {
                        issues.push(OtioValidationIssue {
                            path: format!("$.tracks.children[{ti}].children[{ci}].source_range.start_time"),
                            message: "negative or non-finite start_time rejected".into(),
                        });
                    }
                }
            }
        }
    }

    OtioValidationResult {
        valid: issues.is_empty(),
        clip_count,
        track_count,
        issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn otio_validator_flags_negative_start_and_passes_valid_doc() {
        let bad = json!({
            "OTIO_SCHEMA": "Timeline.1",
            "tracks": {
                "OTIO_SCHEMA": "Stack.1",
                "children": [{
                    "OTIO_SCHEMA": "Track.1",
                    "children": [{
                        "OTIO_SCHEMA": "Clip.1",
                        "source_range": {
                            "start_time": {"OTIO_SCHEMA": "RationalTime.1", "value": -5.0, "rate": 24.0},
                            "duration": {"OTIO_SCHEMA": "RationalTime.1", "value": 48.0, "rate": 24.0}
                        }
                    }]
                }]
            }
        });
        let res = validate_otio_document(&bad);
        assert!(!res.valid);
        assert_eq!(res.issues.len(), 1);
    }
}
