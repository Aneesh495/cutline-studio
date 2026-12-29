//! Rights-cleared synthetic media generator and demo project bootstrapper.

use cs_color::BlendMode;
use cs_core::{
    AlphaMode, AudioChannelLayout, ClipId, ColorSpace, Dimensions, MarkerId, MediaId, Rational64,
    Result, SampleRate, Timebase, VfrFrameEntry, VfrFrameTable,
};
use cs_media::{
    encode_h264_mp4, encode_wav, generate_proxy_asset, import_media_entry,
    inject_synthetic_exif_tags, save_image, AudioBuffer, ImageExportFormat, ImageSaveOptions,
    Mp4EncodeOptions,
};
use cs_photo::{
    CropRect, CurvePoint, LocalAdjustment, LocalMaskShape, PhotoBuffer, PhotoEditStack,
    PhotoPreset, SplineCurve,
};
use cs_timeline::{
    Clip, ClipKind, ClipTransform, Marker, Project, Sequence, SpeedCurve, SpeedKeyframe,
    SpeedRampMode, SubtitleCue,
};
use cs_undo::save_project_atomic;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DemoWorkspace {
    pub root_dir: PathBuf,
    pub project_path: PathBuf,
    pub still_chart_path: PathBuf,
    pub video_2997_path: PathBuf,
    pub video_vfr_path: PathBuf,
    pub audio_alt_path: PathBuf,
    pub media_ids: DemoMediaIds,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DemoMediaIds {
    pub still_chart: MediaId,
    pub video_2997: MediaId,
    pub video_vfr: MediaId,
    pub audio_alt: MediaId,
}

/// Generates a calibrated 6-patch color checker image with crisp geometric boundaries.
pub fn synthesize_color_patch_still(width: u32, height: u32) -> Result<PhotoBuffer> {
    let mut buf = PhotoBuffer::new(width, height, ColorSpace::Srgb, AlphaMode::Opaque)?;
    let patches: [[f32; 3]; 6] = [
        [0.80, 0.20, 0.20], // Red patch
        [0.20, 0.75, 0.25], // Green patch
        [0.18, 0.30, 0.82], // Blue patch
        [0.88, 0.76, 0.18], // Yellow patch
        [0.50, 0.50, 0.50], // Neutral 50% gray
        [0.92, 0.92, 0.92], // White patch
    ];
    for y in 0..height {
        for x in 0..width {
            let col = ((x * 3) / width).min(2);
            let row = ((y * 2) / height).min(1);
            let idx = (row * 3 + col) as usize;
            let c = patches[idx];
            buf.set_pixel(x, y, [c[0], c[1], c[2], 1.0]);
        }
    }
    Ok(buf)
}

/// Generates synthetic video frames with a moving frame counter bar and color swatches.
pub fn synthesize_video_frames(
    width: u32,
    height: u32,
    frame_count: usize,
    base_hue_shift: f32,
) -> Result<Vec<PhotoBuffer>> {
    let mut frames = Vec::with_capacity(frame_count);
    for f in 0..frame_count {
        let mut buf = PhotoBuffer::new(width, height, ColorSpace::Srgb, AlphaMode::Opaque)?;
        let phase = (f as f32) / (frame_count.max(1) as f32);
        let bar_x = ((phase * (width as f32)) as u32).min(width.saturating_sub(16));
        for y in 0..height {
            let gy = (y as f32) / (height as f32);
            for x in 0..width {
                let gx = (x as f32) / (width as f32);
                let in_bar = x >= bar_x && x < bar_x + 12 && y < height / 4;
                let px = if in_bar {
                    [0.95, 0.95, 0.95, 1.0]
                } else if y > (height * 3) / 4 {
                    // Bottom reference strip for color patch sampling
                    if x < width / 2 {
                        [0.2, 0.6, 0.85, 1.0]
                    } else {
                        [0.85, 0.45, 0.2, 1.0]
                    }
                } else {
                    [
                        (0.15 + 0.55 * gx + base_hue_shift).clamp(0.0, 1.0),
                        (0.2 + 0.5 * gy).clamp(0.0, 1.0),
                        (0.35 + 0.4 * phase).clamp(0.0, 1.0),
                        1.0,
                    ]
                };
                buf.set_pixel(x, y, px);
            }
        }
        frames.push(buf);
    }
    Ok(frames)
}

/// Generates stereo 48kHz audio with distinct L (440 Hz) and R (660 Hz) tones plus
/// short cue-point impulse bursts at integer second landmarks.
pub fn synthesize_stereo_test_audio(duration_sec: f64, sample_rate: SampleRate) -> AudioBuffer {
    let total_frames = (duration_sec * (sample_rate.hz() as f64)).round() as usize;
    let mut samples = Vec::with_capacity(total_frames * 2);
    let sr = sample_rate.hz() as f32;
    for i in 0..total_frames {
        let t = (i as f32) / sr;
        let is_cue = (t.fract() * sr) < 48.0; // 1 ms impulse at every exact second
        let amp = if is_cue { 0.75 } else { 0.22 };
        let l = (TAU * 440.0 * t).sin() * amp;
        let r = (TAU * 660.0 * t).sin() * amp;
        samples.push(l);
        samples.push(r);
    }
    AudioBuffer {
        sample_rate,
        layout: AudioChannelLayout::Stereo,
        samples,
    }
}

/// Creates a complete editable Cutline Studio demo project with rights-cleared synthetic media,
/// proxies, stills, 29.97 DF + VFR clips, speed ramp, color stack, J/L cut, and captions.
pub fn bootstrap_demo_project(
    out_dir: &Path,
) -> Result<(Project, DemoWorkspace, HashMap<MediaId, AudioBuffer>)> {
    fs::create_dir_all(out_dir)?;
    let media_dir = out_dir.join("media");
    let proxy_dir = out_dir.join("proxies");
    fs::create_dir_all(&media_dir)?;
    fs::create_dir_all(&proxy_dir)?;

    // 1. Calibrated still with synthetic EXIF GPS/Serial tags
    let still_path = media_dir.join("still_chart.png");
    let still_buf = synthesize_color_patch_still(320, 180)?;
    save_image(
        &still_buf,
        &still_path,
        ImageSaveOptions {
            format: ImageExportFormat::Png,
            strip_privacy_metadata: false,
            jpeg_quality: 95,
        },
    )?;
    inject_synthetic_exif_tags(&still_path, "40.4259N,86.9081W", "CAM-SN-44021", "CutlineTest")?;

    let mut still_entry = import_media_entry(
        "Color Chart Still",
        &still_path,
        true,
        true,
        false,
        Dimensions {
            width: 320,
            height: 180,
        },
        Timebase::Fps29_97 { drop_frame: true },
        Rational64::from_int(10),
        ColorSpace::Srgb,
        None,
    )?;
    generate_proxy_asset(&mut still_entry, &proxy_dir, Some(&[still_buf]))?;
    still_entry.photo_stack.crop = CropRect {
        x: 0.05,
        y: 0.05,
        width: 0.90,
        height: 0.90,
        straighten_deg: 0.0,
    };
    still_entry.photo_stack.exposure_ev = 0.25;

    // 2. 29.97 DF MP4 clip (60 frames = ~2.002s)
    let v2997_path = media_dir.join("clip_2997df.mp4");
    let v2997_frames = synthesize_video_frames(320, 180, 60, 0.0)?;
    encode_h264_mp4(
        &v2997_frames,
        &v2997_path,
        Mp4EncodeOptions {
            width: 320,
            height: 180,
            fps: Timebase::Fps29_97 { drop_frame: true }.fps(),
            bitrate_bps: 1_200_000,
        },
    )?;
    let mut v2997_entry = import_media_entry(
        "B-Roll 29.97 DF",
        &v2997_path,
        false,
        true,
        false,
        Dimensions {
            width: 320,
            height: 180,
        },
        Timebase::Fps29_97 { drop_frame: true },
        Rational64::from_int(2),
        ColorSpace::Rec709,
        None,
    )?;
    generate_proxy_asset(&mut v2997_entry, &proxy_dir, Some(&v2997_frames))?;

    // 3. VFR phone clip (48 frames with alternating frame durations)
    let vfr_path = media_dir.join("phone_vfr.mp4");
    let vfr_frames = synthesize_video_frames(320, 180, 48, 0.2)?;
    encode_h264_mp4(
        &vfr_frames,
        &vfr_path,
        Mp4EncodeOptions {
            width: 320,
            height: 180,
            fps: Rational64::from_int(24),
            bitrate_bps: 1_000_000,
        },
    )?;
    let mut vfr_entries = Vec::new();
    let mut pts_cursor = Rational64::ZERO;
    for i in 0..48u64 {
        let dur = match i % 3 {
            0 => Rational64::new(1, 30)?,
            1 => Rational64::new(1, 20)?,
            _ => Rational64::new(1, 24)?,
        };
        vfr_entries.push(VfrFrameEntry {
            source_frame: i,
            pts: pts_cursor,
            duration: dur,
            is_keyframe: i % 16 == 0,
        });
        pts_cursor = pts_cursor.checked_add(dur)?;
    }
    let vfr_table = VfrFrameTable::new(vfr_entries)?;
    let vfr_dur = vfr_table.total_duration();
    let mut vfr_entry = import_media_entry(
        "Phone Clip VFR",
        &vfr_path,
        false,
        true,
        false,
        Dimensions {
            width: 320,
            height: 180,
        },
        Timebase::Fps24,
        vfr_dur,
        ColorSpace::DisplayP3,
        Some(vfr_table),
    )?;
    generate_proxy_asset(&mut vfr_entry, &proxy_dir, Some(&vfr_frames))?;

    // 4. Alternate 48kHz stereo audio
    let audio_path = media_dir.join("alt_audio.wav");
    let audio_buf = synthesize_stereo_test_audio(8.0, SampleRate::HZ_48000);
    encode_wav(&audio_buf, &audio_path)?;
    let audio_entry = import_media_entry(
        "Alternate Stereo Audio",
        &audio_path,
        false,
        false,
        true,
        Dimensions {
            width: 320,
            height: 180,
        },
        Timebase::Fps29_97 { drop_frame: true },
        Rational64::from_int(8),
        ColorSpace::Srgb,
        None,
    )?;

    let ids = DemoMediaIds {
        still_chart: still_entry.id,
        video_2997: v2997_entry.id,
        video_vfr: vfr_entry.id,
        audio_alt: audio_entry.id,
    };

    // Build main sequence (320x180 @ 29.97 DF)
    let mut seq = Sequence::new(
        "Cutline Demo Sequence",
        Timebase::Fps29_97 { drop_frame: true },
        Dimensions {
            width: 320,
            height: 180,
        },
    )?;
    let v1 = seq.tracks[0].id;
    let a1 = seq.tracks[1].id;
    let s1 = seq.tracks[2].id;

    // Clip 1: Still photo 0..2s with color grade & local mask
    let mut still_stack = PhotoEditStack::default();
    still_stack.exposure_ev = 0.25;
    still_stack.temperature_kelvin = 6000.0;
    still_stack.curves.master = SplineCurve::new(vec![
        CurvePoint { x: 0.0, y: 0.0 },
        CurvePoint { x: 0.5, y: 0.54 },
        CurvePoint { x: 1.0, y: 1.0 },
    ])?;
    still_stack.local_adjustments.push(LocalAdjustment {
        id: "vignette-boost".into(),
        enabled: true,
        mask: LocalMaskShape::Radial {
            center_x: 0.5,
            center_y: 0.5,
            radius_x: 0.4,
            radius_y: 0.4,
            feather: 0.35,
            invert: false,
        },
        exposure_ev: 0.15,
        saturation: 0.1,
        temperature_shift: 0.0,
        clarity: 0.0,
    });

    seq.track_mut(v1)?.clips.push(Clip {
        id: ClipId::new(),
        name: "Color Chart Intro".into(),
        kind: ClipKind::Media {
            media_id: ids.still_chart,
            is_still: true,
        },
        timeline_start: Rational64::ZERO,
        timeline_duration: Rational64::from_int(2),
        source_in: Rational64::ZERO,
        source_out: Rational64::from_int(2),
        link_group_id: None,
        jl_audio_offset: Rational64::ZERO,
        speed_curve: SpeedCurve::default(),
        transform: ClipTransform::default(),
        photo_stack: still_stack,
        masks: Vec::new(),
        blend_mode: BlendMode::Normal,
        alpha_mode: AlphaMode::Opaque,
        gain_db: 0.0,
        pan: 0.0,
        enabled: true,
    });

    // Clip 2: 29.97 DF video 2..4s with speed ramp (0.75x -> 1.25x)
    seq.track_mut(v1)?.clips.push(Clip {
        id: ClipId::new(),
        name: "29.97 DF Speed Ramp".into(),
        kind: ClipKind::Media {
            media_id: ids.video_2997,
            is_still: false,
        },
        timeline_start: Rational64::from_int(2),
        timeline_duration: Rational64::from_int(2),
        source_in: Rational64::ZERO,
        source_out: Rational64::from_int(2),
        link_group_id: None,
        jl_audio_offset: Rational64::ZERO,
        speed_curve: SpeedCurve::new(vec![
            SpeedKeyframe {
                timeline_offset: Rational64::ZERO,
                speed: Rational64::new(3, 4)?,
                mode: SpeedRampMode::Linear,
            },
            SpeedKeyframe {
                timeline_offset: Rational64::from_int(2),
                speed: Rational64::new(5, 4)?,
                mode: SpeedRampMode::Linear,
            },
        ])?,
        transform: ClipTransform::default(),
        photo_stack: PhotoEditStack::default(),
        masks: Vec::new(),
        blend_mode: BlendMode::Normal,
        alpha_mode: AlphaMode::Opaque,
        gain_db: 0.0,
        pan: 0.0,
        enabled: true,
    });

    // Clip 3: VFR phone clip 4..5.5s
    seq.track_mut(v1)?.clips.push(Clip {
        id: ClipId::new(),
        name: "VFR Phone Clip".into(),
        kind: ClipKind::Media {
            media_id: ids.video_vfr,
            is_still: false,
        },
        timeline_start: Rational64::from_int(4),
        timeline_duration: Rational64::new(3, 2)?,
        source_in: Rational64::ZERO,
        source_out: Rational64::new(3, 2)?,
        link_group_id: None,
        jl_audio_offset: Rational64::ZERO,
        speed_curve: SpeedCurve::default(),
        transform: ClipTransform::default(),
        photo_stack: PhotoEditStack::default(),
        masks: Vec::new(),
        blend_mode: BlendMode::Normal,
        alpha_mode: AlphaMode::Opaque,
        gain_db: 0.0,
        pan: 0.0,
        enabled: true,
    });

    // Audio track A1 with J-cut starting at 0..5.5s
    seq.track_mut(a1)?.clips.push(Clip {
        id: ClipId::new(),
        name: "Alt Stereo Bed".into(),
        kind: ClipKind::Media {
            media_id: ids.audio_alt,
            is_still: false,
        },
        timeline_start: Rational64::ZERO,
        timeline_duration: Rational64::new(11, 2)?,
        source_in: Rational64::ZERO,
        source_out: Rational64::new(11, 2)?,
        link_group_id: None,
        jl_audio_offset: Rational64::new(-1, 2)?,
        speed_curve: SpeedCurve::default(),
        transform: ClipTransform::default(),
        photo_stack: PhotoEditStack::default(),
        masks: Vec::new(),
        blend_mode: BlendMode::Normal,
        alpha_mode: AlphaMode::Opaque,
        gain_db: -1.5,
        pan: 0.0,
        enabled: true,
    });

    // Subtitle track S1
    seq.track_mut(s1)?.subtitle_cues.push(SubtitleCue {
        id: "sub-1".into(),
        start: Rational64::from_int(1),
        end: Rational64::from_int(4),
        text: "CUTLINE STUDIO DEMO".into(),
        font_family: "CutlineSans".into(),
        font_size: 20.0,
        color_rgba: [255, 255, 255, 255],
        position_y: 0.85,
    });

    seq.markers.push(Marker {
        id: MarkerId::new(),
        time: Rational64::from_int(2),
        duration: Rational64::ZERO,
        label: "Speed Ramp Cue".into(),
        note: "Transition to 29.97 DF speed ramp".into(),
        color: "CYAN".into(),
    });

    let mut project = Project::new("Cutline Studio Demo", seq)?;
    project.media.insert(still_entry.id, still_entry);
    project.media.insert(v2997_entry.id, v2997_entry);
    project.media.insert(vfr_entry.id, vfr_entry);
    project.media.insert(audio_entry.id, audio_entry);
    project.photo_presets.push(PhotoPreset {
        name: "Warm Daylight +0.25EV".into(),
        description: "Balanced contrast curve with subtle exposure lift".into(),
        preserve_crop: true,
        stack: PhotoEditStack {
            exposure_ev: 0.25,
            temperature_kelvin: 5800.0,
            contrast: 0.12,
            ..PhotoEditStack::default()
        },
    });

    let project_path = out_dir.join("project.cutline.json");
    save_project_atomic(&project, &project_path)?;

    let mut audio_map = HashMap::new();
    audio_map.insert(ids.audio_alt, audio_buf);

    let ws = DemoWorkspace {
        root_dir: out_dir.to_path_buf(),
        project_path,
        still_chart_path: still_path,
        video_2997_path: v2997_path,
        video_vfr_path: vfr_path,
        audio_alt_path: audio_path,
        media_ids: ids,
    };

    Ok((project, ws, audio_map))
}
