# ADR-009: Proxy Media Lifecycle, Offline Blocking, and Hash-Verified Relinking

## Status
Accepted

## Context
Editors rely on lightweight proxies during interactive scrubbing, but exporting a final delivery from a proxy or missing master file silently degrades output quality.

## Decision
Maintain separate `master_path`/`sha256` and `proxy_path`/`proxy_sha256` fields on `MediaEntry`. Allow proxy playback in preview mode with a visible UI badge, block final master export (`CutlineError::MediaOffline`) whenever a master file is missing, and verify file identity via `sha256_file` during `relink_media_asset`.

## Consequences
- Once a disconnected drive or relocated file returns, relinking restores exact asset identity and cue points.
- Accidental substitution of a different file with the same name is rejected when exact identity matching is enabled.
