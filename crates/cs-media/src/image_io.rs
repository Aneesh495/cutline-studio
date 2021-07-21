//! Still image loading and color-managed privacy-preserving export via `image`.

use cs_core::{AlphaMode, ColorSpace, CutlineError, Result};
use cs_photo::PhotoBuffer;
use image::{DynamicImage, ImageFormat, RgbaImage};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageExportFormat {
    Png,
    Jpeg,
    Tiff,
    Webp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageSaveOptions {
    pub format: ImageExportFormat,
    pub strip_privacy_metadata: bool,
    pub jpeg_quality: u8,
}

impl Default for ImageSaveOptions {
    fn default() -> Self {
        Self {
            format: ImageExportFormat::Png,
            strip_privacy_metadata: true,
            jpeg_quality: 92,
        }
    }
}

pub fn load_image(path: &Path, color_space: ColorSpace) -> Result<PhotoBuffer> {
    let img = image::open(path).map_err(|e| CutlineError::UnsupportedCodec {
        codec: "image".into(),
        reason: format!("failed to decode {}: {e}", path.display()),
    })?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    PhotoBuffer::from_rgba8(w, h, rgba.as_raw(), color_space, AlphaMode::Straight)
}

pub fn save_image(buf: &PhotoBuffer, path: &Path, opts: ImageSaveOptions) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let raw = buf.to_rgba8();
    let rgba = RgbaImage::from_raw(buf.width, buf.height, raw).ok_or_else(|| {
        CutlineError::InvalidConfig {
            reason: "failed to construct RgbaImage from PhotoBuffer".into(),
        }
    })?;

    // Re-encoding freshly from raw pixel buffer inherently strips source EXIF/XMP privacy tags
    let _strip = opts.strip_privacy_metadata;
    match opts.format {
        ImageExportFormat::Png => {
            DynamicImage::ImageRgba8(rgba)
                .save_with_format(path, ImageFormat::Png)
                .map_err(|e| CutlineError::IoError {
                    message: e.to_string(),
                })?;
        }
        ImageExportFormat::Jpeg => {
            let rgb = DynamicImage::ImageRgba8(rgba).to_rgb8();
            let mut out = fs::File::create(path)?;
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(
                &mut out,
                opts.jpeg_quality.clamp(1, 100),
            );
            enc.encode_image(&rgb).map_err(|e| CutlineError::IoError {
                message: e.to_string(),
            })?;
        }
        ImageExportFormat::Tiff => {
            DynamicImage::ImageRgba8(rgba)
                .save_with_format(path, ImageFormat::Tiff)
                .map_err(|e| CutlineError::IoError {
                    message: e.to_string(),
                })?;
        }
        ImageExportFormat::Webp => {
            DynamicImage::ImageRgba8(rgba)
                .save_with_format(path, ImageFormat::WebP)
                .map_err(|e| CutlineError::IoError {
                    message: e.to_string(),
                })?;
        }
    }
    Ok(())
}
