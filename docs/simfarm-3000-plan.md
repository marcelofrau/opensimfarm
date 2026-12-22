# SimFarm 3000 — Master Technical Plan (v2)

Status: **M2 in progress.** M1 visuals accepted on Windows; Linux deferred. Cards 2A–2E and 2F climate/water (v7) and fertility/treatments (v8) are complete. Corn is playable. The catalog has 24 entries. The remaining crops, economy, town and `--report` still block M2.

**Checkpoint (2026-12-22):** The owner accepted the current HUD, seasonal ground, river and road visuals for this iteration. All 111 release tests passed across 14 suites. M3 remains open. See the [execution queue](../tasks/todo.md#retomada-2026-12-22) for remaining checks and 2F work.

Date: 2026-12-22.
Decision owner: Marcelo Frauches.
Purpose: Complete architectural contract, milestone execution blueprint, and agent-execution guide so small/specialized agents can implement SimFarm 3000 incrementally without guesswork, architectural drift, or silent regressions.

This repository keeps the C++17 OpenSimFarm engine (`engine/`) intact as the **behavioural oracle and reference implementation**. SimFarm 3000 is a **separate Rust workspace** (`simfarm3000/`) with **Warcraft III-inspired stylized low-poly 3D meshes and original hand-painted textures** (preserving 2:1 dimetric framing and miniature world readability alongside Land & Liege / SC3000 references), and a modern SimCity 4 / Cities: Skylines panel HUD.

## Companion Specifications

**Terra / Sol: start with the [implementation guide](../tasks/plan.md) and [ordered task cards](../tasks/todo.md).** Section 7 defines milestone scope; the cards explain where to start, what crosses crate boundaries, and which evidence closes each slice.

Use these companion specifications alongside the master plan:

| Document | Scope | Primary Consumers |
| --- | --- | --- |
| [Visual and interaction atlas](simfarm-3000-interface.md) | Desktop HUD, screens, visual language, interaction states, world composition and acceptance scenes | Terra, Sol, owner |
| [Implementation guide](../tasks/plan.md), [ordered task cards](../tasks/todo.md) & [session handoff](../tasks/handoff.md) | Active milestone execution slices, current git/verification handoff, visual preferences, open code gaps, and test evidence | Terra, Sol, owner |
| `docs/simfarm-3000-plan.md` (this file) | Vision, v1 review findings, architecture, crate contracts, save format, M0–M7 milestones, checklists, verification gates, agent roster | Owner, `sf3k-planner`, all agents |
| `docs/simfarm-3000-sim-spec.md` | Complete empirical simulation rules extracted from `engine/src/game/*` with `file:line` citations, formulas, state machines, and the M5 8×8 decoupling matrix | `sf3k-sim`, `sf3k-oracle`, `sf3k-qa` |
| [Crop parity reference](simfarm-3000-crop-parity.md) | DOS `.CRP` audit across 24 crops plus controlled Corn & Apple numeric reference traces for 2F parity | `sf3k-sim`, `sf3k-oracle`, `sf3k-qa` |
| `docs/simfarm-3000-art-pipeline.md` | Stylized low-poly 3D + hand-painted texture bible, 2:1 projection, seasonal variants, and original asset catalog mapped from `extracted_assets/` | `sf3k-assets`, `sf3k-render`, `sf3k-ui` |
| [Tracker music pilot spec](simfarm-3000-music-spec.md) | Original `.xm` tracker music pilot direction (`music.farm_day` / `Daybreak Acres`) and loop acceptance criteria | `sf3k-assets`, `sf3k-audio` |

---

## 1. Review of v1 Plan & Key Upgrades

Auditing v1 (`2a73eca`) against the real OpenSimFarm C++ codebase (`engine/src/`) and `extracted_assets/` surfaced six structural gaps that v2 resolves:

1. **Original art**: v1 proposed reprojecting exported 16×16 top-down DOS tiles into diamonds as placeholders. All shipped visual and audio assets are created from scratch. `extracted_assets/` remains a read-only gameplay reference catalog. See the [art pipeline](simfarm-3000-art-pipeline.md) for the approved Warcraft III-inspired stylized low-poly 3D + hand-painted texture direction and reference scenes.
2. **Example code mismatch in v1**: v1 Section 4 specified `Camera3d` + `OrthographicProjection` (textured quads in 3D space) for the 3D upgrade path, but its code snippet used `Camera2d` + `Sprite`. v2 standardizes on `Camera3d` + `OrthographicProjection` (`ScalingMode::FixedVertical`) from M1 onward so coordinates, ray-plane picking, and depth sorting never need a rewrite in M6.
3. **Hidden catalogue dependency**: OpenSimFarm's machine and livestock base prices (`CatalogPrice(n)` across 103 records) and building footprints live inside original save/game data, not static C++ tables. SimFarm 3000 must define its own explicit, human-editable **game balance data tables** (`data/catalog/*.ron` or `.yaml`) in M0/M2 rather than expecting runtime SimFarm files.
4. **Known `extracted_assets/` quirks documented**: `convert_planar.py` wrote byte-widths instead of pixel-widths into the 22 BMP-derived PNGs (widths are 1/8 of true width), and `png_remaster/` contains 4 AI-generated 1372×784 JPEGs (farmer neutral, thumbs-up, distressed, farm landscape). Agents must not use those dimensions or files as production specs.
5. **Drag-to-build & preview-before-commit contract**: The fork's drag-to-build preview work (L-path roads/fences/ditches, rectangular bulldoze capped at 64×64, explicit preview before commit) must be a first-class contract in `crates/render` and `crates/ui`, never immediate-placement-on-drag.
6. **Agent-ready granularity**: v1 listed high-level milestones. v2 decomposes M0–M7 into atomic, verifiable task checklists, strict crate dependency rules, determinism invariants, and an 8-agent OpenCode roster in `.opencode/agents/`.

---

## 2. Goals & Explicit Non-Goals

### Goals
- **Stylized low-poly 3D + hand-painted textures on an orthographic Bevy renderer**: `Camera3d` with 2:1 dimetric framing (`30°` elevation, `90°` rotatable yaw). Low-poly world meshes (trees, rocks, buildings, roads, ditches, ambient fauna) and ground/billboard detail cards share the scene; their apparent size and seasonal variations are independent of simulation occupancy.
- **100% original, from-scratch assets**: every terrain tile, crop stage, building, machine, animal, disaster effect, UI icon, portrait, music track, and sound effect is newly created, inspired by SimFarm's gameplay catalog (`extracted_assets/`).
- **Modern SimCity 4 / Cities: Skylines HUD**: docked panels, contextual toolbars, readable typography (`IBM Plex Sans Condensed` / `JetBrains Mono`), live tooltips, drag previews with cost overlays, sortable financial/market tables.
- **Deterministic headless simulation**: `crates/sim` has zero Bevy/render/audio dependencies, fixed timestep, deterministic RNG, and state hashing for replay testing.
- **Own human-inspectable save format**: single `.sfarm` file (header + UTF-8 YAML metadata + `postcard` binary state blob) with explicit versioned migrations.
- **Desktop first**: Windows and Linux (native builds, CI-verifiable headless tests).

### Explicit Non-Goals (M0–M5)
- Reading or writing legacy `.SFM` SimFarm saves or `MEGADATA.IDX/EEA` archives.
- Shipping or loading any file from `extracted_assets/` at runtime.
- Browser (WASM), Android, or touch input (re-evaluate after M5).
- Multiplayer or networking.
- Variable-size fields before M5 (the 8×8 plot/field grid is kept cleanly isolated until M5).

---

## 3. Confirmed Decisions & Resolved Open Questions

All five open questions from v1 have concrete recommendations below. Owner sign-off on this table unlocks M0 execution.

| # | Decision | Choice | Rationale |
| --- | --- | --- | --- |
| D1 | Language / Engine | **Rust (edition 2024) + Bevy 0.20.1** | ECS cleanly separates deterministic `sim` from `render` and `ui`; native Windows/Linux performance. |
| D2 | Camera & Projection | **`Camera3d` + `OrthographicProjection`** (`ScalingMode::FixedVertical`, 2:1 dimetric angle) | Ray-plane cursor picking works uniformly across 2:1 dimetric terrain quads, billboard detail cards, and stylized 3D meshes, without rewriting camera or picking for M6 heightmaps/glTF upgrades. |
| D3 | UI Framework (Q1) | **Bevy UI from day one** (no `bevy_egui` throwaway) | Avoids a full UI rewrite between M3 and M4; Bevy 0.20 UI supports flexbox, scrolling, text input, and theming cleanly. Keep all UI behind `crates/ui`. |
| D4 | Save Format (Q2) | **Single `.sfarm` file** (16-byte header + YAML + `postcard` blob) **+ `sf3k unpack/pack` CLI** | Single file is clean for players; `sf3k info/unpack/pack` gives developers instant YAML inspection without maintaining two save code paths. |
| D5 | Oracle Parity (Q3) | **Behavioural & economic parity, not byte-for-byte parity** | Match crop preferences, season windows, weather impacts, machine workflows, animal needs, and disaster rules; allow cleaner tuning tables and fixed bugs (e.g., no accidental price shock on refused disaster repeat). |
| D6 | Repository Layout (Q4) | **Subdirectory `simfarm3000/` in this monorepo** (separate Cargo workspace) | Keeps OpenSimFarm C++ oracle (`engine/`), `extracted_assets/` reference, docs, and `.opencode/agents/` in one searchable workspace with zero build interference. Can be split via `git subtree` later if desired. |
| D7 | Art Production (Q5) | **From-scratch stylized 3D + hand-painted texture pipeline** led by `sf3k-assets` | Stylized low-poly 3D meshes in `crates/render` paired with original hand-painted Nano Banana / procedural textures and detail cards validated against strict manifest rules. Zero original SimFarm art shipped. |
| D8 | 8×8 Coupling | **Isolated behind `FieldBounds` / `PlotId` in M1–M4; unlocked in M5** | Prevents hardcoding `>> 3` / `* 8` bitshifts across the codebase (the root cause of OpenSimFarm's rigidity). |
| D9 | YAML & Binary Crates | **`noyalib = "0.0.64"`** (YAML) + **`postcard`** (binary) + **`serde`** | Pure Rust, maintained, no deprecated `serde_yaml`/`serde_yml`. |
| D10 | Default Fonts | **`IBM Plex Sans Condensed Bold`** (UI) + **`JetBrains Mono Bold`** (numbers/ledgers) | Already licensed (`OFL.txt`) in `engine/src/third_party/fonts/`; crisp tabular digits for budgets/dates. |

---

## 4. Architecture & Crate Boundaries

```mermaid
flowchart TB
    subgraph Workspace ["simfarm3000/ Cargo Workspace"]
        direction TB
        cli["apps/sf3k-cli<br/>headless sim, replay,<br/>save info/unpack, oracle diff"]
        game["apps/sf3k-game<br/>Bevy App entry, schedules,<br/>plugin wiring"]

        subgraph Domain ["Pure Rust (NO Bevy dependency)"]
            sim["crates/sim<br/>WorldState, FixedStep, Commands,<br/>Crops, Weather, Economy, Machines,<br/>Animals, Traffic, Disasters, Rng"]
            io["crates/io<br/>.sfarm codec (YAML + postcard),<br/>migrations, state hash"]
            assets_meta["crates/assets-meta<br/>Asset manifest schema,<br/>catalog data loader (RON/YAML)"]
        end

        subgraph Presentation ["Bevy 0.20 Plugins"]
            render["crates/render<br/>Camera3d ortho iso, meadow/water,<br/>stylized 3D meshes &amp; painted textures,<br/>billboards, picking, drag-preview"]
            ui["crates/ui<br/>SC4-style HUD panels, toolbars,<br/>windows, tooltips, dialogs<br/>(emits SimCommand only)"]
            audio["crates/audio<br/>Music mood router,<br/>positional SFX triggers"]
        end
    end

    game --> sim
    game --> io
    game --> render
    game --> ui
    game --> audio
    game --> assets_meta

    cli --> sim
    cli --> io
    cli --> assets_meta

    render --> sim
    render --> assets_meta
    ui --> sim
    ui --> assets_meta
    audio --> sim
    io --> sim
```

### Hard Dependency Rules (Enforced by `sf3k-reviewer` and CI)
1. **`crates/sim` MUST NEVER depend on `bevy`, `wgpu`, `rodio`, or `std::time::Instant`.**
2. **Determinism invariant**: `crates/sim` MUST NEVER iterate over `std::collections::HashMap` or `HashSet` in order-sensitive logic (use `BTreeMap`, `BTreeSet`, or dense `Vec`/slotmap with deterministic IDs). All randomness flows exclusively through `sim::Rng` (explicit seeded PRNG, e.g., `Xoshiro256PlusPlus` or `SplitMix64`, serialized in `WorldState`).
3. **One-way command flow**: `crates/ui` and `crates/render` (picking/tools) NEVER mutate `WorldState` directly. Every player action produces a serializable `SimCommand` pushed into a `CommandQueue` and applied inside `sim::step()`. This guarantees replayability and clean undo/preview separation.
4. **No hardcoded `8` for field/plot math**: `crates/sim` exposes `PlotCoord`, `CellCoord`, and `FieldBounds { origin: CellCoord, size: UVec2 }`. In M1–M4, `FieldBounds::standard_plot()` constructs an 8×8 region; M5 simply lifts the fixed-size constructor without rewriting every system.
5. **Rendering abstraction**: `crates/sim` never knows pixel coordinates, sprite IDs, or meshes. `crates/render` maps semantic `TileKind`, `CropVisualState`, `BuildingKind`, `MachineKind`, `AnimalKind`, and `DisasterKind` through the asset manifest (`crates/assets-meta`).
6. **Preview-before-commit contract**: Every drag-based construction tool (roads, fences, ditches, bulldoze, land buy, field placement) computes a `ToolPreview` (valid cells, invalid cells, total cost, path geometry) via a pure read-only query `sim::preview_command(&world, &cmd)` while dragging, renders the preview overlay in `crates/render`, and emits the mutating `SimCommand` ONLY on mouse release.

### Schedule wiring (`apps/sf3k-game`, current vs M2/M3 target)
Currently in `apps/sf3k-game/src/main.rs`, `advance_clock` runs in `FixedUpdate` at `50 Hz` (`TICKS_PER_SECOND = 50`, toggled by `Space` via `FarmPaused` in `PreUpdate`), advancing logical time, daily field moisture, and weekly corn stages via `WorldState::advance_ticks(1)`. Player `SimCommandIssued` events are currently drained by `apply_commands` in `Update` (ordered between `drag_input` and `sync_tiles`), while `assets/manifest.yaml` and `data/catalog/{crops,climates}.yaml` are embedded at compile time via `include_str!` (with texture PNGs loaded at `Startup` from `SF3K_ASSETS` or `simfarm3000/assets/`).
- **Target M2/M3 schedule**:
  - `Startup`: load manifest/catalogs, spawn `Camera3d` (orthographic iso), initialize/load `WorldState`, build HUD root.
  - `PreUpdate`: input capture, ray-plane cursor picking (`HoveredCell`), drag state machine -> `ToolPreview`.
  - `FixedUpdate` (configurable sim speed: Pause / Slow / Normal / Fast / Ultra): drain `CommandQueue` -> `sim::step(&mut world, &commands)` + advance logical clock -> emit `SimEvent`s (SFX triggers, notifications, news, disasters, dirty-chunk flags).
  - `Update`: sync `WorldState` diffs + dirty chunks to `crates/render` (terrain, entities, animations, preview ghosts), update `crates/ui` view models, dispatch `SimEvent`s to `crates/audio`.

---

## 5. Workspace Directory Layout

```text
opensimfarm/
├── engine/                       # Existing C++17 OpenSimFarm (UNTOUCHED oracle)
├── extracted_assets/             # Read-only reference assets (NEVER shipped)
├── docs/
│   ├── simfarm-3000-plan.md         # Master plan (this file)
│   ├── simfarm-3000-sim-spec.md     # Simulation rules & 8x8 decoupling oracle
│   ├── simfarm-3000-crop-parity.md  # DOS .CRP audit & Corn/Apple numeric cases
│   ├── simfarm-3000-art-pipeline.md # Stylized 3D & hand-painted asset bible
│   ├── simfarm-3000-interface.md    # Desktop HUD, screens & acceptance boards
│   ├── simfarm-3000-music-spec.md   # Tracker music pilot spec (XM)
│   └── adr/                         # Architecture Decision Records (M0+)
├── tasks/
│   ├── plan.md                      # Terra & Sol implementation guide
│   └── todo.md                      # Ordered task cards & test evidence
├── .opencode/
│   └── agents/                      # Specialized OpenCode agents for this project
└── simfarm3000/                     # Rust workspace (created in M0)
    ├── Cargo.toml                   # Workspace manifest & pinned deps
    ├── apps/
    │   ├── sf3k-game/               # Desktop binary (Windows / Linux)
    │   └── sf3k-cli/                # Headless runner, replay, save inspector
    ├── crates/
    │   ├── sim/                     # Pure deterministic simulation
    │   ├── io/                      # .sfarm save/load + replay verifier
    │   ├── assets-meta/             # Manifest & balance catalog structs
    │   ├── render/                  # Bevy 3D ortho iso renderer + picking
    │   ├── ui/                      # Bevy farm console, tool palette and diagnostics
    │   └── audio/                   # Music mood router & SFX playback (M3)
    ├── data/
    │   └── catalog/                 # Human-editable crops, machines, animals, buildings, climates
    ├── tools/
    │   └── gen_m1_sprites.py        # Procedural starter sprite/surface generator
    ├── music/
    │   ├── farm_day.xm              # Editable XM tracker music pilot (+ proposals/)
    │   └── README.md                # Pilot arrangement & CC0 sample provenance
    └── assets/                      # 100% original textures, sprites, fonts (no extracted_assets/)
        ├── manifest.yaml            # Semantic ID -> texture/sprite/audio mapping
        ├── sprites/                 # Hand-painted textures, buildings, props, roads, terrain, overlays, cursors
        ├── fonts/                   # OFL fonts (IBM Plex Sans Condensed, JetBrains Mono)
        ├── ui/                      # HUD icons, pointer and frosted glass shader; portraits pending
        └── audio/                   # Original music & SFX OGG/WAV (planned M3)
```

---

## 6. Save Format Specification (`.sfarm`)

Single binary-framed file with human-inspectable YAML header:

```text
Offset  Size       Field             Notes
------  ---------  ----------------  --------------------------------------------
0       4 bytes    magic             ASCII "SF3K" (0x53 0x46 0x33 0x4B)
4       4 bytes    format_version    u32 little-endian (CURRENT_FORMAT_VERSION = 6; supports 1..=6)
8       4 bytes    yaml_len          u32 little-endian (bytes, UTF-8)
12      4 bytes    bin_len           u32 little-endian (bytes, postcard blob)
16      yaml_len   yaml_metadata     UTF-8 YAML (noyalib) SaveMeta: format_version,
                                     seed, tick, width, height, cash, blob_hash
16+y    bin_len    binary_state      postcard-encoded WorldState blob (grid, fields,
                                     next_field_id, corn stock, climate, rng state)
```

### Integrity & Version Compatibility Rules
- **Strict version check**: `format_version > CURRENT_FORMAT_VERSION` (`6`) returns `SaveError::UnsupportedFutureVersion { found, supported }`, and `format_version == 0` returns `SaveError::UnsupportedOldVersion { found, supported }`. No silent fallback.
- **Checksum & consistency**: `SaveMeta` stores `blob_hash` (`blake3` hex) verified against `binary_state` on load, checks metadata parity against the decoded `WorldState`, and validates `world.has_consistent_grid()`.
- **Versioned encoding/decoding (`WorldState::encode_state` / `WorldState::decode_state` in `crates/sim/src/world.rs`)**:
  - **v1**: base `WorldState` (`format_version`, `seed`, `tick`, `width`, `height`, `cash`, `rng`, `grid`).
  - **v2**: separates infrastructure/props (`CellObject::{PavedRoad, DirtRoad, Tree, Rock}`) from underlying `TerrainKind` ground; legacy v1 roads/rocks/trees restore grass on bulldoze and legacy bridges restore water.
  - **v3**: appends `fields: Vec<Field>` and `next_field_id: FieldId`.
  - **v4**: adds `CellObject::Pump` and `CellObject::ClosedValve` irrigation network objects.
  - **v5**: appends `corn: CornStock` (seed/harvest inventory and planted corn stages).
  - **v6** (`CURRENT_FORMAT_VERSION`): appends `climate: Climate` (`Temperate`, `Arid`, `Northern`, `Humid`; v1–v5 saves default to `Temperate` on decode).
  - Untouched v1–v5 saves re-encode in their original version byte-for-byte; commands touching newer features bump `format_version` forward explicitly.
- **Developer CLI (`sf3k-cli`)**:
  - `sf3k-cli new <file.sfarm> [--climate temperate|arid|northern|humid]` — creates a new generated world save.
  - `sf3k-cli simulate --days <count> [--seed <seed>]` — advances headless simulation and prints date + `state_hash` (`--report` planned in 2F).
  - `sf3k-cli corn-demo` — runs a complete scripted corn planting, growth, harvest, and sale cycle.
  - `sf3k-cli crops` — lists all 24 crop definitions from `data/catalog/crops.yaml`.
  - `sf3k-cli replay <initial.sfarm> <orders.yaml>` — verifies deterministic command replay with checkpoint save/load round-trip.
  - `sf3k-cli info <file.sfarm>` — prints `SaveMeta` fields + climate + `blob_hash` verification.
  - `sf3k-cli verify <file.sfarm>` — loads and re-saves in memory, asserting byte-identical output.
  - `sf3k-cli unpack <file.sfarm> <dir>` — extracts `meta.yaml` + `state.bin` for debugging.
  - `sf3k-cli pack <dir> <file.sfarm>` — reassembles and validates `meta.yaml` + `state.bin` into a `.sfarm` file.

---

## 7. Milestone Roadmap & Atomic Checklists (M0–M7)

Every milestone ends with an explicit **Exit Gate** and owner review (`"sim"` / `"segue"`) before the next milestone begins.

### M0 — Foundation, ADRs & Workspace Skeleton
**Goal**: Lock contracts, pin dependencies, scaffold compilable workspace and CI/test harness.
**Owners**: `sf3k-planner`, `sf3k-sim`, `sf3k-assets`

- [x] Owner approves Section 3 decisions (D1–D10).
- [x] Create `docs/adr/0001-rust-bevy-workspace.md`, `0002-camera3d-iso-projection.md`, `0003-sfarm-save-format.md`, `0004-sc3000-from-scratch-assets.md`.
- [x] Scaffold `simfarm3000/Cargo.toml` workspace with all 6 crates + 2 apps (`sf3k-game`, `sf3k-cli`).
- [x] Pin exact versions: `bevy = "0.20.1"`, `serde`, `noyalib = "0.0.64"`, `postcard`, `blake3`. Workspace also pins `glam = "0.33.2"` for `UVec2` without a Bevy dependency in `crates/sim`.
- [x] Define core types in `crates/sim`: `CellCoord`, `PlotCoord`, `FieldBounds`, `SimCommand`, `SimEvent`, `ToolPreview`, `WorldState` skeleton, deterministic `Rng`, `WorldState::state_hash()`. `preview_command()` and `step()` implement the preview-before-commit command path.
- [x] Create initial `simfarm3000/data/catalog/` schema files (crops, machines, animals, buildings, climates) in `crates/assets-meta`.
- [x] Create initial `simfarm3000/assets/manifest.yaml` schema + validator test in `crates/assets-meta`.
- [x] Copy OFL fonts (`IBMPlexSansCondensed-Bold.ttf`, `JetBrainsMono-Bold.ttf` + `OFL.txt`) into `simfarm3000/assets/fonts/`.
- [x] **Exit Gate M0 (Windows)**: `cargo check --workspace` clean, `cargo test --workspace` 14 passed, `cargo clippy --workspace --all-targets -- -D warnings` clean.
- [ ] **Exit Gate M0 (Linux)**: same commands still to run in CI or WSL. Not executed on this Windows host.

### M1 — Isometric Engine Slice, Camera, Picking & Save Round-Trip
**Goal**: Open a real Bevy window showing an isometric terrain grid with stylized 3D world geometry and hand-painted textures, smooth pan/zoom/rotate-90°, accurate cell picking, drag preview, and working `.sfarm` save/load.
**Owners**: `sf3k-render`, `sf3k-sim`, `sf3k-assets`, `sf3k-qa`

- [x] Implement `WorldGrid` with layered terrain/elevation/moisture/owner/object/field_id arrays in `crates/sim`. M1 started at `96×96`; new games now use `192×192`. Existing saves keep their dimensions.
- [x] Implement `WorldGen` basic terrain generator (flat pond / rolling river, scattered trees/groves and rocks, starting 16×16 fenced farm + homestead + initial town plot) in `crates/sim`.
- [x] Produce M1 terrain, overlays, cursors, hand-painted Nano Banana surface/building textures, and procedural starter sprites (`simfarm3000/tools/gen_m1_sprites.py`, `assets/sprites/`), paired with Warcraft III-inspired stylized low-poly 3D meshes (`trees.rs`, `scenery.rs`, `road.rs`, `water.rs`, `details.rs`, `fauna.rs`).
- [x] Implement `Camera3d` + `OrthographicProjection` (`ScalingMode::FixedVertical`) with WASD/middle-drag pan, 9 zoom steps (`0.10x` to `6.0x`, initial `1.0x`) with smooth interpolation, and smooth 90° snap rotation (`Q`/`E`).
- [x] Implement screen-to-cell picking as the analytic inverse of the same orthographic iso basis (equivalent to ray-plane picking for this camera), tested across 9 zoom steps, 4 headings and 3 aspect ratios.
- [x] Implement drag-to-build L-path preview (roads/fences/ditches) and rectangular preview (bulldoze, capped at 64×64) with preview-before-commit; commit happens only on mouse release via `SimCommand`.
- [x] Implement `.sfarm` read/write (`v1`–`v6`) + `blake3` hash verification in `crates/io`; `sf3k-cli new/info/verify/unpack/pack`. Manual CLI round-trip produced byte-identical files (SHA256 match).
- [x] **Exit Gate M1 (automated, Windows)**: `cargo test --workspace` **71 passed**; `cargo check --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` clean; app launched with a window and no asset errors.
- [x] **Exit Gate M1 (manual QA, Windows)**: owner play session approved camera/picking/drag/demolition, continuous meadow + shoreline, RCT-style fading grid, Warcraft III-style stylized 3D trees (9 species, wind sway) + hand-painted textures, buildings with chimney smoke, ambient birds & deer, and release performance (< 16.67 ms/frame across zooms).
- [ ] **Exit Gate M1 (Linux)**: launch, test suite, and visual check in CI or Linux host. Deferred on this Windows workstation.

**Visual direction summary:** Early experiments with flat ground quads, screen-space pixelation, voxel tree slices, and discrete 4-view 2D sprites (`farmhouse_view_*`, `oak_view_*`) were replaced by native-resolution rendering of stylized low-poly 3D meshes with hand-painted textures, continuous ground/shoreline meshes with cutaway soil borders, warm directional sunlight with grounded shadows, and camera-facing billboard grass/foliage detail cards. Picking regression tests project world points through the render camera transform independently of the inverse picking formula.

### M2 — Core Farming Simulation (Headless Complete)
**Goal**: Full deterministic farming loop (calendar, weather, soil, irrigation, all 24 crops, land purchase, economy, bank, market/futures, town growth, annual evaluation) verified headlessly against OpenSimFarm oracle rules.
**Owners**: `sf3k-sim`, `sf3k-oracle`, `sf3k-qa`

- [x] Implement `Calendar` baseline (`TICKS_PER_SECOND = 50` in `FixedUpdate`, `Space` pause, `TICKS_PER_DAY = 257`, 7 days/week, 4 weeks/month, 12 months/year = 336 days/year); configurable Slow/Normal/Fast/Ultra speed presets remain for M2/M3.
- [x] Implement `Weather` & `Climate` baseline (4 profiles, deterministic forecast, save v6), agricultural frost and water stress (v7). Full disasters remain in M4.
- [x] Implement irrigation (pump, ditch, open/closed valves, BFS and daily moisture), NPK, treatments, toxicity and alerts (v8). Track windbreak exposure separately.
- [x] Implement `BuyLand` (one 8×8 plot @ `$9,000`), `CreateField` (8×8 field registration with stable `FieldId`s), playable `corn` 5-stage weekly growth/harvest/storage/sale cycle (`sf3k-cli corn-demo`), and the **24-crop** catalog in `data/catalog/crops.yaml` (`sf3k-cli crops`).
- [x] Implement deterministic replay harness (`sf3k-cli simulate --days <N> [--seed <N>]`, `sf3k-cli replay <initial.sfarm> <orders.yaml>`, `crates/io::verify_replay` with checkpoint save/load and tick/order divergence reporting).
- [ ] Complete 2F agricultural parity across all 24 crops (heat deficit, cold accumulation, water stress/excess, NPK nutrients & treatments, quality/spoilage, perennial regrowth, resolving open `strawberries` / `sweet_corn` vs `sweet_potato` decisions in `docs/simfarm-3000-crop-parity.md`).
- [ ] Implement remaining `Economy` (bank loans/credit limit/interest, annual property/income taxes, commodity market + price history + futures contracts) and `Town` / `Evaluation` (town pot growth, player town votes, annual Farm Bureau evaluation, homestead tier upgrades).
- [ ] Add `--report` output to `sf3k-cli simulate` (mirroring OpenSimFarm `--simulate 400`).
- [ ] **Exit Gate M2**:
  - Deterministic replay test: two independent 400-day multi-crop/economy runs with same seed + command log produce identical `state_hash`.
  - Oracle parity suite: unit tests verify all 24 crop growth curves, irrigation stress/reach, NPK/treatments, loan/tax math, and harvest payouts against `docs/simfarm-3000-sim-spec.md` and `docs/simfarm-3000-crop-parity.md`.

### M3 — Playable Vertical Slice: SC3000 Art Set 1 + Modern SC4-Style HUD
**Goal**: First truly playable, visually cohesive isometric farm game. **Stop-and-polish gate**: if look or feel is wrong, iterate here before adding M4 complexity.
**Owners**: `sf3k-ui`, `sf3k-render`, `sf3k-assets`, `sf3k-qa`

- [ ] Produce M3 SC3000 core art set (`sf3k-assets`):
  - Terrain transitions & water edges, irrigation ditches/valves/pumps.
  - All 24 crops × 5 distinct isometric visual growth stages (or grouped silhouettes with unmistakable crop palettes/foliage).
  - Core farm buildings (homestead tiers, small/large silo, small/large shed, small/large barn, windmill, water tower, basic town blocks).
  - HUD icon set (32×32 / 48×48 crisp vector/pixel icons), cursors, gauges, and 4 original farmer/advisor event portraits.
- [ ] Build SC4/Cities-style Bevy UI HUD (`crates/ui`):
  - [x] Bottom-left console with date, current weather, funds, fields, speed, pause and F12 diagnostics. Keep the top clear during normal play.
  - [x] Interactive minimap with camera viewport and click-to-jump.
  - [x] Rounded frosted console, simulation clock, active session timer, custom pointer, 14 tool icons and 10 Office icons. The session timer excludes pauses and resets on launch.
  - [ ] Complete matching controls for Season, Zoom In, Zoom Out, Pause, Resume and Game Speed. Weather already has its own Office icon.
  - [ ] Finish the paired tool palette and office shortcuts. Seven tools are wired; disabled entries and remaining dialogs are tracked in [the execution queue](../tasks/todo.md#retomada-2026-12-18). Path costs still require simulation pricing.
  - Core dialogs: Crop Picker & Almanac, Field Inspector (moisture/soil/health gauges), Buy/Sell Shop, Bank/Loans, Market & Futures, Weather Forecast, Farm Bureau Evaluation, Town Vote, New Game / Climate Picker, Save/Load, Settings.
- [ ] Implement overlay modes (SC3000 data views): Moisture/Irrigation overlay, Soil Fertility overlay, Ownership/Lot boundaries overlay.
- [ ] Implement audio baseline (`crates/audio`): original ambient music mood switching + core UI/tool SFX.
- [ ] **Exit Gate M3**:
  - Manual play session by owner: start new farm, build roads/ditches/silo, plant & irrigate multiple crops, survive a full year, harvest, sell, save & reload.
  - Visual polish review of isometric alignment, depth sorting, HUD legibility, and tooltips.

### M4 — Full Gameplay Systems: Machines, Livestock, Traffic, Crop Duster & Disasters
**Goal**: Bring SimFarm 3000 to full feature parity with OpenSimFarm's gameplay depth.
**Owners**: `sf3k-sim`, `sf3k-render`, `sf3k-ui`, `sf3k-assets`, `sf3k-qa`

- [ ] Implement **Machines & Implements** (7 ground machines: tractor, plow, planter, sprayer, harvester, trailer, truck) + shed/barn 12-slot storage + field job state machines (plow+plant, spray, machine harvest, hand harvest) + wear, AutoBuy, AutoLease, AutoDoze, sell.
- [ ] Implement **Livestock** (4 species: horse, cow, pig, sheep): fence/gate/barn containment, trough water, hay feed, field grazing, odd-day needs, reproduction, aging, condition/sale formula, fence escape (`1/128`), vehicle bump.
- [ ] Implement **Traffic & Crop Duster**: road cars (max 16), airport hangar, interactive crop duster flight (altitude, 45° turns, fuel/load/wear, spraying passes, safe landing vs crash).
- [ ] Implement **Disasters & Town Events**: all 6 disasters (tornado, drought, flood, locusts, frost, windstorm) with triggers, damage rules, market shocks, windbreak mitigation, plus July Rodeo & October Fair.
- [ ] Produce M4 SC3000 art & audio set (`sf3k-assets`): 4-direction/8-direction machine & aircraft sprites, animated livestock sprites, tornado & locust swarm animations, rodeo/fair grounds, full 25-SFX & 7-mood music suite.
- [ ] Build headless `AutoPlayer` bot in `sf3k-cli` (mirrors OpenSimFarm's `AutoPlayer`) for multi-year soak testing.
- [ ] **Exit Gate M4**:
  - 10-year headless `AutoPlayer` soak test completes with zero panics, zero leaked entities, valid save/reload at every year boundary, and deterministic hash replay.
  - Manual play session covering machines, livestock, crop duster flight, and disasters.

### M5 — Decouple 8×8 Grid: Variable-Size Fields & Smarter Machine Routing
**Goal**: Deliver the headline modern-sequel gameplay upgrade over 1993 SimFarm — arbitrary rectangular fields (e.g., 4×4 up to 16×16), flexible irrigation coverage, and machine pathfinding that works on any field geometry.
**Owners**: `sf3k-sim`, `sf3k-render`, `sf3k-ui`, `sf3k-qa`

- [ ] Unlock `FieldBounds` in `crates/sim` from fixed 8×8 to arbitrary rectangles within owned contiguous land.
- [ ] Update irrigation reach, windbreak exposure calculation, yield scaling (proportional to cell count), seed/chemical consumption, and machine sweep paths to operate on `FieldBounds.size`.
- [ ] Update drag-to-build field creation tool with live size, cell count, seed cost, and estimated yield preview.
- [ ] **Exit Gate M5**:
  - All M2/M4 8×8 regression replay scenarios still pass.
  - New variable-size field scenarios (4×6, 12×8, 16×16) pass machine sweep, irrigation, harvest, and save/load tests.

### M6 — Terrain Heightmap & External glTF Mesh Upgrade (Optional / Visual Evolution)
**Goal**: Upgrade the active procedural stylized 3D meshes and flat ground plane in `crates/render` to a stitched elevation heightmap mesh + optional external glTF asset pipeline while keeping the orthographic 2:1 camera feel and zero changes to `crates/sim`. *(Stylized low-poly 3D meshes for trees, rocks, buildings, roads, ditches, and fauna are already active in M1.)*
**Owners**: `sf3k-render`, `sf3k-assets`, `sf3k-qa`

- [ ] Introduce an optional `RenderBackend` / asset-tier toggle inside `crates/render` if dual detail tiers are needed.
- [ ] Replace the flat meadow + cutaway plane with a stitched elevation heightmap mesh (`WorldGrid::elevation`) + crisp stylized shading.
- [ ] Optionally replace procedural Rust-generated meshes for buildings, machines, and trees with authored external glTF assets while preserving footprints and anchors.
- [ ] **Exit Gate M6**: Identical `crates/sim` replay tests and `.sfarm` saves run seamlessly with heightmap / glTF assets enabled.

### M7 — Polish, Localization, Map Editor & Packaging
**Goal**: Production release readiness for Windows and Linux.
- [ ] Scenario & Map Editor mode (mirroring OpenSimFarm's `MapEditor`).
- [ ] Localization pipeline (English UI default + pt-BR and other languages via Fluent `.ftl`, verified by automated glyph/fit test).
- [ ] Windows (portable zip + installer) and Linux (AppImage / tar.gz) release builds.
- [ ] **Exit Gate M7**: Clean install & play test on both Windows and Linux with zero references to original SimFarm files.

---

## 8. Verification & Quality Gates Matrix

Run from `simfarm3000/`. Record the test count: a filter that runs zero tests is not a pass. Future M2 2F/M4 flags below (`--report`, `autoplayer`) are targets, not existing options.

| Check | Command | Scope | Introduced |
| --- | --- | --- | --- |
| Workspace compile & unit tests | `cargo test --workspace` | All crates (71 tests currently) | M0 |
| World generation | `cargo test -p sf3k-sim same_seed_replays_identically` | Same seed produces the same initial world | M1 |
| Save round-trip & migrations | `cargo test -p sf3k-io roundtrip` / `cargo test -p sf3k-io` | Save -> load -> re-save hash equality, v1–v6, replay | M1/M2 |
| Asset manifest integrity | `cargo test -p sf3k-assets-meta real_manifest` | Validate bundled manifest, PNG RGBA8 headers, and catalogs | M0 |
| Preview purity / L-path geometry | `cargo test -p sf3k-sim preview_does_not_mutate_world` and `cargo test -p sf3k-render l_path` | Pure query, L-path shape, and release-only commit | M1 |
| 400-day headless sim | `cargo run -p sf3k-cli -- simulate --days 400 --seed 1` | Deterministic clock/weather run (`--report` planned in 2F) | M2 |
| Corn & command replay | `cargo run -p sf3k-cli -- corn-demo` and `sf3k-cli replay <initial.sfarm> <orders.yaml>` | Scripted corn cycle & checkpoint replay verification | M2 |
| 10-year AutoPlayer soak | `cargo run -p sf3k-cli -- autoplayer --years 10 --seed 1` *(planned)* | Full entities, machines, animals, disasters | M4 |
| Static checks | `cargo clippy --workspace --all-targets -- -D warnings` | Compiler/lint diagnostics; review iteration order separately | M0 |

---

## 9. OpenCode Agent Roster & Execution Playbook

Project-specific agents are configured in `.opencode/agents/` so work can be delegated cheaply and safely across specialized roles:

| Agent | Model Tier | Role & Hard Boundaries |
| --- | --- | --- |
| `sf3k-planner` | `opencode-go/beam-free` (free) | Breaks milestones into atomic task cards, writes ADRs, updates checklists. **Never writes production code.** |
| `sf3k-oracle` | `opencode-go/hy4-flash-free` (free) | Read-only C++ OpenSimFarm researcher (`engine/src/`). Answers rule questions with exact `file:line` and formulas. **Never edits files.** |
| `sf3k-sim` | `opencode-go/deepseek-v4.1-flash` (low-cost) | Implements `crates/sim`, `crates/io`, `crates/assets-meta`, `apps/sf3k-cli`. **Zero Bevy deps; strict determinism.** |
| `sf3k-render` | `opencode-go/gpt-6-luna` (low-cost) | Implements `crates/render` (`Camera3d` ortho iso, terrain, stylized 3D meshes & painted textures, picking, drag preview). **Never mutates `WorldState` directly.** |
| `sf3k-ui` | `opencode-go/claude-haiku-5-5` (low-cost) | Implements `crates/ui` (SC4-style Bevy UI HUD, windows, tooltips). **Emits `SimCommand` only.** |
| `sf3k-assets` | `github-copilot/gemini-4-neon` (multimodal) | Stylized 3D Texture & Asset Pipeline Lead. Creates/validates original hand-painted textures, sprites, icons, portraits, manifests, atlases, audio specs. **Never copies/ships `extracted_assets/`.** |
| `sf3k-qa` | `opencode-go/iceman-contributor-free` (free) | Writes & runs unit tests, replay tests, save round-trips, AutoPlayer soak tests, and milestone exit-gate reports. |
| `sf3k-reviewer` | `opencode-go/hungerg-free` (free) | Read-only diff reviewer. Audits crate boundaries, determinism hazards, preview-before-commit, and licensing boundaries. |

### Standard Task Execution Loop for Lesser Agents
1. **Before coding**: Read only the relevant section of `docs/simfarm-3000-plan.md` + the matching companion spec (`sim-spec.md` or `art-pipeline.md`). If a C++ rule is unclear, ask `sf3k-oracle` instead of grepping `engine/` blindly.
2. **Scoped change**: Stay strictly inside your crate(s). Emit `SimCommand` across boundaries.
3. **Verify before reporting**: Run `cargo test -p <crate>` and `cargo clippy -p <crate> -- -D warnings`. Paste exact command output summary.
4. **Review gate**: Run `sf3k-reviewer` on the diff before marking a milestone checklist item complete.
