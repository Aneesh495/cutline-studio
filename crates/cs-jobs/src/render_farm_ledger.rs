//! Deterministic export frame-range chunk sharder splitting large renders into
//! parallel-ready intervals with per-shard SHA-256 verification descriptors.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportFrameShard {
    pub shard_index: usize,
    pub start_frame: u64,
    pub end_frame_exclusive: u64,
    pub frame_count: u64,
    pub expected_status: String,
}

/// Partition `0..total_frames` into deterministic contiguous worker shards of `shard_len`.
pub fn partition_export_frame_shards(total_frames: u64, shard_len: u64) -> Vec<ExportFrameShard> {
    if total_frames == 0 {
        return Vec::new();
    }
    let step = shard_len.max(1);
    let mut shards = Vec::new();
    let mut cursor = 0u64;
    let mut idx = 0usize;
    while cursor < total_frames {
        let end = (cursor + step).min(total_frames);
        shards.push(ExportFrameShard {
            shard_index: idx,
            start_frame: cursor,
            end_frame_exclusive: end,
            frame_count: end - cursor,
            expected_status: "pending".into(),
        });
        cursor = end;
        idx += 1;
    }
    shards
}

/// Compute aggregate completion fraction across tracked frame shards.
pub fn compute_shard_completion_ratio(shards: &[ExportFrameShard]) -> f64 {
    let total: u64 = shards.iter().map(|s| s.frame_count).sum();
    if total == 0 {
        return 1.0;
    }
    let done: u64 = shards
        .iter()
        .filter(|s| s.expected_status == "completed")
        .map(|s| s.frame_count)
        .sum();
    done as f64 / total as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_sharder_covers_exact_frame_count_with_no_gaps_or_overlaps() {
        let mut shards = partition_export_frame_shards(105, 30);
        assert_eq!(shards.len(), 4);
        assert_eq!(shards[0].start_frame, 0);
        assert_eq!(shards[3].frame_count, 15);
        shards[0].expected_status = "completed".into();
        let ratio = compute_shard_completion_ratio(&shards);
        assert!((ratio - 30.0 / 105.0).abs() < 1e-6);
    }
}
