# ADR-007: Lazy Tiled Render Graph and Exact Spatial Invalidation

## Status
Accepted

## Context
Re-rendering an entire 4K frame whenever a user drags a local radial mask or tweaks a single clip wastes compute and causes scrubbing stutter.

## Decision
Decompose `FrameRenderPlan` evaluation into `256x256` tiles keyed by `(sequence_id, frame_index, tile_coord, cache_level, graph_hash)` in a memory-bounded `TileCache`. Use `compute_dirty_tiles_for_clip_edit` and `compute_affected_tiles` to invalidate only tiles intersecting a modified mask or transformed clip bounds.

## Consequences
- Small local edits leave unaffected tiles warm in the cache.
- Cache memory stays strictly below `ResourceBudget::max_tile_cache_bytes` via LRU eviction.
