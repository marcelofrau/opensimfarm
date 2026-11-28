# ADR-0004: From-scratch SimCity 3000-style assets

## Status
Accepted

## Date
2026-11-28

## Context
`extracted_assets/` contains 498 files from a player's own copy of 1993 SimFarm. They are useful as a gameplay and catalog reference, but they are not a legally clean or visually suitable source for the sequel. The v1 plan proposed reprojecting those top-down DOS tiles into diamonds; that produced weak placeholder art and kept the original look.

SimFarm 3000 targets a modern SimCity 3000 isometric aesthetic: crisp 2:1 diamonds, warm top-left sunlight, real architectural volume, distinct crop stages, animated machines and livestock, and clean SC4-style HUD chrome.

## Decision
Create every shipped asset from scratch. `extracted_assets/` stays a read-only reference catalog; zero files, palettes, sprites, sounds, or generated JPEGs from it may be copied into `simfarm3000/assets/`, loaded at runtime, or packaged.

Production rules:
- Terrain diamonds are `128x64` px; sprites declare `anchor_px` at the bottom-center of their footprint.
- Buildings use a pre-rendered 3D miniature pipeline; crops, icons, portraits, and skies use an illustrated pipeline normalized by a deterministic script.
- `assets/manifest.yaml` maps every semantic enum variant to a real asset. `sf3k-assets-meta` validates paths, formats, dimensions, anchors, and absence of `extracted_assets/` references.
- Fonts are OFL-licensed copies from `engine/src/third_party/fonts/`: IBM Plex Sans Condensed Bold for UI, JetBrains Mono Bold for numbers.

## Alternatives Considered

### Reproject extracted DOS tiles
- Pros: Fast placeholders with correct gameplay semantics.
- Cons: Poor readability at modern resolutions; unclear redistribution status.
- Rejected: The sequel's visual identity depends on original art.

### Package direct copies of original sprites/audio
- Pros: Perfect fidelity.
- Cons: Ships assets derived from a commercial game.
- Rejected: Hard licensing rule.

### Generate art with no normalization or validation
- Pros: Fewer tools.
- Cons: Inconsistent dimensions and anchors break depth sorting and atlas packing.
- Rejected: Manifest validation is mandatory.

## Consequences
- Asset work is a larger share of M1/M3/M4 than code work.
- Missing or malformed manifest entries fail `cargo test -p sf3k-assets-meta`.
- AI-assisted concepts require hand-cleaning and palette/dimension normalization before commit.
- The four `png_remaster/` JPEGs are reference-only and never production specs.
