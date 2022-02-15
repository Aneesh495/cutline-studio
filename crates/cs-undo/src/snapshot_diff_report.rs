//! Structured Markdown & JSON diff formatter comparing two Cutline Project snapshots.

use crate::diff::diff_projects;
use cs_timeline::Project;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotChangeSummary {
    pub baseline_name: String,
    pub candidate_name: String,
    pub change_count: usize,
    pub markdown_report: String,
}

/// Produce a clear Markdown summary of every timeline, media, or parameter change between snapshots.
pub fn format_project_diff_markdown(before: &Project, after: &Project) -> SnapshotChangeSummary {
    let diff = diff_projects(before, after);
    let total_changes = diff.added_media
        + diff.removed_media
        + diff.modified_media
        + diff.added_clips
        + diff.removed_clips
        + diff.modified_clips
        + diff.marker_delta.unsigned_abs();
    let mut md = format!(
        "## Snapshot Comparison: `{}` -> `{}`\n\nTotal detected changes: {}\n\n",
        before.name, after.name, total_changes
    );
    if diff.is_empty() && before.name == after.name {
        md.push_str("- No structural, clip, or color parameter changes detected.\n");
    } else {
        if before.name != after.name {
            md.push_str(&format!("- Renamed project: `{}` -> `{}`\n", before.name, after.name));
        }
        for line in &diff.summary {
            md.push_str(&format!("- {line}\n"));
        }
    }
    SnapshotChangeSummary {
        baseline_name: before.name.clone(),
        candidate_name: after.name.clone(),
        change_count: total_changes.max(if before.name != after.name { 1 } else { 0 }),
        markdown_report: md,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{Dimensions, Timebase};
    use cs_timeline::Sequence;

    #[test]
    fn snapshot_diff_markdown_summarizes_project_title_or_param_edits() {
        let seq = Sequence::new("Seq", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let p1 = Project::new("Cut1", seq).unwrap();
        let mut p2 = p1.clone();
        p2.name = "Cut2_Final".into();
        let summary = format_project_diff_markdown(&p1, &p2);
        assert!(summary.change_count >= 1);
        assert!(summary.markdown_report.contains("Cut2_Final"));
    }
}
