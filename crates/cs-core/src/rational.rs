//! Exact rational time representation and cross-clock sample conversion.
//!
//! Video frame rates (such as 24000/1001 and 30000/1001) and audio sample clocks
//! (44100 Hz, 48000 Hz, 96000 Hz) cannot be represented exactly in IEEE-754
//! floating point without cumulative drift across thousands of edits. Every
//! timeline position, duration, trim, and sample index uses `Rational64` with
//! `i128` checked intermediate arithmetic.

use crate::error::{CutlineError, Result};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// Quantization rounding policy when mapping continuous rational times to discrete
/// frame or audio sample indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RoundingMode {
    Floor,
    #[default]
    NearestEven,
    Ceiling,
}

/// Reduced exact rational number `num / den` with `den > 0`.
#[derive(Debug, Clone, Copy, Eq, Hash, Serialize, Deserialize)]
pub struct Rational64 {
    pub num: i64,
    pub den: i64,
}

impl Rational64 {
    pub const ZERO: Self = Self { num: 0, den: 1 };
    pub const ONE: Self = Self { num: 1, den: 1 };

    /// Creates a normalized rational number, returning an error if `den == 0`.
    pub fn new(num: i64, den: i64) -> Result<Self> {
        if den == 0 {
            return Err(CutlineError::ZeroDenominator);
        }
        Self::normalize_i128(num as i128, den as i128)
    }

    /// Creates a rational number representing an integer `value / 1`.
    pub const fn from_int(value: i64) -> Self {
        Self { num: value, den: 1 }
    }

    /// Creates a rational number from milliseconds (`ms / 1000`).
    pub fn from_millis(ms: i64) -> Self {
        Self::normalize_i128(ms as i128, 1000).expect("1000 is non-zero")
    }

    /// Creates a rational number from nanoseconds (`ns / 1_000_000_000`).
    pub fn from_nanos(ns: i128) -> Result<Self> {
        Self::normalize_i128(ns, 1_000_000_000)
    }

    fn normalize_i128(mut num: i128, mut den: i128) -> Result<Self> {
        if den == 0 {
            return Err(CutlineError::ZeroDenominator);
        }
        if num == 0 {
            return Ok(Self::ZERO);
        }
        if den < 0 {
            num = num
                .checked_neg()
                .ok_or_else(|| CutlineError::ClockOverflow {
                    op: "normalize_neg_num".into(),
                })?;
            den = den
                .checked_neg()
                .ok_or_else(|| CutlineError::ClockOverflow {
                    op: "normalize_neg_den".into(),
                })?;
        }
        let g = gcd_i128(num.abs(), den);
        let r_num = num / g;
        let r_den = den / g;
        let n = i64::try_from(r_num).map_err(|_| CutlineError::ClockOverflow {
            op: format!("i64 numerator overflow ({r_num}/{r_den})"),
        })?;
        let d = i64::try_from(r_den).map_err(|_| CutlineError::ClockOverflow {
            op: format!("i64 denominator overflow ({r_num}/{r_den})"),
        })?;
        Ok(Self { num: n, den: d })
    }

    pub fn is_zero(self) -> bool {
        self.num == 0
    }

    pub fn is_negative(self) -> bool {
        self.num < 0
    }

    pub fn is_positive(self) -> bool {
        self.num > 0
    }

    pub fn abs(self) -> Result<Self> {
        let n = self.num.checked_abs().ok_or_else(|| CutlineError::ClockOverflow {
            op: "abs".into(),
        })?;
        Ok(Self {
            num: n,
            den: self.den,
        })
    }

    pub fn reciprocal(self) -> Result<Self> {
        Self::normalize_i128(self.den as i128, self.num as i128)
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self> {
        let g = gcd_i128(self.den as i128, rhs.den as i128);
        let a = (self.num as i128)
            .checked_mul((rhs.den as i128) / g)
            .ok_or_else(|| CutlineError::ClockOverflow { op: "add_lhs".into() })?;
        let b = (rhs.num as i128)
            .checked_mul((self.den as i128) / g)
            .ok_or_else(|| CutlineError::ClockOverflow { op: "add_rhs".into() })?;
        let num = a
            .checked_add(b)
            .ok_or_else(|| CutlineError::ClockOverflow { op: "add_sum".into() })?;
        let den = ((self.den as i128) / g)
            .checked_mul(rhs.den as i128)
            .ok_or_else(|| CutlineError::ClockOverflow { op: "add_den".into() })?;
        Self::normalize_i128(num, den)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self> {
        let neg_rhs = Self::normalize_i128(-(rhs.num as i128), rhs.den as i128)?;
        self.checked_add(neg_rhs)
    }

    pub fn checked_mul(self, rhs: Self) -> Result<Self> {
        let g1 = gcd_i128((self.num as i128).abs(), rhs.den as i128);
        let g2 = gcd_i128((rhs.num as i128).abs(), self.den as i128);
        let num = ((self.num as i128) / g1)
            .checked_mul((rhs.num as i128) / g2)
            .ok_or_else(|| CutlineError::ClockOverflow { op: "mul_num".into() })?;
        let den = ((self.den as i128) / g2)
            .checked_mul((rhs.den as i128) / g1)
            .ok_or_else(|| CutlineError::ClockOverflow { op: "mul_den".into() })?;
        Self::normalize_i128(num, den)
    }

    pub fn checked_div(self, rhs: Self) -> Result<Self> {
        if rhs.num == 0 {
            return Err(CutlineError::ZeroDenominator);
        }
        self.checked_mul(rhs.reciprocal()?)
    }

    /// Quantizes this rational value to an integer with `self * scale` using `mode`.
    pub fn to_scaled_i64(self, scale: i64, mode: RoundingMode) -> Result<i64> {
        if scale <= 0 {
            return Err(CutlineError::InvalidTimebase {
                num: scale,
                den: 1,
                reason: "scale must be positive".into(),
            });
        }
        let num = (self.num as i128)
            .checked_mul(scale as i128)
            .ok_or_else(|| CutlineError::ClockOverflow {
                op: "to_scaled_i64".into(),
            })?;
        let den = self.den as i128;
        let result = div_round_i128(num, den, mode);
        i64::try_from(result).map_err(|_| CutlineError::ClockOverflow {
            op: "to_scaled_i64_narrow".into(),
        })
    }

    /// Converts seconds into integer nanoseconds.
    pub fn to_nanos(self) -> Result<i128> {
        let num = (self.num as i128)
            .checked_mul(1_000_000_000)
            .ok_or_else(|| CutlineError::ClockOverflow {
                op: "to_nanos".into(),
            })?;
        Ok(div_round_i128(num, self.den as i128, RoundingMode::NearestEven))
    }

    /// Approximate f64 seconds for UI display and shader uniforms only.
    pub fn to_f64(self) -> f64 {
        (self.num as f64) / (self.den as f64)
    }

    /// Converts a floating-point value into a reduced rational with denominator `precision`.
    pub fn from_f64_quantized(value: f64, precision: i64) -> Result<Self> {
        if !value.is_finite() {
            return Err(CutlineError::InvalidConfig {
                reason: "non-finite float cannot become Rational64".into(),
            });
        }
        if precision <= 0 {
            return Err(CutlineError::ZeroDenominator);
        }
        let scaled = (value * (precision as f64)).round();
        if scaled.abs() > (i64::MAX as f64) {
            return Err(CutlineError::ClockOverflow {
                op: "from_f64_quantized".into(),
            });
        }
        Self::new(scaled as i64, precision)
    }

    pub fn min(self, other: Self) -> Self {
        if self <= other {
            self
        } else {
            other
        }
    }

    pub fn max(self, other: Self) -> Self {
        if self >= other {
            self
        } else {
            other
        }
    }

    pub fn clamp(self, lo: Self, hi: Self) -> Self {
        self.max(lo).min(hi)
    }
}

impl Default for Rational64 {
    fn default() -> Self {
        Self::ZERO
    }
}

impl PartialEq for Rational64 {
    fn eq(&self, other: &Self) -> bool {
        (self.num as i128) * (other.den as i128) == (other.num as i128) * (self.den as i128)
    }
}

impl PartialOrd for Rational64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Rational64 {
    fn cmp(&self, other: &Self) -> Ordering {
        let lhs = (self.num as i128) * (other.den as i128);
        let rhs = (other.num as i128) * (self.den as i128);
        lhs.cmp(&rhs)
    }
}

impl fmt::Display for Rational64 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

impl Add for Rational64 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        self.checked_add(rhs).expect("rational add overflow")
    }
}

impl Sub for Rational64 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        self.checked_sub(rhs).expect("rational sub overflow")
    }
}

impl Mul for Rational64 {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self::Output {
        self.checked_mul(rhs).expect("rational mul overflow")
    }
}

impl Div for Rational64 {
    type Output = Self;
    fn div(self, rhs: Self) -> Self::Output {
        self.checked_div(rhs).expect("rational div overflow")
    }
}

impl Neg for Rational64 {
    type Output = Self;
    fn neg(self) -> Self::Output {
        Self::normalize_i128(-(self.num as i128), self.den as i128).expect("rational neg overflow")
    }
}

/// Exact timeline position in seconds (stored as a normalized rational).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub struct TimelineTick(pub Rational64);

impl TimelineTick {
    pub const ZERO: Self = Self(Rational64::ZERO);

    pub fn from_seconds(sec: Rational64) -> Self {
        Self(sec)
    }

    pub fn from_frames(frame: i64, fps: Rational64) -> Result<Self> {
        let sec = Rational64::from_int(frame).checked_div(fps)?;
        Ok(Self(sec))
    }

    pub fn to_frame_index(self, fps: Rational64, mode: RoundingMode) -> Result<i64> {
        let frames = self.0.checked_mul(fps)?;
        frames.to_scaled_i64(1, mode)
    }

    pub fn to_sample_index(self, sample_rate: SampleRate, mode: RoundingMode) -> Result<i64> {
        self.0.to_scaled_i64(sample_rate.hz() as i64, mode)
    }

    pub fn as_rational(self) -> Rational64 {
        self.0
    }
}

/// Audio sample clock rate in Hz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SampleRate(pub u32);

impl SampleRate {
    pub const HZ_44100: Self = Self(44_100);
    pub const HZ_48000: Self = Self(48_000);
    pub const HZ_96000: Self = Self(96_000);

    pub const fn hz(self) -> u32 {
        self.0
    }

    pub fn period(self) -> Result<Rational64> {
        Rational64::new(1, self.0 as i64)
    }
}

impl Default for SampleRate {
    fn default() -> Self {
        Self::HZ_48000
    }
}

/// Exact position on an audio sample clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SampleTime {
    pub sample_index: i64,
    pub sample_rate: SampleRate,
}

impl SampleTime {
    pub const fn new(sample_index: i64, sample_rate: SampleRate) -> Self {
        Self {
            sample_index,
            sample_rate,
        }
    }

    pub fn to_seconds(self) -> Result<Rational64> {
        Rational64::new(self.sample_index, self.sample_rate.hz() as i64)
    }

    pub fn from_seconds(
        sec: Rational64,
        sample_rate: SampleRate,
        mode: RoundingMode,
    ) -> Result<Self> {
        let idx = sec.to_scaled_i64(sample_rate.hz() as i64, mode)?;
        Ok(Self {
            sample_index: idx,
            sample_rate,
        })
    }

    pub fn resampled(self, target_rate: SampleRate, mode: RoundingMode) -> Result<Self> {
        if self.sample_rate == target_rate {
            return Ok(self);
        }
        let sec = self.to_seconds()?;
        Self::from_seconds(sec, target_rate, mode)
    }
}

/// Half-open time interval `[start, end)` in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimeRange {
    pub start: Rational64,
    pub end: Rational64,
}

impl TimeRange {
    pub fn new(start: Rational64, end: Rational64) -> Result<Self> {
        if start > end {
            return Err(CutlineError::InvalidTimeRange {
                start: start.to_string(),
                end: end.to_string(),
            });
        }
        Ok(Self { start, end })
    }

    pub fn from_start_duration(start: Rational64, duration: Rational64) -> Result<Self> {
        if duration.is_negative() {
            return Err(CutlineError::InvalidTimeRange {
                start: start.to_string(),
                end: format!("{start} + {duration}"),
            });
        }
        let end = start.checked_add(duration)?;
        Ok(Self { start, end })
    }

    pub fn duration(self) -> Result<Rational64> {
        self.end.checked_sub(self.start)
    }

    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    pub fn contains(self, t: Rational64) -> bool {
        t >= self.start && t < self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn intersect(self, other: Self) -> Option<Self> {
        let s = self.start.max(other.start);
        let e = self.end.min(other.end);
        if s < e {
            Some(Self { start: s, end: e })
        } else {
            None
        }
    }
}

const fn gcd_i128(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

/// Exact integer division with Floor, Ceiling, or Round-Half-to-Even.
pub fn div_round_i128(num: i128, den: i128, mode: RoundingMode) -> i128 {
    debug_assert!(den > 0);
    let q = num.div_euclid(den);
    let r = num.rem_euclid(den);
    if r == 0 {
        return q;
    }
    match mode {
        RoundingMode::Floor => q,
        RoundingMode::Ceiling => q + 1,
        RoundingMode::NearestEven => {
            let twice_r = r * 2;
            match twice_r.cmp(&den) {
                Ordering::Less => q,
                Ordering::Greater => q + 1,
                Ordering::Equal => {
                    if q % 2 == 0 {
                        q
                    } else {
                        q + 1
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rational_ntsc_no_drift() {
        let fps = Rational64::new(30_000, 1001).unwrap();
        let frame_dur = fps.reciprocal().unwrap();
        // Accumulate 18,000 frames (~10 minutes at 29.97 fps)
        let mut acc = Rational64::ZERO;
        for _ in 0..18_000 {
            acc = acc.checked_add(frame_dur).unwrap();
        }
        let expected = Rational64::from_int(18_000).checked_div(fps).unwrap();
        assert_eq!(acc, expected);
        // Convert to 48kHz audio samples and check exactness
        let samples = TimelineTick::from_seconds(acc)
            .to_sample_index(SampleRate::HZ_48000, RoundingMode::NearestEven)
            .unwrap();
        // 18000 * 1001 / 30000 * 48000 = 28,828,800 exact samples
        assert_eq!(samples, 28_828_800);
    }

    #[test]
    fn rounding_half_to_even() {
        let half = Rational64::new(1, 2).unwrap();
        assert_eq!(half.to_scaled_i64(1, RoundingMode::NearestEven).unwrap(), 0);
        let three_halves = Rational64::new(3, 2).unwrap();
        assert_eq!(
            three_halves.to_scaled_i64(1, RoundingMode::NearestEven).unwrap(),
            2
        );
        let neg_half = Rational64::new(-1, 2).unwrap();
        assert_eq!(
            neg_half.to_scaled_i64(1, RoundingMode::NearestEven).unwrap(),
            0
        );
    }
}
