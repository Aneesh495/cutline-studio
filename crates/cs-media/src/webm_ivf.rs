//! Pure-Rust IVF (`DKIF`) elementary bitstream container reader and writer
//! supporting VP8, VP9, and AV1 codec fourCC transport for deterministic bitstream testing.

use cs_core::{CutlineError, Rational64, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IvfCodec {
    Vp8,
    Vp9,
    Av1,
}

impl IvfCodec {
    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::Vp8 => *b"VP80",
            Self::Vp9 => *b"VP90",
            Self::Av1 => *b"AV01",
        }
    }

    pub fn from_fourcc(tag: &[u8; 4]) -> Result<Self> {
        match tag {
            b"VP80" => Ok(Self::Vp8),
            b"VP90" => Ok(Self::Vp9),
            b"AV01" => Ok(Self::Av1),
            _ => Err(CutlineError::InvalidConfig {
                reason: format!(
                    "unsupported IVF fourcc: {:?}",
                    std::str::from_utf8(tag)
                ),
            }),
        }
    }
}

#[derive(Debug, Clone)]
pub struct IvfHeader {
    pub codec: IvfCodec,
    pub width: u16,
    pub height: u16,
    pub fps: Rational64,
    pub frame_count: u32,
}

#[derive(Debug, Clone)]
pub struct IvfFramePacket {
    pub pts: u64,
    pub payload: Vec<u8>,
}

/// Write an IVF elementary video container cleanly without external muxer binaries.
pub fn write_ivf_container(path: &Path, header: &IvfHeader, frames: &[IvfFramePacket]) -> Result<()> {
    let mut f = File::create(path)?;
    // 32-byte DKIF header
    f.write_all(b"DKIF")?;
    f.write_all(&0u16.to_le_bytes())?; // version
    f.write_all(&32u16.to_le_bytes())?; // header size
    f.write_all(&header.codec.fourcc())?;
    f.write_all(&header.width.to_le_bytes())?;
    f.write_all(&header.height.to_le_bytes())?;
    let rate = header.fps.num.max(1) as u32;
    let scale = header.fps.den.max(1) as u32;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&scale.to_le_bytes())?;
    f.write_all(&(frames.len() as u32).to_le_bytes())?;
    f.write_all(&0u32.to_le_bytes())?; // unused

    for pkt in frames {
        f.write_all(&(pkt.payload.len() as u32).to_le_bytes())?;
        f.write_all(&pkt.pts.to_le_bytes())?;
        f.write_all(&pkt.payload)?;
    }
    f.flush()?;
    Ok(())
}

/// Parse an IVF container header and all frame packets.
pub fn read_ivf_container(path: &Path) -> Result<(IvfHeader, Vec<IvfFramePacket>)> {
    let mut f = File::open(path)?;
    let mut hdr = [0u8; 32];
    f.read_exact(&mut hdr)?;
    if &hdr[0..4] != b"DKIF" {
        return Err(CutlineError::InvalidConfig {
            reason: "invalid IVF magic signature".into(),
        });
    }
    let fourcc: [u8; 4] = hdr[8..12].try_into().unwrap();
    let codec = IvfCodec::from_fourcc(&fourcc)?;
    let width = u16::from_le_bytes([hdr[12], hdr[13]]);
    let height = u16::from_le_bytes([hdr[14], hdr[15]]);
    let rate = u32::from_le_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]) as i64;
    let scale = u32::from_le_bytes([hdr[20], hdr[21], hdr[22], hdr[23]]).max(1) as i64;
    let frame_count = u32::from_le_bytes([hdr[24], hdr[25], hdr[26], hdr[27]]);

    let mut packets = Vec::with_capacity(frame_count as usize);
    let mut frame_hdr = [0u8; 12];
    while f.read_exact(&mut frame_hdr).is_ok() {
        let len = u32::from_le_bytes([frame_hdr[0], frame_hdr[1], frame_hdr[2], frame_hdr[3]]) as usize;
        let pts = u64::from_le_bytes(frame_hdr[4..12].try_into().unwrap());
        let mut payload = vec![0u8; len];
        f.read_exact(&mut payload)?;
        packets.push(IvfFramePacket { pts, payload });
    }

    Ok((
        IvfHeader {
            codec,
            width,
            height,
            fps: Rational64::new(rate, scale)?,
            frame_count,
        },
        packets,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ivf_container_roundtrip_preserves_pts_and_codec() {
        let path = std::env::temp_dir().join(format!("cutline_ivf_{}.ivf", uuid::Uuid::new_v4()));
        let header = IvfHeader {
            codec: IvfCodec::Av1,
            width: 1920,
            height: 1080,
            fps: Rational64::new(24000, 1001).unwrap(),
            frame_count: 2,
        };
        let frames = vec![
            IvfFramePacket { pts: 0, payload: vec![0xAA, 0xBB, 0xCC] },
            IvfFramePacket { pts: 1, payload: vec![0x11, 0x22] },
        ];
        write_ivf_container(&path, &header, &frames).unwrap();
        let (parsed_hdr, parsed_pkts) = read_ivf_container(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(parsed_hdr.codec, IvfCodec::Av1);
        assert_eq!(parsed_hdr.width, 1920);
        assert_eq!(parsed_pkts.len(), 2);
        assert_eq!(parsed_pkts[1].pts, 1);
    }
}
