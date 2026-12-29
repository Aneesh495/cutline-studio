# ADR-001: Exact Rational Timebase and Checked Cross-Clock Arithmetic

## Status
Accepted

## Context
Video frame rates such as 24000/1001 (23.976 fps) and 30000/1001 (29.97 fps) cannot be represented exactly in IEEE-754 floating point. Across 10,000+ timeline edits or hour-long timelines, naive float accumulation drifts away from 48 kHz and 96 kHz audio sample clocks.

## Decision
Represent all timeline positions, clip trims, durations, and speed-curve integrations using reduced `Rational64 { num: i64, den: i64 }` values (`den > 0`) with `i128` checked intermediate arithmetic in `cs-core`. Convert to discrete frame indices or audio sample indices only at frame/sample boundaries with explicit `RoundingMode` (`Floor`, `NearestEven`, `Ceiling`).

## Consequences
- Zero cumulative clock drift between video frames and audio sample buffers.
- Overflow in extreme denominator chains fails cleanly with `CutlineError::ClockOverflow` rather than silent wrap-around.
- UI display layers convert `Rational64` to floats strictly at presentation time.
