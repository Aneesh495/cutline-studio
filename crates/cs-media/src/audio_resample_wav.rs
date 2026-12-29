//! 32-bit IEEE Float (`WAVE_FORMAT_IEEE_FLOAT` tag 3) studio master WAV encoder and decoder
//! preserving >0 dBFS unclipped dynamic range headroom during mastering.

use cs_core::{CutlineError, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

/// Write interleaved 32-bit IEEE float PCM WAV audio cleanly with no hard clipping.
pub fn write_wav_f32(path: &Path, sample_rate_hz: u32, channels: u16, samples: &[f32]) -> Result<()> {
    let chs = channels.max(1);
    let data_bytes = (samples.len() * 4) as u32;
    let byte_rate = sample_rate_hz * chs as u32 * 4;
    let block_align = chs * 4;
    let riff_size = 4 + (8 + 16) + (8 + data_bytes);

    let mut f = File::create(path)?;
    f.write_all(b"RIFF")?;
    f.write_all(&riff_size.to_le_bytes())?;
    f.write_all(b"WAVE")?;

    f.write_all(b"fmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&3u16.to_le_bytes())?; // IEEE_FLOAT
    f.write_all(&chs.to_le_bytes())?;
    f.write_all(&sample_rate_hz.to_le_bytes())?;
    f.write_all(&byte_rate.to_le_bytes())?;
    f.write_all(&block_align.to_le_bytes())?;
    f.write_all(&32u16.to_le_bytes())?; // bits per sample

    f.write_all(b"data")?;
    f.write_all(&data_bytes.to_le_bytes())?;
    for &s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    f.flush()?;
    Ok(())
}

/// Read interleaved 32-bit IEEE float PCM WAV audio back into `Vec<f32>` + sample rate/channels.
pub fn read_wav_f32(path: &Path) -> Result<(u32, u16, Vec<f32>)> {
    let mut f = File::open(path)?;
    let mut hdr = [0u8; 12];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != b"RIFF" || &hdr[8..12] != b"WAVE" {
        return Err(CutlineError::InvalidConfig {
            reason: "not a RIFF/WAVE stream".into(),
        });
    }

    let mut sr = 48_000u32;
    let mut ch = 2u16;
    let mut format_tag = 0u16;
    let mut ch_hdr = [0u8; 8];
    let mut samples = Vec::new();

    while f.read_exact(&mut ch_hdr).is_ok() {
        let len = u32::from_le_bytes(ch_hdr[4..8].try_into().unwrap()) as usize;
        let padded = len + (len % 2);
        let mut payload = vec![0u8; padded];
        f.read_exact(&mut payload)?;

        if &ch_hdr[0..4] == b"fmt " && len >= 16 {
            format_tag = u16::from_le_bytes([payload[0], payload[1]]);
            ch = u16::from_le_bytes([payload[2], payload[3]]);
            sr = u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]);
        } else if &ch_hdr[0..4] == b"data" {
            if format_tag != 3 {
                return Err(CutlineError::UnsupportedCodec {
                    codec: format!("WAV tag {format_tag}"),
                    reason: "expected 32-bit IEEE float format tag 3".into(),
                });
            }
            for chunk in payload[..len].chunks_exact(4) {
                samples.push(f32::from_le_bytes(chunk.try_into().unwrap()));
            }
        }
    }

    Ok((sr, ch, samples))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_f32_preserves_overs_above_0dbfs_without_clipping() {
        let p = std::env::temp_dir().join(format!("cutline_f32_{}.wav", uuid::Uuid::new_v4()));
        let orig = vec![0.25f32, 1.45, -1.35, 0.0];
        write_wav_f32(&p, 48_000, 2, &orig).unwrap();
        let (sr, ch, back) = read_wav_f32(&p).unwrap();
        let _ = std::fs::remove_file(&p);
        assert_eq!(sr, 48_000);
        assert_eq!(ch, 2);
        assert_eq!(back, orig);
    }
}
