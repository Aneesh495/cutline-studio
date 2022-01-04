//! ISO-BMFF `udta`/`meta` privacy-box locator and clean container atom copier
//! allowing metadata scrubbing or normalized tag insertion without touching media frames.

use cs_core::{CutlineError, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopLevelBox {
    pub tag: String,
    pub offset: usize,
    pub size: usize,
}

/// Scan top-level ISO-BMFF container boxes (`ftyp`, `moov`, `mdat`, `free`, `udta`, `uuid`).
pub fn scan_bmff_top_boxes(bytes: &[u8]) -> Result<Vec<TopLevelBox>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 8 <= bytes.len() {
        let size32 = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        if size32 < 8 || pos + size32 > bytes.len() {
            return Err(CutlineError::InvalidConfig {
                reason: format!("corrupt ISO-BMFF atom length {size32} at offset {pos}"),
            });
        }
        let tag = String::from_utf8_lossy(&bytes[pos + 4..pos + 8]).to_string();
        out.push(TopLevelBox {
            tag,
            offset: pos,
            size: size32,
        });
        pos += size32;
    }
    Ok(out)
}

/// Strip top-level metadata/user-data boxes (`udta`, `meta`, `uuid`, `free`) while preserving `ftyp`, `moov`, and `mdat`.
pub fn strip_bmff_privacy_boxes(input_bytes: &[u8]) -> Result<(Vec<u8>, usize)> {
    let boxes = scan_bmff_top_boxes(input_bytes)?;
    let mut cleaned = Vec::with_capacity(input_bytes.len());
    let mut removed = 0usize;
    for b in boxes {
        if matches!(b.tag.as_str(), "udta" | "meta" | "uuid" | "free") {
            removed += 1;
            continue;
        }
        cleaned.extend_from_slice(&input_bytes[b.offset..b.offset + b.size]);
    }
    Ok((cleaned, removed))
}

/// Scrub privacy-sensitive ISO-BMFF top-level boxes on disk cleanly.
pub fn scrub_mp4_top_privacy_file(src_path: &Path, dst_path: &Path) -> Result<usize> {
    let raw = fs::read(src_path)?;
    let (cleaned, removed) = strip_bmff_privacy_boxes(&raw)?;
    if let Some(p) = dst_path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(dst_path, cleaned)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_box(tag: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let len = (8 + payload.len()) as u32;
        let mut v = len.to_be_bytes().to_vec();
        v.extend_from_slice(tag);
        v.extend_from_slice(payload);
        v
    }

    #[test]
    fn bmff_privacy_scrubber_removes_udta_and_keeps_moov_mdat() {
        let mut stream = Vec::new();
        stream.extend(mk_box(b"ftyp", b"isom"));
        stream.extend(mk_box(b"udta", b"GPS_SECRET"));
        stream.extend(mk_box(b"moov", b"header"));
        stream.extend(mk_box(b"mdat", b"video"));

        let (cleaned, removed) = strip_bmff_privacy_boxes(&stream).unwrap();
        assert_eq!(removed, 1);
        let kept = scan_bmff_top_boxes(&cleaned).unwrap();
        let tags: Vec<&str> = kept.iter().map(|b| b.tag.as_str()).collect();
        assert_eq!(tags, vec!["ftyp", "moov", "mdat"]);
    }
}
