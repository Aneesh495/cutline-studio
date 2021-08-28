//! Lossless YUV4MPEG2 (`.y4m`) streaming video writer/reader and HDR OpenEXR (`.exr`) I/O.

use cs_core::{AlphaMode, ColorSpace, CutlineError, Rational64, Result};
use cs_photo::PhotoBuffer;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;

/// Streams `frames` into an uncompressed lossless YUV4MPEG2 (`.y4m`, 4:4:4) file.
pub fn write_y4m_stream(frames: &[PhotoBuffer], path: &Path, fps: Rational64) -> Result<()> {
    if frames.is_empty() {
        return Err(CutlineError::InvalidConfig {
            reason: "empty frame slice for Y4M".into(),
        });
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let w = frames[0].width;
    let h = frames[0].height;
    let mut f = File::create(path)?;
    writeln!(f, "YUV4MPEG2 W{w} H{h} F{}:{} Ip A1:1 C444", fps.num, fps.den)?;

    let plane_len = (w as usize) * (h as usize);
    let mut y_plane = vec![0u8; plane_len];
    let mut u_plane = vec![0u8; plane_len];
    let mut v_plane = vec![0u8; plane_len];

    for frame in frames {
        writeln!(f, "FRAME")?;
        for y in 0..h {
            for x in 0..w {
                let p = frame.get_pixel(x, y);
                let r = p[0].clamp(0.0, 1.0) * 255.0;
                let g = p[1].clamp(0.0, 1.0) * 255.0;
                let b = p[2].clamp(0.0, 1.0) * 255.0;
                let idx = (y as usize) * (w as usize) + (x as usize);
                y_plane[idx] = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 255.0) as u8;
                u_plane[idx] = (-0.1146 * r - 0.3854 * g + 0.5 * b + 128.0).clamp(0.0, 255.0) as u8;
                v_plane[idx] = (0.5 * r - 0.4542 * g - 0.0458 * b + 128.0).clamp(0.0, 255.0) as u8;
            }
        }
        f.write_all(&y_plane)?;
        f.write_all(&u_plane)?;
        f.write_all(&v_plane)?;
    }
    Ok(())
}

/// Reads an uncompressed YUV4MPEG2 (`C444`) file back into `PhotoBuffer` frames.
pub fn read_y4m_stream(path: &Path, color_space: ColorSpace) -> Result<Vec<PhotoBuffer>> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut header = String::new();
    reader.read_line(&mut header)?;
    if !header.starts_with("YUV4MPEG2") {
        return Err(CutlineError::UnsupportedCodec {
            codec: "y4m".into(),
            reason: "invalid YUV4MPEG2 header".into(),
        });
    }
    let mut w = 0u32;
    let mut h = 0u32;
    for tok in header.split_whitespace() {
        if let Some(rest) = tok.strip_prefix('W') {
            w = rest.parse().unwrap_or(0);
        } else if let Some(rest) = tok.strip_prefix('H') {
            h = rest.parse().unwrap_or(0);
        }
    }
    if w == 0 || h == 0 {
        return Err(CutlineError::UnsupportedCodec {
            codec: "y4m".into(),
            reason: "missing width/height in Y4M header".into(),
        });
    }
    let plane_len = (w as usize) * (h as usize);
    let mut y_plane = vec![0u8; plane_len];
    let mut u_plane = vec![0u8; plane_len];
    let mut v_plane = vec![0u8; plane_len];
    let mut out = Vec::new();

    loop {
        let mut frame_hdr = String::new();
        let n = reader.read_line(&mut frame_hdr)?;
        if n == 0 {
            break;
        }
        if !frame_hdr.starts_with("FRAME") {
            continue;
        }
        reader.read_exact(&mut y_plane)?;
        reader.read_exact(&mut u_plane)?;
        reader.read_exact(&mut v_plane)?;
        let mut buf = PhotoBuffer::new(w, h, color_space, AlphaMode::Opaque)?;
        for py in 0..h {
            for px in 0..w {
                let idx = (py as usize) * (w as usize) + (px as usize);
                let y = y_plane[idx] as f32;
                let cb = (u_plane[idx] as f32) - 128.0;
                let cr = (v_plane[idx] as f32) - 128.0;
                let r = ((y + 1.5748 * cr) / 255.0).clamp(0.0, 1.0);
                let g = ((y - 0.1873 * cb - 0.4681 * cr) / 255.0).clamp(0.0, 1.0);
                let b = ((y + 1.8556 * cb) / 255.0).clamp(0.0, 1.0);
                buf.set_pixel(px, py, [r, g, b, 1.0]);
            }
        }
        out.push(buf);
    }
    Ok(out)
}

/// Saves a scene-referred `f32` `PhotoBuffer` as a 32-bit float OpenEXR (`.exr`) image.
pub fn save_exr_hdr(buf: &PhotoBuffer, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let img = image::Rgba32FImage::from_raw(buf.width, buf.height, buf.data.clone()).ok_or_else(
        || CutlineError::InvalidConfig {
            reason: "failed to wrap PhotoBuffer into Rgba32FImage".into(),
        },
    )?;
    image::DynamicImage::ImageRgba32F(img)
        .save_with_format(path, image::ImageFormat::OpenExr)
        .map_err(|e| CutlineError::IoError {
            message: e.to_string(),
        })?;
    Ok(())
}
