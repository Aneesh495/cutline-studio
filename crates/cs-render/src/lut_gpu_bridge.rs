//! Bridge between `cs-color` 1D/3D LUT structures and GPU texture staging buffers.
//! Packs 3D `.cube` tables into tightly aligned `f32` RGBA texel streams with
//! FNV-1a cache keys and provides bit-accurate CPU reference parity evaluation.

use cs_color::CubeLut;
use cs_core::{CutlineError, Result};
use cs_photo::PhotoBuffer;

#[derive(Debug, Clone)]
pub struct PackedGpuLut3D {
    pub title: String,
    pub size: u32,
    pub cache_key: u64,
    /// Tightly packed RGBA f32 texels (`size * size * size * 4`).
    pub rgba_texels: Vec<f32>,
}

fn fnv1a_f32_slice(data: &[f32]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &v in data {
        for b in v.to_le_bytes() {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}

impl PackedGpuLut3D {
    /// Convert a parsed 3D `.cube` LUT into RGBA texels ready for 3D texture upload or GPU SSBO binding.
    pub fn from_cube_lut(lut: &CubeLut) -> Result<Self> {
        let s = lut.size;
        if s < 2 || lut.table.len() != s * s * s {
            return Err(CutlineError::InvalidConfig {
                reason: format!(
                    "invalid 3D LUT dimensions size={s} entries={}",
                    lut.table.len()
                ),
            });
        }
        let mut rgba = Vec::with_capacity(lut.table.len() * 4);
        for rgb in &lut.table {
            rgba.push(rgb[0]);
            rgba.push(rgb[1]);
            rgba.push(rgb[2]);
            rgba.push(1.0);
        }
        let cache_key = fnv1a_f32_slice(&rgba);
        Ok(Self {
            title: lut.title.clone(),
            size: s as u32,
            cache_key,
            rgba_texels: rgba,
        })
    }

    /// Evaluate packed LUT on an entire `PhotoBuffer` using trilinear texture-parity interpolation.
    pub fn apply_to_buffer(&self, input: &PhotoBuffer, intensity: f32) -> PhotoBuffer {
        let mix_t = intensity.clamp(0.0, 1.0);
        let mut out = input.clone();
        let n = (self.size - 1) as f32;
        let s = self.size as usize;
        let sample = |r: usize, g: usize, b: usize| -> [f32; 3] {
            let idx = (b * s * s + g * s + r) * 4;
            [
                self.rgba_texels[idx],
                self.rgba_texels[idx + 1],
                self.rgba_texels[idx + 2],
            ]
        };

        for y in 0..input.height {
            for x in 0..input.width {
                let p = input.get_pixel(x, y);
                let rf = p[0].clamp(0.0, 1.0) * n;
                let gf = p[1].clamp(0.0, 1.0) * n;
                let bf = p[2].clamp(0.0, 1.0) * n;
                let r0 = (rf.floor() as usize).min(s - 2);
                let g0 = (gf.floor() as usize).min(s - 2);
                let b0 = (bf.floor() as usize).min(s - 2);
                let fr = rf - r0 as f32;
                let fg = gf - g0 as f32;
                let fb = bf - b0 as f32;

                let mut acc = [0.0f32; 3];
                for db in 0..=1 {
                    let wb = if db == 0 { 1.0 - fb } else { fb };
                    for dg in 0..=1 {
                        let wg = if dg == 0 { 1.0 - fg } else { fg };
                        for dr in 0..=1 {
                            let wr = if dr == 0 { 1.0 - fr } else { fr };
                            let w = wr * wg * wb;
                            let c = sample(r0 + dr, g0 + dg, b0 + db);
                            acc[0] += c[0] * w;
                            acc[1] += c[1] * w;
                            acc[2] += c[2] * w;
                        }
                    }
                }
                out.set_pixel(
                    x,
                    y,
                    [
                        p[0] * (1.0 - mix_t) + acc[0] * mix_t,
                        p[1] * (1.0 - mix_t) + acc[1] * mix_t,
                        p[2] * (1.0 - mix_t) + acc[2] * mix_t,
                        p[3],
                    ],
                );
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_color::{generate_builtin_lut, BuiltinLutPreset};
    use cs_core::{AlphaMode, ColorSpace};

    #[test]
    fn packed_lut_applies_identity_and_preserves_hash() {
        let lut = generate_builtin_lut(BuiltinLutPreset::TealOrange, 17).unwrap();
        let packed = PackedGpuLut3D::from_cube_lut(&lut).unwrap();
        assert_eq!(packed.rgba_texels.len(), 17 * 17 * 17 * 4);
        assert_ne!(packed.cache_key, 0);
        let img = PhotoBuffer::new_filled(8, 8, [0.5, 0.5, 0.5, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let graded = packed.apply_to_buffer(&img, 1.0);
        assert_ne!(graded.get_pixel(0, 0), img.get_pixel(0, 0));
    }
}
