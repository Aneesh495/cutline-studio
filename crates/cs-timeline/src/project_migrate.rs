//! Versioned Cutline project schema migration framework (`v0 -> v1`) with
//! deterministic field normalization, invariant repair, and migration ledger reporting.

use crate::model::Project;
use cs_core::{ConfigVersion, CutlineError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationReport {
    pub from_version: u32,
    pub to_version: u32,
    pub normalized_tracks: usize,
    pub repaired_clips: usize,
}

/// Migrate a project JSON payload forward to `ConfigVersion::CURRENT` and validate invariants.
pub fn migrate_project_json(raw_json: &str) -> Result<(Project, MigrationReport)> {
    let mut value: serde_json::Value = serde_json::from_str(raw_json).map_err(|e| {
        CutlineError::InvalidConfig {
            reason: format!("project JSON parse failure during migration: {e}"),
        }
    })?;

    let from_version = value
        .get("schema_version")
        .and_then(|v| v.get("major").and_then(|x| x.as_u64()).or_else(|| v.as_u64()))
        .unwrap_or(0) as u32;

    if from_version > ConfigVersion::CURRENT.major {
        return Err(CutlineError::InvalidConfig {
            reason: format!(
                "unsupported future project schema v{from_version} > v{}",
                ConfigVersion::CURRENT.major
            ),
        });
    }

    if let Some(obj) = value.as_object_mut() {
        obj.insert(
            "schema_version".into(),
            serde_json::to_value(ConfigVersion::CURRENT)?,
        );
        if !obj.contains_key("photo_presets") {
            obj.insert("photo_presets".into(), serde_json::json!([]));
        }
    }

    let mut project: Project = serde_json::from_value(value).map_err(|e| {
        CutlineError::InvalidConfig {
            reason: format!("migrated project failed deserialization: {e}"),
        }
    })?;

    let mut normalized_tracks = 0usize;
    let mut repaired_clips = 0usize;
    for seq in project.sequences.values_mut() {
        for tr in &mut seq.tracks {
            tr.sort_clips();
            normalized_tracks += 1;
            for c in &mut tr.clips {
                if !c.pan.is_finite() {
                    c.pan = 0.0;
                    repaired_clips += 1;
                }
                if !c.gain_db.is_finite() {
                    c.gain_db = 0.0;
                    repaired_clips += 1;
                }
            }
        }
    }
    project.validate()?;

    Ok((
        project,
        MigrationReport {
            from_version,
            to_version: ConfigVersion::CURRENT.major,
            normalized_tracks,
            repaired_clips,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Sequence;
    use cs_core::{Dimensions, Timebase};

    #[test]
    fn schema_migration_upgrades_legacy_version_and_validates() {
        let seq = Sequence::new("Seq", Timebase::Fps24, Dimensions { width: 1280, height: 720 }).unwrap();
        let proj = Project::new("LegacyProj", seq).unwrap();
        let mut val = serde_json::to_value(&proj).unwrap();
        val.as_object_mut().unwrap().insert("schema_version".into(), serde_json::json!(0));
        val.as_object_mut().unwrap().remove("photo_presets");

        let (migrated, rep) = migrate_project_json(&serde_json::to_string(&val).unwrap()).unwrap();
        assert_eq!(rep.from_version, 0);
        assert_eq!(migrated.schema_version, ConfigVersion::CURRENT);
    }
}
