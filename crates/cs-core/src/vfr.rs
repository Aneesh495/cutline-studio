//! Variable Frame Rate (VFR) presentation timestamp tables and frame sampling.
//!
//! Mobile phone clips frequently record with VFR timestamps where frame durations
//! fluctuate under thermal throttling or low light. This module represents VFR
//! media explicitly via sorted presentation timestamp (PTS) entries rather than
//! assuming a constant nominal rate.

use crate::error::{CutlineError, Result};
use crate::rational::Rational64;
use serde::{Deserialize, Serialize};

/// Sampling policy when mapping a continuous source timestamp onto a VFR frame stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VfrSamplingMode {
    /// Hold the most recent frame whose `pts <= target`.
    #[default]
    Hold,
    /// Snap to the frame whose midpoint or PTS is closest to `target`.
    Nearest,
    /// Return a pair of adjacent frames with an exact blend weight in `[0, 1]`.
    BlendPair,
}

/// One decoded frame entry in a VFR presentation table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VfrFrameEntry {
    pub source_frame: u64,
    pub pts: Rational64,
    pub duration: Rational64,
    pub is_keyframe: bool,
}

/// Result of resolving a continuous source time against a `VfrFrameTable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VfrSampleMatch {
    pub primary_frame: u64,
    pub secondary_frame: Option<u64>,
    /// Blend weight of `secondary_frame` in `[0, 1]`, zero when no blend is needed.
    pub secondary_weight: Rational64,
    pub pts_error: Rational64,
}

/// Sorted table of VFR presentation timestamps for a video stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VfrFrameTable {
    entries: Vec<VfrFrameEntry>,
    total_duration: Rational64,
    is_vfr: bool,
}

impl VfrFrameTable {
    /// Constructs and validates a `VfrFrameTable` from monotonically increasing entries.
    pub fn new(entries: Vec<VfrFrameEntry>) -> Result<Self> {
        if entries.is_empty() {
            return Err(CutlineError::InvalidConfig {
                reason: "VfrFrameTable requires at least one frame entry".into(),
            });
        }

        let first_dur = entries[0].duration;
        let mut is_vfr = false;
        for (idx, entry) in entries.iter().enumerate() {
            if entry.pts.is_negative() {
                return Err(CutlineError::InvalidConfig {
                    reason: format!("negative PTS at frame index {idx}"),
                });
            }
            if !entry.duration.is_positive() {
                return Err(CutlineError::InvalidConfig {
                    reason: format!("non-positive frame duration at frame index {idx}"),
                });
            }
            if idx > 0 {
                let prev = entries[idx - 1];
                if entry.pts <= prev.pts {
                    return Err(CutlineError::InvalidConfig {
                        reason: format!(
                            "non-monotonic PTS at frame {idx}: {} <= {}",
                            entry.pts, prev.pts
                        ),
                    });
                }
                if entry.duration != first_dur {
                    is_vfr = true;
                }
            }
        }

        let last = entries.last().expect("non-empty checked");
        let total_duration = last.pts.checked_add(last.duration)?;

        Ok(Self {
            entries,
            total_duration,
            is_vfr,
        })
    }

    /// Generates a constant-frame-rate (CFR) presentation table.
    pub fn from_cfr(frame_count: u64, fps: Rational64) -> Result<Self> {
        if frame_count == 0 {
            return Err(CutlineError::InvalidConfig {
                reason: "frame_count must be >= 1".into(),
            });
        }
        let dur = fps.reciprocal()?;
        let mut entries = Vec::with_capacity(frame_count as usize);
        for i in 0..frame_count {
            let pts = Rational64::from_int(i as i64).checked_mul(dur)?;
            entries.push(VfrFrameEntry {
                source_frame: i,
                pts,
                duration: dur,
                is_keyframe: i % 30 == 0,
            });
        }
        Self::new(entries)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn is_vfr(&self) -> bool {
        self.is_vfr
    }

    pub fn total_duration(&self) -> Rational64 {
        self.total_duration
    }

    pub fn entries(&self) -> &[VfrFrameEntry] {
        &self.entries
    }

    pub fn average_fps(&self) -> Result<Rational64> {
        Rational64::from_int(self.entries.len() as i64).checked_div(self.total_duration)
    }

    /// Resolves `source_time` in seconds onto frame index(es) in O(log N).
    pub fn sample_at(&self, source_time: Rational64, mode: VfrSamplingMode) -> Result<VfrSampleMatch> {
        if source_time <= self.entries[0].pts {
            let err = self.entries[0].pts.checked_sub(source_time)?;
            return Ok(VfrSampleMatch {
                primary_frame: self.entries[0].source_frame,
                secondary_frame: None,
                secondary_weight: Rational64::ZERO,
                pts_error: err,
            });
        }

        let last_idx = self.entries.len() - 1;
        if source_time >= self.entries[last_idx].pts {
            let err = source_time.checked_sub(self.entries[last_idx].pts)?;
            return Ok(VfrSampleMatch {
                primary_frame: self.entries[last_idx].source_frame,
                secondary_frame: None,
                secondary_weight: Rational64::ZERO,
                pts_error: err,
            });
        }

        // Binary search for greatest index i where entries[i].pts <= source_time
        let idx = match self
            .entries
            .binary_search_by(|e| e.pts.cmp(&source_time))
        {
            Ok(exact) => exact,
            Err(insert_pos) => insert_pos.saturating_sub(1),
        };

        let cur = self.entries[idx];
        let next = self.entries[(idx + 1).min(last_idx)];

        match mode {
            VfrSamplingMode::Hold => Ok(VfrSampleMatch {
                primary_frame: cur.source_frame,
                secondary_frame: None,
                secondary_weight: Rational64::ZERO,
                pts_error: source_time.checked_sub(cur.pts)?,
            }),
            VfrSamplingMode::Nearest => {
                let d_cur = source_time.checked_sub(cur.pts)?;
                let d_next = next.pts.checked_sub(source_time)?;
                if d_next < d_cur {
                    Ok(VfrSampleMatch {
                        primary_frame: next.source_frame,
                        secondary_frame: None,
                        secondary_weight: Rational64::ZERO,
                        pts_error: d_next,
                    })
                } else {
                    Ok(VfrSampleMatch {
                        primary_frame: cur.source_frame,
                        secondary_frame: None,
                        secondary_weight: Rational64::ZERO,
                        pts_error: d_cur,
                    })
                }
            }
            VfrSamplingMode::BlendPair => {
                if cur.source_frame == next.source_frame || source_time == cur.pts {
                    return Ok(VfrSampleMatch {
                        primary_frame: cur.source_frame,
                        secondary_frame: None,
                        secondary_weight: Rational64::ZERO,
                        pts_error: Rational64::ZERO,
                    });
                }
                let span = next.pts.checked_sub(cur.pts)?;
                let offset = source_time.checked_sub(cur.pts)?;
                let weight = offset.checked_div(span)?;
                Ok(VfrSampleMatch {
                    primary_frame: cur.source_frame,
                    secondary_frame: Some(next.source_frame),
                    secondary_weight: weight,
                    pts_error: offset,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vfr_table_lookup_across_varying_durations() {
        let entries = vec![
            VfrFrameEntry {
                source_frame: 0,
                pts: Rational64::ZERO,
                duration: Rational64::new(1, 30).unwrap(),
                is_keyframe: true,
            },
            VfrFrameEntry {
                source_frame: 1,
                pts: Rational64::new(1, 30).unwrap(),
                duration: Rational64::new(1, 20).unwrap(),
                is_keyframe: false,
            },
            VfrFrameEntry {
                source_frame: 2,
                pts: Rational64::new(1, 12).unwrap(),
                duration: Rational64::new(1, 60).unwrap(),
                is_keyframe: false,
            },
        ];
        let table = VfrFrameTable::new(entries).unwrap();
        assert!(table.is_vfr());
        assert_eq!(table.total_duration(), Rational64::new(1, 10).unwrap());

        let m_hold = table
            .sample_at(Rational64::new(1, 15).unwrap(), VfrSamplingMode::Hold)
            .unwrap();
        assert_eq!(m_hold.primary_frame, 1);

        let m_near = table
            .sample_at(Rational64::new(1, 15).unwrap(), VfrSamplingMode::Nearest)
            .unwrap();
        assert_eq!(m_near.primary_frame, 2);
    }
}
