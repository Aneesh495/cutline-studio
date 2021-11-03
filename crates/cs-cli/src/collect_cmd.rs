//! CLI `collect` and `migrate` subcommands for portable studio bundle archiving
//! and schema migration auditing.

use cs_core::Result;
use cs_jobs::collect_project_bundle;
use cs_timeline::migrate_project_json;
use cs_undo::{load_project, save_project_atomic};
use std::fs;
use std::path::Path;

pub fn run_collect_bundle(project_path: &Path, bundle_dir: &Path) -> Result<()> {
    let proj = load_project(project_path)?;
    let summary = collect_project_bundle(&proj, bundle_dir)?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}

pub fn run_migrate_project(project_path: &Path, out_path: &Path) -> Result<()> {
    let raw = fs::read_to_string(project_path)?;
    let (migrated, report) = migrate_project_json(&raw)?;
    save_project_atomic(&migrated, out_path)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
