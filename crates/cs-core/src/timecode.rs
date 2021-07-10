//! SMPTE Timecode and rational timebase definitions including 29.97 / 59.94 Drop-Frame.

use crate::error::{CutlineError, Result};
use crate::rational::{Rational64, RoundingMode};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Standard and custom video timeline timebases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Timebase {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97 { drop_frame: bool },
    Fps30,
    Fps50,
    Fps59_94 { drop_frame: bool },
    Fps60,
    Custom { fps: Rational64, drop_frame: bool },
}

impl Default for Timebase {
    fn default() -> Self {
        Self::Fps29_97 { drop_frame: true }
    }
}

impl Timebase {
    pub fn validate(self) -> Result<Self> {
        let r = self.fps();
        if r.num <= 0 || r.den <= 0 {
            return Err(CutlineError::InvalidTimebase {
                num: r.num,
                den: r.den,
                reason: "timebase FPS must be strictly positive".into(),
            });
        }
        if self.is_drop_frame() {
            let n = self.nominal_int_fps();
            if n != 30 && n != 60 {
                return Err(CutlineError::InvalidTimebase {
                    num: r.num,
                    den: r.den,
                    reason: "SMPTE drop-frame is only defined for 29.97 (30) and 59.94 (60)".into(),
                });
            }
        }
        Ok(self)
    }

    /// Exact rational frame rate in frames per second.
    pub const fn fps(self) -> Rational64 {
        match self {
            Self::Fps23_976 => Rational64 {
                num: 24_000,
                den: 1001,
            },
            Self::Fps24 => Rational64 { num: 24, den: 1 },
            Self::Fps25 => Rational64 { num: 25, den: 1 },
            Self::Fps29_97 { .. } => Rational64 {
                num: 30_000,
                den: 1001,
            },
            Self::Fps30 => Rational64 { num: 30, den: 1 },
            Self::Fps50 => Rational64 { num: 50, den: 1 },
            Self::Fps59_94 { .. } => Rational64 {
                num: 60_000,
                den: 1001,
            },
            Self::Fps60 => Rational64 { num: 60, den: 1 },
            Self::Custom { fps, .. } => fps,
        }
    }

    /// Exact duration of one frame in seconds (`1 / fps`).
    pub fn frame_duration(self) -> Result<Rational64> {
        self.fps().reciprocal()
    }

    pub const fn is_drop_frame(self) -> bool {
        match self {
            Self::Fps29_97 { drop_frame }
            | Self::Fps59_94 { drop_frame }
            | Self::Custom { drop_frame, .. } => drop_frame,
            _ => false,
        }
    }

    /// Nominal integer frame base used for SMPTE timecode counting.
    pub fn nominal_int_fps(self) -> u32 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97 { .. } | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps59_94 { .. } | Self::Fps60 => 60,
            Self::Custom { fps, .. } => {
                let rounded = fps.to_scaled_i64(1, RoundingMode::NearestEven).unwrap_or(30);
                rounded.max(1) as u32
            }
        }
    }

    /// Converts a non-negative timeline frame index into a SMPTE `Timecode`.
    ///
    /// Implements SMPTE ST 12-1 drop-frame counting for 29.97 (drops 2 frame numbers
    /// per minute except every 10th minute) and 59.94 (drops 4 frame numbers per
    /// minute except every 10th minute).
    pub fn frame_to_timecode(self, frame_index: u64) -> Result<Timecode> {
        self.validate()?;
        let tb_fps = self.nominal_int_fps() as u64;
        let drop_frame = self.is_drop_frame();

        if !drop_frame {
            let frames_per_hour = tb_fps * 3600;
            let f = frame_index % frames_per_hour;
            let hours = (frame_index / frames_per_hour) as u32;
            let minutes = ((f / tb_fps) / 60) as u32;
            let seconds = ((f / tb_fps) % 60) as u32;
            let frames = (f % tb_fps) as u32;
            return Ok(Timecode {
                hours,
                minutes,
                seconds,
                frames,
                drop_frame: false,
            });
        }

        // SMPTE drop-frame algorithm (29.97 -> drop_frames=2, 59.94 -> drop_frames=4)
        let drop_frames: u64 = if tb_fps == 60 { 4 } else { 2 };
        let frames_per_10min = tb_fps * 600 - drop_frames * 9;
        let frames_per_min = tb_fps * 60 - drop_frames;

        let frames_per_24h = frames_per_10min * 144;
        let mut frame = frame_index % frames_per_24h;

        let d = frame / frames_per_10min;
        let m = frame % frames_per_10min;
        if m >= drop_frames {
            frame += drop_frames * 9 * d + drop_frames * ((m - drop_frames) / frames_per_min);
        } else {
            frame += drop_frames * 9 * d;
        }

        let frames = (frame % tb_fps) as u32;
        let total_seconds = frame / tb_fps;
        let seconds = (total_seconds % 60) as u32;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u32;
        let hours = (total_minutes / 60) as u32;

        Ok(Timecode {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: true,
        })
    }

    /// Converts a SMPTE `Timecode` back into a 0-based frame index.
    pub fn timecode_to_frame(self, tc: Timecode) -> Result<u64> {
        self.validate()?;
        let tb_fps = self.nominal_int_fps();
        if tc.minutes >= 60 || tc.seconds >= 60 || tc.frames >= tb_fps {
            return Err(CutlineError::InvalidTimecode {
                input: tc.to_string(),
                reason: format!(
                    "components out of range for nominal FPS {tb_fps}: {tc}"
                ),
            });
        }
        if tc.drop_frame && !self.is_drop_frame() {
            return Err(CutlineError::InvalidTimecode {
                input: tc.to_string(),
                reason: "drop-frame timecode supplied for non-drop-frame timebase".into(),
            });
        }

        let total_minutes = (tc.hours as u64) * 60 + (tc.minutes as u64);
        if !tc.drop_frame {
            return Ok(
                ((total_minutes * 60) + (tc.seconds as u64)) * (tb_fps as u64) + (tc.frames as u64),
            );
        }

        let drop_frames: u64 = if tb_fps == 60 { 4 } else { 2 };
        if tc.seconds == 0 && (tc.minutes % 10 != 0) && (tc.frames as u64) < drop_frames {
            return Err(CutlineError::InvalidTimecode {
                input: tc.to_string(),
                reason: format!(
                    "illegal dropped frame label at minute {:02} frame {}",
                    tc.minutes, tc.frames
                ),
            });
        }

        let dropped = drop_frames * (total_minutes - total_minutes / 10);
        let raw_frames =
            ((total_minutes * 60) + (tc.seconds as u64)) * (tb_fps as u64) + (tc.frames as u64);
        Ok(raw_frames - dropped)
    }

    /// Formats an arbitrary rational timeline second offset as a timecode string.
    pub fn format_time(self, time: Rational64) -> Result<String> {
        if time.is_negative() {
            let abs_tc = self.format_time(time.abs()?)?;
            return Ok(format!("-{abs_tc}"));
        }
        let frame_idx = time
            .checked_mul(self.fps())?
            .to_scaled_i64(1, RoundingMode::Floor)? as u64;
        Ok(self.frame_to_timecode(frame_idx)?.to_string())
    }
}

/// SMPTE timecode display components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Timecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub drop_frame: bool,
}

impl Timecode {
    pub fn parse(input: &str) -> Result<Self> {
        let trimmed = input.trim();
        let drop_frame = trimmed.contains(';');
        let normalized = trimmed.replace(';', ":");
        let parts: Vec<&str> = normalized.split(':').collect();
        if parts.len() != 4 {
            return Err(CutlineError::InvalidTimecode {
                input: input.to_string(),
                reason: "expected HH:MM:SS:FF or HH:MM:SS;FF".into(),
            });
        }
        let parse_u32 = |s: &str| {
            s.parse::<u32>().map_err(|_| CutlineError::InvalidTimecode {
                input: input.to_string(),
                reason: format!("invalid integer component '{s}'"),
            })
        };
        Ok(Self {
            hours: parse_u32(parts[0])?,
            minutes: parse_u32(parts[1])?,
            seconds: parse_u32(parts[2])?,
            frames: parse_u32(parts[3])?,
            drop_frame,
        })
    }
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = if self.drop_frame { ';' } else { ':' };
        write!(
            f,
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_frame_roundtrip_and_minute_skip() {
        let tb = Timebase::Fps29_97 { drop_frame: true };
        // Frame 1799 is 00:00:59;29, Frame 1800 is 00:01:00;02 (skipping ;00 and ;01)
        let tc_1799 = tb.frame_to_timecode(1799).unwrap();
        assert_eq!(tc_1799.to_string(), "00:00:59;29");
        let tc_1800 = tb.frame_to_timecode(1800).unwrap();
        assert_eq!(tc_1800.to_string(), "00:01:00;02");

        // 10-minute mark does NOT drop frames: 17982 -> 00:10:00;00
        let tc_10m = tb.frame_to_timecode(17_982).unwrap();
        assert_eq!(tc_10m.to_string(), "00:10:00;00");

        // Verify exhaustive round-trip for first 25,000 frames
        for f in 0..25_000 {
            let tc = tb.frame_to_timecode(f).unwrap();
            let back = tb.timecode_to_frame(tc).unwrap();
            assert_eq!(back, f, "mismatch at frame {f}: {tc}");
        }
    }

    #[test]
    fn illegal_drop_frame_label_rejected() {
        let tb = Timebase::Fps29_97 { drop_frame: true };
        let tc = Timecode::parse("00:01:00;00").unwrap();
        assert!(tb.timecode_to_frame(tc).is_err());
    }
}
