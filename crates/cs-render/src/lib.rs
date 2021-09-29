//! Lazy tiled/layer render graph, bounded LRU tile cache with exact invalidation,
//! GPU compute compositor (`wgpu` WGSL), CPU reference compositor, scopes, and font fallback.

pub mod audio_dsp;
pub mod cache;
pub mod cpu;
pub mod font;
pub mod gpu;
pub mod graph;
pub mod optical_flow;
pub mod profiler;
pub mod scopes;
pub mod scopes_pro;
pub mod transitions;
pub mod wgsl_shaders;

pub use audio_dsp::{apply_compressor, measure_bs1770_lufs, BiquadFilter};
pub use cache::{CacheLevel, CacheStats, TileCache, TileCoord, TileKey};
pub use cpu::{composite_frame_cpu, FrameSourceProvider, RenderOutput};
pub use font::{draw_subtitle_text, resolve_font, FontResolution};
pub use gpu::{composite_frame_gpu_or_fallback, GpuComputeContext, RenderBackendUsed};
pub use graph::{
    build_frame_render_plan, compute_dirty_tiles_for_clip_edit, FrameRenderPlan, LayerOp,
    TransitionOp,
};
pub use optical_flow::{estimate_block_motion, interpolate_frame_optical_flow, MotionVector};
pub use profiler::{export_render_plan_dot, summarize_render_timings, RenderTelemetrySummary};
pub use scopes::{compute_scopes, ScopesReport};
pub use scopes_pro::{
    analyze_cie_gamut, render_false_color_ire, render_focus_peaking, GamutReport,
};
pub use transitions::evaluate_transition_frame;
pub use wgsl_shaders::{validate_wgsl_sources, BLUR_SEPARABLE_WGSL, LUT3D_WGSL};
