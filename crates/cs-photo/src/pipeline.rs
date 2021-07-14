//! Parallelized photo stack evaluation and tile invalidation footprint calculator.

use crate::buffer::PhotoBuffer;
use crate::geometry::warp_crop_perspective;
use crate::heal::{apply_heal_strokes, evaluate_local_mask};
use crate::params::PhotoEditStack;
use cs_color::{eotf_rgb, oetf_rgb, white_balance_gains};
use cs_core::{ColorSpace, Result};
use rayon::prelude::*;

/// Evaluates the full non-destructive `PhotoEditStack` on `src` into a linear/encoded buffer.
pub fn apply_photo_stack(
    src: &PhotoBuffer,
    stack: &PhotoEditStack,
    high_quality: bool,
) -> Result<PhotoBuffer> {
    stack.validate()?;
    let mut work = src.clone();

    // 1. Masked heal retouch in source space before crop/perspective
    if !stack.heal_strokes.is_empty() {
        apply_heal_strokes(&mut work, &stack.heal_strokes);
    }

    // 2. Crop, straighten & perspective warp
    if !stack.crop.is_identity() || !stack.perspective.is_identity() {
        work = warp_crop_perspective(&work, stack.crop, stack.perspective, high_quality)?;
    }

    let w = work.width;
    let h = work.height;
    let space = work.color_space;
    let wb = white_balance_gains(stack.temperature_kelvin, stack.tint);
    let exp_mult = 2.0f32.powf(stack.exposure_ev);
    let contrast_slope = 1.0 + stack.contrast.clamp(-0.9, 1.5);

    let mut out_data = vec![0.0f32; work.data.len()];
    let src_data = &work.data;

    out_data
        .par_chunks_mut((w as usize) * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let ny = (y as f32 + 0.5) / (h as f32);
            let row_offset = y * (w as usize) * 4;
            for x in 0..(w as usize) {
                let idx = row_offset + x * 4;
                let nx = (x as f32 + 0.5) / (w as f32);
                let raw = [src_data[idx], src_data[idx + 1], src_data[idx + 2]];
                let a = src_data[idx + 3];

                // Convert to linear light for exposure & white balance
                let mut lin = eotf_rgb(raw, space);
                for c in 0..3 {
                    lin[c] *= exp_mult * wb[c];
                }

                // Local mask adjustments in linear light
                for local in &stack.local_adjustments {
                    if !local.enabled {
                        continue;
                    }
                    let mask_w = evaluate_local_mask(&local.mask, nx, ny);
                    if mask_w <= 1e-4 {
                        continue;
                    }
                    let local_exp = 2.0f32.powf(local.exposure_ev * mask_w);
                    let temp_scale = 1.0 + local.temperature_shift * 0.15 * mask_w;
                    lin[0] *= local_exp * temp_scale;
                    lin[1] *= local_exp;
                    lin[2] *= local_exp / temp_scale.max(0.2);

                    if local.saturation.abs() > 1e-4 {
                        let luma = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
                        let sat_m = 1.0 + local.saturation * mask_w;
                        for c in 0..3 {
                            lin[c] = luma + (lin[c] - luma) * sat_m;
                        }
                    }
                }

                // Tone mapping controls (highlights/shadows/whites/blacks) in display-ish curve space
                let mut enc = oetf_rgb(lin, ColorSpace::Srgb);
                for c in 0..3 {
                    let v = enc[c].clamp(0.0, 1.0);
                    let shadow_w = (1.0 - v).powi(2);
                    let high_w = v.powi(2);
                    let mut adj = v
                        + stack.shadows * 0.25 * shadow_w
                        + stack.highlights * 0.25 * high_w
                        + stack.whites * 0.15 * v
                        + stack.blacks * 0.15 * (1.0 - v);
                    // Contrast pivot at 0.5
                    adj = (adj - 0.5) * contrast_slope + 0.5;
                    enc[c] = adj.clamp(0.0, 1.0);
                }

                // Monotone spline curves
                enc = stack.curves.apply_rgb(enc);

                // Optional 3D LUT
                if let Some(lut) = &stack.lut {
                    enc = lut.apply(enc);
                }

                // Saturation & vibrance
                let luma = 0.2126 * enc[0] + 0.7152 * enc[1] + 0.0722 * enc[2];
                let max_c = enc[0].max(enc[1]).max(enc[2]);
                let min_c = enc[0].min(enc[1]).min(enc[2]);
                let cur_sat = max_c - min_c;
                let vib_boost = stack.vibrance * (1.0 - cur_sat);
                let sat_factor = (stack.saturation + vib_boost).max(0.0);
                for c in 0..3 {
                    enc[c] = (luma + (enc[c] - luma) * sat_factor).clamp(0.0, 1.0);
                }

                // Convert back to buffer's declared ColorSpace if different from sRGB
                let final_rgb = if space == ColorSpace::Srgb {
                    enc
                } else {
                    oetf_rgb(eotf_rgb(enc, ColorSpace::Srgb), space)
                };

                let out_i = x * 4;
                row[out_i] = final_rgb[0];
                row[out_i + 1] = final_rgb[1];
                row[out_i + 2] = final_rgb[2];
                row[out_i + 3] = a;
            }
        });

    let mut result = PhotoBuffer {
        width: w,
        height: h,
        color_space: space,
        alpha_mode: work.alpha_mode,
        data: out_data,
    };

    // Unsharp mask sharpening pass if requested
    if stack.sharpen_amount > 1e-4 && w >= 3 && h >= 3 {
        result = apply_unsharp_mask(&result, stack.sharpen_amount.clamp(0.0, 2.0));
    }

    Ok(result)
}

/// Evaluates a single tile `[tx*tile_size, ty*tile_size)` for lazy tiled render graphs.
pub fn apply_photo_stack_tile(
    src: &PhotoBuffer,
    stack: &PhotoEditStack,
    tx: u32,
    ty: u32,
    tile_size: u32,
    high_quality: bool,
) -> Result<PhotoBuffer> {
    let full = apply_photo_stack(src, stack, high_quality)?;
    let x0 = tx * tile_size;
    let y0 = ty * tile_size;
    let tw = tile_size.min(full.width.saturating_sub(x0)).max(1);
    let th = tile_size.min(full.height.saturating_sub(y0)).max(1);
    let mut tile = PhotoBuffer::new(tw, th, full.color_space, full.alpha_mode)?;
    for y in 0..th {
        for x in 0..tw {
            if x0 + x < full.width && y0 + y < full.height {
                tile.set_pixel(x, y, full.get_pixel(x0 + x, y0 + y));
            }
        }
    }
    Ok(tile)
}

/// Computes which tile coordinates `(tx, ty)` are invalidated by modifying a local mask
/// or heal stroke vs a global adjustment.
pub fn compute_affected_tiles(
    width: u32,
    height: u32,
    tile_size: u32,
    mask: Option<&crate::params::LocalMaskShape>,
) -> Vec<(u32, u32)> {
    let cols = width.div_ceil(tile_size);
    let rows = height.div_ceil(tile_size);
    let mut tiles = Vec::new();
    for ty in 0..rows {
        for tx in 0..cols {
            let Some(m) = mask else {
                tiles.push((tx, ty));
                continue;
            };
            // Sample a 5x5 grid inside the tile to test mask support
            let mut hit = false;
            let x0 = tx * tile_size;
            let y0 = ty * tile_size;
            let x1 = ((tx + 1) * tile_size).min(width);
            let y1 = ((ty + 1) * tile_size).min(height);
            'probe: for sy in 0..5 {
                let py = y0 as f32 + ((sy as f32 + 0.5) / 5.0) * ((y1 - y0) as f32);
                let ny = py / (height as f32);
                for sx in 0..5 {
                    let px = x0 as f32 + ((sx as f32 + 0.5) / 5.0) * ((x1 - x0) as f32);
                    let nx = px / (width as f32);
                    if evaluate_local_mask(m, nx, ny) > 1e-4 {
                        hit = true;
                        break 'probe;
                    }
                }
            }
            if hit {
                tiles.push((tx, ty));
            }
        }
    }
    tiles
}

fn apply_unsharp_mask(buf: &PhotoBuffer, amount: f32) -> PhotoBuffer {
    let mut out = buf.clone();
    let w = buf.width;
    let h = buf.height;
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let c = buf.get_pixel(x, y);
            let l = buf.get_pixel(x - 1, y);
            let r = buf.get_pixel(x + 1, y);
            let u = buf.get_pixel(x, y - 1);
            let d = buf.get_pixel(x, y + 1);
            let mut sharpened = c;
            for ch in 0..3 {
                let blur = (c[ch] * 4.0 + l[ch] + r[ch] + u[ch] + d[ch]) / 8.0;
                sharpened[ch] = (c[ch] + (c[ch] - blur) * amount).clamp(0.0, 1.0);
            }
            out.set_pixel(x, y, sharpened);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{CropRect, LocalMaskShape};
    use cs_core::AlphaMode;

    #[test]
    fn crop_changes_output_dimensions_and_exposure_scales_luma() {
        let mut buf = PhotoBuffer::new(100, 80, ColorSpace::Srgb, AlphaMode::Opaque).unwrap();
        for y in 0..80 {
            for x in 0..100 {
                buf.set_pixel(x, y, [0.25, 0.25, 0.25, 1.0]);
            }
        }
        let mut stack = PhotoEditStack::default();
        stack.exposure_ev = 1.0;
        stack.crop = CropRect {
            x: 0.1,
            y: 0.2,
            width: 0.5,
            height: 0.5,
            straighten_deg: 0.0,
        };
        let out = apply_photo_stack(&buf, &stack, false).unwrap();
        assert_eq!(out.width, 50);
        assert_eq!(out.height, 40);
        let p = out.get_pixel(25, 20);
        assert!(p[0] > 0.33, "expected exposure +1EV boost, got {}", p[0]);
    }

    #[test]
    fn radial_mask_invalidates_only_local_tiles() {
        let mask = LocalMaskShape::Radial {
            center_x: 0.1,
            center_y: 0.1,
            radius_x: 0.08,
            radius_y: 0.08,
            feather: 0.2,
            invert: false,
        };
        let affected = compute_affected_tiles(1920, 1080, 256, Some(&mask));
        let total = 1920u32.div_ceil(256) * 1080u32.div_ceil(256);
        assert!(!affected.is_empty());
        assert!((affected.len() as u32) < total / 2);
    }
}
