//! Luma waveform, RGB parade, histogram, and Cb/Cr vectorscope analyzers.

use cs_photo::PhotoBuffer;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScopesReport {
    pub width: u32,
    pub height: u32,
    pub waveform_cols: usize,
    pub waveform_rows: usize,
    /// Normalized `[0, 1]` density bins (`waveform_rows * waveform_cols`).
    pub luma_waveform: Vec<f32>,
    /// RGB histogram (256 bins each).
    pub hist_r: Vec<u32>,
    pub hist_g: Vec<u32>,
    pub hist_b: Vec<u32>,
    pub hist_luma: Vec<u32>,
    /// Vectorscope 64x64 Cb/Cr density bins.
    pub vectorscope_size: usize,
    pub vectorscope: Vec<f32>,
    pub mean_luma: f32,
    pub peak_luma: f32,
    pub min_luma: f32,
    pub clipped_highlights_pct: f32,
    pub crushed_blacks_pct: f32,
}

pub fn compute_scopes(buf: &PhotoBuffer) -> ScopesReport {
    let wf_cols = 64usize;
    let wf_rows = 64usize;
    let vs_size = 64usize;

    let mut wf = vec![0u32; wf_cols * wf_rows];
    let mut hr = vec![0u32; 256];
    let mut hg = vec![0u32; 256];
    let mut hb = vec![0u32; 256];
    let mut hl = vec![0u32; 256];
    let mut vs = vec![0u32; vs_size * vs_size];

    let mut sum_luma = 0.0f64;
    let mut peak = 0.0f32;
    let mut min_l = f32::MAX;
    let mut clipped = 0u64;
    let mut crushed = 0u64;
    let total = (buf.width as u64) * (buf.height as u64);

    for y in 0..buf.height {
        for x in 0..buf.width {
            let p = buf.get_pixel(x, y);
            let r = p[0].clamp(0.0, 1.0);
            let g = p[1].clamp(0.0, 1.0);
            let b = p[2].clamp(0.0, 1.0);
            let y_luma = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0);

            sum_luma += y_luma as f64;
            if y_luma > peak {
                peak = y_luma;
            }
            if y_luma < min_l {
                min_l = y_luma;
            }
            if r > 0.99 || g > 0.99 || b > 0.99 {
                clipped += 1;
            }
            if y_luma < 0.01 {
                crushed += 1;
            }

            hr[(r * 255.0).round() as usize] += 1;
            hg[(g * 255.0).round() as usize] += 1;
            hb[(b * 255.0).round() as usize] += 1;
            hl[(y_luma * 255.0).round() as usize] += 1;

            let col = ((x as usize) * wf_cols / (buf.width as usize)).min(wf_cols - 1);
            let row = (wf_rows - 1) - ((y_luma * ((wf_rows - 1) as f32)).round() as usize);
            wf[row * wf_cols + col] += 1;

            // Rec.709 Cb / Cr in [-0.5, 0.5]
            let cb = -0.1146 * r - 0.3854 * g + 0.5000 * b;
            let cr = 0.5000 * r - 0.4542 * g - 0.0458 * b;
            let vx = ((cb + 0.5).clamp(0.0, 0.999) * (vs_size as f32)) as usize;
            let vy = ((0.5 - cr).clamp(0.0, 0.999) * (vs_size as f32)) as usize;
            vs[vy * vs_size + vx] += 1;
        }
    }

    let wf_max = (*wf.iter().max().unwrap_or(&1)).max(1) as f32;
    let vs_max = (*vs.iter().max().unwrap_or(&1)).max(1) as f32;
    let tot_f = (total.max(1)) as f32;

    ScopesReport {
        width: buf.width,
        height: buf.height,
        waveform_cols: wf_cols,
        waveform_rows: wf_rows,
        luma_waveform: wf.into_iter().map(|c| (c as f32) / wf_max).collect(),
        hist_r: hr,
        hist_g: hg,
        hist_b: hb,
        hist_luma: hl,
        vectorscope_size: vs_size,
        vectorscope: vs.into_iter().map(|c| (c as f32) / vs_max).collect(),
        mean_luma: if total > 0 { (sum_luma / total as f64) as f32 } else { 0.0 },
        peak_luma: peak,
        min_luma: if total > 0 { min_l } else { 0.0 },
        clipped_highlights_pct: (clipped as f32 / tot_f) * 100.0,
        crushed_blacks_pct: (crushed as f32 / tot_f) * 100.0,
    }
}
