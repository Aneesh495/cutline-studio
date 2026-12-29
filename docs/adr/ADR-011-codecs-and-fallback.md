# ADR-011: Built-In Codecs with External FFmpeg Health Probe and Fallback

## Status
Accepted

## Context
Relying exclusively on a host-installed `ffmpeg` binary fails whenever shared libraries drift (for example broken dynamic links) or when minimal distribution environments lack external tools.

## Decision
Bundle pure-Rust and source-compiled codecs directly into `cs-media`: Cisco OpenH264 (`openh264`) with a custom ISO-BMFF MP4 muxer/demuxer, `symphonia` + `hound` for audio, and `image` for PNG/JPEG/TIFF/WebP/OpenEXR. Probe optional external `ffmpeg -version` at runtime and fall back cleanly with `DiagnosticCode::CodecFallbackUsed` whenever unavailable.

## Consequences
- Both `cutline` CLI and release archives encode, decode, and verify playable `.mp4` and `.wav` files standalone.
- All third-party codec licenses and notices are documented in `THIRD_PARTY_NOTICES.md` and surfaced via `cutline notices` and `/api/notices`.
