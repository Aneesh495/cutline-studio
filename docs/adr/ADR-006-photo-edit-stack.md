# ADR-006: Non-Destructive Photo Stack Shared Across Stills and Clips

## Status
Accepted

## Context
Cutline Studio lets users edit imported stills and video clips in one project. Maintaining separate adjustment models for photos and video would duplicate color math and break batch preset workflows.

## Decision
Define a unified `PhotoEditStack` in `cs-photo` containing exposure, tone sliders, Bradford white balance, monotone Fritsch-Carlson spline curves, normalized crop/straighten, 3x3 homography perspective warp, local radial/gradient/brush masks, masked healing strokes, bilateral denoise, and lens correction. Both standalone photo exports and timeline `Clip` nodes evaluate through `apply_photo_stack`.

## Consequences
- Batch `PhotoPreset` definitions apply uniformly across stills and video clips with optional crop preservation.
- Cropped photo dimensions propagate deterministically to exported images for semantic verification.
