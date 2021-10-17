//! Automatic best-match source patch finder for masked blemish/object heal retouch.

use crate::buffer::PhotoBuffer;

/// Searches an annular neighborhood around normalized `(target_x, target_y)` outside `radius`
/// to locate the lowest-SAD matching texture patch offset `(dx, dy)` for `HealStroke`.
pub fn find_best_heal_source_offset(
    buf: &PhotoBuffer,
    target_x: f32,
    target_y: f32,
    radius: f32,
) -> [f32; 2] {
    let w = buf.width as i32;
    let h = buf.height as i32;
    let tx = (target_x * w as f32).round() as i32;
    let ty = (target_y * h as f32).round() as i32;
    let r_px = ((radius * w.min(h) as f32).round() as i32).max(3);
    let min_dist = (r_px * 2).max(4);
    let max_dist = (r_px * 5).min(w.min(h) / 2);

    let mut best_sad = f32::MAX;
    let mut best_off = [radius * 2.5, 0.0];

    for oy in (-max_dist..=max_dist).step_by(3) {
        for ox in (-max_dist..=max_dist).step_by(3) {
            let d2 = ox * ox + oy * oy;
            if d2 < min_dist * min_dist || d2 > max_dist * max_dist {
                continue;
            }
            let sx = tx + ox;
            let sy = ty + oy;
            if sx - r_px < 0 || sy - r_px < 0 || sx + r_px >= w || sy + r_px >= h {
                continue;
            }

            // Compare ring boundary around candidate vs ring boundary around target
            let mut sad = 0.0f32;
            let mut cnt = 0.0f32;
            for angle_i in 0..8 {
                let ang = (angle_i as f32) * std::f32::consts::TAU / 8.0;
                let rx = (ang.cos() * (r_px as f32 + 2.0)).round() as i32;
                let ry = (ang.sin() * (r_px as f32 + 2.0)).round() as i32;
                let pt = buf.get_pixel((tx + rx).clamp(0, w - 1) as u32, (ty + ry).clamp(0, h - 1) as u32);
                let ps = buf.get_pixel((sx + rx).clamp(0, w - 1) as u32, (sy + ry).clamp(0, h - 1) as u32);
                sad += (pt[0] - ps[0]).abs() + (pt[1] - ps[1]).abs() + (pt[2] - ps[2]).abs();
                cnt += 1.0;
            }
            let mean = sad / cnt.max(1.0);
            if mean < best_sad {
                best_sad = mean;
                best_off = [(ox as f32) / (w as f32), (oy as f32) / (h as f32)];
            }
        }
    }

    best_off
}
