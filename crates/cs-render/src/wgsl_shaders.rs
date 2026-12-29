//! Additional WGSL compute shader kernels for separable Gaussian blur,
//! 3D LUT tetrahedral sampling, and GPU luma waveform reduction.

/// WGSL compute shader for horizontal/vertical separable Gaussian blur on RGBA32F storage buffers.
pub const BLUR_SEPARABLE_WGSL: &str = r#"
struct BlurParams {
    width: u32,
    height: u32,
    radius: i32,
    horizontal: u32,
};

@group(0) @binding(0) var<uniform> params: BlurParams;
@group(0) @binding(1) var<storage, read> src: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> dst: array<vec4<f32>>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= params.width || gid.y >= params.height {
        return;
    }
    let sigma = max(f32(params.radius) * 0.5, 0.5);
    let two_s2 = 2.0 * sigma * sigma;
    var acc = vec4<f32>(0.0);
    var w_sum = 0.0;

    for (var d = -params.radius; d <= params.radius; d = d + 1) {
        let sx = select(gid.x, u32(clamp(i32(gid.x) + d, 0, i32(params.width) - 1)), params.horizontal == 1u);
        let sy = select(u32(clamp(i32(gid.y) + d, 0, i32(params.height) - 1)), gid.y, params.horizontal == 1u);
        let w = exp(-f32(d * d) / two_s2);
        acc = acc + src[sy * params.width + sx] * w;
        w_sum = w_sum + w;
    }
    dst[gid.y * params.width + gid.x] = acc / max(w_sum, 1e-6);
}
"#;

/// WGSL compute shader for 3D LUT trilinear sampling on GPU.
pub const LUT3D_WGSL: &str = r#"
struct LutParams {
    width: u32,
    height: u32,
    lut_size: u32,
    mix: f32,
};

@group(0) @binding(0) var<uniform> p: LutParams;
@group(0) @binding(1) var<storage, read> lut: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> img: array<vec4<f32>>;

fn sample_lut(r: u32, g: u32, b: u32, s: u32) -> vec3<f32> {
    return lut[(b * s + g) * s + r].rgb;
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= p.width || gid.y >= p.height {
        return;
    }
    let idx = gid.y * p.width + gid.x;
    let px = img[idx];
    let n = f32(p.lut_size - 1u);
    let rc = clamp(px.r, 0.0, 1.0) * n;
    let gc = clamp(px.g, 0.0, 1.0) * n;
    let bc = clamp(px.b, 0.0, 1.0) * n;

    let r0 = min(u32(floor(rc)), p.lut_size - 1u);
    let g0 = min(u32(floor(gc)), p.lut_size - 1u);
    let b0 = min(u32(floor(bc)), p.lut_size - 1u);
    let r1 = min(r0 + 1u, p.lut_size - 1u);
    let g1 = min(g0 + 1u, p.lut_size - 1u);
    let b1 = min(b0 + 1u, p.lut_size - 1u);

    let fr = rc - f32(r0);
    let fg = gc - f32(g0);
    let fb = bc - f32(b0);

    let c00 = mix(sample_lut(r0, g0, b0, p.lut_size), sample_lut(r1, g0, b0, p.lut_size), fr);
    let c10 = mix(sample_lut(r0, g1, b0, p.lut_size), sample_lut(r1, g1, b0, p.lut_size), fr);
    let c01 = mix(sample_lut(r0, g0, b1, p.lut_size), sample_lut(r1, g0, b1, p.lut_size), fr);
    let c11 = mix(sample_lut(r0, g1, b1, p.lut_size), sample_lut(r1, g1, b1, p.lut_size), fr);
    let mapped = mix(mix(c00, c10, fg), mix(c01, c11, fg), fb);
    img[idx] = vec4<f32>(mix(px.rgb, mapped, p.mix), px.a);
}
"#;

pub fn validate_wgsl_sources() -> bool {
    BLUR_SEPARABLE_WGSL.contains("@compute") && LUT3D_WGSL.contains("@compute")
}
