//! Strongly-typed IDs, color space tags, alpha semantics, config versions, and resource budgets.

use crate::error::{CutlineError, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

pub const CURRENT_PROJECT_SCHEMA_VERSION: u32 = 1;
pub const MIN_SUPPORTED_PROJECT_SCHEMA_VERSION: u32 = 1;

macro_rules! define_id {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub struct $name(pub Uuid);

        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            pub fn deterministic(namespace: &str, name: &str) -> Self {
                let ns = Uuid::new_v5(&Uuid::NAMESPACE_OID, namespace.as_bytes());
                Self(Uuid::new_v5(&ns, name.as_bytes()))
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

define_id!(MediaId);
define_id!(SequenceId);
define_id!(TrackId);
define_id!(ClipId);
define_id!(MarkerId);
define_id!(TransitionId);

/// Color spaces supported across media ingest, linear compositing, preview, and export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ColorSpace {
    #[default]
    Srgb,
    LinearSrgb,
    Rec709,
    LinearRec709,
    DisplayP3,
    Rec2020,
    Rec2100Pq,
    Rec2100Hlg,
    AcesCg,
}

impl ColorSpace {
    pub const fn is_linear(self) -> bool {
        matches!(self, Self::LinearSrgb | Self::LinearRec709 | Self::AcesCg)
    }

    pub const fn is_hdr(self) -> bool {
        matches!(self, Self::Rec2100Pq | Self::Rec2100Hlg)
    }

    pub const fn ocio_name(self) -> &'static str {
        match self {
            Self::Srgb => "sRGB - Texture",
            Self::LinearSrgb => "Linear sRGB",
            Self::Rec709 => "Rec.709 (Display)",
            Self::LinearRec709 => "Linear Rec.709 (sRGB)",
            Self::DisplayP3 => "Display P3",
            Self::Rec2020 => "Rec.2020",
            Self::Rec2100Pq => "Rec.2100 PQ",
            Self::Rec2100Hlg => "Rec.2100 HLG",
            Self::AcesCg => "ACEScg",
        }
    }
}

/// Alpha channel premultiplication semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AlphaMode {
    Straight,
    #[default]
    Premultiplied,
    Opaque,
}

/// Pixel memory layout for rendered frames and tile buffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PixelFormat {
    Rgba8,
    #[default]
    Rgba32F,
    Yuv420p8,
}

/// Audio channel layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AudioChannelLayout {
    Mono,
    #[default]
    Stereo,
    Surround51,
}

impl AudioChannelLayout {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
        }
    }

    pub const fn channel_names(self) -> &'static [&'static str] {
        match self {
            Self::Mono => &["M"],
            Self::Stereo => &["L", "R"],
            Self::Surround51 => &["L", "R", "C", "LFE", "Ls", "Rs"],
        }
    }
}

/// Frame dimensions in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
}

impl Dimensions {
    pub const HD_1080P: Self = Self {
        width: 1920,
        height: 1080,
    };
    pub const UHD_4K: Self = Self {
        width: 3840,
        height: 2160,
    };
    pub const PROXY_540P: Self = Self {
        width: 960,
        height: 540,
    };

    pub fn validate(self) -> Result<Self> {
        if self.width == 0 || self.height == 0 {
            return Err(CutlineError::InvalidConfig {
                reason: format!("dimensions must be non-zero, got {}x{}", self.width, self.height),
            });
        }
        Ok(self)
    }

    pub const fn pixel_count(self) -> usize {
        (self.width as usize) * (self.height as usize)
    }
}

impl Default for Dimensions {
    fn default() -> Self {
        Self::HD_1080P
    }
}

/// Explicit schema version tag checked before mutating state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigVersion {
    pub major: u32,
    pub minor: u32,
}

impl ConfigVersion {
    pub const CURRENT: Self = Self {
        major: CURRENT_PROJECT_SCHEMA_VERSION,
        minor: 0,
    };

    pub fn validate(self) -> Result<Self> {
        if self.major < MIN_SUPPORTED_PROJECT_SCHEMA_VERSION
            || self.major > CURRENT_PROJECT_SCHEMA_VERSION
        {
            return Err(CutlineError::IncompatibleConfigVersion {
                found: self.major,
                min: MIN_SUPPORTED_PROJECT_SCHEMA_VERSION,
                max: CURRENT_PROJECT_SCHEMA_VERSION,
            });
        }
        Ok(self)
    }
}

impl Default for ConfigVersion {
    fn default() -> Self {
        Self::CURRENT
    }
}

/// Measured runtime limits for memory, tile cache, and storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceBudget {
    pub config_version: ConfigVersion,
    pub max_tile_cache_bytes: u64,
    pub max_project_storage_bytes: u64,
    pub min_free_disk_bytes: u64,
    pub max_render_threads: usize,
    pub tile_size: u32,
}

impl Default for ResourceBudget {
    fn default() -> Self {
        Self {
            config_version: ConfigVersion::CURRENT,
            max_tile_cache_bytes: 512 * 1024 * 1024,
            max_project_storage_bytes: 5_000_000_000,
            min_free_disk_bytes: 100 * 1024 * 1024,
            max_render_threads: 8,
            tile_size: 256,
        }
    }
}

impl ResourceBudget {
    pub fn validate(self) -> Result<Self> {
        self.config_version.validate()?;
        if self.tile_size < 16 || !self.tile_size.is_power_of_two() {
            return Err(CutlineError::InvalidConfig {
                reason: format!("tile_size must be a power of two >= 16, got {}", self.tile_size),
            });
        }
        if self.max_project_storage_bytes > 5_000_000_000 {
            return Err(CutlineError::BudgetExceeded {
                resource: "max_project_storage_bytes".into(),
                limit: 5_000_000_000,
                requested: self.max_project_storage_bytes,
            });
        }
        Ok(self)
    }
}
