//! EXIF/XMP privacy metadata inspection, synthetic test injection, and export scrubbing.

use cs_core::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivacyAuditReport {
    pub path: String,
    pub has_gps_tags: bool,
    pub has_device_serial: bool,
    pub has_author_tags: bool,
    pub detected_tags: Vec<String>,
    pub clean_for_export: bool,
}

const PRIVACY_MARKERS: &[(&str, &str)] = &[
    ("GPSLatitude", "gps"),
    ("GPSLongitude", "gps"),
    ("GPSAltitude", "gps"),
    ("BodySerialNumber", "serial"),
    ("LensSerialNumber", "serial"),
    ("CameraSerial", "serial"),
    ("Artist", "author"),
    ("CreatorTool", "author"),
    ("HostComputer", "author"),
    ("exif:GPS", "gps"),
    ("photoshop:AuthorsPosition", "author"),
];

/// Inspects an image or container file for embedded GPS, serial, or author metadata strings
/// (scanning PNG tEXt/iTXt/eXIf, JPEG APP1/XMP, and TIFF/RIFF metadata blocks).
pub fn inspect_privacy_metadata(path: &Path) -> Result<PrivacyAuditReport> {
    let bytes = fs::read(path)?;
    let lossy = String::from_utf8_lossy(&bytes);
    let mut detected = Vec::new();
    let mut has_gps = false;
    let mut has_serial = false;
    let mut has_author = false;

    for &(marker, category) in PRIVACY_MARKERS {
        if lossy.contains(marker) {
            detected.push(marker.to_string());
            match category {
                "gps" => has_gps = true,
                "serial" => has_serial = true,
                "author" => has_author = true,
                _ => {}
            }
        }
    }

    Ok(PrivacyAuditReport {
        path: path.display().to_string(),
        has_gps_tags: has_gps,
        has_device_serial: has_serial,
        has_author_tags: has_author,
        detected_tags: detected.clone(),
        clean_for_export: detected.is_empty(),
    })
}

/// Injects an XMP/EXIF text metadata block into a PNG (as a `tEXt` chunk before `IEND`) or
/// JPEG (as an APP1 XMP segment after SOI) for deterministic privacy-scrub testing.
pub fn inject_synthetic_exif_tags(path: &Path, gps_coords: &str, serial: &str, author: &str) -> Result<()> {
    let mut bytes = fs::read(path)?;
    let payload = format!(
        "<x:xmpmeta><GPSLatitude>{gps_coords}</GPSLatitude><BodySerialNumber>{serial}</BodySerialNumber><Artist>{author}</Artist></x:xmpmeta>"
    );

    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) && bytes.len() > 12 {
        // Insert PNG tEXt chunk right before 12-byte IEND chunk
        let iend_pos = bytes.len() - 12;
        let mut chunk_data = b"XML:com.adobe.xmp\0".to_vec();
        chunk_data.extend_from_slice(payload.as_bytes());
        let len = (chunk_data.len() as u32).to_be_bytes();
        let mut crc_input = b"tEXt".to_vec();
        crc_input.extend_from_slice(&chunk_data);
        let crc = crc32_ieee(&crc_input).to_be_bytes();

        let mut new_bytes = Vec::with_capacity(bytes.len() + chunk_data.len() + 12);
        new_bytes.extend_from_slice(&bytes[..iend_pos]);
        new_bytes.extend_from_slice(&len);
        new_bytes.extend_from_slice(b"tEXt");
        new_bytes.extend_from_slice(&chunk_data);
        new_bytes.extend_from_slice(&crc);
        new_bytes.extend_from_slice(&bytes[iend_pos..]);
        fs::write(path, new_bytes)?;
        return Ok(());
    }

    if bytes.starts_with(&[0xFF, 0xD8]) {
        // JPEG APP1 marker
        let mut app1 = Vec::new();
        let seg_len = (payload.len() + 2) as u16;
        app1.push(0xFF);
        app1.push(0xE1);
        app1.extend_from_slice(&seg_len.to_be_bytes());
        app1.extend_from_slice(payload.as_bytes());
        let mut out = Vec::with_capacity(bytes.len() + app1.len());
        out.extend_from_slice(&bytes[..2]);
        out.extend_from_slice(&app1);
        out.extend_from_slice(&bytes[2..]);
        fs::write(path, out)?;
        return Ok(());
    }

    // Fallback: append comment block
    bytes.extend_from_slice(payload.as_bytes());
    fs::write(path, bytes)?;
    Ok(())
}

/// Re-encodes or strips metadata chunks from an image file so zero GPS/serial/author tags remain.
pub fn scrub_file_metadata(src_path: &Path, dst_path: &Path) -> Result<PrivacyAuditReport> {
    let img = image::open(src_path).map_err(|e| cs_core::CutlineError::UnsupportedCodec {
        codec: "image".into(),
        reason: e.to_string(),
    })?;
    if let Some(parent) = dst_path.parent() {
        fs::create_dir_all(parent)?;
    }
    img.save(dst_path).map_err(|e| cs_core::CutlineError::IoError {
        message: e.to_string(),
    })?;
    inspect_privacy_metadata(dst_path)
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privacy_metadata_injection_and_scrub() {
        let dir = std::env::temp_dir().join(format!("cutline_priv_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("photo.png");
        let clean = dir.join("clean.png");

        let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([120, 180, 60, 255]));
        img.save(&src).unwrap();
        inject_synthetic_exif_tags(&src, "40.4259N,86.9081W", "SN-99887766", "TestPhotographer")
            .unwrap();

        let dirty = inspect_privacy_metadata(&src).unwrap();
        assert!(dirty.has_gps_tags);
        assert!(dirty.has_device_serial);
        assert!(dirty.has_author_tags);
        assert!(!dirty.clean_for_export);

        let scrubbed = scrub_file_metadata(&src, &clean).unwrap();
        assert!(scrubbed.clean_for_export);
        assert!(!scrubbed.has_gps_tags);

        let _ = fs::remove_dir_all(&dir);
    }
}
