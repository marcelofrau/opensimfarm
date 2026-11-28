# ADR-0001: Rust + Bevy workspace for SimFarm 3000

## Status
Accepted

## Date
2026-11-28

## Context
SimFarm 3000 is a new game that reuses OpenSimFarm's behaviour, not its code. The existing `engine/` C++17 tree is the behavioural oracle: agents read it to recover crop rules, economy formulas, and machine workflows. The sequel needs a deterministic headless simulation, a 3D-ready isometric renderer, a modern HUD, and native Windows/Linux builds.

The classic engine hardcodes 8x8 plot math across ownership, fields, irrigation, and town systems. Reusing it directly would carry that coupling into the sequel. A single workspace also keeps the oracle, extracted reference assets, and docs searchable together without changing C++ build outputs.

## Decision
Build SimFarm 3000 as a separate Rust 2024 Cargo workspace in `simfarm3000/` inside this monorepo. Use Bevy `0.20.1` for the desktop app and presentation crates. Keep `crates/sim`, `crates/io`, and `crates/assets-meta` free of Bevy.

Workspace layout: six crates (`sim`, `io`, `assets-meta`, `render`, `ui`, `audio`) and two apps (`sf3k-game`, `sf3k-cli`). Pinned dependencies: `bevy = 0.20.1`, `serde`, `noyalib = 0.0.64`, `postcard`, `blake3`.

Hard boundaries:
- `crates/sim` depends on no Bevy, renderer, audio, or wall-clock time.
- State-changing player actions cross crate boundaries as serializable `SimCommand`s applied inside `sim::step()`.
- `crates/render` and `crates/ui` never mutate `WorldState` directly.
- Field and plot geometry uses typed coords and bounds; the 8x8 rule stays isolated behind `FieldBounds::standard_plot()` until M5.

## Alternatives Considered

### Extend the C++17 engine
- Pros: Existing simulation code already implements the rules.
- Cons: Carries 8x8 coupling, legacy save/game-data dependencies, and no deterministic replay contract.
- Rejected: The sequel requires a clean simulation core and a different renderer.

### Separate Git repository
- Pros: Clean history and independent release cadence.
- Cons: Removes `engine/` and `extracted_assets/` from the same searchable workspace.
- Rejected: A subdirectory preserves the oracle relationship; `git subtree` can split it later.

### Bevy 0.15 / older version
- Pros: More tutorials and a stable API.
- Cons: `Camera3d` UI and projection behaviour would lag the plan's fixed contract.
- Rejected: Pin the documented version to avoid API drift.

## Consequences
- `cargo check --workspace` and `cargo test --workspace` become the M0 exit gate.
- Simulation tests run headlessly without a window or game folder.
- Bevy API changes require a workspace-wide version bump, so the version stays pinned.
- The C++ oracle remains untouched and is never linked into the new workspace.
