# Cutline Studio Operations Guide

## Prerequisites

- Rust toolchain (`1.88.0` or newer; use `--locked` with `Cargo.lock`)
- Node.js `20+` and `npm` to compile the React/TypeScript web shell in `web/`
- Optional: Graphviz (`dot`) for re-rendering architecture `.dot` diagrams
- Optional: `ffmpeg` binary in `PATH` as a secondary external codec fallback; Cutline Studio operates standalone without external binaries via pure-Rust / embedded `openh264`, `symphonia`, `hound`, and `image`

## Build and Verification Targets

```bash
# Build workspace in release mode with locked dependencies
cargo build --locked --workspace --release

# Build React/TypeScript studio UI bundle
cd web && npm install && npm run typecheck && npm run build && cd ..

# Run full workspace unit and integration test suite
cargo test --locked --workspace

# Inspect local hardware GPU/codec health
./target/release/cutline doctor
```

## Standard Project Workflows

```bash
# 1. Generate synthetic rights-cleared media and editable demo project
./target/release/cutline bootstrap --out-dir data/demo-project

# 2. Run seeded first-demo verification
./target/release/cutline demo --run-id local-demo --out-dir evidence/first-demo

# 3. Launch Studio Server and Web UI
./target/release/cutline serve --project data/demo-project/project.cutline.json --web-dir web/dist --port 8788
```

## Acceptance Gates and Negative Controls

```bash
./target/release/cutline acceptance --out-dir evidence/acceptance --source-revision local
./target/release/cutline verify --bundle evidence/acceptance --out evidence/acceptance/verification_report.json
./target/release/cutline neg-controls --bundle evidence/acceptance --out evidence/acceptance/negative_controls.json
```
