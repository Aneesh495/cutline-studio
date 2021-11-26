//! Adaptive lookahead frame prefetch planner along active playback shuttle velocity.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrefetchSchedule {
    pub current_frame: u64,
    pub shuttle_rate: i32,
    pub queued_frames: Vec<u64>,
    pub budget_tiles: usize,
}

/// Compute ordered frame indices to pre-warm into `TileCache` along playback direction.
pub fn compute_prefetch_schedule(
    current_frame: u64,
    shuttle_rate: i32,
    lookahead_steps: usize,
    total_sequence_frames: u64,
    tiles_per_frame: usize,
    max_cache_tiles: usize,
) -> PrefetchSchedule {
    let dir = if shuttle_rate >= 0 { 1i64 } else { -1i64 };
    let stride = shuttle_rate.abs().max(1) as i64;
    let max_f = total_sequence_frames.saturating_sub(1) as i64;
    let safe_steps = lookahead_steps
        .min(max_cache_tiles / tiles_per_frame.max(1))
        .max(1);

    let mut queued = Vec::with_capacity(safe_steps);
    for step in 1..=safe_steps as i64 {
        let f = current_frame as i64 + dir * stride * step;
        if f >= 0 && f <= max_f {
            queued.push(f as u64);
        }
    }

    PrefetchSchedule {
        current_frame,
        shuttle_rate,
        budget_tiles: queued.len() * tiles_per_frame.max(1),
        queued_frames: queued,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_shuttle_schedules_preceding_frames_within_budget() {
        let sched = compute_prefetch_schedule(50, -2, 8, 120, 4, 20);
        assert_eq!(sched.queued_frames, vec![48, 46, 44, 42, 40]);
    }
}
