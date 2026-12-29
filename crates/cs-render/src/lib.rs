//! Lazy tiled/layer render graph, bounded LRU tile cache with exact invalidation,
//! GPU compute compositor (`wgpu` WGSL), CPU reference compositor, scopes, and font fallback.

pub mod audio_dsp;
pub mod cache;
pub mod cache_policy;
pub mod cpu;
pub mod deinterlace;
pub mod font;
pub mod gpu;
pub mod graph;
pub mod hdr_overlay;
pub mod lut_gpu_bridge;
pub mod matte_feather;
pub mod optical_flow;
pub mod particle_gen;
pub mod profiler;
pub mod scope_parade;
pub mod scopes;
pub mod scopes_pro;
pub mod scopes_vector_parade;
pub mod split_compare;
pub mod transitions;
pub mod vector_shapes_ext;
pub mod vector_title;
pub mod vector_title_ext;
pub mod wgsl_color_kernels;
pub mod wgsl_effects_kernels;
pub mod wgsl_kernels_ext;
pub mod wgsl_shaders;

pub use audio_dsp::{apply_compressor, measure_bs1770_lufs, BiquadFilter};
pub use cache::{CacheLevel, CacheStats, TileCache, TileCoord, TileKey};
pub use cache_policy::{compute_prefetch_schedule, PrefetchSchedule};
pub use cpu::{composite_frame_cpu, FrameSourceProvider, RenderOutput};
pub use deinterlace::{deinterlace_frame, DeinterlaceMode, FieldDominance};
pub use font::{draw_subtitle_text, resolve_font, FontResolution};
pub use gpu::{composite_frame_gpu_or_fallback, GpuComputeContext, RenderBackendUsed};
pub use graph::{
    build_frame_render_plan, compute_dirty_tiles_for_clip_edit, FrameRenderPlan, LayerOp,
    TransitionOp,
};
pub use hdr_overlay::{overlay_highlight_zebras, ZebraConfig};
pub use lut_gpu_bridge::PackedGpuLut3D;
pub use matte_feather::{refine_alpha_matte, unpremultiply_buffer, MatteRefineParams};
pub use optical_flow::{estimate_block_motion, interpolate_frame_optical_flow, MotionVector};
pub use particle_gen::{generate_calibration_slate, generate_smpte_rp219_bars};
pub use profiler::{export_render_plan_dot, summarize_render_timings, RenderTelemetrySummary};
pub use scope_parade::{
    render_cie_diagram_image, render_luma_waveform_image, render_rgb_parade_image,
    render_vectorscope_image, ScopeRenderConfig,
};
pub use scopes::{compute_scopes, ScopesReport};
pub use scopes_pro::{
    analyze_cie_gamut, render_false_color_ire, render_focus_peaking, GamutReport,
};
pub use scopes_vector_parade::{inspect_broadcast_safety, BroadcastSafetyReport};
pub use split_compare::{render_comparison_view, CompareViewMode};
pub use transitions::evaluate_transition_frame;
pub use vector_shapes_ext::{overlay_safe_area_guides, overlay_timecode_hud, OverlayGuideStyle};
pub use vector_title::{
    draw_lower_third_card, draw_rounded_rect, eval_cubic_bezier_2d, fill_linear_gradient,
    LinearGradientSpec, RoundedRectSpec,
};
pub use vector_title_ext::{
    render_animated_lower_third, render_progress_bar_overlay, AnimatedLowerThirdSpec,
};
pub use wgsl_color_kernels::validate_color_wgsl_sources;
pub use wgsl_effects_kernels::validate_fx_wgsl_sources;
pub use wgsl_kernels_ext::{
    validate_extended_wgsl_sources, GpuBlendUniforms, GpuChromaKeyUniforms, GpuHistogramParams,
};
pub use wgsl_shaders::{validate_wgsl_sources, BLUR_SEPARABLE_WGSL, LUT3D_WGSL};
