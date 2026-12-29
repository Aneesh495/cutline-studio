//! Floating-point linear RGBA image buffer with tile extraction and hashing.

use cs_core::{AlphaMode, ColorSpace, CutlineError, Dimensions, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotoBuffer {
    pub width: u32,
    pub height: u32,
    pub color_space: ColorSpace,
    pub alpha_mode: AlphaMode,
    /// Row-major RGBA f32 pixels (`width * height * 4`).
    pub data: Vec<f32>,
}

impl PhotoBuffer {
    pub fn new(
        width: u32,
        height: u32,
        color_space: ColorSpace,
        alpha_mode: AlphaMode,
    ) -> Result<Self> {
        Dimensions { width, height }.validate()?;
        let len = (width as usize) * (height as usize) * 4;
        Ok(Self {
            width,
            height,
            color_space,
            alpha_mode,
            data: vec![0.0; len],
        })
    }

    pub fn new_filled(
        width: u32,
        height: u32,
        rgba: [f32; 4],
        color_space: ColorSpace,
        alpha_mode: AlphaMode,
    ) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        let count = (w as usize) * (h as usize);
        let mut data = Vec::with_capacity(count * 4);
        for _ in 0..count {
            data.extend_from_slice(&rgba);
        }
        Self {
            width: w,
            height: h,
            color_space,
            alpha_mode,
            data,
        }
    }

    pub fn from_rgba8(
        width: u32,
        height: u32,
        bytes: &[u8],
        color_space: ColorSpace,
        alpha_mode: AlphaMode,
    ) -> Result<Self> {
        Dimensions { width, height }.validate()?;
        let expected = (width as usize) * (height as usize) * 4;
        if bytes.len() != expected {
            return Err(CutlineError::InvalidConfig {
                reason: format!("expected {expected} RGBA8 bytes, got {}", bytes.len()),
            });
        }
        let data = bytes.iter().map(|&b| (b as f32) / 255.0).collect();
        Ok(Self {
            width,
            height,
            color_space,
            alpha_mode,
            data,
        })
    }

    pub fn to_rgba8(&self) -> Vec<u8> {
        self.data
            .iter()
            .map(|&v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect()
    }

    #[inline]
    pub fn get_pixel(&self, x: u32, y: u32) -> [f32; 4] {
        let cx = x.min(self.width - 1) as usize;
        let cy = y.min(self.height - 1) as usize;
        let idx = (cy * (self.width as usize) + cx) * 4;
        [
            self.data[idx],
            self.data[idx + 1],
            self.data[idx + 2],
            self.data[idx + 3],
        ]
    }

    #[inline]
    pub fn set_pixel(&mut self, x: u32, y: u32, px: [f32; 4]) {
        if x < self.width && y < self.height {
            let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
            self.data[idx] = px[0];
            self.data[idx + 1] = px[1];
            self.data[idx + 2] = px[2];
            self.data[idx + 3] = px[3];
        }
    }

    pub fn dimensions(&self) -> Dimensions {
        Dimensions {
            width: self.width,
            height: self.height,
        }
    }

    /// Computes a deterministic SHA-256 over quantized pixel values and metadata.
    pub fn content_hash(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.width.to_le_bytes());
        hasher.update(self.height.to_le_bytes());
        hasher.update(format!("{:?}:{:?}", self.color_space, self.alpha_mode).as_bytes());
        for &v in &self.data {
            // Canonicalize -0.0 -> 0.0 and quantize to 1e-5 to avoid cross-platform FMA jitter
            let q = (v * 100_000.0).round() as i32;
            hasher.update(q.to_le_bytes());
        }
        hex::encode(hasher.finalize())
    }

    /// Computes mean RGBA over a normalized `[0, 1]` rectangle for color patch verification.
    pub fn mean_rect_normalized(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 4] {
        let px0 = ((x0.clamp(0.0, 1.0)) * (self.width as f32)).floor() as u32;
        let py0 = ((y0.clamp(0.0, 1.0)) * (self.height as f32)).floor() as u32;
        let px1 = (((x1.clamp(0.0, 1.0)) * (self.width as f32)).ceil() as u32)
            .max(px0 + 1)
            .min(self.width);
        let py1 = (((y1.clamp(0.0, 1.0)) * (self.height as f32)).ceil() as u32)
            .max(py0 + 1)
            .min(self.height);

        let mut acc = [0.0f64; 4];
        let mut count = 0u64;
        for y in py0..py1 {
            for x in px0..px1 {
                let p = self.get_pixel(x, y);
                for c in 0..4 {
                    acc[c] += p[c] as f64;
                }
                count += 1;
            }
        }
        let inv = if count > 0 { 1.0 / (count as f64) } else { 0.0 };
        [
            (acc[0] * inv) as f32,
            (acc[1] * inv) as f32,
            (acc[2] * inv) as f32,
            (acc[3] * inv) as f32,
        ]
    }
}
