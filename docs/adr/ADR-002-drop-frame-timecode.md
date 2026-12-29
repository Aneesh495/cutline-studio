# ADR-002: SMPTE 29.97 and 59.94 Drop-Frame Timecode Labeling

## Status
Accepted

## Context
Broadcast NTSC 29.97 and 59.94 timelines require SMPTE ST 12-1 drop-frame timecode counting (`HH:MM:SS;FF`) so displayed wall-clock labels match real elapsed seconds without changing the underlying frame rate.

## Decision
Separate timebase frame progression from SMPTE display labeling in `cs-core::Timebase`. Drop-frame counting skips frame numbers 0 and 1 (or 0..3 at 59.94) at the start of every minute except every tenth minute, and `timecode_to_frame` explicitly rejects illegal dropped labels such as `00:01:00;00`.

## Consequences
- Frame-to-timecode and timecode-to-frame conversions round-trip bijectively across 24-hour spans.
- CMX 3600 EDL export uses the exact same `Timebase::format_time` path as the UI playhead readout.
