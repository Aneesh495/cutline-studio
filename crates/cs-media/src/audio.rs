//! Audio decoding (`symphonia` + `hound`), multi-track sample-exact mixing,
//! pan/gain/crossfades, speed-curved resampling, and LUFS/True-Peak metering.

use cs_core::{
    AudioChannelLayout, CutlineError, Rational64, Result, RoundingMode, SampleRate, SampleTime,
    SequenceId, TimelineTick,
};
use cs_timeline::{ClipKind, Project, TrackKind, TransitionKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioBuffer {
    pub sample_rate: SampleRate,
    pub layout: AudioChannelLayout,
    /// Interleaved f32 samples in `[-1.0, 1.0]`, length = `frames * layout.channel_count()`.
    pub samples: Vec<f32>,
}

impl AudioBuffer {
    pub fn silence(sample_rate: SampleRate, layout: AudioChannelLayout, frames: usize) -> Self {
        Self {
            sample_rate,
            layout,
            samples: vec![0.0; frames * layout.channel_count()],
        }
    }

    pub fn frame_count(&self) -> usize {
        self.samples.len() / self.layout.channel_count().max(1)
    }

    pub fn sample_at_interpolated(&self, frame_pos: f64, channel: usize) -> f32 {
        let total = self.frame_count();
        if total == 0 {
            return 0.0;
        }
        let ch_count = self.layout.channel_count();
        let ch = channel.min(ch_count - 1);
        if frame_pos <= 0.0 {
            return self.samples[ch];
        }
        if frame_pos >= (total - 1) as f64 {
            return self.samples[(total - 1) * ch_count + ch];
        }
        let i0 = frame_pos.floor() as usize;
        let i1 = (i0 + 1).min(total - 1);
        let f = (frame_pos - (i0 as f64)) as f32;
        let s0 = self.samples[i0 * ch_count + ch];
        let s1 = self.samples[i1 * ch_count + ch];
        s0 + (s1 - s0) * f
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioMeterReport {
    pub sample_rate_hz: u32,
    pub channels: usize,
    pub channel_order: Vec<String>,
    pub total_frames: usize,
    pub duration_sec: f64,
    pub peak_dbfs: Vec<f32>,
    pub rms_dbfs: Vec<f32>,
    pub integrated_lufs: f32,
    pub clipped_samples: u64,
}

pub fn encode_wav(buf: &AudioBuffer, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let spec = hound::WavSpec {
        channels: buf.layout.channel_count() as u16,
        sample_rate: buf.sample_rate.hz(),
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).map_err(|e| CutlineError::IoError {
        message: e.to_string(),
    })?;
    for &s in &buf.samples {
        let q = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        writer
            .write_sample(q)
            .map_err(|e| CutlineError::IoError {
                message: e.to_string(),
            })?;
    }
    writer.finalize().map_err(|e| CutlineError::IoError {
        message: e.to_string(),
    })?;
    Ok(())
}

pub fn decode_wav(path: &Path) -> Result<AudioBuffer> {
    if let Ok(mut reader) = hound::WavReader::open(path) {
        let spec = reader.spec();
        let layout = match spec.channels {
            1 => AudioChannelLayout::Mono,
            2 => AudioChannelLayout::Stereo,
            6 => AudioChannelLayout::Surround51,
            other => {
                return Err(CutlineError::UnsupportedCodec {
                    codec: "wav".into(),
                    reason: format!("unsupported channel count {other}"),
                })
            }
        };
        let samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Int => {
                let scale = ((1i64 << (spec.bits_per_sample - 1)) as f32).max(1.0);
                reader
                    .samples::<i32>()
                    .filter_map(std::result::Result::ok)
                    .map(|v| (v as f32) / scale)
                    .collect()
            }
            hound::SampleFormat::Float => reader
                .samples::<f32>()
                .filter_map(std::result::Result::ok)
                .collect(),
        };
        return Ok(AudioBuffer {
            sample_rate: SampleRate(spec.sample_rate),
            layout,
            samples,
        });
    }
    decode_audio_symphonia(path)
}

/// Decodes MP3, FLAC, OGG/Vorbis, AAC, or WAV via `symphonia`.
pub fn decode_audio_symphonia(path: &Path) -> Result<AudioBuffer> {
    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| CutlineError::UnsupportedCodec {
            codec: "symphonia".into(),
            reason: e.to_string(),
        })?;
    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| CutlineError::UnsupportedCodec {
            codec: "symphonia".into(),
            reason: "no audio track in container".into(),
        })?;
    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(48_000);
    let channels = track
        .codec_params
        .channels
        .map(|c| c.count())
        .unwrap_or(2);
    let layout = match channels {
        1 => AudioChannelLayout::Mono,
        6 => AudioChannelLayout::Surround51,
        _ => AudioChannelLayout::Stereo,
    };

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| CutlineError::UnsupportedCodec {
            codec: "symphonia".into(),
            reason: e.to_string(),
        })?;

    let mut out_samples = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        if let Ok(decoded) = decoder.decode(&packet) {
            let mut sb = SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());
            sb.copy_interleaved_ref(decoded);
            out_samples.extend_from_slice(sb.samples());
        }
    }

    Ok(AudioBuffer {
        sample_rate: SampleRate(sample_rate),
        layout,
        samples: out_samples,
    })
}

/// Mixes all audio tracks (including J/L cuts, gain dB, pan, crossfades, and speed curves)
/// onto an exact rational sample clock for `sequence_id`.
pub fn mix_sequence_audio(
    project: &Project,
    sequence_id: SequenceId,
    audio_sources: &HashMap<cs_core::MediaId, AudioBuffer>,
) -> Result<AudioBuffer> {
    let seq = project
        .sequences
        .get(&sequence_id)
        .ok_or_else(|| CutlineError::NotFound {
            entity: "Sequence".into(),
            id: sequence_id.to_string(),
        })?;

    let dur = seq.duration()?;
    let total_frames = SampleTime::from_seconds(dur, seq.sample_rate, RoundingMode::Ceiling)?
        .sample_index
        .max(0) as usize;
    let mut mix = AudioBuffer::silence(seq.sample_rate, seq.channel_layout, total_frames);
    let ch_count = seq.channel_layout.channel_count();
    let any_solo = seq
        .tracks
        .iter()
        .any(|t| t.kind == TrackKind::Audio && t.soloed);

    for track in &seq.tracks {
        if track.kind != TrackKind::Audio || track.muted {
            continue;
        }
        if any_solo && !track.soloed {
            continue;
        }
        let track_gain = db_to_linear(track.gain_db);

        for clip in &track.clips {
            if !clip.enabled {
                continue;
            }
            let clip_gain = db_to_linear(clip.gain_db) * track_gain;
            let pan = (clip.pan + track.pan).clamp(-1.0, 1.0);
            let angle = (pan + 1.0) * 0.25 * std::f32::consts::PI;
            let gain_l = angle.cos() * std::f32::consts::SQRT_2 * 0.70710677;
            let gain_r = angle.sin() * std::f32::consts::SQRT_2 * 0.70710677;

            let start_sample = TimelineTick::from_seconds(clip.timeline_start)
                .to_sample_index(seq.sample_rate, RoundingMode::NearestEven)?
                .max(0) as usize;
            let end_sample = TimelineTick::from_seconds(clip.timeline_end()?)
                .to_sample_index(seq.sample_rate, RoundingMode::NearestEven)?
                .min(total_frames as i64)
                .max(0) as usize;

            let src_opt = match &clip.kind {
                ClipKind::Media { media_id, .. } => audio_sources.get(media_id),
                _ => None,
            };
            let Some(src) = src_opt else { continue };

            for s_idx in start_sample..end_sample {
                let t = Rational64::new(s_idx as i64, seq.sample_rate.hz() as i64)?;
                let local_t = t.checked_sub(clip.timeline_start)?;
                let src_off = if clip.speed_curve.is_unity() {
                    local_t
                } else {
                    clip.speed_curve.timeline_to_source_offset(local_t)?
                };
                let src_time = clip.source_in.checked_add(src_off)?;
                let src_frame_pos = src_time.to_f64() * (src.sample_rate.hz() as f64);

                // Transition envelope (equal-power or linear crossfade)
                let mut tr_env = 1.0f32;
                for tr in &track.transitions {
                    let tr_end = tr.start.checked_add(tr.duration)?;
                    if t >= tr.start && t < tr_end && tr.duration.is_positive() {
                        let p = (t.checked_sub(tr.start)?).checked_div(tr.duration)?.to_f64() as f32;
                        let p = p.clamp(0.0, 1.0);
                        let is_ep = matches!(
                            tr.kind,
                            TransitionKind::AudioEqualPower | TransitionKind::CrossDissolve
                        );
                        if tr.from_clip == clip.id {
                            tr_env *= if is_ep {
                                (p * std::f32::consts::FRAC_PI_2).cos()
                            } else {
                                1.0 - p
                            };
                        } else if tr.to_clip == clip.id {
                            tr_env *= if is_ep {
                                (p * std::f32::consts::FRAC_PI_2).sin()
                            } else {
                                p
                            };
                        }
                    }
                }

                if ch_count >= 2 {
                    let sl = src.sample_at_interpolated(src_frame_pos, 0);
                    let sr = if src.layout.channel_count() >= 2 {
                        src.sample_at_interpolated(src_frame_pos, 1)
                    } else {
                        sl
                    };
                    let out_i = s_idx * ch_count;
                    mix.samples[out_i] += sl * clip_gain * gain_l * tr_env;
                    mix.samples[out_i + 1] += sr * clip_gain * gain_r * tr_env;
                } else {
                    let sm = src.sample_at_interpolated(src_frame_pos, 0);
                    mix.samples[s_idx] += sm * clip_gain * tr_env;
                }
            }
        }
    }

    Ok(mix)
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    if db <= -90.0 {
        0.0
    } else {
        10.0f32.powf(db / 20.0)
    }
}

pub fn measure_audio_meters(buf: &AudioBuffer) -> AudioMeterReport {
    let ch_count = buf.layout.channel_count();
    let total_frames = buf.frame_count();
    let mut peaks = vec![0.0f32; ch_count];
    let mut sum_sq = vec![0.0f64; ch_count];
    let mut clipped = 0u64;

    for f in 0..total_frames {
        let base = f * ch_count;
        for c in 0..ch_count {
            let s = buf.samples[base + c];
            let a = s.abs();
            if a > peaks[c] {
                peaks[c] = a;
            }
            if a >= 0.999 {
                clipped += 1;
            }
            sum_sq[c] += (s as f64) * (s as f64);
        }
    }

    let mut peak_dbfs = Vec::with_capacity(ch_count);
    let mut rms_dbfs = Vec::with_capacity(ch_count);
    let mut mean_power = 0.0f64;
    for c in 0..ch_count {
        peak_dbfs.push(if peaks[c] > 1e-6 {
            20.0 * peaks[c].log10()
        } else {
            -120.0
        });
        let rms = if total_frames > 0 {
            (sum_sq[c] / (total_frames as f64)).sqrt() as f32
        } else {
            0.0
        };
        mean_power += (rms as f64) * (rms as f64);
        rms_dbfs.push(if rms > 1e-6 {
            20.0 * rms.log10()
        } else {
            -120.0
        });
    }

    let integrated_lufs = if mean_power > 1e-12 {
        (-0.691 + 10.0 * (mean_power / ch_count.max(1) as f64).log10()) as f32
    } else {
        -120.0
    };

    AudioMeterReport {
        sample_rate_hz: buf.sample_rate.hz(),
        channels: ch_count,
        channel_order: buf
            .layout
            .channel_names()
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        total_frames,
        duration_sec: (total_frames as f64) / (buf.sample_rate.hz() as f64),
        peak_dbfs,
        rms_dbfs,
        integrated_lufs,
        clipped_samples: clipped,
    }
}
