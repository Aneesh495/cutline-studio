//! Media registry, proxy generation and relinking, image I/O, privacy metadata scrubber,
//! multi-track audio mixer and LUFS metering, and ISO-BMFF MP4 + OpenH264 codecs.

pub mod audio;
pub mod exif_full;
pub mod image_io;
pub mod lut_io;
pub mod mp4;
pub mod mux_av;
pub mod privacy;
pub mod probe;
pub mod proxy;
pub mod raw_stream;
pub mod thumbnail;
pub mod waveform_cache;

pub use audio::{
    decode_wav, encode_wav, measure_audio_meters, mix_sequence_audio, AudioBuffer,
    AudioMeterReport,
};
pub use exif_full::{parse_tiff_exif_block, ExifSummary};
pub use image_io::{load_image, save_image, ImageExportFormat, ImageSaveOptions};
pub use lut_io::parse_3dl_lut;
pub use mp4::{
    decode_mp4_h264_frames, encode_h264_mp4, probe_external_ffmpeg, CodecBackendStatus,
    Mp4EncodeOptions,
};
pub use mux_av::encode_av_mp4;
pub use privacy::{
    inject_synthetic_exif_tags, inspect_privacy_metadata, scrub_file_metadata, PrivacyAuditReport,
};
pub use probe::{probe_mp4_container, MediaProbeReport, Mp4AtomSummary};
pub use proxy::{
    generate_proxy_asset, import_media_entry, relink_media_asset, sha256_file,
    verify_masters_online, MediaSourceProvider,
};
pub use raw_stream::{read_y4m_stream, save_exr_hdr, write_y4m_stream};
pub use thumbnail::{build_filmstrip_sheet, detect_scene_cuts, SceneCutEvent};
pub use waveform_cache::{
    build_waveform_mipmap, estimate_audio_sync_offset, PeakBucket, WaveformMipmap,
};
