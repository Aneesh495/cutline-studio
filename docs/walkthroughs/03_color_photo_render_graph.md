# Walkthrough 03: Color Pipeline, Non-Destructive Photo Stack, and GPU Render Graph

Compositing and still photo finishing operate in linear light with explicit color space tagging, bounded tile caching, and hardware GPU compute parity.

## Source Traceability

- Color matrices, EOTF/OETF, and CIEDE2000: [`crates/cs-color/src/matrices.rs`](../../crates/cs-color/src/matrices.rs), [`crates/cs-color/src/transfer.rs`](../../crates/cs-color/src/transfer.rs), [`crates/cs-color/src/metrics.rs`](../../crates/cs-color/src/metrics.rs)
- 3D tetrahedral `.cube` LUT evaluator and cooker: [`crates/cs-color/src/lut.rs`](../../crates/cs-color/src/lut.rs), [`crates/cs-color/src/gamut_compress.rs`](../../crates/cs-color/src/gamut_compress.rs)
- Photo non-destructive stack and tile invalidation: [`crates/cs-photo/src/pipeline.rs`](../../crates/cs-photo/src/pipeline.rs), [`crates/cs-photo/src/geometry.rs`](../../crates/cs-photo/src/geometry.rs)
- Lazy tiled render graph and bounded LRU cache: [`crates/cs-render/src/graph.rs`](../../crates/cs-render/src/graph.rs), [`crates/cs-render/src/cache.rs`](../../crates/cs-render/src/cache.rs)
- WebGPU WGSL shaders and CPU parity: [`crates/cs-render/src/gpu.rs`](../../crates/cs-render/src/gpu.rs), [`crates/cs-render/src/wgsl_color_kernels.rs`](../../crates/cs-render/src/wgsl_color_kernels.rs)

## Step-by-Step Pipeline

1. **Color Conversion and Premultiplication**: Source images are linearized via exact Rec.709, sRGB, PQ (ST 2084), or HLG transfer curves before Porter-Duff alpha-over compositing (`AlphaMode::Premultiplied`), avoiding dark halation edges on soft masks and titles.
2. **Photo Develop Stack**: `apply_photo_stack` executes exposure, Kelvin/tint white balance, tone curves (`SplineCurve`), homography perspective warp, local radial/gradient masks, and spot-healing patches non-destructively.
3. **Exact Tile Invalidation**: Modifying a localized mask computes intersected 256x256 tiles via `compute_affected_tiles`, evicting only affected keys inside `TileCache` while keeping unmodified regions warm.
4. **WGSL GPU vs CPU Equivalence**: `composite_frame_gpu_or_fallback` dispatches validated WGSL compute shaders via `wgpu` when an adapter is available and falls back seamlessly to the deterministic CPU compositor on headless runners (`DiagnosticCode::GpuFallbackUsed`).
