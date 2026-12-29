# Cutline Studio Troubleshooting and Recovery Runbook

## Triage Matrix

| Symptom / Error Code | Root Cause | Resolution Procedure |
|---|---|---|
| `CutlineError::MediaOffline` | Archival export requested while a referenced master file is unreachable | Locate master asset or toggle proxy preview temporarily; run `POST /api/media/relink` or `cutline inspect-assets` |
| `CutlineError::MediaIdentityMismatch` | File at relink path fails SHA-256 verification against stored `MediaEntry.sha256` | Restore exact original camera master or intentionally clear strict digest flag when replacing graded conform footage |
| `CutlineError::IncompatibleConfigVersion` | Future project schema version opened on an older binary | Run `cutline migrate` or upgrade binary matching schema major version |
| `DiagnosticCode::GpuFallbackUsed` | Headless container or driver lacks Metal/Vulkan/DX12 adapter | Expected safe behavior; CPU compositor automatically renders deterministically |
| `DiagnosticCode::CodecFallbackUsed` | Optional external `ffmpeg` binary missing or dynamically unlinked | Built-in `openh264` + pure-Rust ISO-BMFF muxer executes automatically; verify via `cutline doctor` |
| `CutlineError::OutOfDiskSpace` | Destination volume headroom below safety reserve | Free disk space or adjust target directory; inspect partial chunks using `cutline audit-staging` |

## Crash Recovery Procedures

### Interrupted Export Resumption

1. Re-invoke `cutline export` with the identical `--job-id` and `--out-dir`.
2. Export coordinator reads `<job_id>.ckpt.json`, validates previously completed chunk hashes, and encodes only remaining frames.
3. Temporary orphaned `.tmp` partial files are removed cleanly via `cutline audit-staging --staging-dir <dir>`.

### Project WAL Replay

If Cutline Studio exits abnormally during editing, `load_project_with_wal` replays uncheckpointed atomic WAL commands over the last saved `.cutline.json` snapshot without losing edits, while `AutosaveIndex` maintains SHA-256 verified backup slots.
