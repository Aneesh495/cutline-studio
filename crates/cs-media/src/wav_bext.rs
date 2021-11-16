//! Broadcast Wave Format (BWF EBU Tech 3285) `bext` chunk builder and RIFF parser
//! carrying sample-accurate timecode references and production metadata.

use cs_core::{CutlineError, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BwfBextMetadata {
    pub description: String,
    pub originator: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference_samples: u64,
    pub version: u16,
}

fn write_fixed_ascii(buf: &mut [u8], s: &str) {
    let bytes = s.as_bytes();
    let n = bytes.len().min(buf.len());
    buf[..n].copy_from_slice(&bytes[..n]);
}

/// Encode a 602-byte EBU Tech 3285 `bext` payload.
pub fn encode_bext_chunk(meta: &BwfBextMetadata) -> Vec<u8> {
    let mut body = vec![0u8; 602];
    write_fixed_ascii(&mut body[0..256], &meta.description);
    write_fixed_ascii(&mut body[256..288], &meta.originator);
    write_fixed_ascii(&mut body[320..330], &meta.origination_date);
    write_fixed_ascii(&mut body[330..338], &meta.origination_time);
    body[338..342].copy_from_slice(&((meta.time_reference_samples & 0xffff_ffff) as u32).to_le_bytes());
    body[342..346].copy_from_slice(&((meta.time_reference_samples >> 32) as u32).to_le_bytes());
    body[346..348].copy_from_slice(&meta.version.to_le_bytes());
    body
}

/// Write a Broadcast Wave `.wav` file containing `bext`, `fmt `, and `data` chunks (16-bit PCM mono).
pub fn write_bwf_pcm16(path: &Path, sample_rate: u32, samples: &[i16], meta: &BwfBextMetadata) -> Result<()> {
    let bext = encode_bext_chunk(meta);
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 4 + (8 + bext.len() as u32) + (8 + 16) + (8 + data_bytes);

    let mut f = File::create(path)?;
    f.write_all(b"RIFF")?;
    f.write_all(&riff_size.to_le_bytes())?;
    f.write_all(b"WAVE")?;

    f.write_all(b"bext")?;
    f.write_all(&(bext.len() as u32).to_le_bytes())?;
    f.write_all(&bext)?;

    f.write_all(b"fmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&1u16.to_le_bytes())?; // mono
    f.write_all(&sample_rate.to_le_bytes())?;
    f.write_all(&(sample_rate * 2).to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;

    f.write_all(b"data")?;
    f.write_all(&data_bytes.to_le_bytes())?;
    for &s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    f.flush()?;
    Ok(())
}

/// Inspect a RIFF/WAVE file and extract the `bext` timecode reference if present.
pub fn read_bwf_bext(path: &Path) -> Result<Option<BwfBextMetadata>> {
    let mut f = File::open(path)?;
    let mut hdr = [0u8; 12];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != b"RIFF" || &hdr[8..12] != b"WAVE" {
        return Err(CutlineError::InvalidConfig {
            reason: "file is not a RIFF/WAVE audio file".into(),
        });
    }

    let mut ch_hdr = [0u8; 8];
    while f.read_exact(&mut ch_hdr).is_ok() {
        let len = u32::from_le_bytes(ch_hdr[4..8].try_into().unwrap()) as usize;
        let padded = len + (len % 2);
        let mut payload = vec![0u8; padded];
        f.read_exact(&mut payload)?;
        if &ch_hdr[0..4] == b"bext" && payload.len() >= 348 {
            let clean = |s: &[u8]| {
                String::from_utf8_lossy(s)
                    .trim_end_matches('\0')
                    .to_string()
            };
            let lo = u32::from_le_bytes(payload[338..342].try_into().unwrap()) as u64;
            let hi = u32::from_le_bytes(payload[342..346].try_into().unwrap()) as u64;
            let version = u16::from_le_bytes(payload[346..348].try_into().unwrap());
            return Ok(Some(BwfBextMetadata {
                description: clean(&payload[0..256]),
                originator: clean(&payload[256..288]),
                origination_date: clean(&payload[320..330]),
                origination_time: clean(&payload[330..338]),
                time_reference_samples: (hi << 32) | lo,
                version,
            }));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bwf_bext_time_reference_roundtrips_cleanly() {
        let p = std::env::temp_dir().join(format!("cutline_bwf_{}.wav", uuid::Uuid::new_v4()));
        let meta = BwfBextMetadata {
            description: "Scene 14 Take 3".into(),
            originator: "Cutline Audio".into(),
            origination_date: "2026-12-29".into(),
            origination_time: "11:00:00".into(),
            time_reference_samples: 48_000 * 3600,
            version: 1,
        };
        write_bwf_pcm16(&p, 48_000, &[0, 100, -100, 0], &meta).unwrap();
        let back = read_bwf_bext(&p).unwrap().unwrap();
        let _ = std::fs::remove_file(&p);
        assert_eq!(back, meta);
    }
}
