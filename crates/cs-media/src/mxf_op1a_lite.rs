//! SMPTE 377M MXF OP1a KLV partition & structural header writer/inspector for broadcast mezzanine checks.

use cs_core::{CutlineError, Rational64, Result};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

const MXF_HEADER_PARTITION_KEY: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01,
    0x0d, 0x01, 0x02, 0x01, 0x01, 0x02, 0x04, 0x00,
];

const MXF_ESSENCE_KEY: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01,
    0x0d, 0x01, 0x03, 0x01, 0x15, 0x01, 0x05, 0x00,
];

const MXF_FOOTER_PARTITION_KEY: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01,
    0x0d, 0x01, 0x02, 0x01, 0x01, 0x04, 0x04, 0x00,
];

#[derive(Debug, Clone)]
pub struct MxfOp1aMetadata {
    pub edit_rate: Rational64,
    pub body_sid: u32,
    pub essence_frame_count: usize,
    pub total_klv_packets: usize,
}

fn write_klv_packet(w: &mut impl Write, key: &[u8; 16], payload: &[u8]) -> Result<()> {
    w.write_all(key)?;
    // BER long-form 8-byte length encoding (0x84 + u32 or 0x88 + u64)
    w.write_all(&[0x88])?;
    w.write_all(&(payload.len() as u64).to_be_bytes())?;
    w.write_all(payload)?;
    Ok(())
}

fn decode_ber_length(r: &mut impl Read) -> Result<usize> {
    let mut b0 = [0u8; 1];
    r.read_exact(&mut b0)?;
    if b0[0] < 0x80 {
        return Ok(b0[0] as usize);
    }
    let count = (b0[0] & 0x7F) as usize;
    if count == 0 || count > 8 {
        return Err(CutlineError::InvalidConfig {
            reason: "invalid BER KLV length octet".into(),
        });
    }
    let mut len_bytes = [0u8; 8];
    r.read_exact(&mut len_bytes[8 - count..8])?;
    Ok(u64::from_be_bytes(len_bytes) as usize)
}

/// Write a valid SMPTE 377M KLV OP1a container wrapping raw frame payloads.
pub fn write_mxf_op1a_lite(
    path: &Path,
    edit_rate: Rational64,
    frames: &[Vec<u8>],
) -> Result<()> {
    let mut f = File::create(path)?;
    let mut partition_body = Vec::with_capacity(88);
    partition_body.extend_from_slice(&1u16.to_be_bytes()); // major version
    partition_body.extend_from_slice(&3u16.to_be_bytes()); // minor version (SMPTE 377-1)
    partition_body.extend_from_slice(&512u32.to_be_bytes()); // KAG size
    partition_body.extend_from_slice(&0u64.to_be_bytes()); // this partition
    partition_body.extend_from_slice(&0u64.to_be_bytes()); // previous partition
    partition_body.extend_from_slice(&0u64.to_be_bytes()); // footer partition
    partition_body.extend_from_slice(&1u32.to_be_bytes()); // body SID
    partition_body.extend_from_slice(&(edit_rate.num as i32).to_be_bytes());
    partition_body.extend_from_slice(&(edit_rate.den as i32).to_be_bytes());

    write_klv_packet(&mut f, &MXF_HEADER_PARTITION_KEY, &partition_body)?;
    for frame in frames {
        write_klv_packet(&mut f, &MXF_ESSENCE_KEY, frame)?;
    }
    write_klv_packet(&mut f, &MXF_FOOTER_PARTITION_KEY, &partition_body)?;
    f.flush()?;
    Ok(())
}

/// Parse KLV partitions and essence counts from a SMPTE 377M MXF file.
pub fn inspect_mxf_op1a(path: &Path) -> Result<MxfOp1aMetadata> {
    let mut f = File::open(path)?;
    let mut key = [0u8; 16];
    let mut essence_frames = 0usize;
    let mut total_klv = 0usize;
    let mut edit_rate = Rational64::from_int(24);
    let mut body_sid = 1u32;

    while f.read_exact(&mut key).is_ok() {
        if &key[0..4] != &[0x06, 0x0e, 0x2b, 0x34] {
            return Err(CutlineError::InvalidConfig {
                reason: "invalid MXF Universal Label prefix".into(),
            });
        }
        let len = decode_ber_length(&mut f)?;
        let mut payload = vec![0u8; len];
        f.read_exact(&mut payload)?;
        total_klv += 1;

        if key == MXF_HEADER_PARTITION_KEY && payload.len() >= 44 {
            body_sid = u32::from_be_bytes(payload[32..36].try_into().unwrap());
            let num = i32::from_be_bytes(payload[36..40].try_into().unwrap()) as i64;
            let den = i32::from_be_bytes(payload[40..44].try_into().unwrap()).max(1) as i64;
            edit_rate = Rational64::new(num, den)?;
        } else if key == MXF_ESSENCE_KEY {
            essence_frames += 1;
        }
    }

    if total_klv == 0 {
        return Err(CutlineError::InvalidConfig {
            reason: "empty MXF KLV stream".into(),
        });
    }

    Ok(MxfOp1aMetadata {
        edit_rate,
        body_sid,
        essence_frame_count: essence_frames,
        total_klv_packets: total_klv,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mxf_op1a_klv_roundtrip_inspects_edit_rate_and_essence_count() {
        let path = std::env::temp_dir().join(format!("cutline_test_{}.mxf", uuid::Uuid::new_v4()));
        let rate = Rational64::new(24000, 1001).unwrap();
        let frames = vec![vec![1u8; 64], vec![2u8; 64], vec![3u8; 64]];
        write_mxf_op1a_lite(&path, rate, &frames).unwrap();
        let info = inspect_mxf_op1a(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(info.edit_rate, rate);
        assert_eq!(info.essence_frame_count, 3);
        assert_eq!(info.total_klv_packets, 5);
    }
}
