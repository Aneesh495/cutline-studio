//! Media registry, proxy generation and relinking, image I/O, privacy metadata scrubber,
//! multi-track audio mixer and LUFS metering, and ISO-BMFF MP4 + OpenH264 codecs.

pub mod audio;
pub mod audio_resample_wav;
pub mod exif_full;
pub mod exr_multilayer;
pub mod image_io;
pub mod image_resize;
pub mod lut_io;
pub mod mov_atom_builder;
pub mod mov_prores_header;
pub mod mp4;
pub mod mp4_chapter_track;
pub mod mp4_dash_init;
pub mod mux_av;
pub mod mxf_op1a_lite;
pub mod privacy;
pub mod probe;
pub mod proxy;
pub mod proxy_manager;
pub mod proxy_sidecar;
pub mod raw_stream;
pub mod subtitle_burn_font;
pub mod thumbnail;
pub mod wav_bext;
pub mod waveform_cache;
pub mod webm_ivf;

pub use audio::{
    decode_wav, encode_wav, measure_audio_meters, mix_sequence_audio, AudioBuffer,
    AudioMeterReport,
};
pub use audio_resample_wav::{read_wav_f32, write_wav_f32};
pub use exif_full::{parse_tiff_exif_block, ExifSummary};
pub use exr_multilayer::{f16_bits_to_f32, f32_to_f16_bits, inspect_exr_header, write_exr_half_rgba, ExrInspectionReport};
pub use image_io::{load_image, save_image, ImageExportFormat, ImageSaveOptions};
pub use image_resize::{resize_bicubic_linear, BicubicKernel};
pub use lut_io::parse_3dl_lut;
pub use mov_atom_builder::{
    scan_bmff_top_boxes, scrub_mp4_top_privacy_file, strip_bmff_privacy_boxes, TopLevelBox,
};
pub use mov_prores_header::NclcColorAtom;
pub use mp4::{
    decode_mp4_h264_frames, encode_h264_mp4, probe_external_ffmpeg, CodecBackendStatus,
    Mp4EncodeOptions,
};
pub use mp4_chapter_track::{decode_mp4_chpl_box, encode_mp4_chpl_box, Mp4ChapterMarker};
pub use mp4_dash_init::{encode_fmp4_fragment, write_fmp4_fragments_file, Fmp4FragmentSpec};
pub use mux_av::encode_av_mp4;
pub use mxf_op1a_lite::{inspect_mxf_op1a, write_mxf_op1a_lite, MxfOp1aMetadata};
pub use privacy::{
    inject_synthetic_exif_tags, inspect_privacy_metadata, scrub_file_metadata, PrivacyAuditReport,
};
pub use probe::{probe_mp4_container, MediaProbeReport, Mp4AtomSummary};
pub use proxy::{
    generate_proxy_asset, import_media_entry, relink_media_asset, sha256_file,
    verify_masters_online, MediaSourceProvider,
};
pub use proxy_manager::{ProxyCacheEntry, ProxyCacheManifest, ProxyScaleTier};
pub use proxy_sidecar::{load_proxy_sidecar, ProxySidecarDescriptor};
pub use raw_stream::{read_y4m_stream, save_exr_hdr, write_y4m_stream};
pub use subtitle_burn_font::{
    layout_subtitle_lines, render_burned_subtitle_card, SubtitleBurnStyle,
};
pub use thumbnail::{build_filmstrip_sheet, detect_scene_cuts, SceneCutEvent};
pub use wav_bext::{encode_bext_chunk, read_bwf_bext, write_bwf_pcm16, BwfBextMetadata};
pub use waveform_cache::{
    build_waveform_mipmap, estimate_audio_sync_offset, PeakBucket, WaveformMipmap,
};
pub use webm_ivf::{read_ivf_container, write_ivf_container, IvfCodec, IvfFramePacket, IvfHeader};
