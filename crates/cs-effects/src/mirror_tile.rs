//! Seamless affine mirror tiling and radial kaleidoscope symmetry transform.

use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KaleidoscopeParams {
    pub sectors: u32,
    pub rotation_deg: f32,
    pub zoom: f32,
}

impl Default for KaleidoscopeParams {
    fn default() -> Self {
        Self {
            sectors: 6,
            rotation_deg: 0.0,
            zoom: 1.0,
        }
    }
}

fn mirror_coord(mut v: f32) -> f32 {
    v = v.rem_euclid(2.0);
    if v > 1.0 { 2.0 - v } else { v }
}

/// Apply N-fold symmetric kaleidoscope mirroring around the normalized image center.
pub fn apply_kaleidoscope_mirror(img: &PhotoBuffer, p: KaleidoscopeParams) -> PhotoBuffer {
    let mut out = img.clone();
    let sectors = p.sectors.clamp(2, 32) as f32;
    let sector_angle = std::f32::consts::TAU / sectors;
    let rot_rad = p.rotation_deg.to_radians();
    let zoom = p.zoom.clamp(0.25, 4.0);

    let cx = img.width as f32 * 0.5;
    let cy = img.height as f32 * 0.5;

    for y in 0..img.height {
        for x in 0..img.width {
            let dx = (x as f32 - cx) / zoom;
            let dy = (y as f32 - cy) / zoom;
            let r = (dx * dx + dy * dy).sqrt();
            let mut theta = (dy.atan2(dx) + rot_rad).rem_euclid(sector_angle);
            if theta > sector_angle * 0.5 {
                theta = sector_angle - theta;
            }
            let sx_norm = mirror_coord((cx + r * theta.cos()) / img.width.max(1) as f32);
            let sy_norm = mirror_coord((cy + r * theta.sin()) / img.height.max(1) as f32);
            let sx = (sx_norm * (img.width - 1) as f32).round() as u32;
            let sy = (sy_norm * (img.height - 1) as f32).round() as u32;
            out.set_pixel(x, y, img.get_pixel(sx, sy));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn kaleidoscope_produces_symmetric_output_across_axes() {
        let mut img = PhotoBuffer::new_filled(32, 32, [0.1, 0.2, 0.3, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        for x in 18..30 {
            img.set_pixel(x, 16, [0.95, 0.3, 0.2, 1.0]);
        }
        let k = apply_kaleidoscope_mirror(&img, KaleidoscopeParams { sectors: 4, rotation_deg: 0.0, zoom: 1.0 });
        assert_eq!(k.get_pixel(24, 16), k.get_pixel(8, 16));
    }
}
