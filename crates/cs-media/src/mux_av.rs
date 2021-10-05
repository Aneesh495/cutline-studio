//! Unified A/V ISO-BMFF MP4 muxer combining an H.264 `vide` (`avc1`) track and
//! a synchronized linear-PCM `soun` (`twos` / `lpcm`) track in one `.mp4`/`.mov` container.

use crate::audio::AudioBuffer;
use crate::mp4::Mp4EncodeOptions;
use cs_core::{CutlineError, Result};
use cs_photo::PhotoBuffer;
use openh264::encoder::{Encoder, EncoderConfig};
use openh264::formats::{RgbSliceU8, YUVBuffer};
use openh264::OpenH264API;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

/// Encodes `frames` (H.264) and `audio` (16-bit big-endian PCM `twos`) into a single
/// two-track ISO-BMFF container with synchronized timescales.
pub fn encode_av_mp4(
    frames: &[PhotoBuffer],
    audio: &AudioBuffer,
    out_path: &Path,
    opts: Mp4EncodeOptions,
) -> Result<()> {
    if frames.is_empty() {
        return Err(CutlineError::InvalidConfig {
            reason: "encode_av_mp4 requires >= 1 video frame".into(),
        });
    }
    let w = (opts.width & !1).max(16);
    let h = (opts.height & !1).max(16);

    let config = EncoderConfig::new()
        .set_bitrate_bps(opts.bitrate_bps)
        .max_frame_rate(opts.fps.to_f64() as f32);
    let mut encoder = Encoder::with_api_config(OpenH264API::from_source(), config).map_err(|e| {
        CutlineError::UnsupportedCodec {
            codec: "openh264".into(),
            reason: format!("OpenH264 init error: {e}"),
        }
    })?;

    let mut sps_nal: Option<Vec<u8>> = None;
    let mut pps_nal: Option<Vec<u8>> = None;
    let mut video_samples: Vec<Vec<u8>> = Vec::with_capacity(frames.len());
    let mut keyframes: Vec<u32> = Vec::new();

    for (idx, frame) in frames.iter().enumerate() {
        let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
        for y in 0..h {
            let sy = ((y as f32 / h as f32) * frame.height as f32) as u32;
            for x in 0..w {
                let sx = ((x as f32 / w as f32) * frame.width as f32) as u32;
                let p = frame.get_pixel(sx, sy);
                rgb.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
                rgb.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
                rgb.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
        let yuv = YUVBuffer::from_rgb_source(RgbSliceU8::new(&rgb, (w as usize, h as usize)));
        let bs = encoder.encode(&yuv).map_err(|e| CutlineError::UnsupportedCodec {
            codec: "openh264".into(),
            reason: format!("encode frame {idx}: {e}"),
        })?;
        let raw = bs.to_vec();
        let mut pkt = Vec::new();
        let mut is_idr = false;
        for nal in split_nals(&raw) {
            if nal.is_empty() {
                continue;
            }
            match nal[0] & 0x1F {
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
                    pkt.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                    pkt.extend_from_slice(nal);
                }
                _ => {
                    pkt.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                    pkt.extend_from_slice(nal);
                }
            }
        }
        if is_idr || idx == 0 {
            keyframes.push((idx + 1) as u32);
        }
        video_samples.push(pkt);
    }

    let sps = sps_nal.ok_or_else(|| CutlineError::UnsupportedCodec {
        codec: "openh264".into(),
        reason: "missing SPS".into(),
    })?;
    let pps = pps_nal.ok_or_else(|| CutlineError::UnsupportedCodec {
        codec: "openh264".into(),
        reason: "missing PPS".into(),
    })?;

    // Pack audio into 1024-frame big-endian 16-bit PCM chunks (`twos`)
    let ch = audio.layout.channel_count() as u16;
    let sr = audio.sample_rate.hz();
    let audio_frames = audio.frame_count();
    let chunk_frames = 1024usize;
    let mut audio_chunks: Vec<(Vec<u8>, u32)> = Vec::new();
    let mut pos = 0usize;
    while pos < audio_frames {
        let end = (pos + chunk_frames).min(audio_frames);
        let cnt = (end - pos) as u32;
        let mut bytes = Vec::with_capacity((cnt as usize) * (ch as usize) * 2);
        for f in pos..end {
            for c in 0..(ch as usize) {
                let q = (audio.samples[f * (ch as usize) + c].clamp(-1.0, 1.0) * 32767.0).round() as i16;
                bytes.extend_from_slice(&q.to_be_bytes());
            }
        }
        audio_chunks.push((bytes, cnt));
        pos = end;
    }

    let mut ftyp_b = Vec::new();
    ftyp_b.extend_from_slice(b"qt  ");
    ftyp_b.extend_from_slice(&0x2005_0300u32.to_be_bytes());
    ftyp_b.extend_from_slice(b"qt  isommp41");
    let ftyp = box_wrap(b"ftyp", &ftyp_b);

    let mut mdat_payload = Vec::new();
    let mut v_offsets = Vec::with_capacity(video_samples.len());
    let mut v_sizes = Vec::with_capacity(video_samples.len());
    for pkt in &video_samples {
        v_offsets.push(mdat_payload.len() as u32);
        v_sizes.push(pkt.len() as u32);
        mdat_payload.extend_from_slice(pkt);
    }
    let mut a_offsets = Vec::with_capacity(audio_chunks.len());
    let mut a_sizes = Vec::with_capacity(audio_chunks.len());
    for (bytes, _) in &audio_chunks {
        a_offsets.push(mdat_payload.len() as u32);
        a_sizes.push(bytes.len() as u32);
        mdat_payload.extend_from_slice(bytes);
    }
    let mdat = box_wrap(b"mdat", &mdat_payload);

    let v_timescale = (opts.fps.num.max(1)) as u32;
    let v_delta = (opts.fps.den.max(1)) as u32;
    let v_dur = (video_samples.len() as u32).saturating_mul(v_delta);
    let a_dur = audio_frames as u32;

    let build_moov = |mdat_data_off: u32| -> Vec<u8> {
        let mut mvhd_b = Vec::new();
        mvhd_b.extend_from_slice(&[0u8; 8]);
        mvhd_b.extend_from_slice(&v_timescale.to_be_bytes());
        mvhd_b.extend_from_slice(&v_dur.to_be_bytes());
        mvhd_b.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        mvhd_b.extend_from_slice(&0x0100u16.to_be_bytes());
        mvhd_b.extend_from_slice(&[0u8; 10]);
        for val in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
            mvhd_b.extend_from_slice(&val.to_be_bytes());
        }
        mvhd_b.extend_from_slice(&[0u8; 24]);
        mvhd_b.extend_from_slice(&3u32.to_be_bytes()); // next track id 3
        let mvhd = full_box(b"mvhd", 0, 0, &mvhd_b);

        let v_trak = build_video_trak(
            w,
            h,
            v_timescale,
            v_delta,
            v_dur,
            &sps,
            &pps,
            &v_sizes,
            &v_offsets,
            &keyframes,
            mdat_data_off,
        );
        let a_trak = build_audio_trak(
            sr,
            ch,
            a_dur,
            &audio_chunks,
            &a_sizes,
            &a_offsets,
            mdat_data_off,
        );
        let mut moov_b = Vec::new();
        moov_b.extend_from_slice(&mvhd);
        moov_b.extend_from_slice(&v_trak);
        moov_b.extend_from_slice(&a_trak);
        box_wrap(b"moov", &moov_b)
    };

    let mdat_hdr = (ftyp.len() + 8) as u32;
    let probe_moov = build_moov(0);
    let moov = build_moov(mdat_hdr + probe_moov.len() as u32);

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut f = File::create(out_path)?;
    f.write_all(&ftyp)?;
    f.write_all(&moov)?;
    f.write_all(&mdat)?;
    f.sync_all()?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn build_video_trak(
    width: u32,
    height: u32,
    timescale: u32,
    sample_delta: u32,
    dur: u32,
    sps: &[u8],
    pps: &[u8],
    sizes: &[u32],
    rel_offsets: &[u32],
    keyframes: &[u32],
    base_off: u32,
) -> Vec<u8> {
    let mut tkhd_b = Vec::new();
    tkhd_b.extend_from_slice(&[0u8; 8]);
    tkhd_b.extend_from_slice(&1u32.to_be_bytes());
    tkhd_b.extend_from_slice(&0u32.to_be_bytes());
    tkhd_b.extend_from_slice(&dur.to_be_bytes());
    tkhd_b.extend_from_slice(&[0u8; 16]);
    for val in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
        tkhd_b.extend_from_slice(&val.to_be_bytes());
    }
    tkhd_b.extend_from_slice(&(width << 16).to_be_bytes());
    tkhd_b.extend_from_slice(&(height << 16).to_be_bytes());
    let tkhd = full_box(b"tkhd", 0, 3, &tkhd_b);

    let mut mdhd_b = Vec::new();
    mdhd_b.extend_from_slice(&[0u8; 8]);
    mdhd_b.extend_from_slice(&timescale.to_be_bytes());
    mdhd_b.extend_from_slice(&dur.to_be_bytes());
    mdhd_b.extend_from_slice(&0x55C4u16.to_be_bytes());
    mdhd_b.extend_from_slice(&0u16.to_be_bytes());
    let mdhd = full_box(b"mdhd", 0, 0, &mdhd_b);

    let mut hdlr_b = Vec::new();
    hdlr_b.extend_from_slice(&0u32.to_be_bytes());
    hdlr_b.extend_from_slice(b"vide");
    hdlr_b.extend_from_slice(&[0u8; 12]);
    hdlr_b.extend_from_slice(b"Cutline Video\0");
    let hdlr = full_box(b"hdlr", 0, 0, &hdlr_b);
    let vmhd = full_box(b"vmhd", 0, 1, &[0u8; 8]);
    let dinf = build_dinf();

    let mut avcc_b = Vec::new();
    avcc_b.extend_from_slice(&[1, *sps.get(1).unwrap_or(&66), *sps.get(2).unwrap_or(&0xC0), *sps.get(3).unwrap_or(&30), 0xFF, 0xE1]);
    avcc_b.extend_from_slice(&(sps.len() as u16).to_be_bytes());
    avcc_b.extend_from_slice(sps);
    avcc_b.push(1);
    avcc_b.extend_from_slice(&(pps.len() as u16).to_be_bytes());
    avcc_b.extend_from_slice(pps);
    let avcc = box_wrap(b"avcC", &avcc_b);

    let mut avc1_b = Vec::new();
    avc1_b.extend_from_slice(&[0u8; 6]);
    avc1_b.extend_from_slice(&1u16.to_be_bytes());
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

    let mut stts_b = Vec::new();
    stts_b.extend_from_slice(&1u32.to_be_bytes());
    stts_b.extend_from_slice(&(sizes.len() as u32).to_be_bytes());
    stts_b.extend_from_slice(&sample_delta.to_be_bytes());
    let stts = full_box(b"stts", 0, 0, &stts_b);

    let mut stss_b = Vec::new();
    stss_b.extend_from_slice(&(keyframes.len() as u32).to_be_bytes());
    for &k in keyframes {
        stss_b.extend_from_slice(&k.to_be_bytes());
    }
    let stss = full_box(b"stss", 0, 0, &stss_b);

    let stsc = full_box(b"stsc", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
    let stsz = build_stsz(sizes);
    let stco = build_stco(rel_offsets, base_off);

    let mut stbl_b = Vec::new();
    for b in [stsd, stts, stss, stsc, stsz, stco] {
        stbl_b.extend_from_slice(&b);
    }
    let stbl = box_wrap(b"stbl", &stbl_b);
    let minf = box_wrap(b"minf", &[vmhd, dinf, stbl].concat());
    let mdia = box_wrap(b"mdia", &[mdhd, hdlr, minf].concat());
    box_wrap(b"trak", &[tkhd, mdia].concat())
}

fn build_audio_trak(
    sample_rate: u32,
    channels: u16,
    dur_samples: u32,
    chunks: &[(Vec<u8>, u32)],
    sizes: &[u32],
    rel_offsets: &[u32],
    base_off: u32,
) -> Vec<u8> {
    let mut tkhd_b = Vec::new();
    tkhd_b.extend_from_slice(&[0u8; 8]);
    tkhd_b.extend_from_slice(&2u32.to_be_bytes());
    tkhd_b.extend_from_slice(&0u32.to_be_bytes());
    tkhd_b.extend_from_slice(&dur_samples.to_be_bytes());
    tkhd_b.extend_from_slice(&[0u8; 12]);
    tkhd_b.extend_from_slice(&0x0100u16.to_be_bytes());
    tkhd_b.extend_from_slice(&0u16.to_be_bytes());
    for val in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
        tkhd_b.extend_from_slice(&val.to_be_bytes());
    }
    tkhd_b.extend_from_slice(&[0u8; 8]);
    let tkhd = full_box(b"tkhd", 0, 3, &tkhd_b);

    let mut mdhd_b = Vec::new();
    mdhd_b.extend_from_slice(&[0u8; 8]);
    mdhd_b.extend_from_slice(&sample_rate.to_be_bytes());
    mdhd_b.extend_from_slice(&dur_samples.to_be_bytes());
    mdhd_b.extend_from_slice(&0x55C4u16.to_be_bytes());
    mdhd_b.extend_from_slice(&0u16.to_be_bytes());
    let mdhd = full_box(b"mdhd", 0, 0, &mdhd_b);

    let mut hdlr_b = Vec::new();
    hdlr_b.extend_from_slice(&0u32.to_be_bytes());
    hdlr_b.extend_from_slice(b"soun");
    hdlr_b.extend_from_slice(&[0u8; 12]);
    hdlr_b.extend_from_slice(b"Cutline Audio\0");
    let hdlr = full_box(b"hdlr", 0, 0, &hdlr_b);
    let smhd = full_box(b"smhd", 0, 0, &[0u8; 4]);
    let dinf = build_dinf();

    let mut twos_b = Vec::new();
    twos_b.extend_from_slice(&[0u8; 6]);
    twos_b.extend_from_slice(&1u16.to_be_bytes());
    twos_b.extend_from_slice(&[0u8; 8]);
    twos_b.extend_from_slice(&channels.to_be_bytes());
    twos_b.extend_from_slice(&16u16.to_be_bytes());
    twos_b.extend_from_slice(&[0u8; 4]);
    twos_b.extend_from_slice(&(sample_rate << 16).to_be_bytes());
    let twos = box_wrap(b"twos", &twos_b);

    let mut stsd_b = Vec::new();
    stsd_b.extend_from_slice(&1u32.to_be_bytes());
    stsd_b.extend_from_slice(&twos);
    let stsd = full_box(b"stsd", 0, 0, &stsd_b);

    let mut stts_b = Vec::new();
    stts_b.extend_from_slice(&(chunks.len() as u32).to_be_bytes());
    for (_, cnt) in chunks {
        stts_b.extend_from_slice(&1u32.to_be_bytes());
        stts_b.extend_from_slice(&cnt.to_be_bytes());
    }
    let stts = full_box(b"stts", 0, 0, &stts_b);
    let stsc = full_box(b"stsc", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
    let stsz = build_stsz(sizes);
    let stco = build_stco(rel_offsets, base_off);

    let stbl = box_wrap(b"stbl", &[stsd, stts, stsc, stsz, stco].concat());
    let minf = box_wrap(b"minf", &[smhd, dinf, stbl].concat());
    let mdia = box_wrap(b"mdia", &[mdhd, hdlr, minf].concat());
    box_wrap(b"trak", &[tkhd, mdia].concat())
}

fn build_dinf() -> Vec<u8> {
    let url_box = full_box(b"url ", 0, 1, &[]);
    let mut dref_b = Vec::new();
    dref_b.extend_from_slice(&1u32.to_be_bytes());
    dref_b.extend_from_slice(&url_box);
    let dref = full_box(b"dref", 0, 0, &dref_b);
    box_wrap(b"dinf", &dref)
}

fn build_stsz(sizes: &[u32]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&0u32.to_be_bytes());
    b.extend_from_slice(&(sizes.len() as u32).to_be_bytes());
    for &s in sizes {
        b.extend_from_slice(&s.to_be_bytes());
    }
    full_box(b"stsz", 0, 0, &b)
}

fn build_stco(rel_offsets: &[u32], base_off: u32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&(rel_offsets.len() as u32).to_be_bytes());
    for &o in rel_offsets {
        b.extend_from_slice(&(base_off + o).to_be_bytes());
    }
    full_box(b"stco", 0, 0, &b)
}

fn split_nals(data: &[u8]) -> Vec<&[u8]> {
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
    let mut out = Vec::new();
    for k in 0..starts.len() {
        let s = starts[k].1;
        let e = if k + 1 < starts.len() { starts[k + 1].0 } else { data.len() };
        if e > s {
            out.push(&data[s..e]);
        }
    }
    out
}

fn box_wrap(t: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let sz = (8 + payload.len()) as u32;
    let mut out = Vec::with_capacity(sz as usize);
    out.extend_from_slice(&sz.to_be_bytes());
    out.extend_from_slice(t);
    out.extend_from_slice(payload);
    out
}

fn full_box(t: &[u8; 4], v: u8, flags: u32, payload: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(4 + payload.len());
    body.push(v);
    body.push(((flags >> 16) & 0xFF) as u8);
    body.push(((flags >> 8) & 0xFF) as u8);
    body.push((flags & 0xFF) as u8);
    body.extend_from_slice(payload);
    box_wrap(t, &body)
}
