# Cutline Studio Data Formats, Fixtures, and Schemas

Cutline Studio stores all project state in human-inspectable, versioned UTF-8 JSON alongside deterministic WAL recovery logs and SHA-256 checksum manifests.

## Project File Schema (`.cutline.json`)

- **Schema envelope**: `ConfigVersion { major: 1, minor: 0 }` validated on load (`crates/cs-timeline/src/model.rs`) and upgraded cleanly via `migrate_project_json`.
- **Media table (`media`)**: Maps deterministic/random UUID `MediaId` keys to `MediaEntry` structs storing `master_path`, optional `proxy_path`, `sha256`, `dimensions`, `timebase`, `vfr_table`, `color_space`, `alpha_mode`, and non-destructive `photo_stack`.
- **Sequences (`sequences`)**: Acyclic directed topology rooted at `root_sequence_id` with typed tracks (`Video`, `Audio`, `Subtitle`, `Adjustment`), clips, transitions, and timeline markers.

## Synthetic Rights-Cleared Demonstration Media

No proprietary footage is checked into the repository or required for automated verification. `cutline bootstrap` (`crates/cs-verify/src/fixtures.rs`) generates deterministic local assets on demand:

1. Synthetic H.264/MP4 test clips rendered cleanly via `openh264` with SMPTE color-bar plates and moving counters.
2. Broadcast PCM / 32-bit float WAV stems calibrated for ITU-R BS.1770 LUFS tests and voice activity timing tests.
3. Synthetic high-resolution PNG/EXR still frames containing injected synthetic GPS/camera EXIF markers (`inject_synthetic_exif_tags`) for privacy scrubbing verification.

## Container Formats Supported Without External Tools

- **MP4 / ISO-BMFF**: Built-in `moov`/`mdat`/`ftyp`/`stts`/`colr`/`chpl` muxer, demuxer, and fMP4 fragment writer (`cs-media`).
- **WAV / BWF**: Standard 16-bit PCM, 32-bit IEEE float (`audio_resample_wav.rs`), and EBU Tech 3285 `bext` timecode chunks (`wav_bext.rs`).
- **OpenEXR 2.0**: Uncompressed 16-bit half-float RGBA scanline writer and header parser (`exr_multilayer.rs`).
- **IVF / MXF OP1a**: Elementary VP8/VP9/AV1 (`webm_ivf.rs`) and SMPTE 377M KLV mezzanine inspect/write (`mxf_op1a_lite.rs`).
- **Interchange**: OpenTimelineIO (`.otio`), FCPXML v1.10, XMEML v5, CMX 3600 EDL, SRT/VTT/ASS subtitles, and `.cube`/`.3dl` LUTs.
