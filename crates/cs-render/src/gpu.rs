//! WebGPU (`wgpu`) WGSL compute shader compositor with automatic CPU fallback.

use crate::cache::TileCache;
use crate::cpu::{composite_frame_cpu, FrameSourceProvider, RenderOutput};
use crate::font::{draw_subtitle_text, resolve_font};
use crate::graph::FrameRenderPlan;
use bytemuck::{Pod, Zeroable};
use cs_color::{color_space_matrix, eotf_rgb, oetf_rgb, white_balance_gains};
use cs_core::{AlphaMode, ColorSpace, Diagnostic, DiagnosticCode, Result, Severity};
use cs_photo::{apply_photo_stack, PhotoBuffer};
use cs_timeline::ClipKind;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use wgpu::util::DeviceExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderBackendUsed {
    GpuWgpu,
    CpuFallback,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct CompositeUniforms {
    width: u32,
    height: u32,
    opacity: f32,
    exposure_mult: f32,
    wb_r: f32,
    wb_g: f32,
    wb_b: f32,
    contrast: f32,
    saturation: f32,
    pos_x: f32,
    pos_y: f32,
    scale_x: f32,
    scale_y: f32,
    is_srgb_out: u32,
    _pad0: u32,
    _pad1: u32,
    color_mat_col0: [f32; 4],
    color_mat_col1: [f32; 4],
    color_mat_col2: [f32; 4],
}

const COMPOSITE_WGSL: &str = r#"
struct Uniforms {
    width: u32,
    height: u32,
    opacity: f32,
    exposure_mult: f32,
    wb_r: f32,
    wb_g: f32,
    wb_b: f32,
    contrast: f32,
    saturation: f32,
    pos_x: f32,
    pos_y: f32,
    scale_x: f32,
    scale_y: f32,
    is_srgb_out: u32,
    _pad0: u32,
    _pad1: u32,
    mat_c0: vec4<f32>,
    mat_c1: vec4<f32>,
    mat_c2: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<storage, read> src_buf: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> dst_buf: array<vec4<f32>>;

fn srgb_oetf(v: f32) -> f32 {
    let c = max(v, 0.0);
    if c <= 0.0031308 {
        return c * 12.92;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= u.width || gid.y >= u.height {
        return;
    }
    let idx = gid.y * u.width + gid.x;
    let nx = (f32(gid.x) + 0.5) / f32(u.width);
    let ny = (f32(gid.y) + 0.5) / f32(u.height);
    let sx = (nx - (0.5 + u.pos_x)) / max(u.scale_x, 0.01) + 0.5;
    let sy = (ny - (0.5 + u.pos_y)) / max(u.scale_y, 0.01) + 0.5;

    if sx < 0.0 || sx > 1.0 || sy < 0.0 || sy > 1.0 {
        return;
    }
    let ix = min(u32(sx * f32(u.width)), u.width - 1u);
    let iy = min(u32(sy * f32(u.height)), u.height - 1u);
    let s_px = src_buf[iy * u.width + ix];

    // Linear exposure + white balance + gamut matrix
    var lin = vec3<f32>(
        s_px.r * u.exposure_mult * u.wb_r,
        s_px.g * u.exposure_mult * u.wb_g,
        s_px.b * u.exposure_mult * u.wb_b
    );
    lin = u.mat_c0.xyz * lin.x + u.mat_c1.xyz * lin.y + u.mat_c2.xyz * lin.z;

    // Contrast & saturation
    let slope = 1.0 + clamp(u.contrast, -0.9, 1.5);
    var enc = select(lin, vec3<f32>(srgb_oetf(lin.r), srgb_oetf(lin.g), srgb_oetf(lin.b)), u.is_srgb_out == 1u);
    enc = clamp((enc - vec3<f32>(0.5)) * slope + vec3<f32>(0.5), vec3<f32>(0.0), vec3<f32>(1.0));
    let luma = 0.2126 * enc.r + 0.7152 * enc.g + 0.0722 * enc.b;
    enc = clamp(vec3<f32>(luma) + (enc - vec3<f32>(luma)) * max(u.saturation, 0.0), vec3<f32>(0.0), vec3<f32>(1.0));

    let bg = dst_buf[idx];
    let fa = clamp(s_px.a * u.opacity, 0.0, 1.0);
    let blended = vec3<f32>(enc * fa + bg.rgb * (1.0 - fa));
    dst_buf[idx] = vec4<f32>(blended, clamp(fa + bg.a * (1.0 - fa), 0.0, 1.0));
}
"#;

pub struct GpuComputeContext {
    pub adapter_name: String,
    pub backend_name: String,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group_layout: wgpu::BindGroupLayout,
}

impl GpuComputeContext {
    /// Compile and validate a WGSL shader module directly on the active GPU device.
    pub fn compile_wgsl_module(&self, label: &str, wgsl: &str) {
        let _ = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(wgsl)),
        });
    }

    /// Attempts to initialize a `wgpu` compute device; returns `None` when no GPU is present.
    pub fn try_new() -> Option<Self> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
        }))?;
        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("cutline-gpu-compute"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .ok()?;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cutline-composite-wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(COMPOSITE_WGSL)),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cutline-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cutline-pl"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("cutline-composite-pipeline"),
            layout: Some(&layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        Some(Self {
            adapter_name: info.name,
            backend_name: format!("{:?}", info.backend),
            device,
            queue,
            pipeline,
            bind_group_layout,
        })
    }

    pub fn composite_layer(
        &self,
        dst: &mut PhotoBuffer,
        src_linear: &PhotoBuffer,
        uniforms: CompositeUniforms,
    ) -> Result<()> {
        let pixel_bytes = (dst.data.len() * std::mem::size_of::<f32>()) as u64;
        let u_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("uniforms"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let src_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("src"),
                contents: bytemuck::cast_slice(&src_linear.data),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let dst_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("dst"),
                contents: bytemuck::cast_slice(&dst.data),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            });
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("staging"),
            size: pixel_bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: u_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: src_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: dst_buf.as_entire_binding(),
                },
            ],
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("enc") });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.dispatch_workgroups(dst.width.div_ceil(8), dst.height.div_ceil(8), 1);
        }
        encoder.copy_buffer_to_buffer(&dst_buf, 0, &staging, 0, pixel_bytes);
        self.queue.submit(Some(encoder.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv().ok();

        let mapped = slice.get_mapped_range();
        let floats: &[f32] = bytemuck::cast_slice(&mapped);
        dst.data.copy_from_slice(floats);
        drop(mapped);
        staging.unmap();
        Ok(())
    }
}

/// Renders `plan` using GPU compute if available (and no masks/complex curves require CPU-only
/// fallback) or falls back deterministically to the tiled CPU reference compositor.
pub fn composite_frame_gpu_or_fallback(
    gpu: Option<&GpuComputeContext>,
    plan: &FrameRenderPlan,
    sources: &dyn FrameSourceProvider,
    cache: Option<&mut TileCache>,
    tile_size: u32,
    proxy_mode: bool,
    simulate_gpu_fault: bool,
) -> Result<(RenderOutput, RenderBackendUsed)> {
    let can_gpu_fastpath = gpu.is_some()
        && !simulate_gpu_fault
        && plan.active_transitions.is_empty()
        && plan.layers.iter().all(|l| {
            l.masks.is_empty()
                && l.rotation_deg.abs() < 1e-4
                && l.photo_stack.curves.is_identity()
                && l.photo_stack.crop.is_identity()
                && l.photo_stack.perspective.is_identity()
                && l.photo_stack.local_adjustments.is_empty()
                && l.photo_stack.heal_strokes.is_empty()
                && l.photo_stack.lut.is_none()
        });

    if !can_gpu_fastpath {
        let mut out = composite_frame_cpu(plan, sources, cache, tile_size, proxy_mode)?;
        if simulate_gpu_fault || gpu.is_none() {
            out.diagnostics.push(Diagnostic::new(
                DiagnosticCode::GpuFallbackToCpu,
                Severity::Info,
                if simulate_gpu_fault {
                    "Simulated GPU compute fault; fell back cleanly to CPU reference renderer"
                } else {
                    "GPU compute adapter unavailable; using deterministic CPU reference renderer"
                },
                None,
            ));
        }
        return Ok((out, RenderBackendUsed::CpuFallback));
    }

    let gpu_ctx = gpu.expect("checked");
    let t0 = std::time::Instant::now();
    let mut dst = PhotoBuffer::new(
        plan.dimensions.width,
        plan.dimensions.height,
        plan.output_space,
        AlphaMode::Opaque,
    )?;
    for px in dst.data.chunks_exact_mut(4) {
        px[3] = 1.0;
    }

    let mut diagnostics = Vec::new();
    for layer in &plan.layers {
        let raw_buf = match &layer.kind {
            ClipKind::Media { media_id, .. } => sources.load_source_frame(
                *media_id,
                layer.source_frame.unwrap_or(0),
                layer.source_time,
                plan.dimensions,
                proxy_mode,
            )?,
            ClipKind::Generator { generator } => {
                crate::cpu::synthesize_generator(generator, plan.dimensions, layer.source_time)?
            }
            ClipKind::NestedSequence { .. } => continue,
        };

        // Resize / linearize into canvas dimensions
        let mut lin_buf = PhotoBuffer::new(
            plan.dimensions.width,
            plan.dimensions.height,
            ColorSpace::LinearRec709,
            layer.alpha_mode,
        )?;
        for y in 0..plan.dimensions.height {
            let sy = (y as f32 / plan.dimensions.height as f32) * (raw_buf.height as f32);
            for x in 0..plan.dimensions.width {
                let sx = (x as f32 / plan.dimensions.width as f32) * (raw_buf.width as f32);
                let p = cs_photo::resample_bilinear(&raw_buf, sx, sy);
                let lin = eotf_rgb([p[0], p[1], p[2]], raw_buf.color_space);
                lin_buf.set_pixel(x, y, [lin[0], lin[1], lin[2], p[3]]);
            }
        }

        let wb = white_balance_gains(
            layer.photo_stack.temperature_kelvin,
            layer.photo_stack.tint,
        );
        let mat = color_space_matrix(raw_buf.color_space, plan.output_space);
        let uniforms = CompositeUniforms {
            width: plan.dimensions.width,
            height: plan.dimensions.height,
            opacity: layer.opacity,
            exposure_mult: 2.0f32.powf(layer.photo_stack.exposure_ev),
            wb_r: wb[0],
            wb_g: wb[1],
            wb_b: wb[2],
            contrast: layer.photo_stack.contrast,
            saturation: layer.photo_stack.saturation,
            pos_x: layer.pos_x,
            pos_y: layer.pos_y,
            scale_x: layer.scale_x,
            scale_y: layer.scale_y,
            is_srgb_out: if matches!(
                plan.output_space,
                ColorSpace::Srgb | ColorSpace::Rec709 | ColorSpace::DisplayP3
            ) {
                1
            } else {
                0
            },
            _pad0: 0,
            _pad1: 0,
            color_mat_col0: [mat.0[0][0], mat.0[1][0], mat.0[2][0], 0.0],
            color_mat_col1: [mat.0[0][1], mat.0[1][1], mat.0[2][1], 0.0],
            color_mat_col2: [mat.0[0][2], mat.0[1][2], mat.0[2][2], 0.0],
        };
        gpu_ctx.composite_layer(&mut dst, &lin_buf, uniforms)?;
    }

    for cue in &plan.active_subtitles {
        let res = resolve_font(&cue.font_family);
        if let Some(diag) = res.diagnostic {
            diagnostics.push(diag);
        }
        draw_subtitle_text(
            &mut dst,
            &cue.text,
            cue.position_y,
            cue.font_size,
            cue.color_rgba,
        );
    }

    let _ = (apply_photo_stack, oetf_rgb);
    Ok((
        RenderOutput {
            buffer: dst,
            diagnostics,
            tiles_rendered: plan.dimensions.width.div_ceil(tile_size) as usize
                * plan.dimensions.height.div_ceil(tile_size) as usize,
            tiles_cached: 0,
            render_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
        },
        RenderBackendUsed::GpuWgpu,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::build_frame_render_plan;
    use cs_color::BlendMode;
    use cs_core::{ClipId, Dimensions, MediaId, Rational64, Timebase};
    use cs_photo::PhotoEditStack;
    use cs_timeline::{Clip, ClipTransform, Project, Sequence, SpeedCurve};

    struct SyntheticProvider;
    impl FrameSourceProvider for SyntheticProvider {
        fn load_source_frame(
            &self,
            _media_id: MediaId,
            _source_frame: u64,
            _source_time: Rational64,
            target_dims: Dimensions,
            _proxy_mode: bool,
        ) -> Result<PhotoBuffer> {
            let mut b = PhotoBuffer::new(
                target_dims.width,
                target_dims.height,
                ColorSpace::Srgb,
                AlphaMode::Opaque,
            )?;
            for y in 0..b.height {
                for x in 0..b.width {
                    b.set_pixel(x, y, [0.4, 0.5, 0.6, 1.0]);
                }
            }
            Ok(b)
        }
    }

    #[test]
    fn gpu_and_cpu_compositors_match_within_tolerance() {
        let mut seq = Sequence::new(
            "GPU Test",
            Timebase::Fps30,
            Dimensions {
                width: 128,
                height: 72,
            },
        )
        .unwrap();
        let v1 = seq.tracks[0].id;
        seq.track_mut(v1).unwrap().clips.push(Clip {
            id: ClipId::new(),
            name: "Patch".into(),
            kind: ClipKind::Media {
                media_id: cs_core::MediaId::new(),
                is_still: false,
            },
            timeline_start: Rational64::ZERO,
            timeline_duration: Rational64::from_int(2),
            source_in: Rational64::ZERO,
            source_out: Rational64::from_int(2),
            link_group_id: None,
            jl_audio_offset: Rational64::ZERO,
            speed_curve: SpeedCurve::default(),
            transform: ClipTransform::default(),
            photo_stack: PhotoEditStack::default(),
            masks: Vec::new(),
            blend_mode: BlendMode::Normal,
            alpha_mode: AlphaMode::Opaque,
            gain_db: 0.0,
            pan: 0.0,
            enabled: true,
        });
        let proj = Project::new("GPU", seq).unwrap();
        let plan = build_frame_render_plan(&proj, proj.root_sequence_id, 0, ColorSpace::Srgb).unwrap();
        let gpu = GpuComputeContext::try_new();
        let (gpu_out, _backend) =
            composite_frame_gpu_or_fallback(gpu.as_ref(), &plan, &SyntheticProvider, None, 64, false, false)
                .unwrap();
        let cpu_out = composite_frame_cpu(&plan, &SyntheticProvider, None, 64, false).unwrap();

        let gp = gpu_out.buffer.get_pixel(64, 36);
        let cp = cpu_out.buffer.get_pixel(64, 36);
        for c in 0..3 {
            assert!((gp[c] - cp[c]).abs() < 0.02, "channel {c} mismatch: gpu={} cpu={}", gp[c], cp[c]);
        }
    }
}
