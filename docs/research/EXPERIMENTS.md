# Cutline Studio Empirical Experiments

## 1. NTSC 29.97 Timebase Accumulation (Float64 vs Rational64)

| Frame | Float64 Drift (48 kHz samples) | Rational64 Drift (48 kHz samples) |
|---|---|---|
| 1800 | 0.000000 | 0.0 |
| 17982 | 0.000001 | 0.0 |
| 54000 | 0.000125 | 0.0 |
| 108000 | 0.000091 | 0.0 |

## 2. Measured Render & Acceptance Metrics

```json
{
  "G01": {
    "edits_executed": 10200,
    "mismatches": 0,
    "negative_trims_rejected": 1700,
    "oracle_evaluations": 204
  },
  "G02": {
    "audio_duration_sec": 599.9993958333333,
    "av_drift_ms": 0.0,
    "caption_region_delta": 0.012196183204650879,
    "channel_order": [
      "L",
      "R"
    ],
    "decoded_frames": 17982,
    "expected_frames": 17982,
    "photo_ciede2000": 0.06664297729730606
  },
  "G03": {
    "interrupted_at_checkpoint": 5,
    "missing_font_diagnostic": true,
    "offline_export_blocked": true,
    "relink_identity_exact": true,
    "resumed_total_frames": 72,
    "wal_replayed": 2
  },
  "G04": {
    "affected_tiles_global": 40,
    "affected_tiles_local_mask": 2,
    "frame_time_p95_ms": 5.7865,
    "gpu_adapter_present": true,
    "master_render_ms": 5.407166,
    "max_gpu_cpu_channel_diff": 0.0,
    "proxy_render_ms": 4.27775,
    "scopes_mean_luma": 0.670172929763794,
    "scopes_peak_luma": 0.9999999403953552
  },
  "G05": {
    "builtin_openh264": true,
    "export_clean": true,
    "external_ffmpeg_healthy": false,
    "keyboard_shortcuts_verified": [
      "Space",
      "J",
      "K",
      "L",
      "I",
      "O",
      "V",
      "B",
      "R",
      "M"
    ],
    "source_detected_tags": [
      "GPSLatitude",
      "BodySerialNumber",
      "Artist"
    ]
  },
  "G06": {
    "demo_mp4_exists": true,
    "otio_sequence": "Cutline Demo Sequence",
    "project_exists": true
  }
}
```
