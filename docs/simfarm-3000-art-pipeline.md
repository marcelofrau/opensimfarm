# SimFarm 3000 — Stylized 3D & Hand-Painted Asset Pipeline

Status: **active specification** (M1 stylized 3D + hand-painted texture standard accepted on Windows).

See the [visual and interaction atlas](simfarm-3000-interface.md) for screen composition, UI states, world readability and acceptance scenes, and the [tracker music pilot spec](simfarm-3000-music-spec.md) for the editable `.xm` daytime music pilot (`simfarm3000/music/farm_day.xm`).
Date: 2026-12-15.
Primary Owner: `sf3k-assets` (`github-copilot/gemini-4-neon`), with `sf3k-render` and `sf3k-ui`.

> **Hard Licensing Rule**: `extracted_assets/` (498 files from a player's own copy of 1993 SimFarm) is strictly a **read-only gameplay reference catalog**. **Zero** files, palettes, sprites, sounds, or JPEGs from `extracted_assets/` may be copied into `simfarm3000/assets/`, loaded at runtime, or shipped. All shipped art is original. The visual references below do not supply shipped palettes, sprites, models, or textures.

---

## 1. Visual Bible — Stylized Low-Poly 3D & Hand-Painted Textures

[Land & Liege](https://landandliege.com/#world) and SimCity 3000 guide the 2:1 dimetric framing, miniature silhouettes, grouped color clusters, agricultural scale readability, and four-season settlement identity. For 3D forms and surface brushwork, the active visual direction draws on **Warcraft III-inspired stylized low-poly 3D meshes paired with original hand-painted textures** (Nano Banana painterly textures in `assets/sprites/textures/` and `assets/sprites/buildings/`, alongside procedural base assets in `simfarm3000/tools/gen_m1_sprites.py`).

### Active Standard vs. Superseded Early Pilots
- **Native-resolution rendering**: An early screen-aligned low-resolution pixelation pass was tested and dropped because it pixelated untextured geometry and muddied infrastructure. World meshes, textures, and HUD render at native window resolution without a global posterize or Gaussian-splat pass.
- **Continuous 3D meshes replace discrete 2D sprite/voxel pilots**: Early M1 pilots tested 4-view discrete 2D sprites (`farmhouse_view_{0..3}`, `oak_view_{0..3}`) and stacked horizontal pixel-art tree slices. Both were superseded because discrete views looked flat and voxel stacks showed stepped faces during smooth `Q`/`E` camera turns. The accepted standard uses continuous stylized low-poly 3D meshes with smooth/interpolated canopy normals and hand-painted surface maps.
- **Terrain & discrete cell grid**: The playable map renders as a continuous `1024×1024` seamless meadow (`terrain.meadow`), smooth interpolated riverbanks/shorelines (`ground.rs`), and a multi-layer cutaway soil border around the map perimeter. A faint RollerCoaster Tycoon-inspired cell grid (`terrain_grid.rs`) sits above ground and below roads/previews, fading out automatically at overview zooms so distant views never shimmer or moiré.
- **Lighting, shadows & detail cards**: Daylight uses a warm directional sun and cool sky ambient fill (`tiles.rs`) casting real directional shadows across ground, trees, and buildings while keeping tool overlays clear. Camera-facing billboard cards (`grass_tuft`, `grass_reeds`, `grass_flowers`, `leaf_sprig`, `chimney_smoke`) add local life without casting shadows.
- **Trees (9 stylized 3D species)**: `crates/render/src/trees.rs` builds **9 species** (`UmbrellaPine`, `Palm`, `Oak`, `Spruce`, `Birch`, `Eucalyptus`, `Piteco`, `Pine`, `ThreeTierPine`) from grounded trunks and independent canopies with interpolated normals, simplified distant LOD crowns below `0.35×` zoom, and gentle vertex-pivoted canopy wind sway while trunks stay rooted. All 9 species share the `768×512` 3×2 hand-painted `surface.trees` atlas (`sprites/textures/trees.png`: rough bark, pale bark, palm rings, leaf clusters, needles, and palm fronds) modulated by per-species tints.
- **Hand-painted surfaces, buildings & ambient fauna**:
  - `256×256` repeating painterly surfaces (`sprites/textures/{asphalt,shoulder,stone,wood,fur,feathers}.png`) wrap paved roads, gravel shoulders, faceted rocks (`details::stone()` + chip), timber fences, and ambient fauna (`fauna.rs`: 4-bird flying flock + wandering deer that avoids water/constructions and does not occupy sim cells or saves).
  - `256×256` walls (`{farmhouse,town_hall}_{front,side}.png`) and `256×384` roofs (`{farmhouse,town_hall}_roof.png`) wrap the active 3D farmhouse (with demarcated 8×8 farmyard and rising chimney smoke) and town hall.
  - Connected infrastructure (`road.rs`, `water.rs`, `scenery.rs`) resolves 4-bit cardinal neighbor masks dynamically; rivers and connected irrigation ditches share the world-space animated `64×64` `terrain.current` surface texture (`water.rs`) with seamless edge phase.

### Projection & Tile Geometry
- **Projection**: True **2:1 dimetric / isometric** (`tile_width = 2 × tile_height`).
  - Camera azimuth: `45°` base (`yaw_steps` rotatable smoothly in `90°` steps via `Q`/`E`: `45°, 135°, 225°, 315°`).
  - Camera elevation angle: `30°` (`FRAC_PI_6`, giving an exact 2:1 dimetric ratio at 45° azimuth).
- **Tile & texture conventions**:
  - **2:1 ground/overlay diamond sprites**: **`128 × 64 px`** per 1×1 terrain cell (used by soil tiles, tool previews, cursors, and legacy reference diamonds), keeping ground-anchored `anchor_px` aligned to the cell footprint.
  - **Hand-painted mesh textures & atlases**: `256 × 256 px` seamless/facade maps, `256 × 384 px` roof textures, `768 × 512 px` 3×2 tree atlas (`trees.png`), and `1024 × 1024 px` `meadow.png`.
  - **3D world footprints**: World meshes (`trees`, `rocks`, `buildings`, `fences`, `roads`, `ditches`, `fauna`) use 1×1 world units per sim cell; visual silhouettes and shadows may extend beyond occupied cells without altering `WorldGrid` occupancy or ground-plane ray picking.
  - **M3/M4 2D UI & portrait assets**: `48 × 48 px` tool icons, `160 × 120 px` Almanac crop illustrations, and `256 × 256 px` advisor portraits.

### Lighting, Shading & Palette
- **Key light**: Warm late-morning sunlight from **top-left** (`azimuth -45°, elevation 45°`), casting soft grounded contact shadows toward **bottom-right**.
- **Shadows**: Neutral cool-slate multiply shadows (`#1E2A38` at 25–35% alpha), never pure black (`#000000`).
- **Palette philosophy**:
  - **Terrain**: Rich, slightly desaturated pastoral greens (`#6E8F4E`–`#87A85E`), warm loamy tilled earth (`#7A5438`–`#5A3B24`), sun-baked dirt roads (`#C2A67D`), slate-blue reflective water (`#4B7EA1`).
  - **Buildings**: Iconic red painted timber barns (`#A83A2F`), galvanized corrugated metal silos (`#B9C2C8`), weathered cedar fences, warm cream farmhouses with pitched shingle roofs.
  - **Vehicles & Machines**: High-readability agricultural colors (tractor green/red, harvester yellow/orange, crop duster classic biplane yellow-and-red) so small moving units pop immediately against fields.
  - **Contrast & Outlines**: Subtle darkened edges (value-shifted dark tones, **no heavy black cartoon outlines**), matching SimCity 3000's pre-rendered miniature look.
- **Alpha & Edges**: Straight crisp alpha edges (no semi-transparent halo fringing against white/black backgrounds); premultiplied-safe PNGs with 2 px padding inside texture atlases to prevent bilinear bleeding.

---

## 2. Production Workflow (`sf3k-assets`)

World visuals and 2D UI/card assets use two complementary pipelines registered in `assets/manifest.yaml`:

1. **Stylized Low-Poly 3D Mesh + Hand-Painted Texture Pipeline (active for terrain, buildings, trees, props, infrastructure, fauna, and upcoming M3/M4 machines & structures)**:
   - Author stylized low-poly meshes in `crates/render` (or future external glTF upgrades in M6) paired with original hand-painted Nano Banana / procedural RGBA8 PNG textures (`256×256` seamless surfaces & facades, `256×384` roofs, `768×512` 3×2 `trees.png` atlas).
   - Keep details broad enough to read at `1.0×` zoom without moiré, rely on vertex normals and world sunlight for form, and clamp atlas UVs away from swatch seams so linear filtering never bleeds across swatches.
2. **2D Detail Cards, Overlays & UI Sprite Pipeline (active for cards/cursors/soil quads; planned M3 for Almanac/HUD/portraits)**:
   - Procedural starter generation lives in `simfarm3000/tools/gen_m1_sprites.py` (diamond soil/overlay/cursor PNGs, grass detail cards, smoke puffs, water current).
   - The 14 toolbar PNGs and the 10 frames in `assets/ui/office.png` are crops from Marcelo's 4×6 transparent HUD sheet. The seasonal preview sun remains a separate asset.
   - Regenerate the two road atlases from `simfarm3000/` with `python -B -c "from tools.gen_m1_sprites import paved_surfaces; paved_surfaces()"`. Each 512×512 atlas uses 16 connection masks in row-major order (east, south, west, north bits). `road.rs` draws the continuous edge lines on the mesh.
   - Regenerate just the five ground textures from `simfarm3000/` with `python -B -c "from tools.gen_m1_sprites import ground_textures; ground_textures()"`. The full starter script also overwrites painted assets. The ground uses small pixel clusters for grass blades, earth clods and furrows. Seasonal palettes share the same pattern so details stay anchored during fades.
   - Illustrated M3/M4 2D assets (UI icons, advisor portraits, Almanac crop cards, weather sky banners) use consistent style prompts referencing the Visual Bible above (never copying original SimFarm pixels), normalized to crisp RGBA8 PNGs (`simfarm3000/tools/normalize_sprites.py`, planned M3).

### Automated Asset Validation (`cargo test -p sf3k-assets-meta`)
**Implemented today (`crates/assets-meta/src/lib.rs`)**:
- Parses `assets/manifest.yaml` and verifies `version == 1`, `tile_size_px == [128, 64]`, non-zero `size_px`, `anchor_px <= size_px`, and non-zero `footprint_cells`.
- Rejects any empty path, path escaping `assets/`, or path referencing `extracted_assets/`.
- Verifies every declared sprite file exists on disk, has a valid PNG RGBA8 header (`color_type == 6`, `bit_depth == 8`), and matches its declared `size_px`; verifies audio paths end in `.ogg` or `.wav`.
- Verifies all five `data/catalog/*.yaml` catalogs parse at `version: 1` with unique IDs (`catalogs_parse_and_have_unique_ids`).

**Planned for M3**:
- Enforce category-specific dimension rules (e.g., `ui_icon` `48×48` / `32×32`, Almanac card `160×120`, portrait `256×256`).
- Exhaustive enum-to-manifest coverage checks ensuring every `TileKind`, `CropKind × 5 stages`, `BuildingKind`, `MachineKind`, `AnimalKind`, `DisasterKind`, `SfxKind`, and `MusicMood` variant has a non-missing entry in `manifest.yaml`.

---

## 3. 1-to-1 From-Scratch Replacement Manifest

Mapped directly from the empirical audit of `extracted_assets/` (243 PNGs, 4 portraits, 25 VOC, 8 XMI) to clean, modern SC3000 equivalents:

### 3.1 Terrain & Infrastructure (Milestone M1 & M3)
*Replaces `ega16til` (128 tiles), `mskdtile` (128 tiles), `twnevent` (8 rows).*

| Category | Asset IDs / Modules | Footprint / Format | Variants / Directions | Status / Target Milestone |
| --- | --- | --- | --- | --- |
| Base Ground | `terrain.meadow` (`1024×1024`) + `terrain.{grass_{0..3},dirt_{0..2},plowed}` (`128×64`) | Continuous meadow + `1×1` soil quads | Seamless meadow + soil overrides (`stubble`, `dry_bed` M3) | **Active M1** (meadow/bare/plowed); M3 (stubble/dry_bed) |
| Water & Shores | `terrain.current` (`64×64`), `terrain.water` (`128×64`), `ground.rs` shoreline mesh | Smooth interpolated bank + flowing UV surface | World-space scrolling UV water + cutaway rim | **Active M1** (base + smooth shores) |
| Roads & Bridges | `road.rs` + `scenery.rs`, `surface.{asphalt,shoulder}` (`256×256`), `road.{paved,dirt}` | Stylized 3D surface (`1×1` cell) | 16 bitmask connections, curved lane dashes, gravel shoulders (`bridge` M3) | **Active M1** (paved/dirt); M3 (bridges) |
| Irrigation | `irrig.ditch` (`water.rs` + `scenery.rs`), `irrig.valve`, `terrain.current` | **Active stylized 3D mesh** (`1×1` cell) | 16 bitmask channels + seamless flowing water + open valve handle (`irrig.pump`, `irrig.valve_closed`, dry/wet distinction planned) | **Active M1/M2** (`ditch`, `valve`); M2/M3 (`pump`, `closed_valve`, dry/wet) |
| Fences, Trees & Props | `fence.wood`, `prop.rock` (`details::stone()` + `surface.stone`), `prop.tree` (9 stylized 3D species in `trees.rs` + `768×512` `surface.trees`), `detail.{grass_tuft,grass_reeds,grass_flowers,leaf_sprig}` | **Active stylized 3D meshes** + billboard cards (`1×1` cell anchor) | Connected timber fences (`fence.gate`/`broken` M4); faceted rock + chip; 9 swaying tree species; `prop.trough`/`hay` M4 | **Active M1** (`fence`, `prop.rock`, `prop.tree`, grass cards); M4 (`trough`, `hay`, `gate`) |
| Ambient Fauna | `fauna.rs` (`surface.feathers`, `surface.fur`, `256×256`) | **Active stylized 3D meshes** (non-tile) | 4-bird flying flock + wandering deer avoiding water/buildings; paused with `Space` | **Active M1** (decorative only; never saved) |
| Overlays & Cursors | `overlay.{tile_valid,tile_invalid,tile_hover}`, `cursor.{selection,hover}`, `terrain_grid.rs` | `128×64` PNGs + fading cell grid | Drag preview overlays (`moisture`/`fertility`/`owner` ramps M3) | **Active M1** (tool overlays/cursors); M3 (data overlays) |

### 3.2 Crops — 24 Crops × 5 Growth Stages + Withered (Milestone M3)
*Replaces `alltiles_000..023` (24 × 112×64) and legacy top-down crop tiles.*

- **24 crop families**: `corn`, `wheat`, `barley`, `potatoes`, `oats`, `rice`, `sorghum`, `soybeans`, `cotton`, `onions`, `tomatoes`, `lettuce`, `carrots`, `strawberries`, `sugar_beets`, `peanuts`, `gladiolus`, `sweet_corn`, `tobacco`, `sunflowers`, `grapes`, `oranges`, `almonds`, `apples`.
- **Per-crop assets**:
  - **World isometric tiles**: 5 growth stages (`stage_0_sown` .. `stage_4_ripe`) + `withered` (`128×96 px`, allowing tall crops like corn, sunflowers, and orchard trees to rise cleanly above the `128×64` diamond base).
  - **Almanac / Shop card illustration**: `160×120 px` crisp miniature illustration for the Crop Picker and Almanac windows.
- **Smart Ponytail batching for M3**: Share base `stage_0_sown` (seeded furrow) and `stage_1_sprout` across row-crop families (grains, vegetables, tall row crops, orchards, vines) so M3 ships with ~35 unique base sprites + 24 unmistakable `stage_3`/`stage_4` ripe hero sprites, then refine intermediate stages iteratively.

### 3.3 Farm & Town Buildings (Milestone M3 & M4)
*Replaces `alltiles_042..051` and multi-cell `ega16til`/`mskdtile` structures.*

| Asset ID | Footprint | Visual Notes (SC3000 Style) | Milestone |
| --- | --- | --- | --- |
| `bldg.homestead_tier{0..5}` | `2×2` house within reserved `8×8` plot | Evolves from humble cottage to grand farmhouse, with a visibly separate yard | M3 |
| `bldg.silo_small`, `bldg.silo_large` | `1×1` / `2×2` | Galvanized cylindrical grain silos with side chutes | M3 |
| `bldg.shed_small`, `bldg.shed_large` | `2×1` / `2×2` | Open-bay timber/tin equipment sheds | M3 |
| `bldg.barn_small`, `bldg.barn_large` | `2×2` / `3×2` | Classic gambrel-roof red barn with white trim & hayloft | M3 |
| `bldg.windmill` | `1×1` | Tall lattice tower + animated rotor (4 frames) | M3 |
| `bldg.water_tower` | `1×1` | Elevated wooden tank on timber stilts | M3 |
| `bldg.airport_hangar` | `2×2` (+ runway tiles) | Rural airstrip, windsock, corrugated hangar | M4 |
| `bldg.town_res_{0..5}` | `2×2` | Small-town SC3000 houses & yards | M3 |
| `bldg.town_com_{0..3}` | `2×2` | Feed store, Bank, Market exchange, Farm Bureau | M3 |
| `bldg.town_event_{plain,rodeo,fair}` | `4×4` | County fairground: arena/ferris wheel/tents during events | M4 |

### 3.4 Machines, Vehicles & Crop Duster (Milestone M4)
*Replaces `alltiles_034..041`, `airplane_frame00..07`, `apshadow_frame00..07`, `cropdust_frame00..01`.*

- **7 ground machines** (`tractor`, `plow`, `planter`, `sprayer`, `harvester`, `trailer`, `truck`): 4 isometric headings (`NE`, `SE`, `SW`, `NW`) × 2 subtle wheel/work frames (`128×96 px` centered).
- **Road traffic cars**: 3 rural vehicle variants (pickup, sedan, delivery van) × 4 headings.
- **Crop Duster**: 8 headings (`N, NE, E, SE, S, SW, W, NW`) + matching ground shadow sprite + spray particle puff + crash wreck tile.

### 3.5 Livestock (Milestone M4)
*Replaces `alltiles_026/028/030/032` and `cowman1/2/3`.*

- **4 species** (`horse`, `cow`, `pig`, `sheep`): 4 isometric headings × 2 idle/walk frames (`64×64 px`), plus smaller foal/calf/piglet/lamb scale or variant for juveniles.

### 3.6 Disasters & Weather FX (Milestone M3 & M4)
*Replaces `tornado_frame00..03`, `swarm_frame00..03`, `wethsky_000..003`, `wethgrnd_000..003`, `wethvane_face00..01`.*

- **Tornado**: 6-frame swirling funnel cloud + dust base (`192×256 px`).
- **Locust swarm**: 4-frame dense dark-amber insect cloud (`128×96 px`).
- **Weather overlays**: Rain streaks, frost crystalline tint, windstorm dust streaks, flood water shimmer.
- **Weather panel art**: 4 seasonal sky/horizon banners (`320×96 px`) + animated weather vane.
- **Seasonal world art, later milestone:** build spring (shoots and moist soil), summer (full foliage and dry shoulders), autumn (copper canopies and stubble), and winter (bare branches, dormant grass, regional frost or snow) as variants of the same original assets. Reuse geometry, dimensions, anchors and footprints. Route the season into visual lookup from simulation date and climate once those states exist; geometry, picking and construction must not depend on seasonal art. Approve with the same seed, view, time of day and four reference frames. Winter does not imply snow in every climate.

### 3.7 Modern SC4-Style UI Chrome, Icons & Portraits (Milestone M3)
*Replaces 22 legacy BMP windows, `buttons_face00..17`, `fldgrph_face00..19`, `cursors_face00..05`, `alltiles_066/074/075`, and `png_remaster/` (4 JPEGs).*

- **UI Chrome**: Nine-slice panel borders, metallic/slate SC4-inspired headers, bevelled buttons, progress bars, clean gauges (moisture, fertility, disease/pest/weed pressure). Rendered natively via Bevy UI styling + minimal nine-slice PNGs.
- **Tool Icons (`48×48 px` crisp PNGs)**: Bulldoze, Query/Inspect, Buy Land, Field, Paved Road, Dirt Road, Fence, Gate, Ditch, Valve, Pump, Windmill, Buildings, Machines, Livestock, Crop Duster, Overlays (Moisture/Soil/Owner), Disasters, Save/Settings.
- **Event / Advisor Portraits (`256×256 px` PNGs)**: Original illustrated character portraits (Farm Advisor neutral, Happy/Thumbs-Up, Concerned/Distressed, Banker, Weather Forecaster, County Fair Judge) — replacing both legacy pixel faces and the 4 `png_remaster/` reference JPEGs.

### 3.8 Original Audio Replacement Manifest (Milestone M3 & M4)
*Replaces 8 `xmi/` tracks and 25 `voc/` effects. See [docs/simfarm-3000-music-spec.md](simfarm-3000-music-spec.md) for the editable tracker pilot workflow (`simfarm3000/music/farm_day.xm`, kept outside `assets/` until M3 audio integration).*

- **Music (7 moods, OGG Vorbis, seamless loops)**:
  1. `music.title` (replaces `amain`) — warm acoustic guitar & fiddle main theme
  2. `music.farm_day` (replaces `genfarm`) — relaxed pastoral daytime loop
  3. `music.prosperity` (replaces `ffarm`) — upbeat harvest celebration
  4. `music.hard_times` (replaces `dfarm`) — sparse, moody drought/debt theme
  5. `music.rodeo` (replaces `rodeo`) — energetic western banjo/brass
  6. `music.fair` (replaces `carnival`) — cheerful county fair waltz/polka
  7. `music.homestead_up` (replaces `cowman`) — celebratory fanfare/hoedown
- **SFX (25 original CC0 / synthesized / Foley OGG/WAV effects)**:
  - **UI (8)**: `click`, `notify`, `place_item`, `place_tool`, `error`, `cheers`, `boos`, `bump`.
  - **Tools & Machines (2)**: `bulldoze`, `plane_engine`.
  - **Animals (9)**: `bird_1`, `bird_2`, `cow_1`, `cow_2`, `horse`, `pig`, `rooster`, `sheep_1`, `sheep_2`.
  - **Weather & Disasters (6)**: `thunder`, `wind`, `tornado`, `flood`, `swarm`, `explode`.

---

## 4. `assets/manifest.yaml` Schema Example

```yaml
version: 1
tile_size_px: [128, 64]

sprites:
  surface.trees:
    path: "sprites/textures/trees.png"
    size_px: [768, 512]
    anchor_px: [0, 0]
  building.farmhouse_front:
    path: "sprites/buildings/farmhouse_front.png"
    size_px: [256, 256]
    anchor_px: [128, 256]
  building.farmhouse_roof:
    path: "sprites/buildings/farmhouse_roof.png"
    size_px: [256, 384]
    anchor_px: [128, 384]
  terrain.grass_0:
    path: "sprites/terrain/grass_0.png"
    size_px: [128, 64]
    anchor_px: [64, 64]
    footprint_cells: [1, 1]

audio:
  # Populated in M3 (crates/audio)
  music: {}
  sfx: {}
```
