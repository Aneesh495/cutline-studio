//! Filmstrip thumbnail generator and histogram/SAD shot-boundary scene-cut detector.

use cs_core::{Rational64, Result};
use cs_photo::{resample_bilinear, PhotoBuffer};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneCutEvent {
    pub frame_index: usize,
    pub time: Rational64,
    pub luma_delta: f32,
    pub histogram_chi2: f32,
}

/// Detects shot boundaries (scene cuts) across sequential frames via luma SAD + 16-bin histogram delta.
pub fn detect_scene_cuts(
    frames: &[PhotoBuffer],
    fps: Rational64,
    threshold: f32,
) -> Result<Vec<SceneCutEvent>> {
    if frames.len() < 2 {
        return Ok(Vec::new());
    }
    let frame_dur = fps.reciprocal()?;
    let mut cuts = Vec::new();
    let mut prev_hist = luma_hist16(&frames[0]);

    for i in 1..frames.len() {
        let cur_hist = luma_hist16(&frames[i]);
        let mut chi2 = 0.0f32;
        for b in 0..16 {
            let num = (cur_hist[b] - prev_hist[b]).powi(2);
            let den = cur_hist[b] + prev_hist[b] + 1e-5;
            chi2 += num / den;
        }
        let sad = mean_luma_diff(&frames[i - 1], &frames[i]);
        let score = 0.6 * sad + 0.4 * (chi2 * 0.5);
        if score >= threshold {
            let t = Rational64::from_int(i as i64).checked_mul(frame_dur)?;
            cuts.push(SceneCutEvent {
                frame_index: i,
                time: t,
                luma_delta: sad,
                histogram_chi2: chi2,
            });
        }
        prev_hist = cur_hist;
    }
    Ok(cuts)
}

fn luma_hist16(buf: &PhotoBuffer) -> [f32; 16] {
    let mut h = [0.0f32; 16];
    let mut total = 0.0f32;
    for y in (0..buf.height).step_by(2) {
        for x in (0..buf.width).step_by(2) {
            let p = buf.get_pixel(x, y);
            let lum = (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]).clamp(0.0, 0.999);
            h[(lum * 16.0) as usize] += 1.0;
            total += 1.0;
        }
    }
    if total > 0.0 {
        for v in &mut h {
            *v /= total;
        }
    }
    h
}

fn mean_luma_diff(a: &PhotoBuffer, b: &PhotoBuffer) -> f32 {
    let w = a.width.min(b.width);
    let h = a.height.min(b.height);
    let mut acc = 0.0f32;
    let mut cnt = 0.0f32;
    for y in (0..h).step_by(4) {
        for x in (0..w).step_by(4) {
            let pa = a.get_pixel(x, y);
            let pb = b.get_pixel(x, y);
            let la = 0.2126 * pa[0] + 0.7152 * pa[1] + 0.0722 * pa[2];
            let lb = 0.2126 * pb[0] + 0.7152 * pb[1] + 0.0722 * pb[2];
            acc += (la - lb).abs();
            cnt += 1.0;
        }
    }
    acc / cnt.max(1.0)
}

/// Renders a horizontal filmstrip contact sheet of `thumb_w x thumb_h` tiles from `frames`.
pub fn build_filmstrip_sheet(
    frames: &[PhotoBuffer],
    thumb_w: u32,
    thumb_h: u32,
) -> Result<PhotoBuffer> {
    let count = frames.len().max(1) as u32;
    let tw = thumb_w.max(8);
    let th = thumb_h.max(8);
    let mut sheet = PhotoBuffer::new(
        tw * count,
        th,
        frames[0].color_space,
        frames[0].alpha_mode,
    )?;
    for (idx, frame) in frames.iter().enumerate() {
        let x_off = (idx as u32) * tw;
        for y in 0..th {
            let sy = (y as f32 / th as f32) * (frame.height as f32);
            for x in 0..tw {
                let sx = (x as f32 / tw as f32) * (frame.width as f32);
                sheet.set_pixel(x_off + x, y, resample_bilinear(frame, sx, sy));
            }
        }
    }
    Ok(sheet)
}
