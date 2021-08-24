//! Render graph telemetry, frame pacing statistics, and Graphviz DOT plan exporter.

use crate::graph::FrameRenderPlan;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RenderTelemetrySummary {
    pub frames_rendered: usize,
    pub total_tiles_rendered: usize,
    pub total_tiles_cached: usize,
    pub mean_frame_ms: f64,
    pub p95_frame_ms: f64,
    pub cache_hit_ratio: f64,
}

pub fn summarize_render_timings(
    times_ms: &[f64],
    tiles_rendered: usize,
    tiles_cached: usize,
) -> RenderTelemetrySummary {
    if times_ms.is_empty() {
        return RenderTelemetrySummary::default();
    }
    let mut sorted = times_ms.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mean = sorted.iter().sum::<f64>() / (sorted.len() as f64);
    let idx = (((sorted.len() as f64) * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(sorted.len() - 1);
    let total_tiles = tiles_rendered + tiles_cached;
    RenderTelemetrySummary {
        frames_rendered: sorted.len(),
        total_tiles_rendered: tiles_rendered,
        total_tiles_cached: tiles_cached,
        mean_frame_ms: mean,
        p95_frame_ms: sorted[idx],
        cache_hit_ratio: if total_tiles > 0 {
            (tiles_cached as f64) / (total_tiles as f64)
        } else {
            0.0
        },
    }
}

/// Exports a `FrameRenderPlan` DAG as a Graphviz DOT string for inspection.
pub fn export_render_plan_dot(plan: &FrameRenderPlan) -> String {
    let mut dot = String::from("digraph RenderPlan {\n  rankdir=LR;\n  node [shape=box, fontname=\"Helvetica\"];\n");
    dot.push_str(&format!(
        "  out [label=\"Output Frame {}\\n{}x{} {:?}\"];\n",
        plan.frame_index, plan.dimensions.width, plan.dimensions.height, plan.output_space
    ));
    for (i, layer) in plan.layers.iter().enumerate() {
        dot.push_str(&format!(
            "  l{i} [label=\"Layer {i} (Track {})\\nBlend {:?} Opacity {:.2}\"];\n",
            layer.track_index, layer.blend_mode, layer.opacity
        ));
        dot.push_str(&format!("  l{i} -> out;\n"));
    }
    for (j, sub) in plan.active_subtitles.iter().enumerate() {
        dot.push_str(&format!("  s{j} [label=\"Subtitle: {}\"];\n", sub.text));
        dot.push_str(&format!("  s{j} -> out;\n"));
    }
    dot.push_str("}\n");
    dot
}
