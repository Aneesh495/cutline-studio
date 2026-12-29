//! Standard video and photo export presets.

use cs_core::{ColorSpace, Dimensions, Rational64, SampleRate};
use cs_media::ImageExportFormat;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportPresetKind {
    YouTube1080pRec709,
    Master4kRec709,
    Hdr10Rec2100Pq,
    WebPreview540p,
    PhotoJpegClean,
    PhotoPngArchival,
    PhotoTiff16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportPreset {
    pub kind: ExportPresetKind,
    pub name: String,
    pub dimensions: Dimensions,
    pub fps: Option<Rational64>,
    pub color_space: ColorSpace,
    pub sample_rate: SampleRate,
    pub bitrate_bps: u32,
    pub strip_privacy_metadata: bool,
    pub photo_format: ImageExportFormat,
}

impl ExportPreset {
    pub fn from_kind(kind: ExportPresetKind) -> Self {
        match kind {
            ExportPresetKind::YouTube1080pRec709 => Self {
                kind,
                name: "YouTube 1080p (Rec.709 H.264 + WAV)".into(),
                dimensions: Dimensions::HD_1080P,
                fps: None,
                color_space: ColorSpace::Rec709,
                sample_rate: SampleRate::HZ_48000,
                bitrate_bps: 12_000_000,
                strip_privacy_metadata: true,
                photo_format: ImageExportFormat::Png,
            },
            ExportPresetKind::Master4kRec709 => Self {
                kind,
                name: "Master 4K UHD (Rec.709 H.264 + 48kHz Audio)".into(),
                dimensions: Dimensions::UHD_4K,
                fps: None,
                color_space: ColorSpace::Rec709,
                sample_rate: SampleRate::HZ_48000,
                bitrate_bps: 35_000_000,
                strip_privacy_metadata: true,
                photo_format: ImageExportFormat::Tiff,
            },
            ExportPresetKind::Hdr10Rec2100Pq => Self {
                kind,
                name: "HDR10 Master (Rec.2100 PQ)".into(),
                dimensions: Dimensions::UHD_4K,
                fps: None,
                color_space: ColorSpace::Rec2100Pq,
                sample_rate: SampleRate::HZ_48000,
                bitrate_bps: 40_000_000,
                strip_privacy_metadata: true,
                photo_format: ImageExportFormat::Tiff,
            },
            ExportPresetKind::WebPreview540p => Self {
                kind,
                name: "Web Review Proxy 540p".into(),
                dimensions: Dimensions::PROXY_540P,
                fps: None,
                color_space: ColorSpace::Srgb,
                sample_rate: SampleRate::HZ_48000,
                bitrate_bps: 2_500_000,
                strip_privacy_metadata: true,
                photo_format: ImageExportFormat::Jpeg,
            },
            ExportPresetKind::PhotoJpegClean => Self {
                kind,
                name: "Photo Web JPEG (Privacy Scrubbed)".into(),
                dimensions: Dimensions::HD_1080P,
                fps: None,
                color_space: ColorSpace::Srgb,
                sample_rate: SampleRate::HZ_48000,
                bitrate_bps: 0,
                strip_privacy_metadata: true,
                photo_format: ImageExportFormat::Jpeg,
            },
            ExportPresetKind::PhotoPngArchival => Self {
                kind,
                name: "Photo Archival PNG".into(),
                dimensions: Dimensions::HD_1080P,
                fps: None,
                color_space: ColorSpace::Srgb,
                sample_rate: SampleRate::HZ_48000,
                bitrate_bps: 0,
                strip_privacy_metadata: true,
                photo_format: ImageExportFormat::Png,
            },
            ExportPresetKind::PhotoTiff16 => Self {
                kind,
                name: "Photo Print TIFF".into(),
                dimensions: Dimensions::HD_1080P,
                fps: None,
                color_space: ColorSpace::DisplayP3,
                sample_rate: SampleRate::HZ_48000,
                bitrate_bps: 0,
                strip_privacy_metadata: false,
                photo_format: ImageExportFormat::Tiff,
            },
        }
    }
}
