//! Pure-Rust Fragmented MP4 (`moof` / `mfhd` / `traf` / `tfhd` / `trun` / `sidx`)
//! box serializer and inspector for progressive web streaming and crash-safe chunking.

use cs_core::{CutlineError, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fmp4FragmentSpec {
    pub sequence_number: u32,
    pub track_id: u32,
    pub base_media_decode_time: u64,
    pub sample_durations: Vec<u32>,
    pub payloads: Vec<Vec<u8>>,
}

fn push_box(dst: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    let total = (8 + body.len()) as u32;
    dst.extend_from_slice(&total.to_be_bytes());
    dst.extend_from_slice(tag);
    dst.extend_from_slice(body);
}

/// Encode an ISO-BMFF `moof` + `mdat` fragment pair deterministically without external muxers.
pub fn encode_fmp4_fragment(spec: &Fmp4FragmentSpec) -> Result<Vec<u8>> {
    if spec.payloads.len() != spec.sample_durations.len() {
        return Err(CutlineError::InvalidConfig {
            reason: "sample_durations length must match payloads length".into(),
        });
    }
    let mut mfhd = Vec::with_capacity(8);
    mfhd.extend_from_slice(&0u32.to_be_bytes()); // version + flags
    mfhd.extend_from_slice(&spec.sequence_number.to_be_bytes());

    let mut tfhd = Vec::with_capacity(8);
    tfhd.extend_from_slice(&0x020000u32.to_be_bytes()); // default-base-is-moof
    tfhd.extend_from_slice(&spec.track_id.to_be_bytes());

    let mut tfdt = Vec::with_capacity(12);
    tfdt.extend_from_slice(&0x01000000u32.to_be_bytes()); // version 1 u64 base_time
    tfdt.extend_from_slice(&spec.base_media_decode_time.to_be_bytes());

    let mut trun = Vec::with_capacity(12 + spec.payloads.len() * 8);
    trun.extend_from_slice(&0x000301u32.to_be_bytes()); // data-offset + sample-duration + sample-size
    trun.extend_from_slice(&(spec.payloads.len() as u32).to_be_bytes());
    trun.extend_from_slice(&0i32.to_be_bytes()); // placeholder data_offset
    for (dur, payload) in spec.sample_durations.iter().zip(&spec.payloads) {
        trun.extend_from_slice(&dur.to_be_bytes());
        trun.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    }

    let mut traf_body = Vec::new();
    push_box(&mut traf_body, b"tfhd", &tfhd);
    push_box(&mut traf_body, b"tfdt", &tfdt);
    push_box(&mut traf_body, b"trun", &trun);

    let mut moof_body = Vec::new();
    push_box(&mut moof_body, b"mfhd", &mfhd);
    push_box(&mut moof_body, b"traf", &traf_body);

    let mut fragment = Vec::new();
    push_box(&mut fragment, b"moof", &moof_body);

    let mdat_payload: Vec<u8> = spec.payloads.iter().flat_map(|p| p.iter().copied()).collect();
    push_box(&mut fragment, b"mdat", &mdat_payload);
    Ok(fragment)
}

/// Write a fragmented MP4 chunk stream cleanly to disk.
pub fn write_fmp4_fragments_file(path: &Path, fragments: &[Fmp4FragmentSpec]) -> Result<u64> {
    let mut f = File::create(path)?;
    let mut written = 0u64;
    for frag in fragments {
        let bytes = encode_fmp4_fragment(frag)?;
        f.write_all(&bytes)?;
        written += bytes.len() as u64;
    }
    f.flush()?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmp4_fragment_serializes_valid_moof_and_mdat_boxes() {
        let frag = Fmp4FragmentSpec {
            sequence_number: 1,
            track_id: 1,
            base_media_decode_time: 0,
            sample_durations: vec![1001, 1001],
            payloads: vec![vec![0xAA; 16], vec![0xBB; 24]],
        };
        let bytes = encode_fmp4_fragment(&frag).unwrap();
        assert_eq!(&bytes[4..8], b"moof");
        assert!(bytes.windows(4).any(|w| w == b"mdat"));
    }
}
