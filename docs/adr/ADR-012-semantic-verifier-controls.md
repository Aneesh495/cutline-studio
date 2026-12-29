# ADR-012: Semantic Verification and Negative Controls Beyond Ordinary Hashes

## Status
Accepted

## Context
File-level SHA-256 manifests detect bit rot but cannot detect logic bugs where an export pipeline recomputes valid hashes for semantically wrong outputs (wrong timebase, ignored crop, wrong colorspace, dropped frames, or leaked EXIF GPS metadata).

## Decision
Implement an independent semantic verifier (`cs-verify::verify_bundle`) that decodes output MP4 frames, WAV audio samples, and PNG images directly and checks rational timebase, color patch CIEDE2000 math, cropped dimensions, frame counts, and EXIF/XMP privacy cleanliness. Gate releases on five automated negative controls (`NC01` through `NC05`) where ordinary `SHA256SUMS.txt` hashes are recomputed after fault injection.

## Consequences
- Every negative control would pass naive checksum inspection, yet all five are rejected by `cutline neg-controls`.
- Release evidence bundles carry self-contained verification and negative-control proof.
