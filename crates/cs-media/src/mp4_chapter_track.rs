//! QuickTime / Nero `chpl` MP4 chapter box serializer & parser supporting
//! UTF-8 chapter titles paired with 100-nanosecond presentation offsets.

use cs_core::{CutlineError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mp4ChapterMarker {
    pub timestamp_ms: u64,
    pub title: String,
}

/// Encode an ISO-BMFF Nero-compatible `chpl` chapter list box.
pub fn encode_mp4_chpl_box(chapters: &[Mp4ChapterMarker]) -> Result<Vec<u8>> {
    if chapters.len() > 255 {
        return Err(CutlineError::InvalidConfig {
            reason: "MP4 chpl chapter atom supports at most 255 entries".into(),
        });
    }
    let mut body = Vec::new();
    body.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]); // version 1, flags 0
    body.extend_from_slice(&0u32.to_be_bytes()); // unknown/reserved
    body.push(chapters.len() as u8);

    for ch in chapters {
        let ticks_100ns = ch.timestamp_ms.saturating_mul(10_000);
        body.extend_from_slice(&ticks_100ns.to_be_bytes());
        let title_bytes = ch.title.as_bytes();
        let len_u8 = title_bytes.len().min(255) as u8;
        body.push(len_u8);
        body.extend_from_slice(&title_bytes[..len_u8 as usize]);
    }

    let total_len = (8 + body.len()) as u32;
    let mut box_bytes = Vec::with_capacity(total_len as usize);
    box_bytes.extend_from_slice(&total_len.to_be_bytes());
    box_bytes.extend_from_slice(b"chpl");
    box_bytes.extend_from_slice(&body);
    Ok(box_bytes)
}

/// Decode chapters back out of a serialized `chpl` box.
pub fn decode_mp4_chpl_box(bytes: &[u8]) -> Result<Vec<Mp4ChapterMarker>> {
    if bytes.len() < 17 || &bytes[4..8] != b"chpl" {
        return Err(CutlineError::InvalidConfig {
            reason: "invalid MP4 chpl chapter atom header".into(),
        });
    }
    let count = bytes[16] as usize;
    let mut pos = 17usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if pos + 9 > bytes.len() {
            break;
        }
        let ticks = u64::from_be_bytes(bytes[pos..pos + 8].try_into().unwrap());
        pos += 8;
        let tlen = bytes[pos] as usize;
        pos += 1;
        let end = (pos + tlen).min(bytes.len());
        let title = String::from_utf8_lossy(&bytes[pos..end]).to_string();
        pos = end;
        out.push(Mp4ChapterMarker {
            timestamp_ms: ticks / 10_000,
            title,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mp4_chpl_chapter_box_roundtrips_timestamps_and_utf8_titles() {
        let chs = vec![
            Mp4ChapterMarker { timestamp_ms: 0, title: "Intro Slate".into() },
            Mp4ChapterMarker { timestamp_ms: 45_500, title: "Color Showcase".into() },
        ];
        let raw = encode_mp4_chpl_box(&chs).unwrap();
        let parsed = decode_mp4_chpl_box(&raw).unwrap();
        assert_eq!(parsed, chs);
    }
}
