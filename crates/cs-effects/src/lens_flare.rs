//! Optical anamorphic streak and multi-element iris ghost lens flare generator.

use cs_core::Result;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LensFlareParams {
    pub source_x_norm: f32,
    pub source_y_norm: f32,
    pub intensity: f32,
    pub anamorphic_streak: f32,
    pub tint_rgb: [f32; 3],
}

impl Default for LensFlareParams {
    fn default() -> Self {
        Self {
            source_x_norm: 0.72,
            source_y_norm: 0.28,
            intensity: 0.65,
            anamorphic_streak: 0.75,
            tint_rgb: [0.45, 0.75, 1.0],
        }
    }
}

/// Additively composites anamorphic streaks, starburst glow, and chromatic iris ghosts onto `src`.
pub fn apply_lens_flare(src: &PhotoBuffer, params: LensFlareParams) -> Result<PhotoBuffer> {
    let mut out = src.clone();
    let w = src.width as f32;
    let h = src.height as f32;
    let sx = params.source_x_norm * w;
    let sy = params.source_y_norm * h;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let dx_axis = cx - sx;
    let dy_axis = cy - sy;
    let diag = w.hypot(h).max(1.0);

    // 4 secondary ghost discs reflected across image center
    let ghosts = [
        (0.55f32, 0.055f32, [0.95f32, 0.55, 0.25]),
        (1.15, 0.085, [0.35, 0.85, 0.95]),
        (1.55, 0.045, [0.75, 0.40, 0.95]),
        (1.85, 0.110, [0.25, 0.55, 0.95]),
    ];

    for y in 0..src.height {
        let fy = y as f32;
        for x in 0..src.width {
            let fx = x as f32;
            let dist_src = (fx - sx).hypot(fy - sy) / diag;
            let core_glow = (-dist_src * 10.0).exp() * params.intensity;

            // Anamorphic horizontal streak
            let dy_streak = ((fy - sy).abs() / (h * 0.025).max(1.0)).powi(2);
            let dx_streak = ((fx - sx).abs() / (w * 0.45).max(1.0)).powi(2);
            let streak = (-dy_streak - dx_streak).exp() * params.anamorphic_streak * params.intensity;

            let mut add = [
                (core_glow + streak * params.tint_rgb[0]),
                (core_glow + streak * params.tint_rgb[1]),
                (core_glow + streak * params.tint_rgb[2]),
            ];

            for &(t, rad_norm, col) in &ghosts {
                let gx = sx + dx_axis * t;
                let gy = sy + dy_axis * t;
                let r_px = rad_norm * diag;
                let d = (fx - gx).hypot(fy - gy);
                if d < r_px {
                    let ring = (d / r_px).powi(3);
                    let w_g = (0.12 + 0.22 * ring) * params.intensity;
                    add[0] += col[0] * w_g;
                    add[1] += col[1] * w_g;
                    add[2] += col[2] * w_g;
                }
            }

            let p = src.get_pixel(x, y);
            out.set_pixel(
                x,
                y,
                [
                    (p[0] + add[0]).clamp(0.0, 1.0),
                    (p[1] + add[1]).clamp(0.0, 1.0),
                    (p[2] + add[2]).clamp(0.0, 1.0),
                    p[3],
                ],
            );
        }
    }
    Ok(out)
}
