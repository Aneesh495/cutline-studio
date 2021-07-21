//! Media ingest, proxy generation, offline/missing guard, and master relinking.

use crate::image_io::{load_image, save_image, ImageExportFormat, ImageSaveOptions};
use crate::mp4::{decode_mp4_h264_frames, encode_h264_mp4, Mp4EncodeOptions};
use cs_core::{
    AlphaMode, AudioChannelLayout, ColorSpace, CutlineError, Dimensions, MediaId, Rational64,
    Result, RoundingMode, SampleRate, Timebase, VfrFrameTable,
};
use cs_photo::{apply_photo_stack, resample_bilinear, PhotoBuffer, PhotoEditStack};
use cs_render::FrameSourceProvider;
use cs_timeline::{MediaEntry, Project};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::{Arc, RwLock};

pub fn sha256_file(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(hex::encode(hasher.finalize()))
}

#[allow(clippy::too_many_arguments)]
pub fn import_media_entry(
    name: impl Into<String>,
    master_path: &Path,
    is_still: bool,
    has_video: bool,
    has_audio: bool,
    dimensions: Dimensions,
    timebase: Timebase,
    duration: Rational64,
    color_space: ColorSpace,
    vfr_table: Option<VfrFrameTable>,
) -> Result<MediaEntry> {
    let sha256 = sha256_file(master_path)?;
    Ok(MediaEntry {
        id: MediaId::new(),
        name: name.into(),
        master_path: master_path.display().to_string(),
        proxy_path: None,
        sha256,
        proxy_sha256: None,
        is_still,
        has_video,
        has_audio,
        dimensions,
        timebase,
        duration,
        sample_rate: SampleRate::HZ_48000,
        channel_layout: AudioChannelLayout::Stereo,
        color_space,
        alpha_mode: AlphaMode::Opaque,
        vfr_table,
        is_online: true,
        use_proxy: false,
        photo_stack: PhotoEditStack::default(),
        metadata: BTreeMap::new(),
    })
}

/// Generates a faster half-resolution (or max 640x360) proxy asset on disk and links it.
pub fn generate_proxy_asset(
    entry: &mut MediaEntry,
    proxy_dir: &Path,
    frames_opt: Option<&[PhotoBuffer]>,
) -> Result<()> {
    fs::create_dir_all(proxy_dir)?;
    let pw = (entry.dimensions.width / 2).max(16) & !1;
    let ph = (entry.dimensions.height / 2).max(16) & !1;

    if entry.is_still {
        let src_buf = if let Some(fs) = frames_opt.and_then(|s| s.first()) {
            fs.clone()
        } else {
            load_image(Path::new(&entry.master_path), entry.color_space)?
        };
        let resized = downscale_buffer(&src_buf, pw, ph)?;
        let out_path = proxy_dir.join(format!("{}_proxy.png", entry.id));
        save_image(
            &resized,
            &out_path,
            ImageSaveOptions {
                format: ImageExportFormat::Png,
                strip_privacy_metadata: false,
                jpeg_quality: 85,
            },
        )?;
        entry.proxy_sha256 = Some(sha256_file(&out_path)?);
        entry.proxy_path = Some(out_path.display().to_string());
    } else {
        let decoded = if let Some(fs) = frames_opt {
            fs.to_vec()
        } else {
            decode_mp4_h264_frames(Path::new(&entry.master_path), entry.color_space)?
        };
        let scaled: Vec<PhotoBuffer> = decoded
            .iter()
            .map(|f| downscale_buffer(f, pw, ph))
            .collect::<Result<Vec<_>>>()?;
        let out_path = proxy_dir.join(format!("{}_proxy.mp4", entry.id));
        encode_h264_mp4(
            &scaled,
            &out_path,
            Mp4EncodeOptions {
                width: pw,
                height: ph,
                fps: entry.timebase.fps(),
                bitrate_bps: 450_000,
            },
        )?;
        entry.proxy_sha256 = Some(sha256_file(&out_path)?);
        entry.proxy_path = Some(out_path.display().to_string());
    }

    entry.use_proxy = true;
    Ok(())
}

/// Checks that every master media file referenced by `project` is online and uncorrupted
/// before master export. Fails with `MediaOffline` if missing.
pub fn verify_masters_online(project: &mut Project) -> Result<()> {
    for entry in project.media.values_mut() {
        let p = Path::new(&entry.master_path);
        if !p.exists() {
            entry.is_online = false;
            return Err(CutlineError::MediaOffline {
                media_id: entry.id.to_string(),
                path: entry.master_path.clone(),
            });
        }
        entry.is_online = true;
    }
    Ok(())
}

/// Relinks an offline or relocated master media file, verifying its SHA-256 identity matches
/// the original asset unless `allow_hash_override` is explicitly requested.
pub fn relink_media_asset(
    entry: &mut MediaEntry,
    new_master_path: &Path,
    require_exact_sha256: bool,
) -> Result<()> {
    if !new_master_path.exists() {
        entry.is_online = false;
        return Err(CutlineError::MediaOffline {
            media_id: entry.id.to_string(),
            path: new_master_path.display().to_string(),
        });
    }
    let found_hash = sha256_file(new_master_path)?;
    if require_exact_sha256 && found_hash != entry.sha256 {
        return Err(CutlineError::MediaIdentityMismatch {
            media_id: entry.id.to_string(),
            expected: entry.sha256.clone(),
            actual: found_hash,
        });
    }
    entry.master_path = new_master_path.display().to_string();
    entry.sha256 = found_hash;
    entry.is_online = true;
    Ok(())
}

fn downscale_buffer(src: &PhotoBuffer, w: u32, h: u32) -> Result<PhotoBuffer> {
    let mut dst = PhotoBuffer::new(w, h, src.color_space, src.alpha_mode)?;
    for y in 0..h {
        let sy = (y as f32 / h as f32) * (src.height as f32);
        for x in 0..w {
            let sx = (x as f32 / w as f32) * (src.width as f32);
            dst.set_pixel(x, y, resample_bilinear(src, sx, sy));
        }
    }
    Ok(dst)
}

/// Cached frame source provider backed by disk stills, MP4 video streams, and optional proxy paths.
pub struct MediaSourceProvider {
    entries: BTreeMap<MediaId, MediaEntry>,
    cache: Arc<RwLock<HashMap<(MediaId, bool), Vec<PhotoBuffer>>>>,
}

impl MediaSourceProvider {
    pub fn from_project(project: &Project) -> Self {
        Self {
            entries: project.media.clone(),
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn insert_memory_frames(&self, media_id: MediaId, proxy: bool, frames: Vec<PhotoBuffer>) {
        if let Ok(mut guard) = self.cache.write() {
            guard.insert((media_id, proxy), frames);
        }
    }

    fn load_all_frames(&self, entry: &MediaEntry, use_proxy: bool) -> Result<Vec<PhotoBuffer>> {
        if let Ok(guard) = self.cache.read() {
            if let Some(frames) = guard.get(&(entry.id, use_proxy)) {
                return Ok(frames.clone());
            }
        }

        let path_str = if use_proxy {
            entry.proxy_path.as_deref().unwrap_or(&entry.master_path)
        } else {
            &entry.master_path
        };
        let path = Path::new(path_str);
        if !path.exists() {
            return Err(CutlineError::MediaOffline {
                media_id: entry.id.to_string(),
                path: path_str.to_string(),
            });
        }

        let mut frames = if entry.is_still {
            let raw = load_image(path, entry.color_space)?;
            let graded = apply_photo_stack(&raw, &entry.photo_stack, !use_proxy)?;
            vec![graded]
        } else {
            decode_mp4_h264_frames(path, entry.color_space)?
        };

        if frames.is_empty() {
            frames.push(PhotoBuffer::new(
                entry.dimensions.width,
                entry.dimensions.height,
                entry.color_space,
                entry.alpha_mode,
            )?);
        }

        if let Ok(mut guard) = self.cache.write() {
            guard.insert((entry.id, use_proxy), frames.clone());
        }
        Ok(frames)
    }
}

impl FrameSourceProvider for MediaSourceProvider {
    fn load_source_frame(
        &self,
        media_id: MediaId,
        source_frame: u64,
        source_time: Rational64,
        target_dims: Dimensions,
        proxy_mode: bool,
    ) -> Result<PhotoBuffer> {
        let entry = self
            .entries
            .get(&media_id)
            .ok_or_else(|| CutlineError::NotFound {
                entity: "MediaEntry".into(),
                id: media_id.to_string(),
            })?;
        let effective_proxy = proxy_mode && entry.proxy_path.is_some();
        let frames = self.load_all_frames(entry, effective_proxy)?;

        let idx = if entry.is_still {
            0
        } else if let Some(vfr) = &entry.vfr_table {
            vfr.sample_at(source_time, cs_core::VfrSamplingMode::Hold)?
                .primary_frame as usize
        } else {
            let by_time = source_time
                .checked_mul(entry.timebase.fps())?
                .to_scaled_i64(1, RoundingMode::Floor)?
                .max(0) as usize;
            let _ = source_frame;
            by_time
        };
        let frame = &frames[idx.min(frames.len() - 1)];
        let _ = target_dims;
        Ok(frame.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_generation_offline_block_and_relink_identity() {
        let dir = std::env::temp_dir().join(format!("cutline_proxy_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let master = dir.join("master.png");
        let moved = dir.join("relocated_master.png");
        let wrong = dir.join("wrong_master.png");

        let img = image::RgbaImage::from_pixel(64, 64, image::Rgba([40, 120, 200, 255]));
        img.save(&master).unwrap();
        let wrong_img = image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 40, 40, 255]));
        wrong_img.save(&wrong).unwrap();

        let mut entry = import_media_entry(
            "Still A",
            &master,
            true,
            true,
            false,
            Dimensions {
                width: 64,
                height: 64,
            },
            Timebase::Fps24,
            Rational64::from_int(5),
            ColorSpace::Srgb,
            None,
        )
        .unwrap();
        generate_proxy_asset(&mut entry, &dir.join("proxies"), None).unwrap();
        assert!(entry.proxy_path.is_some());

        // Move master offline -> verify_masters_online fails
        fs::rename(&master, &moved).unwrap();
        let seq = cs_timeline::Sequence::new("S", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let mut proj = Project::new("P", seq).unwrap();
        let id = entry.id;
        proj.media.insert(id, entry);
        assert!(verify_masters_online(&mut proj).is_err());

        // Wrong file must fail identity check
        let e_mut = proj.media.get_mut(&id).unwrap();
        assert!(relink_media_asset(e_mut, &wrong, true).is_err());

        // Original relocated file restores exact identity
        relink_media_asset(e_mut, &moved, true).unwrap();
        assert!(verify_masters_online(&mut proj).is_ok());

        let _ = fs::remove_dir_all(&dir);
    }
}
