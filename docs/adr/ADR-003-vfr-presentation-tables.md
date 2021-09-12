# ADR-003: Explicit Variable Frame Rate (VFR) Presentation Tables

## Status
Accepted

## Context
Mobile phone clips frequently vary frame durations under thermal or exposure changes. Treating VFR footage as constant frame rate introduces progressive A/V lip-sync drift.

## Decision
Model VFR streams explicitly via `VfrFrameTable` holding sorted, monotonically increasing `VfrFrameEntry { source_frame, pts, duration, is_keyframe }` records, extracted from ISO-BMFF `stts` atoms or ingest metadata. Provide `O(log N)` binary-search sampling in `Hold`, `Nearest`, and `BlendPair` modes.

## Consequences
- VFR video clips remain aligned to constant-rate 48 kHz audio beds on the same timeline.
- Speed ramps compose cleanly with VFR lookups because `timeline_to_source_offset` produces an exact source timestamp queried against `VfrFrameTable`.
