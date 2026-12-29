//! Broadcast delivery profile validator checking even YUV420p encoder dimensions,
//! legal SMPTE timebases, sample-rate compatibility, and HDR transfer pairings.

use crate::error::{CutlineError, Result};
use crate::rational::SampleRate;
use crate::timecode::Timebase;
use crate::types::{ColorSpace, Dimensions};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileSanityReport {
    pub valid: bool,
    pub yuv420_aligned: bool,
    pub hdr_transfer: bool,
    pub notes: Vec<String>,
}

/// Validate a video export profile for hardware/software YUV420p encoder constraints.
pub fn validate_delivery_profile(
    dims: Dimensions,
    timebase: Timebase,
    sample_rate: SampleRate,
    color_space: ColorSpace,
) -> Result<ProfileSanityReport> {
    dims.validate()?;
    timebase.validate()?;

    let yuv420_aligned = (dims.width % 2 == 0) && (dims.height % 2 == 0);
    if !yuv420_aligned {
        return Err(CutlineError::InvalidConfig {
            reason: format!(
                "YUV420p H.264 delivery requires even dimensions, got {}x{}",
                dims.width, dims.height
            ),
        });
    }

    let mut notes = Vec::new();
    if ![44_100u32, 48_000, 96_000].contains(&sample_rate.0) {
        notes.push(format!(
            "Non-standard audio sample rate {} Hz will be resampled to 48000 Hz",
            sample_rate.0
        ));
    }

    let hdr_transfer = matches!(color_space, ColorSpace::Rec2100Pq | ColorSpace::Rec2100Hlg);
    if hdr_transfer {
        notes.push("HDR transfer active: embed nclx colorimetry atoms in MP4 moov".into());
    }

    Ok(ProfileSanityReport {
        valid: true,
        yuv420_aligned,
        hdr_transfer,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_validator_rejects_odd_yuv420_dimensions_and_flags_hdr() {
        assert!(validate_delivery_profile(
            Dimensions { width: 1921, height: 1080 },
            Timebase::Fps24,
            SampleRate::HZ_48000,
            ColorSpace::Rec709,
        )
        .is_err());

        let rep = validate_delivery_profile(
            Dimensions::HD_1080P,
            Timebase::Fps29_97 { drop_frame: true },
            SampleRate::HZ_48000,
            ColorSpace::Rec2100Pq,
        )
        .unwrap();
        assert!(rep.valid && rep.hdr_transfer && rep.yuv420_aligned);
    }
}
