//! Media registry, proxy generation and relinking, image I/O, privacy metadata scrubber,
//! multi-track audio mixer and LUFS metering, and ISO-BMFF MP4 + OpenH264 codecs.

pub mod audio;
pub mod image_io;
pub mod mp4;
pub mod privacy;
pub mod proxy;

pub use audio::{
    decode_wav, encode_wav, measure_audio_meters, mix_sequence_audio, AudioBuffer,
    AudioMeterReport,
};
pub use image_io::{load_image, save_image, ImageExportFormat, ImageSaveOptions};
pub use mp4::{
    decode_mp4_h264_frames, encode_h264_mp4, probe_external_ffmpeg, CodecBackendStatus,
    Mp4EncodeOptions,
};
pub use privacy::{
    inject_synthetic_exif_tags, inspect_privacy_metadata, scrub_file_metadata, PrivacyAuditReport,
};
pub use proxy::{
    generate_proxy_asset, import_media_entry, relink_media_asset, verify_masters_online,
    MediaSourceProvider,
};
