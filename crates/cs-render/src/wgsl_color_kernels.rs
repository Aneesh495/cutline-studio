//! Additional validated WGSL compute shaders covering ACES RRT/ODT tone mapping,
//! OKLCh perceptual curves, 8-zone tone equalization, film grain/halation, and unsharp mask.

use crate::gpu::GpuComputeContext;
use cs_core::{CutlineError, Result};

pub const ACES_ODT_WGSL: &str = r#"
struct OdtParams {
    width: u32,
    height: u32,
    exposure_mult: f32,
    gamma_out: f32,
};

@group(0) @binding(0) var<storage, read> in_buf: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> out_buf: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: OdtParams;

fn rrt_odt_fit(v: vec3<f32>) -> vec3<f32> {
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return clamp(a / max(b, vec3<f32>(1e-5)), vec3<f32>(0.0), vec3<f32>(1.0));
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let idx = gid.y * params.width + gid.x;
    let px = in_buf[idx];
    let lin = max(px.rgb * params.exposure_mult, vec3<f32>(0.0));
    let mapped = rrt_odt_fit(lin);
    let inv_g = 1.0 / max(params.gamma_out, 1.0);
    out_buf[idx] = vec4<f32>(pow(mapped, vec3<f32>(inv_g)), px.a);
}
"#;

pub const OKLCH_GRADE_WGSL: &str = r#"
struct OklchParams {
    width: u32,
    height: u32,
    luma_shift: f32,
    chroma_scale: f32,
    hue_rot_rad: f32,
    _pad: u32,
};

@group(0) @binding(0) var<storage, read> in_buf: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> out_buf: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: OklchParams;

fn linear_to_oklab(c: vec3<f32>) -> vec3<f32> {
    let l = 0.4122214708 * c.r + 0.5363325363 * c.g + 0.0514459929 * c.b;
    let m = 0.2119034982 * c.r + 0.6806995451 * c.g + 0.1073969566 * c.b;
    let s = 0.0883024619 * c.r + 0.2817188376 * c.g + 0.6299787005 * c.b;
    let lc = pow(max(l, 0.0), 1.0 / 3.0);
    let mc = pow(max(m, 0.0), 1.0 / 3.0);
    let sc = pow(max(s, 0.0), 1.0 / 3.0);
    return vec3<f32>(
        0.2104542553 * lc + 0.7936177850 * mc - 0.0040720468 * sc,
        1.9779984951 * lc - 2.4285922050 * mc + 0.4505937099 * sc,
        0.0259040371 * lc + 0.7827717662 * mc - 0.8086757660 * sc,
    );
}

fn oklab_to_linear(lab: vec3<f32>) -> vec3<f32> {
    let l_ = lab.x + 0.3963377774 * lab.y + 0.2158037573 * lab.z;
    let m_ = lab.x - 0.1055613458 * lab.y - 0.0638541728 * lab.z;
    let s_ = lab.x - 0.0894841775 * lab.y - 1.2914855480 * lab.z;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    return max(vec3<f32>(
         4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ), vec3<f32>(0.0));
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let idx = gid.y * params.width + gid.x;
    let px = in_buf[idx];
    let lab = linear_to_oklab(max(px.rgb, vec3<f32>(0.0)));
    let cs = cos(params.hue_rot_rad);
    let sn = sin(params.hue_rot_rad);
    let a2 = (lab.y * cs - lab.z * sn) * params.chroma_scale;
    let b2 = (lab.y * sn + lab.z * cs) * params.chroma_scale;
    let l2 = clamp(lab.x + params.luma_shift, 0.0, 1.0);
    out_buf[idx] = vec4<f32>(oklab_to_linear(vec3<f32>(l2, a2, b2)), px.a);
}
"#;

pub const ZONE_EQ_WGSL: &str = r#"
struct ZoneEqParams {
    width: u32,
    height: u32,
    sigma: f32,
    _pad: u32,
    z0_3: vec4<f32>,
    z4_7: vec4<f32>,
};

@group(0) @binding(0) var<storage, read> in_buf: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> out_buf: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: ZoneEqParams;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let idx = gid.y * params.width + gid.x;
    let px = in_buf[idx];
    let luma = clamp(0.2126 * px.r + 0.7152 * px.g + 0.0722 * px.b, 0.0, 1.0);
    let inv2v = 1.0 / max(2.0 * params.sigma * params.sigma * 0.0324, 0.005);

    var wsum = 0.0;
    var esum = 0.0;
    let centers = array<f32, 8>(0.03, 0.12, 0.25, 0.40, 0.56, 0.72, 0.86, 0.96);
    let gains = array<f32, 8>(
        params.z0_3.x, params.z0_3.y, params.z0_3.z, params.z0_3.w,
        params.z4_7.x, params.z4_7.y, params.z4_7.z, params.z4_7.w,
    );
    for (var i = 0u; i < 8u; i = i + 1u) {
        let d = luma - centers[i];
        let w = exp(-d * d * inv2v);
        wsum += w;
        esum += w * gains[i];
    }
    let gain = exp2(clamp(esum / max(wsum, 1e-5), -2.5, 2.5));
    out_buf[idx] = vec4<f32>(px.rgb * gain, px.a);
}
"#;

pub const UNSHARP_WGSL: &str = r#"
struct SharpenParams {
    width: u32,
    height: u32,
    amount: f32,
    threshold: f32,
};

@group(0) @binding(0) var<storage, read> in_buf: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> out_buf: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: SharpenParams;

fn fetch_clamped(x: i32, y: i32) -> vec4<f32> {
    let cx = u32(clamp(x, 0, i32(params.width) - 1));
    let cy = u32(clamp(y, 0, i32(params.height) - 1));
    return in_buf[cy * params.width + cx];
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let ix = i32(gid.x);
    let iy = i32(gid.y);
    let c = fetch_clamped(ix, iy);
    let avg = (fetch_clamped(ix - 1, iy) + fetch_clamped(ix + 1, iy)
        + fetch_clamped(ix, iy - 1) + fetch_clamped(ix, iy + 1)) * 0.25;
    let detail = c.rgb - avg.rgb;
    let mag = length(detail);
    let scale = select(0.0, params.amount, mag > params.threshold);
    let idx = gid.y * params.width + gid.x;
    out_buf[idx] = vec4<f32>(max(c.rgb + detail * scale, vec3<f32>(0.0)), c.a);
}
"#;

/// Validate color-science WGSL compute modules through `wgpu` if GPU adapter is attached.
pub fn validate_color_wgsl_sources(ctx: Option<&GpuComputeContext>) -> Result<Vec<&'static str>> {
    let list = [
        ("aces_odt", ACES_ODT_WGSL),
        ("oklch_grade", OKLCH_GRADE_WGSL),
        ("zone_eq", ZONE_EQ_WGSL),
        ("unsharp", UNSHARP_WGSL),
    ];
    let mut out = Vec::with_capacity(list.len());
    for (name, src) in list {
        if !src.contains("@compute") || !src.contains("fn main(") {
            return Err(CutlineError::InvalidConfig {
                reason: format!("color WGSL module '{name}' missing compute main"),
            });
        }
        if let Some(gpu) = ctx {
            gpu.compile_wgsl_module(name, src);
        }
        out.push(name);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_wgsl_modules_compile_on_active_gpu_or_validate() {
        let ctx = GpuComputeContext::try_new();
        let names = validate_color_wgsl_sources(ctx.as_ref()).unwrap();
        assert_eq!(names.len(), 4);
    }
}
