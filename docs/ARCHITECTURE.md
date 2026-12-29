# Cutline Studio Architecture

Cutline Studio is organized as a modular Rust workspace coupled with a thin React/TypeScript web studio client hosted over a local HTTP + JSON + PNG server (`cs-server`).

![System Architecture](diagrams/01_system_architecture.svg)

## Crate Graph and Ownership Boundaries

| Crate | Primary Responsibilities | Key Source Entry |
|---|---|---|
| `cs-core` | Exact `Rational64` fractions, SMPTE timecodes, VFR frame tables, color space tags, diagnostics | [crates/cs-core/src/lib.rs](../crates/cs-core/src/lib.rs) |
| `cs-color` | Matrix transforms, PQ/HLG/Log transfers, 3D tetrahedral `.cube` LUTs, ACES RRT/gamut compression, CIEDE2000 | [crates/cs-color/src/lib.rs](../crates/cs-color/src/lib.rs) |
| `cs-photo` | Non-destructive edit stack, cubic tone splines, perspective homography, local masks, spot heal, HDR fusion | [crates/cs-photo/src/lib.rs](../crates/cs-photo/src/lib.rs) |
| `cs-timeline` | Multi-track timeline graph, nested sequences, J/L cuts, edit transactions, speed ramps, reference oracle | [crates/cs-timeline/src/lib.rs](../crates/cs-timeline/src/lib.rs) |
| `cs-effects` | Separable blurs, chroma/luma keying, film grain, emulsion halation, optical bloom, CRT glitch, 2D stabilize | [crates/cs-effects/src/lib.rs](../crates/cs-effects/src/lib.rs) |
| `cs-render` | Lazy tiled render graph, bounded LRU tile cache, `wgpu` WGSL compute shaders, CPU compositor, scopes | [crates/cs-render/src/lib.rs](../crates/cs-render/src/lib.rs) |
| `cs-audio` | Sample envelopes, stereo reverb/delay, BS.1770 LUFS loudness normalizer, Kaiser-sinc resampler, stem ducking | [crates/cs-audio/src/lib.rs](../crates/cs-audio/src/lib.rs) |
| `cs-media` | Pure-Rust H.264/MP4 (`openh264`), IVF, MXF OP1a, OpenEXR f16, BWF `bext`, proxy manager, privacy scrubber | [crates/cs-media/src/lib.rs](../crates/cs-media/src/lib.rs) |
| `cs-undo` | Transaction command log, project snapshots, WAL crash recovery, branching undo DAG, autosave rotation | [crates/cs-undo/src/lib.rs](../crates/cs-undo/src/lib.rs) |
| `cs-otio` | OpenTimelineIO (`.otio`) JSON interchange, XMEML v5 conform, FCPXML v1.10, structural validator | [crates/cs-otio/src/lib.rs](../crates/cs-otio/src/lib.rs) |
| `cs-jobs` | Resumable export checkpoints, render queue backoff, batch ladder estimator, disk guard, delivery manifests | [crates/cs-jobs/src/lib.rs](../crates/cs-jobs/src/lib.rs) |
| `cs-verify` | Deterministic fixtures, Gates G01 to G06, 10-minute mixed stress pipeline, semantic negative controls | [crates/cs-verify/src/lib.rs](../crates/cs-verify/src/lib.rs) |
| `cs-server` | Local HTTP API + static bundle server exposing edit actions, scopes, palettes, and export | [crates/cs-server/src/lib.rs](../crates/cs-server/src/lib.rs) |
| `cs-cli` | Unified `cutline` binary (`bootstrap`, `demo`, `acceptance`, `verify`, `serve`, `export`, `doctor`, etc.) | [crates/cs-cli/src/main.rs](../crates/cs-cli/src/main.rs) |

## Design Decisions and Diagrams

- Architectural Decision Records: [docs/adr/ADR-001-rational-timebase.md](adr/ADR-001-rational-timebase.md) through `ADR-012`
- Rendered Graphviz diagrams: [docs/diagrams/01_system_architecture.svg](diagrams/01_system_architecture.svg) through `12_studio_server_web_shell.svg`
- Walkthroughs: [docs/walkthroughs/01_ingest_proxy_relink.md](walkthroughs/01_ingest_proxy_relink.md) through `04`
