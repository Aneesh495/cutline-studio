//! Procedural 2D Value/Gradient Perlin noise, Fractional Brownian Motion (fBm),
//! and Worley cellular Voronoi noise for procedural mattes and atmosphere overlays.

use cs_core::{AlphaMode, ColorSpace, Dimensions, Result};
use cs_photo::PhotoBuffer;

#[inline]
fn hash2(ix: i32, iy: i32, seed: u32) -> f32 {
    let mut n = (ix.wrapping_mul(374_761_393))
        .wrapping_add(iy.wrapping_mul(668_265_263))
        .wrapping_add((seed as i32).wrapping_mul(1_274_126_177));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    let u = ((n ^ (n >> 16)) as u32) & 0xFFFF;
    (u as f32) / 65535.0
}

#[inline]
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub fn value_noise_2d(x: f32, y: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = smooth(x - (ix as f32));
    let fy = smooth(y - (iy as f32));

    let v00 = hash2(ix, iy, seed);
    let v10 = hash2(ix + 1, iy, seed);
    let v01 = hash2(ix, iy + 1, seed);
    let v11 = hash2(ix + 1, iy + 1, seed);

    let top = v00 + (v10 - v00) * fx;
    let bot = v01 + (v11 - v01) * fx;
    top + (bot - top) * fy
}

pub fn fbm_2d(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut freq = 1.0f32;
    let mut norm = 0.0f32;
    for oct in 0..octaves.clamp(1, 8) {
        sum += value_noise_2d(x * freq, y * freq, seed.wrapping_add(oct * 17)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm.max(1e-6)
}

pub fn worley_cellular_2d(x: f32, y: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let mut min_d = 10.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = ix + dx;
            let cy = iy + dy;
            let px = (cx as f32) + hash2(cx, cy, seed);
            let py = (cy as f32) + hash2(cx, cy, seed.wrapping_add(97));
            let d = (x - px).hypot(y - py);
            if d < min_d {
                min_d = d;
            }
        }
    }
    min_d.clamp(0.0, 1.0)
}

pub fn render_fbm_cloud_layer(
    dims: Dimensions,
    scale: f32,
    octaves: u32,
    seed: u32,
) -> Result<PhotoBuffer> {
    let mut buf = PhotoBuffer::new(dims.width, dims.height, ColorSpace::Srgb, AlphaMode::Opaque)?;
    let sc = scale.max(0.5);
    for y in 0..dims.height {
        let ny = (y as f32 / dims.height as f32) * sc;
        for x in 0..dims.width {
            let nx = (x as f32 / dims.width as f32) * sc;
            let v = fbm_2d(nx, ny, octaves, seed);
            buf.set_pixel(x, y, [v, v, v, 1.0]);
        }
    }
    Ok(buf)
}
