//! Parallelized CPU tiled reference compositor for Cutline Studio.

use crate::cache::{CacheLevel, TileCache, TileCoord, TileKey};
use crate::font::{draw_subtitle_text, resolve_font};
use crate::graph::{FrameRenderPlan, LayerOp};
use cs_color::{
    blend_pixel, color_space_matrix, eotf_rgb, oetf_rgb, premultiply, tone_map_rgb, ToneMapper,
};
use cs_core::{AlphaMode, ColorSpace, Diagnostic, Dimensions, MediaId, Rational64, Result};
use cs_photo::{apply_photo_stack, resample_bilinear, PhotoBuffer};
use cs_timeline::{evaluate_clip_mask, ClipKind, GeneratorKind};
use rayon::prelude::*;

/// Trait decoupling frame decoding/synthesis from the compositor graph.
pub trait FrameSourceProvider: Send + Sync {
    fn load_source_frame(
        &self,
        media_id: MediaId,
        source_frame: u64,
        source_time: Rational64,
        target_dims: Dimensions,
        proxy_mode: bool,
    ) -> Result<PhotoBuffer>;
}

#[derive(Debug, Clone)]
pub struct RenderOutput {
    pub buffer: PhotoBuffer,
    pub diagnostics: Vec<Diagnostic>,
    pub tiles_rendered: usize,
    pub tiles_cached: usize,
    pub render_time_ms: f64,
}

/// Composites a full frame on CPU using tiled evaluation and optional `TileCache`.
pub fn composite_frame_cpu(
    plan: &FrameRenderPlan,
    sources: &dyn FrameSourceProvider,
    cache: Option<&mut TileCache>,
    tile_size: u32,
    proxy_mode: bool,
) -> Result<RenderOutput> {
    let t0 = std::time::Instant::now();
    let w = plan.dimensions.width;
    let h = plan.dimensions.height;
    let mut diagnostics = Vec::new();

    // Prepare graded layer buffers in working linear space
    let mut prepared_layers: Vec<(&LayerOp, PhotoBuffer)> = Vec::with_capacity(plan.layers.len());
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
                synthesize_generator(generator, plan.dimensions, layer.source_time)?
            }
            ClipKind::NestedSequence { .. } => continue,
        };

        let graded = apply_photo_stack(&raw_buf, &layer.photo_stack, !proxy_mode)?;
        prepared_layers.push((layer, graded));
    }

    let cols = w.div_ceil(tile_size);
    let rows = h.div_ceil(tile_size);
    let level = if proxy_mode {
        CacheLevel::PreviewHalf
    } else {
        CacheLevel::MasterFull
    };

    let mut tiles_rendered = 0usize;
    let mut tiles_cached = 0usize;
    let mut out_buf = PhotoBuffer::new(w, h, plan.output_space, AlphaMode::Opaque)?;

    // Check cache per tile or render tiles in parallel
    let mut uncached_coords = Vec::new();
    let mut cache_opt = cache;
    for ty in 0..rows {
        for tx in 0..cols {
            let coord = TileCoord { tx, ty, tile_size };
            let key = TileKey {
                sequence_id: plan.sequence_id,
                frame_index: plan.frame_index,
                coord,
                level,
                graph_hash: plan.graph_hash.clone(),
            };
            if let Some(ref mut c) = cache_opt {
                if let Some(tile) = c.get(&key) {
                    blit_tile(&mut out_buf, tile, tx * tile_size, ty * tile_size);
                    tiles_cached += 1;
                    continue;
                }
            }
            uncached_coords.push((tx, ty, key));
        }
    }

    let rendered_tiles: Vec<(u32, u32, TileKey, PhotoBuffer)> = uncached_coords
        .into_par_iter()
        .map(|(tx, ty, key)| {
            let tile = render_tile_cpu(plan, &prepared_layers, tx, ty, tile_size);
            (tx, ty, key, tile)
        })
        .collect();

    for (tx, ty, key, tile) in rendered_tiles {
        blit_tile(&mut out_buf, &tile, tx * tile_size, ty * tile_size);
        if let Some(ref mut c) = cache_opt {
            c.insert(key, tile);
        }
        tiles_rendered += 1;
    }

    // Burn in subtitles with deterministic font resolution & missing-font warning
    for cue in &plan.active_subtitles {
        let res = resolve_font(&cue.font_family);
        if let Some(diag) = res.diagnostic {
            diagnostics.push(diag);
        }
        draw_subtitle_text(
            &mut out_buf,
            &cue.text,
            cue.position_y,
            cue.font_size,
            cue.color_rgba,
        );
    }

    Ok(RenderOutput {
        buffer: out_buf,
        diagnostics,
        tiles_rendered,
        tiles_cached,
        render_time_ms: t0.elapsed().as_secs_f64() * 1000.0,
    })
}

fn render_tile_cpu(
    plan: &FrameRenderPlan,
    layers: &[(&LayerOp, PhotoBuffer)],
    tx: u32,
    ty: u32,
    tile_size: u32,
) -> PhotoBuffer {
    let x0 = tx * tile_size;
    let y0 = ty * tile_size;
    let tw = tile_size.min(plan.dimensions.width.saturating_sub(x0)).max(1);
    let th = tile_size.min(plan.dimensions.height.saturating_sub(y0)).max(1);
    let mut tile =
        PhotoBuffer::new(tw, th, plan.output_space, AlphaMode::Opaque).expect("valid tile");

    let fw = plan.dimensions.width as f32;
    let fh = plan.dimensions.height as f32;
    let odt_mat = color_space_matrix(plan.working_space, plan.output_space);

    for ly in 0..th {
        let py = y0 + ly;
        let ny = (py as f32 + 0.5) / fh;
        for lx in 0..tw {
            let px = x0 + lx;
            let nx = (px as f32 + 0.5) / fw;
            let mut accum = [0.0f32, 0.0f32, 0.0f32, 1.0f32];

            for (layer, buf) in layers {
                // Inverse transform around normalized canvas center (0.5, 0.5)
                let dx = nx - (0.5 + layer.pos_x);
                let dy = ny - (0.5 + layer.pos_y);
                let rad = (-layer.rotation_deg).to_radians();
                let rx = dx * rad.cos() - dy * rad.sin();
                let ry = dx * rad.sin() + dy * rad.cos();
                let sx = rx / layer.scale_x.max(0.01) + 0.5;
                let sy = ry / layer.scale_y.max(0.01) + 0.5;
                if !(0.0..=1.0).contains(&sx) || !(0.0..=1.0).contains(&sy) {
                    continue;
                }

                let raw = resample_bilinear(
                    buf,
                    sx * (buf.width as f32) - 0.5,
                    sy * (buf.height as f32) - 0.5,
                );
                let lin = eotf_rgb([raw[0], raw[1], raw[2]], buf.color_space);
                let idt = color_space_matrix(buf.color_space, plan.working_space);
                let work_rgb = idt.mul_vec(lin);

                let mut mask_cov = 1.0f32;
                for m in &layer.masks {
                    mask_cov *= evaluate_clip_mask(m, nx, ny);
                }

                let mut layer_op = layer.opacity * mask_cov;
                // Apply transition envelope if this clip participates
                for tr in &plan.active_transitions {
                    if tr.from_clip == layer.clip_id {
                        layer_op *= 1.0 - tr.progress;
                    } else if tr.to_clip == layer.clip_id {
                        layer_op *= tr.progress;
                    }
                }

                let fg = premultiply(
                    [work_rgb[0], work_rgb[1], work_rgb[2], raw[3]],
                    layer.alpha_mode,
                );
                accum = blend_pixel(accum, fg, layer.blend_mode, layer_op);
            }

            let tm = if plan.output_space.is_hdr() {
                [accum[0], accum[1], accum[2]]
            } else {
                tone_map_rgb([accum[0], accum[1], accum[2]], ToneMapper::None, 4.0)
            };
            let out_lin = odt_mat.mul_vec(tm);
            let enc = oetf_rgb(out_lin, plan.output_space);
            tile.set_pixel(lx, ly, [enc[0], enc[1], enc[2], 1.0]);
        }
    }

    tile
}

fn blit_tile(dst: &mut PhotoBuffer, tile: &PhotoBuffer, x0: u32, y0: u32) {
    for y in 0..tile.height {
        let dy = y0 + y;
        if dy >= dst.height {
            break;
        }
        for x in 0..tile.width {
            let dx = x0 + x;
            if dx >= dst.width {
                break;
            }
            dst.set_pixel(dx, dy, tile.get_pixel(x, y));
        }
    }
}

pub fn synthesize_generator(
    gen_kind: &GeneratorKind,
    dims: Dimensions,
    _t: Rational64,
) -> Result<PhotoBuffer> {
    let mut buf = PhotoBuffer::new(dims.width, dims.height, ColorSpace::Srgb, AlphaMode::Opaque)?;
    match gen_kind {
        GeneratorKind::SolidColor { rgba } => {
            let px = [
                rgba[0] as f32 / 255.0,
                rgba[1] as f32 / 255.0,
                rgba[2] as f32 / 255.0,
                rgba[3] as f32 / 255.0,
            ];
            for y in 0..dims.height {
                for x in 0..dims.width {
                    buf.set_pixel(x, y, px);
                }
            }
        }
        GeneratorKind::ColorBars | GeneratorKind::TimecodeBurnIn => {
            let bars: [[f32; 4]; 7] = [
                [0.75, 0.75, 0.75, 1.0],
                [0.75, 0.75, 0.00, 1.0],
                [0.00, 0.75, 0.75, 1.0],
                [0.00, 0.75, 0.00, 1.0],
                [0.75, 0.00, 0.75, 1.0],
                [0.75, 0.00, 0.00, 1.0],
                [0.00, 0.00, 0.75, 1.0],
            ];
            for y in 0..dims.height {
                for x in 0..dims.width {
                    let b = ((x * 7) / dims.width).min(6) as usize;
                    buf.set_pixel(x, y, bars[b]);
                }
            }
        }
    }
    Ok(buf)
}
