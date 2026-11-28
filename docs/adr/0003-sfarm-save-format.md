# ADR-0003: Single-file .sfarm save format

## Status
Accepted

## Date
2026-11-28

## Context
The game needs its own save format. It must not read legacy `.SFM` files or `MEGADATA.IDX/EEA` archives. Players want one file; developers want to inspect state without a binary editor; corrupted or future files must fail loudly rather than silently migrating into a broken world.

## Decision
Use one `.sfarm` file with a 16-byte header (`SF3K` magic, u32 LE format version, u32 LE YAML length, u32 LE binary length), a UTF-8 YAML metadata block encoded with `noyalib 0.0.64`, and a `postcard` binary `WorldStateBlob`. Store a `blake3` hash of the blob in the YAML metadata and verify it on load.

Rules:
- `format_version > CURRENT_FORMAT_VERSION` returns `SaveError::UnsupportedFutureVersion`.
- Migrations are forward-only, sequential functions (`migrate_v1_to_v2`), chained in `crates/io`.
- `sf3k-cli info`, `unpack`, and `verify` expose metadata and hash checks. `pack` rebuilds a file from unpacked parts.

## Alternatives Considered

### Two files (YAML metadata + binary state)
- Pros: Easy manual editing.
- Cons: Players can lose one half; two save code paths drift.
- Rejected: Single file with a developer `unpack/pack` CLI gives both properties.

### JSON-only or YAML-only save
- Pros: Human-readable.
- Cons: Large dense grids become slow and bulky.
- Rejected: Keep metadata inspectable, dense state compact.

### bincode
- Pros: Simple binary encoding.
- Cons: Format is not self-describing; schema changes are harder to version.
- Rejected: `postcard` fits no-std-style compact serde data with explicit versioning.

## Consequences
- Save round-trip tests assert unchanged `state_hash` after load and re-save.
- Any enum added to `WorldStateBlob` needs a migration path before version bumps.
- Future files are rejected, never partially loaded.
- The CLI becomes the debugging surface for save issues instead of ad-hoc scripts.
