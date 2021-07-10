# Third-Party Notices and Codec Distribution

Cutline Studio integrates established media, audio, image, and GPU libraries through Cargo and optional external system toolchains. All bundled and linked dependencies retain their respective copyright notices and license terms.

## Core Media and Codec Components

1. **Cisco OpenH264 (`openh264` Rust crate, v0.6)**
   - Purpose: H.264 / AVC software video encoding and decoding inside the Cutline ISO-BMFF MP4 pipeline.
   - License: BSD-2-Clause License (Cisco Systems, Inc.).
   - Source: https://github.com/cisco/openh264

2. **Symphonia (`symphonia`, v0.5)**
   - Purpose: Pure-Rust audio container demuxing and decoding (WAV, MP3, FLAC, OGG/Vorbis, AAC, ISO-BMFF).
   - License: MPL-2.0 License.
   - Source: https://github.com/pdeljanov/Symphonia

3. **Hound (`hound`, v3.5)**
   - Purpose: Uncompressed PCM WAV reading and writing for deterministic audio landmark verification.
   - License: Apache-2.0 License.

4. **image-rs (`image`, v0.25)**
   - Purpose: Still image decoding and encoding (PNG, JPEG, TIFF, WebP, BMP, PNM, OpenEXR).
   - License: MIT OR Apache-2.0.

5. **wgpu (`wgpu`, v23.0)**
   - Purpose: Cross-platform WebGPU compute shaders for color grading, tile compositing, and scopes (Metal on macOS, Vulkan/GLES on Linux, with automatic CPU fallback).
   - License: MIT OR Apache-2.0.

6. **Optional External FFmpeg Bridge**
   - When an external `ffmpeg` binary is installed on the host and passes runtime health verification (`ffmpeg -version`), Cutline Studio can optionally delegate container transcode formats beyond the built-in OpenH264/MP4/WAV/image codecs.
   - If `ffmpeg` is absent or fails dynamic-library loading, Cutline Studio automatically falls back to its built-in codecs and surfaces a `codec_fallback_used` diagnostic without halting editing or export.

## Core Rust Infrastructure

- `serde` / `serde_json` (MIT OR Apache-2.0)
- `clap` (MIT OR Apache-2.0)
- `rayon` (MIT OR Apache-2.0)
- `sha2` / `hex` (MIT OR Apache-2.0)
- `thiserror` (MIT OR Apache-2.0)
- `tiny_http` (MIT OR Apache-2.0)
- `chrono` (MIT OR Apache-2.0)
- `uuid` (MIT OR Apache-2.0)
- `rand` / `rand_chacha` (MIT OR Apache-2.0)
