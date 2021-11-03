//! CLI `benchmark` subcommand measuring CPU vs. GPU frame compositing throughput,
//! 3D LUT pack/evaluate throughput, and optical bloom latency.

use cs_color::{generate_builtin_lut, BuiltinLutPreset};
use cs_core::{AlphaMode, ColorSpace, Result};
use cs_effects::{apply_optical_bloom, BloomParams};
use cs_media::MediaSourceProvider;
use cs_photo::PhotoBuffer;
use cs_render::{
    build_frame_render_plan, composite_frame_gpu_or_fallback, GpuComputeContext, PackedGpuLut3D,
    TileCache,
};
use cs_undo::load_project;
use std::path::Path;
use std::time::Instant;

pub fn run_benchmark(project_path: &Path, frames: u32) -> Result<()> {
    let proj = load_project(project_path)?;
    let gpu = GpuComputeContext::try_new();
    let seq = proj.root_sequence()?;
    let sources = MediaSourceProvider::from_project(&proj);
    let mut cache = TileCache::new(64);
    let tile_size = proj.budget.tile_size;

    let t0 = Instant::now();
    let count = frames.max(5);
    let mut backend_used = String::new();
    for f in 0..count {
        let plan = build_frame_render_plan(&proj, seq.id, f as u64, ColorSpace::Srgb)?;
        let (_out, backend) = composite_frame_gpu_or_fallback(
            gpu.as_ref(),
            &plan,
            &sources,
            Some(&mut cache),
            tile_size,
            false,
            false,
        )?;
        backend_used = format!("{backend:?}");
    }
    let render_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let synth = PhotoBuffer::new_filled(640, 360, [0.4, 0.5, 0.6, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
    let lut = generate_builtin_lut(BuiltinLutPreset::Kodak2383Print, 17)?;
    let packed = PackedGpuLut3D::from_cube_lut(&lut)?;
    let t_lut = Instant::now();
    let graded = packed.apply_to_buffer(&synth, 0.85);
    let lut_ms = t_lut.elapsed().as_secs_f64() * 1000.0;

    let t_bloom = Instant::now();
    let _bloomed = apply_optical_bloom(&graded, BloomParams::default());
    let bloom_ms = t_bloom.elapsed().as_secs_f64() * 1000.0;

    let report = serde_json::json!({
        "frames_benchmarked": count,
        "compositor_backend": backend_used,
        "total_compositor_ms": render_ms,
        "avg_frame_ms": render_ms / count as f64,
        "lut_3d_640x360_ms": lut_ms,
        "optical_bloom_640x360_ms": bloom_ms,
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
