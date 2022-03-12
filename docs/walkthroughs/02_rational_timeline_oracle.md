# Walkthrough 02: Exact Rational Timeline Model and Oracle Verification

All timeline positions, clip trims, audio sample boundaries, speed curves, and nested sequence spans run on 64-bit reduced fractions (`Rational64`) rather than floating-point seconds.

## Source Traceability

- Reduced 64-bit rational clock: [`crates/cs-core/src/rational.rs`](../../crates/cs-core/src/rational.rs)
- Drop-frame 29.97 / 59.94 timecode math: [`crates/cs-core/src/timecode.rs`](../../crates/cs-core/src/timecode.rs)
- Non-destructive edit transactions: [`crates/cs-timeline/src/ops.rs`](../../crates/cs-timeline/src/ops.rs)
- Independent slow reference evaluator: [`crates/cs-timeline/src/oracle.rs`](../../crates/cs-timeline/src/oracle.rs)
- Piecewise speed ramp integral mapping: [`crates/cs-timeline/src/speed.rs`](../../crates/cs-timeline/src/speed.rs)
- Recursive nested sequence flattening: [`crates/cs-timeline/src/nested_flatten.rs`](../../crates/cs-timeline/src/nested_flatten.rs)

## Step-by-Step Verification

1. **Zero Accumulation Drift**: Over 108,000 frames at `24000/1001` or `30000/1001`, rational frame additions avoid cumulative IEEE-754 drift relative to 48 kHz audio sample counts (`compute_audio_cadence_pattern`).
2. **Edit Transactions and Guards**: `insert_clip`, `overwrite_clip`, `ripple_trim_in`, `roll_trim`, `slip_clip`, `slide_clip`, `razor_split`, and `apply_jl_cut` preserve closed rational bounds and reject negative `source_in` or zero-length intervals (`CutlineError::NegativeTrimOutOfBounds`).
3. **Differential Oracle Equivalence**: Under Gate G01 (`crates/cs-verify/src/gates.rs`), over 10,000 randomized transactions are applied to complex nested sequences with J/L cuts and speed ramps; every frame query from the production scheduler is cross-checked against `OracleTimelineEvaluator`.
4. **Crash-Safe WAL and Undo/Redo**: [`crates/cs-undo/src/persist.rs`](../../crates/cs-undo/src/persist.rs) records undo transactions into an atomic WAL journal alongside rotating SHA-256 backups in [`crates/cs-undo/src/autosave_index.rs`](../../crates/cs-undo/src/autosave_index.rs).
