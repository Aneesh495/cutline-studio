//! Crop, straighten, 3x3 homography perspective warp, and bilinear / Lanczos3 resampling.

use crate::buffer::PhotoBuffer;
use crate::params::{CropRect, PerspectiveQuad};
use cs_core::Result;

/// Computes a 3x3 homography mapping 4 source corners to 4 destination corners.
pub fn compute_homography(src: [[f32; 2]; 4], dst: [[f32; 2]; 4]) -> [[f64; 3]; 3] {
    // 8x8 linear system for DLT (h33 = 1)
    let mut a = [[0.0f64; 9]; 8];
    for i in 0..4 {
        let (x, y) = (src[i][0] as f64, src[i][1] as f64);
        let (u, v) = (dst[i][0] as f64, dst[i][1] as f64);
        a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }

    // Gaussian elimination with partial pivoting
    for col in 0..8 {
        let mut pivot = col;
        for row in (col + 1)..8 {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        a.swap(col, pivot);
        let div = if a[col][col].abs() < 1e-12 {
            1e-12
        } else {
            a[col][col]
        };
        for c in col..9 {
            a[col][c] /= div;
        }
        for row in 0..8 {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            for c in col..9 {
                a[row][c] -= factor * a[col][c];
            }
        }
    }

    [
        [a[0][8], a[1][8], a[2][8]],
        [a[3][8], a[4][8], a[5][8]],
        [a[6][8], a[7][8], 1.0],
    ]
}

pub fn invert_3x3(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let a = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let b = -(m[1][0] * m[2][2] - m[1][2] * m[2][0]);
    let c = m[1][0] * m[2][1] - m[1][1] * m[2][0];
    let det = m[0][0] * a + m[0][1] * b + m[0][2] * c;
    if det.abs() < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    Some([
        [
            a * inv,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv,
        ],
        [
            b * inv,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv,
        ],
        [
            c * inv,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv,
        ],
    ])
}

#[inline]
pub fn resample_bilinear(buf: &PhotoBuffer, x: f32, y: f32) -> [f32; 4] {
    if x < -0.5 || y < -0.5 || x > (buf.width as f32) - 0.5 || y > (buf.height as f32) - 0.5 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let fx = x.clamp(0.0, (buf.width - 1) as f32);
    let fy = y.clamp(0.0, (buf.height - 1) as f32);
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(buf.width - 1);
    let y1 = (y0 + 1).min(buf.height - 1);
    let tx = fx - (x0 as f32);
    let ty = fy - (y0 as f32);

    let p00 = buf.get_pixel(x0, y0);
    let p10 = buf.get_pixel(x1, y0);
    let p01 = buf.get_pixel(x0, y1);
    let p11 = buf.get_pixel(x1, y1);

    let mut out = [0.0f32; 4];
    for c in 0..4 {
        let top = p00[c] + (p10[c] - p00[c]) * tx;
        let bot = p01[c] + (p11[c] - p01[c]) * tx;
        out[c] = top + (bot - top) * ty;
    }
    out
}

#[inline]
fn lanczos_kernel(x: f32, a: f32) -> f32 {
    if x.abs() < 1e-6 {
        return 1.0;
    }
    if x.abs() >= a {
        return 0.0;
    }
    let pix = std::f32::consts::PI * x;
    let pix_a = pix / a;
    (pix.sin() / pix) * (pix_a.sin() / pix_a)
}

pub fn resample_lanczos3(buf: &PhotoBuffer, x: f32, y: f32) -> [f32; 4] {
    if x < -0.5 || y < -0.5 || x > (buf.width as f32) - 0.5 || y > (buf.height as f32) - 0.5 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let mut sum = [0.0f32; 4];
    let mut w_sum = 0.0f32;

    for dy in -2..=3 {
        let sy = (iy + dy).clamp(0, (buf.height as i32) - 1) as u32;
        let wy = lanczos_kernel(y - ((iy + dy) as f32), 3.0);
        for dx in -2..=3 {
            let sx = (ix + dx).clamp(0, (buf.width as i32) - 1) as u32;
            let w = wy * lanczos_kernel(x - ((ix + dx) as f32), 3.0);
            let p = buf.get_pixel(sx, sy);
            for c in 0..4 {
                sum[c] += p[c] * w;
            }
            w_sum += w;
        }
    }
    if w_sum.abs() > 1e-6 {
        for c in 0..4 {
            sum[c] /= w_sum;
        }
    }
    sum
}

/// Applies normalized crop, straighten angle, and perspective warp, outputting exact cropped dimensions.
pub fn warp_crop_perspective(
    src: &PhotoBuffer,
    crop: CropRect,
    persp: PerspectiveQuad,
    high_quality: bool,
) -> Result<PhotoBuffer> {
    if crop.is_identity() && persp.is_identity() {
        return Ok(src.clone());
    }

    let out_w = ((src.width as f32) * crop.width).round().max(1.0) as u32;
    let out_h = ((src.height as f32) * crop.height).round().max(1.0) as u32;
    let mut dst = PhotoBuffer::new(out_w, out_h, src.color_space, src.alpha_mode)?;

    let unit = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let quad = [
        persp.top_left,
        persp.top_right,
        persp.bottom_right,
        persp.bottom_left,
    ];
    let h_fwd = compute_homography(unit, quad);
    let h_inv = invert_3x3(h_fwd).unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    let rad = crop.straighten_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let cx = crop.x + crop.width * 0.5;
    let cy = crop.y + crop.height * 0.5;

    for y in 0..out_h {
        let ny = crop.y + ((y as f32 + 0.5) / out_h as f32) * crop.height;
        for x in 0..out_w {
            let nx = crop.x + ((x as f32 + 0.5) / out_w as f32) * crop.width;

            // Straighten around crop center
            let dx = nx - cx;
            let dy = ny - cy;
            let rx = cx + dx * cos_a - dy * sin_a;
            let ry = cy + dx * sin_a + dy * cos_a;

            // Perspective inverse map
            let wx = (h_inv[0][0] * (rx as f64) + h_inv[0][1] * (ry as f64) + h_inv[0][2]) as f32;
            let wy = (h_inv[1][0] * (rx as f64) + h_inv[1][1] * (ry as f64) + h_inv[1][2]) as f32;
            let ww = (h_inv[2][0] * (rx as f64) + h_inv[2][1] * (ry as f64) + h_inv[2][2]) as f32;
            let sx = (wx / ww.max(1e-6)) * (src.width as f32) - 0.5;
            let sy = (wy / ww.max(1e-6)) * (src.height as f32) - 0.5;

            let sample = if high_quality {
                resample_lanczos3(src, sx, sy)
            } else {
                resample_bilinear(src, sx, sy)
            };
            dst.set_pixel(x, y, sample);
        }
    }

    Ok(dst)
}
