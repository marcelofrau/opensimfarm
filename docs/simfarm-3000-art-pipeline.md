# SimFarm 3000 — Art Direction & From-Scratch Asset Pipeline (SimCity 3000 Style)

Status: **active specification**.
Date: 2026-11-28.
Primary Owner: `sf3k-assets` (`github-copilot/gemini-4-neon`), with `sf3k-render` and `sf3k-ui`.

> **Hard Licensing Rule**: `extracted_assets/` (498 files from a player's own copy of 1993 SimFarm) is strictly a **read-only gameplay reference catalog**. **Zero** files, palettes, sprites, sounds, or JPEGs from `extracted_assets/` may be copied into `simfarm3000/assets/`, loaded at runtime, or shipped. Every asset in SimFarm 3000 is created **100% from scratch**, inspired by the original catalog and reimagined in a **modern SimCity 3000 isometric aesthetic**.

---

## 1. Visual Bible — Modern SimCity 3000 Isometric Aesthetic

SimCity 3000's timeless appeal comes from crisp 2:1 isometric readability, warm natural sunlight, charming miniature detail, and clean silhouettes that stay legible at every zoom level.

### Projection & Tile Geometry
- **Projection**: True **2:1 dimetric / isometric** (`tile_width = 2 × tile_height`).
  - Camera azimuth: `45°` (rotatable in `90°` steps: `45°, 135°, 225°, 315°`).
  - Camera elevation angle: `30°` (classic SC3000/SC4 orthographic feel; `atan(0.5) ≈ 26.565°` for exact 2:1 pixel-aligned diamond projection).
- **Base cell resolution (HD 2:1 master)**:
  - **Master tile diamond**: **`128 × 64 px`** per 1×1 terrain cell (gives sharp detail on 1080p/1440p/4K screens without blurry upscaling, while keeping classic crisp miniature clarity).
  - **2×2 building footprint**: `256 px` wide base diamond, up to `256–320 px` tall (allows barn roofs, silos, water towers, and windmills to rise cleanly above the ground plane).
  - **Pivot / Anchor rule**: Every sprite in `assets/manifest.yaml` declares an explicit `anchor_px: [x, y]` anchored to the **bottom-center vertex of its footprint diamond** so depth sorting (`x + y` isometric depth key) is 100% deterministic.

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

Assets can be created via two consistent pipelines (both output identical normalized PNGs + atlas metadata):

1. **Pre-rendered 3D Miniature Pipeline (preferred for buildings, silos, machines, terrain slopes)**:
   - Low-poly stylized models rendered in Blender using a fixed orthographic `26.565°` / `45°` rig, 4-angle turntable (`NE`, `SE`, `SW`, `NW`), standardized sun + sky ambient rig, exported as transparent PNGs, optionally finished with a subtle crispness/dither pass.
2. **Illustrated / AI-Assisted + Normalized Sprite Pipeline (preferred for crops, UI icons, event portraits, weather skies)**:
   - Generate concept/base art using consistent style prompts (referencing the Visual Bible above, never copying original SimFarm pixels).
   - Post-process via a deterministic Python normalization script (`simfarm3000/tools/normalize_sprites.py`): crop to footprint template, verify `128×64` diamond mask alignment, remove fringe alpha, enforce palette harmony, and pack into sprite atlases.

### Mandatory Automated Asset Validation (`cargo test -p sf3k-assets-meta`)
Every asset committed to `simfarm3000/assets/` must pass:
- Exists on disk at the exact path declared in `assets/manifest.yaml`.
- Valid PNG (RGBA8) or OGG/WAV audio (no accidental JPEGs for sprites).
- Dimensions match its category rule (e.g., `1×1` terrain = `128×64`, `ui_icon` = `48×48` or `32×32`).
- Zero paths referencing `extracted_assets/`.
- Every `TileKind`, `CropKind × 5 stages`, `BuildingKind`, `MachineKind`, `AnimalKind`, `DisasterKind`, `SfxKind`, and `MusicMood` enum variant in `crates/assets-meta` has a non-missing entry in `manifest.yaml`.

---

## 3. 1-to-1 From-Scratch Replacement Manifest

Mapped directly from the empirical audit of `extracted_assets/` (243 PNGs, 4 portraits, 25 VOC, 8 XMI) to clean, modern SC3000 equivalents:

### 3.1 Terrain & Infrastructure (Milestone M1 & M3)
*Replaces `ega16til` (128 tiles), `mskdtile` (128 tiles), `twnevent` (8 rows).*

| Category | Asset IDs | Footprint | Variants / Directions | Target Milestone |
| --- | --- | --- | --- | --- |
| Base Ground | `terrain.grass_{0..3}`, `terrain.dirt_{0..2}`, `terrain.plowed`, `terrain.stubble`, `terrain.dry_bed` | `128×64` | 4 grass variations to avoid tiling repetition | M1 |
| Water & Shores | `terrain.water_{0..3}` + 16 bitmask shoreline transitions + animated shimmer (4 frames) | `128×64` | Auto-tiled via 4-bit cardinal mask | M1 (base), M3 (shores) |
| Roads & Bridges | `road.dirt_{mask}`, `road.paved_{mask}`, `road.bridge_{ns,ew}` | `128×64` | 16 bitmask variants (straight, corners, T, cross, end) | M1 (core), M3 (full) |
| Irrigation | `irrig.ditch_dry_{mask}`, `irrig.ditch_wet_{mask}`, `irrig.valve_{open,closed}`, `irrig.pump` | `128×64` | Bitmask ditch connections + animated pump | M3 |
| Fences & Props | `fence.wood_{mask}`, `fence.gate_{ns,ew}`, `fence.broken`, `prop.rock_{0..2}`, `prop.tree_{0..3}`, `prop.trough_{empty,full}`, `prop.hay_{0..3}` | `128×64` | Seasonal tree tinting optional | M1 (fence), M3–M4 (props) |
| Overlays & Cursors | `overlay.tile_valid`, `overlay.tile_invalid`, `overlay.tile_hover`, `overlay.moisture_ramp`, `overlay.fertility_ramp` | `128×64` | Semi-transparent diamond overlays | M1 |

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
| `bldg.homestead_tier{0..4}` | `2×2` | Evolves from humble cottage to grand farmhouse + porch/garden | M3 |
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

### 3.7 Modern SC4-Style UI Chrome, Icons & Portraits (Milestone M3)
*Replaces 22 legacy BMP windows, `buttons_face00..17`, `fldgrph_face00..19`, `cursors_face00..05`, `alltiles_066/074/075`, and `png_remaster/` (4 JPEGs).*

- **UI Chrome**: Nine-slice panel borders, metallic/slate SC4-inspired headers, bevelled buttons, progress bars, clean gauges (moisture, fertility, disease/pest/weed pressure). Rendered natively via Bevy UI styling + minimal nine-slice PNGs.
- **Tool Icons (`48×48 px` crisp PNGs)**: Bulldoze, Query/Inspect, Buy Land, Field, Paved Road, Dirt Road, Fence, Gate, Ditch, Valve, Pump, Windmill, Buildings, Machines, Livestock, Crop Duster, Overlays (Moisture/Soil/Owner), Disasters, Save/Settings.
- **Event / Advisor Portraits (`256×256 px` PNGs)**: Original illustrated character portraits (Farm Advisor neutral, Happy/Thumbs-Up, Concerned/Distressed, Banker, Weather Forecaster, County Fair Judge) — replacing both legacy pixel faces and the 4 `png_remaster/` reference JPEGs.

### 3.8 Original Audio Replacement Manifest (Milestone M3 & M4)
*Replaces 8 `xmi/` tracks and 25 `voc/` effects.*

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
  terrain.grass_0:
    path: "sprites/terrain/grass_0.png"
    size_px: [128, 64]
    anchor_px: [64, 64]
  bldg.barn_large:
    path: "sprites/buildings/barn_large.png"
    size_px: [320, 256]
    anchor_px: [160, 240]
    footprint_cells: [3, 2]

audio:
  music:
    farm_day: "audio/music/farm_day.ogg"
  sfx:
    bulldoze: "audio/sfx/bulldoze.ogg"
```
