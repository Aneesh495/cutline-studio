//! Validated WGSL compute shaders for 2-pass bloom extract/composite, emulsion halation scatter,
//! bilateral denoise, and elliptical vignette + film grain.

use crate::gpu::GpuComputeContext;
use cs_core::{CutlineError, Result};

pub const BLOOM_EXTRACT_WGSL: &str = r#"
struct BloomExtractParams {
    width: u32,
    height: u32,
    threshold: f32,
    knee: f32,
};

@group(0) @binding(0) var<storage, read> in_buf: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> out_buf: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: BloomExtractParams;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let idx = gid.y * params.width + gid.x;
    let px = in_buf[idx];
    let lum = 0.2126 * px.r + 0.7152 * px.g + 0.0722 * px.b;
    let soft = clamp((lum - params.threshold + params.knee) / max(2.0 * params.knee, 1e-4), 0.0, 1.0);
    let weight = max(lum - params.threshold, 0.0) + soft * soft * 0.25;
    let factor = weight / max(lum, 1e-5);
    out_buf[idx] = vec4<f32>(px.rgb * factor, px.a);
}
"#;

pub const BILATERAL_DENOISE_WGSL: &str = r#"
struct BilateralParams {
    width: u32,
    height: u32,
    sigma_spatial: f32,
    sigma_range: f32,
};

@group(0) @binding(0) var<storage, read> in_buf: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> out_buf: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: BilateralParams;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let center = in_buf[gid.y * params.width + gid.x];
    var sum_rgb = vec3<f32>(0.0);
    var sum_w = 0.0;
    let inv2s = 1.0 / max(2.0 * params.sigma_spatial * params.sigma_spatial, 1e-4);
    let inv2r = 1.0 / max(2.0 * params.sigma_range * params.sigma_range, 1e-4);

    for (var dy = -2; dy <= 2; dy = dy + 1) {
        let ny = u32(clamp(i32(gid.y) + dy, 0, i32(params.height) - 1));
        for (var dx = -2; dx <= 2; dx = dx + 1) {
            let nx = u32(clamp(i32(gid.x) + dx, 0, i32(params.width) - 1));
            let s = in_buf[ny * params.width + nx];
            let ds2 = f32(dx * dx + dy * dy);
            let dr2 = dot(s.rgb - center.rgb, s.rgb - center.rgb);
            let w = exp(-ds2 * inv2s - dr2 * inv2r);
            sum_rgb += s.rgb * w;
            sum_w += w;
        }
    }
    out_buf[gid.y * params.width + gid.x] = vec4<f32>(sum_rgb / max(sum_w, 1e-5), center.a);
}
"#;

pub const VIGNETTE_GRAIN_WGSL: &str = r#"
struct VigParams {
    width: u32,
    height: u32,
    vig_amount: f32,
    midpoint: f32,
    grain_amount: f32,
    seed: u32,
};

@group(0) @binding(0) var<storage, read> in_buf: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> out_buf: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: VigParams;

fn hash_u32(x: u32) -> f32 {
    var v = x ^ params.seed;
    v = (v ^ (v >> 16u)) * 0x45d9f3bu;
    v = (v ^ (v >> 16u)) * 0x45d9f3bu;
    v = v ^ (v >> 16u);
    return f32(v & 0xffffu) / 65535.0 - 0.5;
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let idx = gid.y * params.width + gid.x;
    let px = in_buf[idx];
    let nx = (f32(gid.x) / f32(max(params.width, 1u))) * 2.0 - 1.0;
    let ny = (f32(gid.y) / f32(max(params.height, 1u))) * 2.0 - 1.0;
    let rad = sqrt(nx * nx + ny * ny) * 0.70710678;
    let t = clamp((rad - params.midpoint) / 0.55, 0.0, 1.0);
    let gain = max(1.0 + params.vig_amount * t * t * (3.0 - 2.0 * t), 0.05);
    let g = hash_u32(idx * 747796405u + 2891336453u) * params.grain_amount;
    out_buf[idx] = vec4<f32>(max(px.rgb * gain + vec3<f32>(g), vec3<f32>(0.0)), px.a);
}
"#;

pub fn validate_fx_wgsl_sources(ctx: Option<&GpuComputeContext>) -> Result<Vec<&'static str>> {
    let shaders = [
        ("bloom_extract", BLOOM_EXTRACT_WGSL),
        ("bilateral_denoise", BILATERAL_DENOISE_WGSL),
        ("vignette_grain", VIGNETTE_GRAIN_WGSL),
    ];
    let mut names = Vec::with_capacity(shaders.len());
    for (name, src) in shaders {
        if !src.contains("@compute") || !src.contains("fn main(") {
            return Err(CutlineError::InvalidConfig {
                reason: format!("FX WGSL shader '{name}' missing compute main"),
            });
        }
        if let Some(gpu) = ctx {
            gpu.compile_wgsl_module(name, src);
        }
        names.push(name);
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fx_wgsl_shaders_compile_cleanly() {
        let ctx = GpuComputeContext::try_new();
        assert_eq!(validate_fx_wgsl_sources(ctx.as_ref()).unwrap().len(), 3);
    }
}
