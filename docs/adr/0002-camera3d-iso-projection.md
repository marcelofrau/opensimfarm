# ADR-0002: Orthographic Camera3d isometric projection

## Status
Accepted

## Date
2026-11-28

## Context
The game projects a square farm grid into a 2:1 dimetric diamond view. M1-M5 draw pre-rendered sprites on quads; M6 may replace them with low-poly meshes. Cursor picking must map screen positions to exact `CellCoord`s at four zoom steps and four 90-degree camera headings, without a rewrite between milestones.

## Decision
Use Bevy `Camera3d` with `OrthographicProjection` (`ScalingMode::FixedVertical`) from M1 onward. Place the camera at a 45-degree azimuth and a 30-degree elevation for pixel-aligned 2:1 projection. A 26.565-degree elevation (`atan(0.5)`) gives a 2.236:1 diamond, so M1 uses 30 degrees instead. Derive picking from a ray cast onto the ground plane, with rotation applied before cell conversion.

Render sprites on 3D quads with an isometric depth key. Keep `anchor_px` metadata in the asset manifest so depth sorting stays deterministic when art changes.

## Alternatives Considered

### Camera2d + Sprite (the v1 plan code snippet)
- Pros: Simpler for flat sprites.
- Cons: Would force a coordinate and picking rewrite when M6 adds meshes; contradicts the v1 prose contract.
- Rejected: One camera contract for M1-M6 avoids the rewrite.

### PerspectiveCamera3d
- Pros: Natural depth and parallax.
- Cons: Grid cells change apparent size across the screen; breaks exact picking and SC3000 readability.
- Rejected: Orthographic projection is required by the art bible.

### DOM/CSS or canvas 2D renderer
- Pros: Easy panels.
- Cons: Duplicates ECS scheduling and adds a second UI stack.
- Rejected: Bevy UI already covers the HUD requirement.

## Consequences
- Picking tests must cover all zoom levels, aspect ratios, and four headings before M1 exits.
- Sprite anchors and depth keys become manifest fields, validated by `sf3k-assets-meta`.
- Zoom uses discrete SC3000-like steps with smooth interpolation; rotation snaps in 90-degree steps.
- M6 changes only the render backend, not camera, picking, or simulation math.
