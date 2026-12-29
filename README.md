# Cutline Studio

Cutline Studio is an original, non-destructive photo and video editing engine built in Rust (`wgpu` GPU compute with deterministic CPU parity), paired with a unified `cutline` CLI and an accessible React/TypeScript web studio workbench.

![Cutline Studio System Architecture](docs/diagrams/01_system_architecture.svg)

## Scope and Distinction

Cutline Studio focuses on unified **timeline-based multi-track video assembly, non-destructive layered photo development, color management, audio loudness mastering, and resumable export workflows**. It is distinct from standalone computational camera RAW/ISP labs (such as `fovea`), standalone telemetry/observability diagnostic harnesses (such as `venturi`), and GPU canvas painting prototypes (such as `stencil`).

## Key Capabilities

- **Exact Rational Clock & SMPTE Timecode (`cs-core`)**: 64-bit reduced fractions (`Rational64`) across NTSC (`23.976`, `29.97 DF/NDF`, `59.94 DF/NDF`), PAL (`25`, `50`), film (`24`), exact 48 kHz audio-video sample cadence tables, and VFR presentation maps.
- **Multi-Track NLE & Differential Oracle (`cs-timeline`)**: Hierarchical nested sequences, J/L audio split cuts, ripple/roll/slip/slide/razor edits, piecewise linear speed ramps, spatial Bezier motion paths, dialogue sidechain ducking, VAD caption alignment, and full verification against a slow reference oracle (`OracleTimelineEvaluator`).
- **Color Science & Non-Destructive Photo Stack (`cs-color`, `cs-photo`)**: Linear-light compositing, premultiplied alpha discipline, Rec.709/Display-P3/Rec.2020 matrices, PQ/HLG HDR transfer curves, 3D tetrahedral `.cube` LUT evaluation and inversion, ACES gamut compression, Bradford chromatic adaptation, splines curves, homography perspective warp, local radial/gradient masks, spot healing, clarity/halation, and calibrated lens profiles.
- **GPU Compute Compositor & Pro Scopes (`cs-render`, `cs-effects`)**: Validated WGSL shaders over `wgpu` with deterministic CPU fallback, 256x256 bounded LRU tile caching with spatial invalidation, RGB Parade, Luma Waveform, Vectorscope, CIE xy gamut charts, false-color IRE, EBU R103 safety audits, optical bloom, chroma/luma keying, and CRT glitch stylizers.
- **Standalone Media Codecs & Privacy (`cs-media`, `cs-jobs`, `cs-otio`, `cs-undo`)**: Built-in H.264/ISO-BMFF MP4 (`openh264`), fMP4 fragments, BWF `bext` WAV + 32-bit float audio, OpenEXR f16, IVF, MXF OP1a, hash-verified proxy/master relinking, EXIF/XMP/BMFF GPS scrubbing, OpenTimelineIO/FCPXML/XMEML/CMX3600 conform, branching undo DAG + WAL recovery, and chunked resumable exports.

## Quick Start

```bash
# Build release binary and web bundle
cargo build --locked --workspace --release
cd web && npm install && npm run build && cd ..

# Verify system health and codec/GPU capabilities
./target/release/cutline doctor

# Bootstrap a synthetic editable demo project
./target/release/cutline bootstrap --out-dir data/demo-project

# Run seeded end-to-end demo and independent verification
./target/release/cutline demo --run-id quickstart --out-dir evidence/quickstart
./target/release/cutline verify --bundle evidence/quickstart --out evidence/quickstart/verification_report.json

# Launch Studio HTTP API and Web UI on port 8788
./target/release/cutline serve --project data/demo-project/project.cutline.json --web-dir web/dist --port 8788
```

## Acceptance Verification and Negative Controls

Cutline Studio ships an automated verification suite (`cs-verify`) implementing gates G01 through G06 (including 10-minute mixed-format assembly and crash-recovered chunked exports) plus semantic negative controls where tampered evidence bundles recompute `SHA256SUMS.txt` so only deep semantic inspection rejects them:

```bash
./target/release/cutline acceptance --out-dir evidence/acceptance --source-revision HEAD
./target/release/cutline verify --bundle evidence/acceptance --out evidence/acceptance/verification_report.json
./target/release/cutline neg-controls --bundle evidence/acceptance --out evidence/acceptance/negative_controls.json
```

## Repository Navigation

- Architecture overview: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- Data schemas & fixture generation: [docs/DATA.md](docs/DATA.md) and [docs/DATA_DICTIONARY.md](docs/DATA_DICTIONARY.md)
- Operations, recovery, and limitations: [docs/OPERATIONS.md](docs/OPERATIONS.md), [docs/RUNBOOK.md](docs/RUNBOOK.md), [docs/LIMITATIONS.md](docs/LIMITATIONS.md)
- Empirical benchmark experiments: [docs/research/EXPERIMENTS.md](docs/research/EXPERIMENTS.md)
- Source-linked system walkthroughs: [docs/walkthroughs/01_ingest_proxy_relink.md](docs/walkthroughs/01_ingest_proxy_relink.md)
- Architecture Decision Records: [docs/adr/ADR-001-rational-timebase.md](docs/adr/ADR-001-rational-timebase.md)
- Third-party codec and shader attributions: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
