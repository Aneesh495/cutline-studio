# Cutline Studio Data Dictionary

Reference definitions for primary schema structures serialized across project snapshots, checkpoints, and verification bundles.

## Core Time and Identity Fields

| Field | Type | Domain & Invariant | Source Reference |
|---|---|---|---|
| `Rational64.num` | `i64` | Reduced signed numerator; exact fraction with `den > 0` | [crates/cs-core/src/rational.rs](../crates/cs-core/src/rational.rs) |
| `Rational64.den` | `i64` | Strictly positive denominator normalized via `gcd` | [crates/cs-core/src/rational.rs](../crates/cs-core/src/rational.rs) |
| `Timebase` | Enum | Standard rates (`Fps23_976`, `Fps24`, `Fps25`, `Fps29_97`, `Fps30`, `Fps50`, `Fps59_94`, `Fps60`, `Custom`) | [crates/cs-core/src/timecode.rs](../crates/cs-core/src/timecode.rs) |
| `ConfigVersion` | `{ major, minor }` | Schema compatibility envelope checked on load (`major == 1`) | [crates/cs-core/src/types.rs](../crates/cs-core/src/types.rs) |
| `ColorSpace` | Enum | `Srgb`, `LinearSrgb`, `Rec709`, `LinearRec709`, `DisplayP3`, `Rec2020`, `Rec2100Pq`, `Rec2100Hlg` | [crates/cs-core/src/types.rs](../crates/cs-core/src/types.rs) |
| `AlphaMode` | Enum | `Straight`, `Premultiplied`, `Opaque` | [crates/cs-core/src/types.rs](../crates/cs-core/src/types.rs) |

## Timeline and Photo Records

| Field | Type | Meaning | Source Reference |
|---|---|---|---|
| `Clip.timeline_start` | `Rational64` | Non-negative clip start timestamp inside parent sequence | [crates/cs-timeline/src/model.rs](../crates/cs-timeline/src/model.rs) |
| `Clip.timeline_duration` | `Rational64` | Strictly positive timeline span | [crates/cs-timeline/src/model.rs](../crates/cs-timeline/src/model.rs) |
| `Clip.source_in` / `source_out` | `Rational64` | Source media bounds with `0 <= source_in < source_out` | [crates/cs-timeline/src/model.rs](../crates/cs-timeline/src/model.rs) |
| `Clip.jl_audio_offset` | `Rational64` | Audio lead/lag split relative to linked video cut | [crates/cs-timeline/src/model.rs](../crates/cs-timeline/src/model.rs) |
| `PhotoEditStack.exposure_ev` | `f32` | Exposure gain in EV stops applied in linear light | [crates/cs-photo/src/params.rs](../crates/cs-photo/src/params.rs) |
| `ExportJobCheckpoint` | JSON | Incremental export frame hashes, status, and output paths | [crates/cs-jobs/src/checkpoint.rs](../crates/cs-jobs/src/checkpoint.rs) |
