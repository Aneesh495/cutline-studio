# ADR-005: Premultiplied Linear Alpha Compositing Semantics

## Status
Accepted

## Context
Combining straight-alpha PNG graphics, opaque video frames, feathered vector masks, and translucent subtitles often produces dark halos when straight and premultiplied pixels are mixed inconsistently.

## Decision
Tag every `PhotoBuffer` and `LayerOp` with an explicit `AlphaMode` (`Straight`, `Premultiplied`, `Opaque`). Normalize layers into linear premultiplied RGBA prior to Porter-Duff and blend-mode evaluation (`Normal`, `Multiply`, `Screen`, `Add`, `Overlay`, `Difference`).

## Consequences
- Feathered clip masks and transitions compose cleanly without edge darkening.
- Unpremultiplication guards against division by zero for fully transparent pixels.
