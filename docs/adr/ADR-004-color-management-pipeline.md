# ADR-004: Scene-Linear Working Space and OpenColorIO Pipeline

## Status
Accepted

## Context
Photo and video pipelines mix sRGB stills, Rec.709 footage, Display P3 mobile clips, and HDR PQ/HLG sources. Blending or scaling exposure in gamma-encoded spaces produces hue shifts and dark fringes.

## Decision
Convert every input layer from its tagged `ColorSpace` (or camera log profile such as ACEScct, ARRI LogC3/C4, Sony S-Log3, RED Log3G10) via exact EOTF and Bradford-adapted 3x3 primary matrices into `LinearRec709` (or `ACEScg`) before compositing, exposure, white balance, and alpha blending. Apply creative 3D `.cube` LUTs via tetrahedral interpolation and view/export ODT transforms at the graph sink.

## Consequences
- Exposure adjustments follow linear photographic stops (`2^EV`).
- CIEDE2000 verification checks remain consistent across CPU and GPU compute paths.
