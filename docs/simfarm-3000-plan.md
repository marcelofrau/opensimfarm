# SimFarm 3000 — technical plan

Status: **proposed**. Date: 2026-11-28. Decision owner: Marcelo Frauches.
Purpose: review document for a second agent before any implementation starts.

This repo keeps the C++17 OpenSimFarm engine. This document proposes a **separate
Rust game**, not a rewrite of that engine. OpenSimFarm stays as the reference
implementation and behavioural oracle.

## 1. Goal

Build a modern farm-management game with:

- Isometric view with pre-rendered sprites, on a 3D-ready renderer.
- Modern HUD in the style of SimCity 4 / Cities: Skylines: panels, contextual
  toolbars, readable typography, proper tooltips.
- Its own save format: one human-inspectable file, no SimFarm save compatibility.
- Windows and Linux first.
- Simulation decoupled from rendering, deterministic, testable headless.

### Non-goals for the first milestones

- Reading or writing original SimFarm saves.
- Browser, Android and touch input.
- Variable-size fields (the 8x8 cell coupling stays until M5).
- Shipping original game art with the game. Extracted reference art is kept
  in this repository for development only (see section 7).

## 2. Why a new engine instead of extending the current one

Facts from the current tree:

- `engine/CMakeLists.txt`: ~82 C++ source files, ~36,300 lines, one external
  dependency (SDL2).
- `engine/src/game/GameState.h`: game state is raw byte tables with hard-coded
  offsets, kept so original saves round-trip unchanged.
- `engine/src/assets/`, `engine/src/game/Simulation.cpp` (3,185 lines) and
  `engine/src/ui/GameUi.cpp` (3,230 lines) hold years of reverse-engineered
  behaviour tied to those byte layouts.
- The fork has 28 modified tracked files (touch UI, phone layout,
  drag-to-build preview, fonts, asset converters). They are committed to
  `main` alongside this plan so a reviewer sees the working state. A rewrite
  must not silently discard that work.

Porting this to Rust is not a translation. It is re-engineering the rules while
dropping the compatibility layer that made the rules possible. The valuable
part to carry over is the **knowledge** in the comments and tests, not the byte
layouts.

## 3. Confirmed decisions

| Decision | Choice | Date |
| --- | --- | --- |
| Language / engine | Rust + Bevy 0.20.1 | 2026-11-28 |
| View | Isometric, orthographic camera, pre-rendered sprites first | 2026-11-28 |
| 3D path | Sprites are textured quads in 3D space; meshes later | 2026-11-28 |
| UI | Panel HUD, SimCity 4 / Cities: Skylines style | 2026-11-28 |
| Saves | Own single-file format, YAML + binary blob | 2026-11-28 |
| Legacy saves | Not supported | 2026-11-28 |
| Platforms | Windows, Linux | 2026-11-28 |
| Art | Reuse exported sprites first, replace later | 2026-11-28 |
| 8x8 coupling | Reduce later, milestone M5 | 2026-11-28 |

## 4. Stack

Versions confirmed from crates.io on 2026-11-28:

- `bevy = "0.20.1"` — Rust 1.97.1, edition 2024. Default features include 2D,
  3D, UI and audio. Disable unused features in the core crate.
- `serde` for all save structures.
- `noyalib = "0.0.64"` for YAML (pure Rust, no unsafe, serde integration).
  `serde_yaml` and `serde_yml` are deprecated; do not use them.
- `postcard` for the binary grid blob. Pin the version at M0.
- HUD framework: decide at M0 between Bevy UI and `bevy_egui`. Bevy UI is the
  end state; egui is faster for the first prototype. Keep all UI code behind a
  single `ui` module so this choice can change.

Rendering path: `Camera3d` with `OrthographicProjection` and
`ScalingMode::FixedVertical`. A sprite is a textured quad. Replacing it with a
`Mesh3d` is an internal change to the `render` module; game logic never sees it.

Bevy mental model for contributors unfamiliar with it:

- `App` is the builder; `Plugin` groups systems and resources.
- `Entity` is an ID. `Component` is data on an entity. `Resource` is global data.
- `System` is a function; its parameters declare what it reads and writes.
- `Query` selects entities by components. `Commands` defers entity changes.
- Schedules: `Startup` once, `FixedUpdate` for the deterministic simulation,
  `Update` for input and UI.

Minimal verified example (Bevy 0.20 API):

```rust
use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_systems(Startup, setup)
        .add_systems(Update, pan)
        .run();
}

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.spawn(Sprite::from_image(asset_server.load("tiles/field.png")));
}

fn pan(
    mut camera: Single<&mut Transform, With<Camera2d>>,
    input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    let d = 400.0 * time.delta_secs();
    if input.pressed(KeyCode::KeyW) { camera.translation.y += d; }
    if input.pressed(KeyCode::KeyS) { camera.translation.y -= d; }
}
```

## 5. Module layout

```mermaid
flowchart LR
    input[Input / picking] --> commands[Game commands]
    commands --> sim[sim crate<br/>FixedUpdate]
    sim --> state[(World state)]
    state --> render[render module<br/>ortho iso]
    state --> ui[ui module<br/>HUD panels]
    state --> io[io module<br/>save / load]
    io --> file[(.sfarm file)]
```

Proposed workspace:

- `crates/sim` — no Bevy dependency. World state, calendar, weather, soil,
  crops, fields, money, market, machines, animals, traffic. Fixed deterministic
  step. Unit tests and replay tests live here.
- `crates/game` — Bevy app, plugins, glue between `sim` and the modules below.
- `crates/render` — orthographic camera, tile atlas, sprite entities, depth
  ordering, cursor-to-cell picking. Later: mesh backend.
- `crates/ui` — HUD, tool palette, windows, dialogs, tooltips. Sends commands;
  never mutates world state directly.
- `crates/io` — `.sfarm` read/write, version negotiation, migration stubs.
- `crates/assets` — asset pipeline and manifest. Reads exported PNGs; produces
  atlases. No original game files are committed.

Dependency direction is one-way: `render`, `ui` and `io` depend on `sim`; `sim`
depends on nothing game-specific.

## 6. Save format

Single file, extension `.sfarm`:

```
offset 0   magic "SF3K"       4 bytes
offset 4   format version     u32 little-endian
offset 8   yaml_len           u32 little-endian
offset 12  bin_len            u32 little-endian
offset 16  YAML text          yaml_len bytes, UTF-8
offset ..  postcard blob      bin_len bytes
```

The 16-byte header is fixed. YAML holds metadata: format version, game version,
calendar, cash, weather table, crop list, field summary, settings. The blob holds
the dense grid, zones, machines, animals, traffic and other high-volume records.

A small `sf3k info <file>` command prints the YAML section for inspection.
Unknown versions fail with an explicit error; no silent fallback.

Migrations: each format version gets one named function from version N to N+1.
Old files migrate forward, then save in the current version.

## 7. Art strategy

`engine/tools/extract_assets.py` already exports the player's own SimFarm files
into PNG and other formats. `extracted_assets/` currently holds 243 PNG files
plus four generated pixel-art portraits used as event art.

Reality check: SimFarm is top-down. Exported art covers interface panels,
buttons, icons, portraits and 16x16 top-down tiles. There is no isometric terrain
art. The first visual phase will:

1. Use exported art for UI, icons and event portraits.
2. Build placeholder isometric terrain by reprojecting the exported top-down
   tiles into diamonds.
3. Keep sprite IDs in a manifest so art can be replaced by drawn isometric
   tiles, and later by meshes, without changing simulation code.

`extracted_assets/` is committed as reference art on `main`: 498 files, about
7 MB, containing exported PNGs, extracted archive members, the manifest and
four generated portraits in `png_remaster/`. It is derived from a player's own
SimFarm files and must not be shipped as game content. See section 12.

## 8. Milestones

Each milestone ends with a review and an explicit go-ahead from the owner
before the next one starts.

| Milestone | Outcome | Exit check |
| --- | --- | --- |
| M0 | ADR, spec, workspace skeleton, dependency pins, UI framework choice | Document reviewed |
| M1 | Bevy app, orthographic iso camera, empty grid, pan/zoom, picking, `.sfarm` round-trip | Headless round-trip test passes; app runs on Windows and Linux |
| M2 | Simulation core: fields, planting, soil, water, weather, time, cash, market | Deterministic replay test; rules compared against OpenSimFarm behaviour |
| M3 | Tools, selection, info panels, modern HUD; playable vertical slice | Manual play session; visual review |
| M4 | Machines, animals, traffic, bank, taxes, evaluation | Headless long-run test; no lost state |
| M5 | Reduce 8x8 coupling: variable-size fields and machine access | Existing scenarios still pass; new variable-size scenarios pass |
| M6 | Replace sprite quads with 3D meshes | Same replay tests pass under both renderers |

M3 is the first playable slice. If the look or feel is wrong, stop and fix it
before adding simulation depth.

## 9. Verification

- `cargo test --workspace` on every milestone.
- `sim` crate has deterministic replay tests: same input sequence, same state
  hash. No wall-clock and no renderer in these tests.
- Save round-trip tests: save, load, compare state hash.
- Golden screenshots for the HUD in M3+, on Windows and Linux.
- Manual play session at the end of M3 and M4.
- OpenSimFarm remains the oracle for rules: compare outcomes, not source code.

## 10. Open questions for the reviewer

1. Bevy UI as the single HUD framework, or egui first and Bevy UI later?
2. Is the fixed 16-byte header acceptable, or prefer a folder with
   `world.yaml` + `world.bin` during development?
3. How much of the OpenSimFarm crop/weather numeric behaviour must match,
   given that saves are not compatible?
4. Should the Rust workspace live in this repository or start as a separate
   repository, with this document kept as the bridge?
5. Who produces the isometric tile art for M3?

## 11. Known gaps in this document

- No benchmark of the current engine; performance was not a stated reason for
  the rewrite.
- No detailed analysis of the 8x8 coupling beyond M5 being a separate milestone.
- The orthographic camera plus tile picking was checked against Bevy examples
  but not prototyped.
- Art production cost is unverified; placeholder tiles may be poor enough to
  hide interaction bugs during M3.

## 12. Repository handoff (2026-11-28)

Committed and pushed to `origin/main`:

- `docs/simfarm-3000-plan.md` — this plan (first commit `2a73eca`).
- The 28 modified tracked files from the fork: engine sources, translations,
  build files, docs and scripts.
- Untracked source and tooling: `AGENTS.md`, `build.ps1`, the PowerShell and
  Python helpers in `engine/tools/`, and the IBM Plex Sans Condensed font with
  its `OFL.txt`.
- `extracted_assets/` — 498 files, about 7 MB, reference art and extracted
  archive members.

Not committed: `engine/build-mingw/`, `engine/build-test/`,
`engine/tools/build-mingw/` (about 35 MB of build output) and `graphify-out/`
(about 16 MB of generated analysis). A `.gitignore` keeps them out of future
commits.

Licensing note: `extracted_assets/` contains data extracted from a player's own
copy of SimFarm. It is committed as a development reference so another agent
can review and prototype. That is not a licence to redistribute the original
game's art or sounds as part of a released product. Production art must be
newly drawn or licensed.

Reviewer handoff: sections 3, 4, 6 and 8 are the contract for M0. The five open
questions in section 10 need answers before implementation starts.
