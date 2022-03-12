# Walkthrough 04: Resumable Export, Codec Fallback, and Semantic Negative Controls

Every release and acceptance verification campaign tests fault injection, crash-recovered chunked encoding, interchange fidelity, and synthetic tamper detection.

## Source Traceability

- Export coordinator and chunk checkpoints: [`crates/cs-jobs/src/exporter.rs`](../../crates/cs-jobs/src/exporter.rs), [`crates/cs-jobs/src/checkpoint.rs`](../../crates/cs-jobs/src/checkpoint.rs)
- Built-in H.264 / ISO-BMFF / WAV encoders: [`crates/cs-media/src/mp4.rs`](../../crates/cs-media/src/mp4.rs), [`crates/cs-media/src/mux_av.rs`](../../crates/cs-media/src/mux_av.rs)
- Acceptance gates G01 to G06 and verifier: [`crates/cs-verify/src/gates.rs`](../../crates/cs-verify/src/gates.rs), [`crates/cs-verify/src/verifier.rs`](../../crates/cs-verify/src/verifier.rs)
- OpenTimelineIO, XMEML v5, and CMX 3600 conform: [`crates/cs-otio/src/lib.rs`](../../crates/cs-otio/src/lib.rs), [`crates/cs-otio/src/resolve_xml.rs`](../../crates/cs-otio/src/resolve_xml.rs)

## Verification Workflow

1. **Chunked Crash Recovery**: The video exporter in [`crates/cs-jobs/src/exporter.rs`](../../crates/cs-jobs/src/exporter.rs) persists frame chunk digests incrementally into `<job_id>.ckpt.json`. When interrupted mid-flight (`cancel_after_frames`), restarting the identical job reuses verified prior chunks cleanly and produces bit-identical MP4 frame hashes across repeat runs.
2. **Independent Bundle Verification**: `cutline verify` inspects container headers, frame counts, pixel colorimetry, ITU-R BS.1770 LUFS loudness, subtitle cue alignment, and `SHA256SUMS.txt` integrity.
3. **Semantic Negative Controls**: `cutline neg-controls` injects targeted defects into copied evidence bundles and recomputes `SHA256SUMS.txt` for each mutated bundle so raw hash checks alone succeed:
   - Missing rendered frame / dropped stream frames
   - Unapproved proxy-substituted low-res render passed off as final master
   - Corrupted drop-frame timecode progression or duration drift
   - Clipped / silenced audio master violating LUFS envelope
   - Privacy EXIF GPS coordinate leakage into scrubbed export outputs
