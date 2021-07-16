//! Piecewise speed curves and rational speed-ramp integration.

use cs_core::{CutlineError, Rational64, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpeedRampMode {
    Step,
    #[default]
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeedKeyframe {
    /// Local timeline offset inside clip (`>= 0`).
    pub timeline_offset: Rational64,
    /// Instantaneous playback rate (`> 0`, e.g. `2/1` = 2x, `1/2` = 0.5x).
    pub speed: Rational64,
    pub mode: SpeedRampMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeedCurve {
    pub keyframes: Vec<SpeedKeyframe>,
}

impl Default for SpeedCurve {
    fn default() -> Self {
        Self::constant(Rational64::ONE)
    }
}

impl SpeedCurve {
    pub fn constant(speed: Rational64) -> Self {
        Self {
            keyframes: vec![SpeedKeyframe {
                timeline_offset: Rational64::ZERO,
                speed,
                mode: SpeedRampMode::Linear,
            }],
        }
    }

    pub fn new(mut keyframes: Vec<SpeedKeyframe>) -> Result<Self> {
        if keyframes.is_empty() {
            return Err(CutlineError::InvalidConfig {
                reason: "SpeedCurve requires at least one keyframe".into(),
            });
        }
        keyframes.sort_by(|a, b| a.timeline_offset.cmp(&b.timeline_offset));
        for (i, kf) in keyframes.iter().enumerate() {
            if kf.timeline_offset.is_negative() {
                return Err(CutlineError::InvalidConfig {
                    reason: "SpeedKeyframe timeline_offset cannot be negative".into(),
                });
            }
            if !kf.speed.is_positive() {
                return Err(CutlineError::InvalidConfig {
                    reason: "SpeedKeyframe speed must be strictly positive".into(),
                });
            }
            if i > 0 && kf.timeline_offset <= keyframes[i - 1].timeline_offset {
                return Err(CutlineError::InvalidConfig {
                    reason: "SpeedKeyframe offsets must be strictly increasing".into(),
                });
            }
        }
        Ok(Self { keyframes })
    }

    pub fn is_unity(&self) -> bool {
        self.keyframes.len() == 1 && self.keyframes[0].speed == Rational64::ONE
    }

    /// Exact instantaneous speed at local clip time `t`.
    pub fn speed_at(&self, t: Rational64) -> Result<Rational64> {
        if self.keyframes.is_empty() {
            return Ok(Rational64::ONE);
        }
        if t <= self.keyframes[0].timeline_offset {
            return Ok(self.keyframes[0].speed);
        }
        let last = self.keyframes.len() - 1;
        if t >= self.keyframes[last].timeline_offset {
            return Ok(self.keyframes[last].speed);
        }
        for i in 0..last {
            let a = self.keyframes[i];
            let b = self.keyframes[i + 1];
            if t >= a.timeline_offset && t < b.timeline_offset {
                if a.mode == SpeedRampMode::Step {
                    return Ok(a.speed);
                }
                let dt = b.timeline_offset.checked_sub(a.timeline_offset)?;
                let ds = b.speed.checked_sub(a.speed)?;
                let frac = t.checked_sub(a.timeline_offset)?.checked_div(dt)?;
                return a.speed.checked_add(ds.checked_mul(frac)?);
            }
        }
        Ok(self.keyframes[last].speed)
    }

    /// Exact rational integral of speed from `0` to `local_t`, returning elapsed
    /// source-media duration in seconds (`tau(local_t)`).
    pub fn timeline_to_source_offset(&self, local_t: Rational64) -> Result<Rational64> {
        if local_t <= Rational64::ZERO {
            return Ok(Rational64::ZERO);
        }
        if self.keyframes.is_empty() {
            return Ok(local_t);
        }

        let mut source_acc = Rational64::ZERO;
        let mut cursor = Rational64::ZERO;

        // Before first keyframe, hold first speed
        let first = self.keyframes[0];
        if first.timeline_offset > Rational64::ZERO {
            let seg_end = local_t.min(first.timeline_offset);
            let seg_dt = seg_end.checked_sub(cursor)?;
            source_acc = source_acc.checked_add(seg_dt.checked_mul(first.speed)?)?;
            cursor = seg_end;
            if cursor >= local_t {
                return Ok(source_acc);
            }
        }

        let half = Rational64::new(1, 2)?;
        for i in 0..(self.keyframes.len() - 1) {
            let a = self.keyframes[i];
            let b = self.keyframes[i + 1];
            if local_t <= a.timeline_offset {
                return Ok(source_acc);
            }
            let seg_end = local_t.min(b.timeline_offset);
            let seg_dt = seg_end.checked_sub(a.timeline_offset)?;
            if seg_dt.is_positive() {
                let avg_speed = match a.mode {
                    SpeedRampMode::Step => a.speed,
                    SpeedRampMode::Linear => {
                        let end_speed = self.speed_at(seg_end)?;
                        a.speed.checked_add(end_speed)?.checked_mul(half)?
                    }
                };
                source_acc = source_acc.checked_add(seg_dt.checked_mul(avg_speed)?)?;
                cursor = seg_end;
            }
            if local_t <= b.timeline_offset {
                return Ok(source_acc);
            }
        }

        // Tail after last keyframe
        let last = self.keyframes[self.keyframes.len() - 1];
        if local_t > cursor {
            let tail_dt = local_t.checked_sub(cursor)?;
            source_acc = source_acc.checked_add(tail_dt.checked_mul(last.speed)?)?;
        }
        Ok(source_acc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_ramp_integral_is_exact() {
        // Ramp from 1x at t=0 to 3x at t=4 -> average 2x -> 8s source elapsed at t=4
        let curve = SpeedCurve::new(vec![
            SpeedKeyframe {
                timeline_offset: Rational64::ZERO,
                speed: Rational64::ONE,
                mode: SpeedRampMode::Linear,
            },
            SpeedKeyframe {
                timeline_offset: Rational64::from_int(4),
                speed: Rational64::from_int(3),
                mode: SpeedRampMode::Linear,
            },
        ])
        .unwrap();
        assert_eq!(
            curve
                .timeline_to_source_offset(Rational64::from_int(4))
                .unwrap(),
            Rational64::from_int(8)
        );
        assert_eq!(
            curve
                .timeline_to_source_offset(Rational64::from_int(6))
                .unwrap(),
            Rational64::from_int(14)
        );
    }
}
