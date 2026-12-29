//! Morphological alpha matte choking/dilation, edge feathering, and edge
//! color decontamination for keyed foreground plates.

use cs_core::{AlphaMode, ColorSpace};
use cs_photo::PhotoBuffer;

#[derive(Debug, Clone, Copy)]
pub struct MatteRefineParams {
    /// Positive values dilate (expand) matte; negative values erode (choke).
    pub choke_radius: i32,
    /// Separable Gaussian feather radius in pixels applied to alpha after choke.
    pub feather_radius: u32,
    /// Strength [0, 1] for foreground edge RGB decontamination into semi-transparent borders.
    pub edge_decontaminate: f32,
}

impl Default for MatteRefineParams {
    fn default() -> Self {
        Self {
            choke_radius: -1,
            feather_radius: 2,
            edge_decontaminate: 0.6,
        }
    }
}

fn morphological_alpha(alpha: &[f32], w: usize, h: usize, radius: i32) -> Vec<f32> {
    if radius == 0 {
        return alpha.to_vec();
    }
    let erode = radius < 0;
    let r = radius.abs() as isize;
    let mut out = vec![0.0f32; w * h];
    for y in 0..h as isize {
        for x in 0..w as isize {
            let mut acc = if erode { 1.0f32 } else { 0.0f32 };
            for dy in -r..=r {
                let ny = (y + dy).clamp(0, h as isize - 1);
                for dx in -r..=r {
                    if dx * dx + dy * dy > r * r {
                        continue;
                    }
                    let nx = (x + dx).clamp(0, w as isize - 1);
                    let a = alpha[ny as usize * w + nx as usize];
                    acc = if erode { acc.min(a) } else { acc.max(a) };
                }
            }
            out[y as usize * w + x as usize] = acc;
        }
    }
    out
}

fn box_blur_1d(alpha: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if radius == 0 {
        return alpha.to_vec();
    }
    let mut tmp = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];
    let r = radius as isize;

    for y in 0..h {
        for x in 0..w as isize {
            let mut sum = 0.0f32;
            let mut count = 0.0f32;
            for dx in -r..=r {
                let nx = (x + dx).clamp(0, w as isize - 1) as usize;
                sum += alpha[y * w + nx];
                count += 1.0;
            }
            tmp[y * w + x as usize] = sum / count;
        }
    }
    for y in 0..h as isize {
        for x in 0..w {
            let mut sum = 0.0f32;
            let mut count = 0.0f32;
            for dy in -r..=r {
                let ny = (y + dy).clamp(0, h as isize - 1) as usize;
                sum += tmp[ny * w + x];
                count += 1.0;
            }
            out[y as usize * w + x] = sum / count;
        }
    }
    out
}

/// Refine a keyed RGBA frame's alpha matte with morphological choke/dilation, smooth feathering,
/// and solid-interior color propagation into semi-transparent boundary pixels.
pub fn refine_alpha_matte(frame: &PhotoBuffer, params: MatteRefineParams) -> PhotoBuffer {
    let w = frame.width as usize;
    let h = frame.height as usize;
    let raw_alpha: Vec<f32> = (0..h)
        .flat_map(|y| (0..w).map(move |x| frame.get_pixel(x as u32, y as u32)[3]))
        .collect();

    let choked = morphological_alpha(&raw_alpha, w, h, params.choke_radius);
    let feathered = if params.feather_radius > 0 {
        let pass1 = box_blur_1d(&choked, w, h, params.feather_radius as usize);
        box_blur_1d(&pass1, w, h, (params.feather_radius as usize / 2).max(1))
    } else {
        choked
    };

    let mut out = PhotoBuffer::new_filled(
        frame.width,
        frame.height,
        [0.0; 4],
        ColorSpace::LinearRec709,
        AlphaMode::Straight,
    );

    for y in 0..h {
        for x in 0..w {
            let px = frame.get_pixel(x as u32, y as u32);
            let a = feathered[y * w + x].clamp(0.0, 1.0);
            let mut rgb = [px[0], px[1], px[2]];
            if params.edge_decontaminate > 0.0 && a > 0.01 && a < 0.92 {
                // Sample nearby high-alpha interior pixel to suppress background fringe spill.
                let mut best_a = a;
                let mut best_rgb = rgb;
                for dy in -2isize..=2 {
                    for dx in -2isize..=2 {
                        let nx = (x as isize + dx).clamp(0, w as isize - 1) as u32;
                        let ny = (y as isize + dy).clamp(0, h as isize - 1) as u32;
                        let n_a = feathered[ny as usize * w + nx as usize];
                        if n_a > best_a {
                            best_a = n_a;
                            let n_px = frame.get_pixel(nx, ny);
                            best_rgb = [n_px[0], n_px[1], n_px[2]];
                        }
                    }
                }
                let blend = params.edge_decontaminate.clamp(0.0, 1.0) * (1.0 - a);
                for c in 0..3 {
                    rgb[c] = rgb[c] * (1.0 - blend) + best_rgb[c] * blend;
                }
            }
            out.set_pixel(x as u32, y as u32, [rgb[0], rgb[1], rgb[2], a]);
        }
    }
    out
}

/// Convert premultiplied RGBA pixels to straight-alpha without dividing near zero.
pub fn unpremultiply_buffer(frame: &PhotoBuffer) -> PhotoBuffer {
    let mut out = PhotoBuffer::new_filled(
        frame.width,
        frame.height,
        [0.0; 4],
        frame.color_space,
        AlphaMode::Straight,
    );
    for y in 0..frame.height {
        for x in 0..frame.width {
            let p = frame.get_pixel(x, y);
            if p[3] > 1e-5 {
                out.set_pixel(x, y, [p[0] / p[3], p[1] / p[3], p[2] / p[3], p[3]]);
            } else {
                out.set_pixel(x, y, [0.0, 0.0, 0.0, 0.0]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matte_choke_erodes_binary_edge_and_feathers_smoothly() {
        let mut frame = PhotoBuffer::new_filled(32, 32, [0.1, 0.8, 0.1, 0.0], ColorSpace::LinearRec709, AlphaMode::Straight);
        for y in 8..24 {
            for x in 8..24 {
                frame.set_pixel(x, y, [0.9, 0.7, 0.6, 1.0]);
            }
        }
        let refined = refine_alpha_matte(&frame, MatteRefineParams { choke_radius: -1, feather_radius: 1, edge_decontaminate: 0.75 });
        // Center stays solid, boundary becomes smooth transition
        assert!(refined.get_pixel(16, 16)[3] > 0.99);
        assert!(refined.get_pixel(8, 16)[3] < 0.85);
    }
}
