//! Pure-Rust ISO-BMFF MP4 container muxer/demuxer + Cisco OpenH264 H.264 encoder/decoder,
//! plus runtime health probe & fallback for optional external `ffmpeg`.

use cs_core::{
    AlphaMode, ColorSpace, CutlineError, Diagnostic, DiagnosticCode, Dimensions, Rational64,
    Result, Severity,
};
use cs_photo::PhotoBuffer;
use openh264::encoder::{Encoder, EncoderConfig};
use openh264::formats::{RgbSliceU8, YUVBuffer, YUVSource};
use openh264::OpenH264API;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodecBackendStatus {
    pub builtin_openh264: bool,
    pub builtin_symphonia: bool,
    pub builtin_image_rs: bool,
    pub external_ffmpeg_healthy: bool,
    pub external_ffmpeg_detail: String,
    pub diagnostics: Vec<Diagnostic>,
}

/// Probes optional external `ffmpeg` safely, recording a typed `codec_fallback_used`
/// diagnostic if `ffmpeg` is absent or broken (for example missing shared dylibs).
pub fn probe_external_ffmpeg() -> CodecBackendStatus {
    let mut diagnostics = Vec::new();
    let (healthy, detail) = match Command::new("ffmpeg").arg("-version").output() {
        Ok(out) if out.status.success() => {
            let first = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("ffmpeg available")
                .to_string();
            (true, first)
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr)
                .lines()
                .take(2)
                .collect::<Vec<_>>()
                .join(" ");
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::CodecFallbackUsed,
                Severity::Warning,
                format!("External ffmpeg failed runtime probe ({err}); using built-in OpenH264/MP4/WAV codecs"),
                Some("Built-in codecs handle H.264 MP4, WAV, and PNG/JPEG/TIFF/WebP without external binaries.".into()),
            ));
            (false, err)
        }
        Err(e) => {
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::CodecFallbackUsed,
                Severity::Info,
                format!("External ffmpeg not found ({e}); using built-in OpenH264/MP4/WAV codecs"),
                None,
            ));
            (false, e.to_string())
        }
    };

    CodecBackendStatus {
        builtin_openh264: true,
        builtin_symphonia: true,
        builtin_image_rs: true,
        external_ffmpeg_healthy: healthy,
        external_ffmpeg_detail: detail,
        diagnostics,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mp4EncodeOptions {
    pub width: u32,
    pub height: u32,
    pub fps: Rational64,
    pub bitrate_bps: u32,
}

impl Default for Mp4EncodeOptions {
    fn default() -> Self {
        Self {
            width: 640,
            height: 360,
            fps: Rational64 {
                num: 30_000,
                den: 1001,
            },
            bitrate_bps: 2_000_000,
        }
    }
}

/// Encodes a sequence of `PhotoBuffer` frames into a standards-compliant ISO-BMFF `.mp4`
/// (`avc1` H.264 track with `avcC` SPS/PPS and exact rational `stts` frame durations).
pub fn encode_h264_mp4(
    frames: &[PhotoBuffer],
    out_path: &Path,
    opts: Mp4EncodeOptions,
) -> Result<()> {
    if frames.is_empty() {
        return Err(CutlineError::InvalidConfig {
            reason: "cannot encode empty frame sequence to MP4".into(),
        });
    }
    // OpenH264 requires even dimensions
    let w = (opts.width & !1).max(16);
    let h = (opts.height & !1).max(16);

    let config = EncoderConfig::new()
        .set_bitrate_bps(opts.bitrate_bps)
        .max_frame_rate(opts.fps.to_f64() as f32);
    let api = OpenH264API::from_source();
    let mut encoder = Encoder::with_api_config(api, config).map_err(|e| {
        CutlineError::UnsupportedCodec {
            codec: "openh264".into(),
            reason: format!("failed to init OpenH264 encoder: {e}"),
        }
    })?;

    let mut sps_nal: Option<Vec<u8>> = None;
    let mut pps_nal: Option<Vec<u8>> = None;
    let mut sample_avcc_packets: Vec<Vec<u8>> = Vec::with_capacity(frames.len());
    let mut keyframe_indices: Vec<u32> = Vec::new();

    for (idx, frame) in frames.iter().enumerate() {
        let rgb = resize_to_rgb24(frame, w, h);
        let yuv = YUVBuffer::from_rgb_source(RgbSliceU8::new(&rgb, (w as usize, h as usize)));
        let bitstream = encoder.encode(&yuv).map_err(|e| CutlineError::UnsupportedCodec {
            codec: "openh264".into(),
            reason: format!("encode error at frame {idx}: {e}"),
        })?;
        let raw_annexb = bitstream.to_vec();
        let nals = split_annexb_nals(&raw_annexb);

        let mut avcc_frame = Vec::new();
        let mut is_idr = false;
        for nal in nals {
            if nal.is_empty() {
                continue;
            }
            let nal_type = nal[0] & 0x1F;
            match nal_type {
                7 => {
                    if sps_nal.is_none() {
                        sps_nal = Some(nal.to_vec());
                    }
                }
                8 => {
                    if pps_nal.is_none() {
                        pps_nal = Some(nal.to_vec());
                    }
                }
                5 => {
                    is_idr = true;
                    avcc_frame.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                    avcc_frame.extend_from_slice(nal);
                }
                _ => {
                    avcc_frame.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                    avcc_frame.extend_from_slice(nal);
                }
            }
        }
        if is_idr || idx == 0 {
            keyframe_indices.push((idx + 1) as u32);
        }
        sample_avcc_packets.push(avcc_frame);
    }

    let sps = sps_nal.ok_or_else(|| CutlineError::UnsupportedCodec {
        codec: "openh264".into(),
        reason: "OpenH264 stream missing SPS NAL".into(),
    })?;
    let pps = pps_nal.ok_or_else(|| CutlineError::UnsupportedCodec {
        codec: "openh264".into(),
        reason: "OpenH264 stream missing PPS NAL".into(),
    })?;

    write_isobmff_mp4(
        out_path,
        w,
        h,
        opts.fps,
        &sps,
        &pps,
        &sample_avcc_packets,
        &keyframe_indices,
    )
}

/// Independently parses an ISO-BMFF `.mp4` (`moov` -> `avcC`, `stsz`, `stco`, `mdat`)
/// and decodes every H.264 video frame via OpenH264 into `PhotoBuffer`s for verification.
pub fn decode_mp4_h264_frames(path: &Path, color_space: ColorSpace) -> Result<Vec<PhotoBuffer>> {
    let bytes = fs::read(path)?;
    let parsed = parse_isobmff_video(&bytes)?;

    let mut decoder = openh264::decoder::Decoder::new().map_err(|e| {
        CutlineError::UnsupportedCodec {
            codec: "openh264".into(),
            reason: format!("failed to init OpenH264 decoder: {e}"),
        }
    })?;

    // Feed SPS + PPS Annex-B header first
    let mut header = Vec::new();
    header.extend_from_slice(&[0, 0, 0, 1]);
    header.extend_from_slice(&parsed.sps);
    header.extend_from_slice(&[0, 0, 0, 1]);
    header.extend_from_slice(&parsed.pps);
    let _ = decoder.decode(&header);

    let mut out_frames = Vec::with_capacity(parsed.samples.len());
    for (idx, sample) in parsed.samples.iter().enumerate() {
        let annexb = avcc_packet_to_annexb(sample);
        let decoded_opt = decoder.decode(&annexb).map_err(|e| CutlineError::UnsupportedCodec {
            codec: "openh264".into(),
            reason: format!("decode failed at frame {idx}: {e}"),
        })?;
        if let Some(yuv) = decoded_opt {
            let (w, h) = yuv.dimensions();
            let mut rgb = vec![0u8; w * h * 3];
            yuv.write_rgb8(&mut rgb);
            let mut rgba = Vec::with_capacity(w * h * 4);
            for chunk in rgb.chunks_exact(3) {
                rgba.push(chunk[0]);
                rgba.push(chunk[1]);
                rgba.push(chunk[2]);
                rgba.push(255);
            }
            out_frames.push(PhotoBuffer::from_rgba8(
                w as u32,
                h as u32,
                &rgba,
                color_space,
                AlphaMode::Opaque,
            )?);
        }
    }
    Ok(out_frames)
}

fn resize_to_rgb24(buf: &PhotoBuffer, w: u32, h: u32) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
    for y in 0..h {
        let sy = if buf.height == h {
            y
        } else {
            ((y as f32 / h as f32) * buf.height as f32) as u32
        };
        for x in 0..w {
            let sx = if buf.width == w {
                x
            } else {
                ((x as f32 / w as f32) * buf.width as f32) as u32
            };
            let p = buf.get_pixel(sx, sy);
            rgb.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
            rgb.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
            rgb.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    rgb
}

fn split_annexb_nals(data: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0usize;
    while i + 3 <= data.len() {
        if i + 4 <= data.len() && data[i..i + 4] == [0, 0, 0, 1] {
            starts.push((i, i + 4));
            i += 4;
        } else if data[i..i + 3] == [0, 0, 1] {
            starts.push((i, i + 3));
            i += 3;
        } else {
            i += 1;
        }
    }
    let mut nals = Vec::new();
    for idx in 0..starts.len() {
        let nal_start = starts[idx].1;
        let nal_end = if idx + 1 < starts.len() {
            starts[idx + 1].0
        } else {
            data.len()
        };
        if nal_end > nal_start {
            nals.push(&data[nal_start..nal_end]);
        }
    }
    nals
}

fn avcc_packet_to_annexb(packet: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(packet.len() + 16);
    let mut pos = 0usize;
    while pos + 4 <= packet.len() {
        let len = u32::from_be_bytes([
            packet[pos],
            packet[pos + 1],
            packet[pos + 2],
            packet[pos + 3],
        ]) as usize;
        pos += 4;
        if pos + len > packet.len() {
            break;
        }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&packet[pos..pos + len]);
        pos += len;
    }
    out
}

fn box_wrap(box_type: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let size = (8 + payload.len()) as u32;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(box_type);
    out.extend_from_slice(payload);
    out
}

fn full_box(box_type: &[u8; 4], version: u8, flags: u32, payload: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(4 + payload.len());
    body.push(version);
    body.push(((flags >> 16) & 0xFF) as u8);
    body.push(((flags >> 8) & 0xFF) as u8);
    body.push((flags & 0xFF) as u8);
    body.extend_from_slice(payload);
    box_wrap(box_type, &body)
}

#[allow(clippy::too_many_arguments)]
fn write_isobmff_mp4(
    out_path: &Path,
    width: u32,
    height: u32,
    fps: Rational64,
    sps: &[u8],
    pps: &[u8],
    samples: &[Vec<u8>],
    keyframes: &[u32],
) -> Result<()> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }

    // Timescale = fps.num (e.g., 30000), sample_delta = fps.den (e.g., 1001)
    let timescale = (fps.num.max(1)) as u32;
    let sample_delta = (fps.den.max(1)) as u32;
    let duration_ticks = (samples.len() as u32).saturating_mul(sample_delta);

    // ftyp
    let mut ftyp_body = Vec::new();
    ftyp_body.extend_from_slice(b"isom");
    ftyp_body.extend_from_slice(&512u32.to_be_bytes());
    ftyp_body.extend_from_slice(b"isomiso2avc1mp41");
    let ftyp = box_wrap(b"ftyp", &ftyp_body);

    // Build mdat payload first to know exact offsets
    let mut mdat_payload = Vec::new();
    let mut sample_sizes = Vec::with_capacity(samples.len());
    let mut rel_offsets = Vec::with_capacity(samples.len());
    for pkt in samples {
        rel_offsets.push(mdat_payload.len() as u32);
        sample_sizes.push(pkt.len() as u32);
        mdat_payload.extend_from_slice(pkt);
    }
    let mdat = box_wrap(b"mdat", &mdat_payload);

    // Construct moov with placeholder stco, then patch stco once moov size is known
    let mdat_header_offset = (ftyp.len() + 8) as u32;
    let build_moov = |base_mdat_offset: u32| -> Vec<u8> {
        // mvhd
        let mut mvhd_b = Vec::new();
        mvhd_b.extend_from_slice(&0u32.to_be_bytes()); // creation
        mvhd_b.extend_from_slice(&0u32.to_be_bytes()); // mod
        mvhd_b.extend_from_slice(&timescale.to_be_bytes());
        mvhd_b.extend_from_slice(&duration_ticks.to_be_bytes());
        mvhd_b.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // rate 1.0
        mvhd_b.extend_from_slice(&0x0100u16.to_be_bytes()); // volume 1.0
        mvhd_b.extend_from_slice(&[0u8; 10]); // reserved
        // identity 3x3 matrix
        for val in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
            mvhd_b.extend_from_slice(&val.to_be_bytes());
        }
        mvhd_b.extend_from_slice(&[0u8; 24]); // pre_defined
        mvhd_b.extend_from_slice(&2u32.to_be_bytes()); // next_track_ID
        let mvhd = full_box(b"mvhd", 0, 0, &mvhd_b);

        // tkhd
        let mut tkhd_b = Vec::new();
        tkhd_b.extend_from_slice(&0u32.to_be_bytes());
        tkhd_b.extend_from_slice(&0u32.to_be_bytes());
        tkhd_b.extend_from_slice(&1u32.to_be_bytes()); // track_id
        tkhd_b.extend_from_slice(&0u32.to_be_bytes());
        tkhd_b.extend_from_slice(&duration_ticks.to_be_bytes());
        tkhd_b.extend_from_slice(&[0u8; 8]);
        tkhd_b.extend_from_slice(&0u16.to_be_bytes()); // layer
        tkhd_b.extend_from_slice(&0u16.to_be_bytes()); // alt group
        tkhd_b.extend_from_slice(&0u16.to_be_bytes()); // volume
        tkhd_b.extend_from_slice(&0u16.to_be_bytes());
        for val in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
            tkhd_b.extend_from_slice(&val.to_be_bytes());
        }
        tkhd_b.extend_from_slice(&(width << 16).to_be_bytes());
        tkhd_b.extend_from_slice(&(height << 16).to_be_bytes());
        let tkhd = full_box(b"tkhd", 0, 3, &tkhd_b);

        // mdhd
        let mut mdhd_b = Vec::new();
        mdhd_b.extend_from_slice(&0u32.to_be_bytes());
        mdhd_b.extend_from_slice(&0u32.to_be_bytes());
        mdhd_b.extend_from_slice(&timescale.to_be_bytes());
        mdhd_b.extend_from_slice(&duration_ticks.to_be_bytes());
        mdhd_b.extend_from_slice(&0x55C4u16.to_be_bytes()); // und
        mdhd_b.extend_from_slice(&0u16.to_be_bytes());
        let mdhd = full_box(b"mdhd", 0, 0, &mdhd_b);

        // hdlr
        let mut hdlr_b = Vec::new();
        hdlr_b.extend_from_slice(&0u32.to_be_bytes());
        hdlr_b.extend_from_slice(b"vide");
        hdlr_b.extend_from_slice(&[0u8; 12]);
        hdlr_b.extend_from_slice(b"Cutline VideoHandler\0");
        let hdlr = full_box(b"hdlr", 0, 0, &hdlr_b);

        // vmhd
        let vmhd = full_box(b"vmhd", 0, 1, &[0u8; 8]);

        // dinf -> dref
        let url_box = full_box(b"url ", 0, 1, &[]);
        let mut dref_b = Vec::new();
        dref_b.extend_from_slice(&1u32.to_be_bytes());
        dref_b.extend_from_slice(&url_box);
        let dref = full_box(b"dref", 0, 0, &dref_b);
        let dinf = box_wrap(b"dinf", &dref);

        // avcC
        let mut avcc_b = Vec::new();
        avcc_b.push(1); // configurationVersion
        avcc_b.push(*sps.get(1).unwrap_or(&66)); // profile
        avcc_b.push(*sps.get(2).unwrap_or(&0xC0)); // profile_compat
        avcc_b.push(*sps.get(3).unwrap_or(&30)); // level
        avcc_b.push(0xFF); // 4-byte NAL lengthMinusOne = 3
        avcc_b.push(0xE1); // numOfSPS = 1
        avcc_b.extend_from_slice(&(sps.len() as u16).to_be_bytes());
        avcc_b.extend_from_slice(sps);
        avcc_b.push(1); // numOfPPS = 1
        avcc_b.extend_from_slice(&(pps.len() as u16).to_be_bytes());
        avcc_b.extend_from_slice(pps);
        let avcc = box_wrap(b"avcC", &avcc_b);

        // avc1
        let mut avc1_b = Vec::new();
        avc1_b.extend_from_slice(&[0u8; 6]);
        avc1_b.extend_from_slice(&1u16.to_be_bytes()); // data_reference_index
        avc1_b.extend_from_slice(&[0u8; 16]);
        avc1_b.extend_from_slice(&(width as u16).to_be_bytes());
        avc1_b.extend_from_slice(&(height as u16).to_be_bytes());
        avc1_b.extend_from_slice(&0x0048_0000u32.to_be_bytes());
        avc1_b.extend_from_slice(&0x0048_0000u32.to_be_bytes());
        avc1_b.extend_from_slice(&0u32.to_be_bytes());
        avc1_b.extend_from_slice(&1u16.to_be_bytes());
        avc1_b.extend_from_slice(&[0u8; 32]);
        avc1_b.extend_from_slice(&0x0018u16.to_be_bytes());
        avc1_b.extend_from_slice(&(-1i16).to_be_bytes());
        avc1_b.extend_from_slice(&avcc);
        let avc1 = box_wrap(b"avc1", &avc1_b);

        let mut stsd_b = Vec::new();
        stsd_b.extend_from_slice(&1u32.to_be_bytes());
        stsd_b.extend_from_slice(&avc1);
        let stsd = full_box(b"stsd", 0, 0, &stsd_b);

        // stts
        let mut stts_b = Vec::new();
        stts_b.extend_from_slice(&1u32.to_be_bytes());
        stts_b.extend_from_slice(&(samples.len() as u32).to_be_bytes());
        stts_b.extend_from_slice(&sample_delta.to_be_bytes());
        let stts = full_box(b"stts", 0, 0, &stts_b);

        // stss
        let mut stss_b = Vec::new();
        stss_b.extend_from_slice(&(keyframes.len() as u32).to_be_bytes());
        for &kf in keyframes {
            stss_b.extend_from_slice(&kf.to_be_bytes());
        }
        let stss = full_box(b"stss", 0, 0, &stss_b);

        // stsc (1 chunk = 1 sample per chunk for exact stco simplicity)
        let mut stsc_b = Vec::new();
        stsc_b.extend_from_slice(&1u32.to_be_bytes());
        stsc_b.extend_from_slice(&1u32.to_be_bytes());
        stsc_b.extend_from_slice(&1u32.to_be_bytes());
        stsc_b.extend_from_slice(&1u32.to_be_bytes());
        let stsc = full_box(b"stsc", 0, 0, &stsc_b);

        // stsz
        let mut stsz_b = Vec::new();
        stsz_b.extend_from_slice(&0u32.to_be_bytes());
        stsz_b.extend_from_slice(&(sample_sizes.len() as u32).to_be_bytes());
        for &sz in &sample_sizes {
            stsz_b.extend_from_slice(&sz.to_be_bytes());
        }
        let stsz = full_box(b"stsz", 0, 0, &stsz_b);

        // stco
        let mut stco_b = Vec::new();
        stco_b.extend_from_slice(&(rel_offsets.len() as u32).to_be_bytes());
        for &rel in &rel_offsets {
            stco_b.extend_from_slice(&(base_mdat_offset + rel).to_be_bytes());
        }
        let stco = full_box(b"stco", 0, 0, &stco_b);

        let mut stbl_b = Vec::new();
        stbl_b.extend_from_slice(&stsd);
        stbl_b.extend_from_slice(&stts);
        stbl_b.extend_from_slice(&stss);
        stbl_b.extend_from_slice(&stsc);
        stbl_b.extend_from_slice(&stsz);
        stbl_b.extend_from_slice(&stco);
        let stbl = box_wrap(b"stbl", &stbl_b);

        let mut minf_b = Vec::new();
        minf_b.extend_from_slice(&vmhd);
        minf_b.extend_from_slice(&dinf);
        minf_b.extend_from_slice(&stbl);
        let minf = box_wrap(b"minf", &minf_b);

        let mut mdia_b = Vec::new();
        mdia_b.extend_from_slice(&mdhd);
        mdia_b.extend_from_slice(&hdlr);
        mdia_b.extend_from_slice(&minf);
        let mdia = box_wrap(b"mdia", &mdia_b);

        let mut trak_b = Vec::new();
        trak_b.extend_from_slice(&tkhd);
        trak_b.extend_from_slice(&mdia);
        let trak = box_wrap(b"trak", &trak_b);

        let mut moov_b = Vec::new();
        moov_b.extend_from_slice(&mvhd);
        moov_b.extend_from_slice(&trak);
        box_wrap(b"moov", &moov_b)
    };

    let moov_probe = build_moov(0);
    let moov = build_moov(mdat_header_offset + moov_probe.len() as u32);

    let tmp = out_path.with_extension("mp4.tmp");
    {
        let mut f = File::create(&tmp)?;
        f.write_all(&ftyp)?;
        f.write_all(&moov)?;
        f.write_all(&mdat)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, out_path)?;
    Ok(())
}

struct ParsedMp4Video {
    sps: Vec<u8>,
    pps: Vec<u8>,
    samples: Vec<Vec<u8>>,
}

fn parse_isobmff_video(data: &[u8]) -> Result<ParsedMp4Video> {
    let mut sps = None;
    let mut pps = None;
    let mut sizes = Vec::new();
    let mut offsets = Vec::new();

    fn walk(
        slice: &[u8],
        sps: &mut Option<Vec<u8>>,
        pps: &mut Option<Vec<u8>>,
        sizes: &mut Vec<u32>,
        offsets: &mut Vec<u32>,
    ) {
        let mut pos = 0usize;
        while pos + 8 <= slice.len() {
            let sz = u32::from_be_bytes([slice[pos], slice[pos + 1], slice[pos + 2], slice[pos + 3]])
                as usize;
            if sz < 8 || pos + sz > slice.len() {
                break;
            }
            let kind = &slice[pos + 4..pos + 8];
            let body = &slice[pos + 8..pos + sz];
            match kind {
                b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" => {
                    walk(body, sps, pps, sizes, offsets);
                }
                b"stsd" if body.len() > 8 => {
                    walk(&body[8..], sps, pps, sizes, offsets);
                }
                b"avc1" if body.len() > 78 => {
                    walk(&body[78..], sps, pps, sizes, offsets);
                }
                b"avcC" if body.len() > 8 => {
                    let sps_len = u16::from_be_bytes([body[6], body[7]]) as usize;
                    if 8 + sps_len <= body.len() {
                        *sps = Some(body[8..8 + sps_len].to_vec());
                        let pps_pos = 8 + sps_len;
                        if pps_pos + 3 <= body.len() {
                            let pps_len =
                                u16::from_be_bytes([body[pps_pos + 1], body[pps_pos + 2]]) as usize;
                            if pps_pos + 3 + pps_len <= body.len() {
                                *pps = Some(body[pps_pos + 3..pps_pos + 3 + pps_len].to_vec());
                            }
                        }
                    }
                }
                b"stsz" if body.len() >= 12 => {
                    let sample_sz = u32::from_be_bytes([body[4], body[5], body[6], body[7]]);
                    let count = u32::from_be_bytes([body[8], body[9], body[10], body[11]]) as usize;
                    if sample_sz > 0 {
                        sizes.extend(std::iter::repeat_n(sample_sz, count));
                    } else {
                        for i in 0..count {
                            let off = 12 + i * 4;
                            if off + 4 <= body.len() {
                                sizes.push(u32::from_be_bytes([
                                    body[off],
                                    body[off + 1],
                                    body[off + 2],
                                    body[off + 3],
                                ]));
                            }
                        }
                    }
                }
                b"stco" if body.len() >= 8 => {
                    let count = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
                    for i in 0..count {
                        let off = 8 + i * 4;
                        if off + 4 <= body.len() {
                            offsets.push(u32::from_be_bytes([
                                body[off],
                                body[off + 1],
                                body[off + 2],
                                body[off + 3],
                            ]));
                        }
                    }
                }
                _ => {}
            }
            pos += sz;
        }
    }

    walk(data, &mut sps, &mut pps, &mut sizes, &mut offsets);

    let sps = sps.ok_or_else(|| CutlineError::UnsupportedCodec {
        codec: "mp4".into(),
        reason: "missing avcC SPS in MP4".into(),
    })?;
    let pps = pps.ok_or_else(|| CutlineError::UnsupportedCodec {
        codec: "mp4".into(),
        reason: "missing avcC PPS in MP4".into(),
    })?;

    let mut samples = Vec::new();
    for (sz, off) in sizes.iter().zip(offsets.iter()) {
        let start = *off as usize;
        let end = start + (*sz as usize);
        if end <= data.len() {
            samples.push(data[start..end].to_vec());
        }
    }

    let _ = Dimensions::HD_1080P;
    Ok(ParsedMp4Video { sps, pps, samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openh264_mp4_encode_and_decode_roundtrip() {
        let dir = std::env::temp_dir().join(format!("cutline_mp4_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let mp4_path = dir.join("clip.mp4");

        let mut frames = Vec::new();
        for f in 0..6u32 {
            let mut b = PhotoBuffer::new(128, 72, ColorSpace::Srgb, AlphaMode::Opaque).unwrap();
            let r = (f as f32) / 6.0;
            for y in 0..72 {
                for x in 0..128 {
                    b.set_pixel(x, y, [r, 0.25, 0.75, 1.0]);
                }
            }
            frames.push(b);
        }

        encode_h264_mp4(
            &frames,
            &mp4_path,
            Mp4EncodeOptions {
                width: 128,
                height: 72,
                fps: Rational64::from_int(30),
                bitrate_bps: 800_000,
            },
        )
        .unwrap();

        let decoded = decode_mp4_h264_frames(&mp4_path, ColorSpace::Srgb).unwrap();
        assert_eq!(decoded.len(), 6);
        assert_eq!(decoded[0].width, 128);
        assert_eq!(decoded[0].height, 72);

        let _ = fs::remove_dir_all(&dir);
    }
}
