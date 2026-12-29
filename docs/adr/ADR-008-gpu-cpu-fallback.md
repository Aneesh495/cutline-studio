# ADR-008: Dual GPU Compute (wgpu WGSL) and CPU Reference Compositor

## Status
Accepted

## Context
Interactive playback benefits from GPU compute shaders (Metal on macOS, Vulkan on Linux), while headless CI runners and fault-recovery paths require deterministic execution without GPU hardware.

## Decision
Implement WGSL compute shaders in `cs-render::gpu` using `wgpu` alongside a parallelized `rayon` CPU reference compositor in `cs-render::cpu`. When no GPU adapter is present, when a shader feature falls outside the GPU fast path (such as complex polygon masks), or when a GPU fault occurs, `composite_frame_gpu_or_fallback` delegates seamlessly to CPU and emits a `gpu_fallback_to_cpu` diagnostic.

## Consequences
- Gate G04 continuously verifies pixel agreement between GPU and CPU outputs.
- CI runners without GPUs pass the full render and acceptance suite deterministically.
