//! ISO-BMFF container atom inspector, VFR `stts` delta prober, and media asset diagnostics.

use cs_core::{CutlineError, Rational64, Result, VfrFrameEntry, VfrFrameTable};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mp4AtomSummary {
    pub atom_type: String,
    pub size_bytes: u64,
    pub offset_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaProbeReport {
    pub path: String,
    pub file_bytes: u64,
    pub timescale: u32,
    pub duration_ticks: u64,
    pub frame_count: usize,
    pub is_vfr: bool,
    pub min_fps: f64,
    pub max_fps: f64,
    pub atoms: Vec<Mp4AtomSummary>,
}

/// Inspects an ISO-BMFF `.mp4`/`.mov` file, extracting top-level atoms, timescale,
/// `stts` frame delta entries, and reconstructing a `VfrFrameTable` when frame durations vary.
pub fn probe_mp4_container(path: &Path) -> Result<(MediaProbeReport, Option<VfrFrameTable>)> {
    let data = fs::read(path)?;
    let mut atoms = Vec::new();
    let mut timescale = 0u32;
    let mut duration_ticks = 0u64;
    let mut stts_runs: Vec<(u32, u32)> = Vec::new();

    fn walk(
        slice: &[u8],
        base_off: u64,
        atoms: &mut Vec<Mp4AtomSummary>,
        timescale: &mut u32,
        duration_ticks: &mut u64,
        stts_runs: &mut Vec<(u32, u32)>,
    ) {
        let mut pos = 0usize;
        while pos + 8 <= slice.len() {
            let sz = u32::from_be_bytes([slice[pos], slice[pos + 1], slice[pos + 2], slice[pos + 3]])
                as usize;
            if sz < 8 || pos + sz > slice.len() {
                break;
            }
            let kind_bytes = &slice[pos + 4..pos + 8];
            let kind = String::from_utf8_lossy(kind_bytes).to_string();
            atoms.push(Mp4AtomSummary {
                atom_type: kind,
                size_bytes: sz as u64,
                offset_bytes: base_off + pos as u64,
            });
            let body = &slice[pos + 8..pos + sz];
            match kind_bytes {
                b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" => {
                    walk(
                        body,
                        base_off + pos as u64 + 8,
                        atoms,
                        timescale,
                        duration_ticks,
                        stts_runs,
                    );
                }
                b"mdhd" if body.len() >= 20 && body[0] == 0 => {
                    *timescale = u32::from_be_bytes([body[12], body[13], body[14], body[15]]);
                    *duration_ticks =
                        u32::from_be_bytes([body[16], body[17], body[18], body[19]]) as u64;
                }
                b"stts" if body.len() >= 8 => {
                    let count = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
                    for i in 0..count {
                        let off = 8 + i * 8;
                        if off + 8 <= body.len() {
                            let sample_count = u32::from_be_bytes([
                                body[off],
                                body[off + 1],
                                body[off + 2],
                                body[off + 3],
                            ]);
                            let sample_delta = u32::from_be_bytes([
                                body[off + 4],
                                body[off + 5],
                                body[off + 6],
                                body[off + 7],
                            ]);
                            stts_runs.push((sample_count, sample_delta));
                        }
                    }
                }
                _ => {}
            }
            pos += sz;
        }
    }

    walk(&data, 0, &mut atoms, &mut timescale, &mut duration_ticks, &mut stts_runs);
    if timescale == 0 {
        return Err(CutlineError::UnsupportedCodec {
            codec: "mp4".into(),
            reason: "missing mdhd timescale in container".into(),
        });
    }

    let mut entries = Vec::new();
    let mut pts = Rational64::ZERO;
    let mut idx = 0u64;
    let mut min_fps = f64::MAX;
    let mut max_fps = 0.0f64;

    for &(cnt, delta) in &stts_runs {
        let dur = Rational64::new(delta.max(1) as i64, timescale as i64)?;
        let inst_fps = (timescale as f64) / (delta.max(1) as f64);
        if inst_fps < min_fps {
            min_fps = inst_fps;
        }
        if inst_fps > max_fps {
            max_fps = inst_fps;
        }
        for _ in 0..cnt {
            entries.push(VfrFrameEntry {
                source_frame: idx,
                pts,
                duration: dur,
                is_keyframe: idx == 0,
            });
            pts = pts.checked_add(dur)?;
            idx += 1;
        }
    }

    let vfr = if !entries.is_empty() {
        Some(VfrFrameTable::new(entries)?)
    } else {
        None
    };
    let is_vfr = vfr.as_ref().map(|v| v.is_vfr()).unwrap_or(false);

    Ok((
        MediaProbeReport {
            path: path.display().to_string(),
            file_bytes: data.len() as u64,
            timescale,
            duration_ticks,
            frame_count: idx as usize,
            is_vfr,
            min_fps: if min_fps < f64::MAX { min_fps } else { 0.0 },
            max_fps,
            atoms,
        },
        vfr,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mp4::{encode_h264_mp4, Mp4EncodeOptions};
    use cs_core::{AlphaMode, ColorSpace};
    use cs_photo::PhotoBuffer;

    #[test]
    fn mp4_probe_extracts_timescale_and_stts_frames() {
        let dir = std::env::temp_dir().join(format!("cutline_probe_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let mp4 = dir.join("test.mp4");
        let frames = vec![
            PhotoBuffer::new(64, 64, ColorSpace::Srgb, AlphaMode::Opaque).unwrap();
            5
        ];
        encode_h264_mp4(
            &frames,
            &mp4,
            Mp4EncodeOptions {
                width: 64,
                height: 64,
                fps: Rational64::new(30_000, 1001).unwrap(),
                bitrate_bps: 300_000,
            },
        )
        .unwrap();

        let (rep, vfr) = probe_mp4_container(&mp4).unwrap();
        assert_eq!(rep.timescale, 30_000);
        assert_eq!(rep.frame_count, 5);
        assert!(!rep.is_vfr);
        assert!(vfr.is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
