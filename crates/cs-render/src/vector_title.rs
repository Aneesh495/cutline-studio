//! Anti-aliased procedural 2D vector graphics, lower-third cards, and Bezier path rasterizer.

use cs_core::Result;
use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoundedRectSpec {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub fill_rgba: [f32; 4],
    pub stroke_rgba: [f32; 4],
    pub stroke_width: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearGradientSpec {
    pub start_xy: [f32; 2],
    pub end_xy: [f32; 2],
    pub color_a: [f32; 4],
    pub color_b: [f32; 4],
}

/// Signed distance to a rounded rectangle centered at `(cx, cy)` with half-extents `(hx, hy)`.
#[inline]
fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - hx + r;
    let qy = (py - cy).abs() - hy + r;
    let out_d = qx.max(0.0).hypot(qy.max(0.0));
    let in_d = qx.max(qy).min(0.0);
    out_d + in_d - r
}

/// Composites an anti-aliased rounded rectangle with optional border stroke onto `buf`.
pub fn draw_rounded_rect(buf: &mut PhotoBuffer, spec: &RoundedRectSpec) -> Result<()> {
    let cx = spec.x + spec.width * 0.5;
    let cy = spec.y + spec.height * 0.5;
    let hx = (spec.width * 0.5).max(1.0);
    let hy = (spec.height * 0.5).max(1.0);
    let r = spec.radius.clamp(0.0, hx.min(hy));
    let aa = 1.0f32;

    let min_x = ((spec.x - spec.stroke_width - 2.0).floor() as i32).max(0) as u32;
    let min_y = ((spec.y - spec.stroke_width - 2.0).floor() as i32).max(0) as u32;
    let max_x = ((spec.x + spec.width + spec.stroke_width + 2.0).ceil() as u32).min(buf.width);
    let max_y = ((spec.y + spec.height + spec.stroke_width + 2.0).ceil() as u32).min(buf.height);

    for y in min_y..max_y {
        for x in min_x..max_x {
            let d = sd_rounded_box(x as f32 + 0.5, y as f32 + 0.5, cx, cy, hx, hy, r);
            let fill_cov = (0.5 - d / aa).clamp(0.0, 1.0);
            let stroke_cov = if spec.stroke_width > 0.0 {
                let half_sw = spec.stroke_width * 0.5;
                (0.5 - (d.abs() - half_sw) / aa).clamp(0.0, 1.0)
            } else {
                0.0
            };

            if fill_cov <= 1e-4 && stroke_cov <= 1e-4 {
                continue;
            }
            let bg = buf.get_pixel(x, y);
            let mut cur = alpha_over(bg, spec.fill_rgba, fill_cov);
            if stroke_cov > 1e-4 {
                cur = alpha_over(cur, spec.stroke_rgba, stroke_cov);
            }
            buf.set_pixel(x, y, cur);
        }
    }
    Ok(())
}

/// Composites a complete lower-third graphic card with accent bar and title text.
pub fn draw_lower_third_card(
    buf: &mut PhotoBuffer,
    title: &str,
    subtitle: &str,
    accent_rgba: [f32; 4],
) -> Result<()> {
    let w = buf.width as f32;
    let h = buf.height as f32;
    let card_w = (w * 0.48).max(160.0);
    let card_h = (h * 0.16).max(42.0);
    let card_x = w * 0.06;
    let card_y = h * 0.76;

    draw_rounded_rect(
        buf,
        &RoundedRectSpec {
            x: card_x,
            y: card_y,
            width: card_w,
            height: card_h,
            radius: 6.0,
            fill_rgba: [0.06, 0.08, 0.12, 0.85],
            stroke_rgba: [0.25, 0.32, 0.42, 0.9],
            stroke_width: 1.5,
        },
    )?;

    draw_rounded_rect(
        buf,
        &RoundedRectSpec {
            x: card_x,
            y: card_y,
            width: 6.0,
            height: card_h,
            radius: 3.0,
            fill_rgba: accent_rgba,
            stroke_rgba: accent_rgba,
            stroke_width: 0.0,
        },
    )?;

    crate::font::draw_subtitle_text(
        buf,
        &format!("{title}\n{subtitle}"),
        0.84,
        (h * 0.032).clamp(10.0, 32.0),
        [248, 250, 252, 255],
    );
    Ok(())
}

/// Evaluates a 2D cubic Bezier curve at parameter `t in [0, 1]`.
pub fn eval_cubic_bezier_2d(
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    t: f32,
) -> [f32; 2] {
    let u = 1.0 - t;
    let u2 = u * u;
    let t2 = t * t;
    let w0 = u2 * u;
    let w1 = 3.0 * u2 * t;
    let w2 = 3.0 * u * t2;
    let w3 = t2 * t;
    [
        w0 * p0[0] + w1 * p1[0] + w2 * p2[0] + w3 * p3[0],
        w0 * p0[1] + w1 * p1[1] + w2 * p2[1] + w3 * p3[1],
    ]
}

/// Fills a smooth linear gradient across `buf`.
pub fn fill_linear_gradient(buf: &mut PhotoBuffer, spec: &LinearGradientSpec) {
    let vx = spec.end_xy[0] - spec.start_xy[0];
    let vy = spec.end_xy[1] - spec.start_xy[1];
    let len2 = (vx * vx + vy * vy).max(1e-6);
    for y in 0..buf.height {
        let ny = (y as f32 + 0.5) / (buf.height as f32);
        for x in 0..buf.width {
            let nx = (x as f32 + 0.5) / (buf.width as f32);
            let t = (((nx - spec.start_xy[0]) * vx + (ny - spec.start_xy[1]) * vy) / len2)
                .clamp(0.0, 1.0);
            buf.set_pixel(
                x,
                y,
                [
                    spec.color_a[0] + (spec.color_b[0] - spec.color_a[0]) * t,
                    spec.color_a[1] + (spec.color_b[1] - spec.color_a[1]) * t,
                    spec.color_a[2] + (spec.color_b[2] - spec.color_a[2]) * t,
                    spec.color_a[3] + (spec.color_b[3] - spec.color_a[3]) * t,
                ],
            );
        }
    }
}

#[inline]
fn alpha_over(bg: [f32; 4], fg: [f32; 4], cov: f32) -> [f32; 4] {
    let a = (fg[3] * cov).clamp(0.0, 1.0);
    [
        fg[0] * a + bg[0] * (1.0 - a),
        fg[1] * a + bg[1] * (1.0 - a),
        fg[2] * a + bg[2] * (1.0 - a),
        (a + bg[3] * (1.0 - a)).clamp(0.0, 1.0),
    ]
}
