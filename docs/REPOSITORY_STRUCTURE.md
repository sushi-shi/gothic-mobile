# Repository structure

This repository is **resource-free** and dedicated to the public domain (CC0).
It contains only recovered-by-hand reconstruction and our own code — never
literal copied binaries.

## Resource storage contract

Three layers:

1. **Authored sources, in this repo** — engine/game/tooling code, transcribed
   data (level tables, dialogue, localization), and the reconstruction ledgers
   (`java/reconstruction/`).
2. **Binary resources, in the private `gothic-resources` sibling** — the
   surviving distributions (`originals/`: 12 top-level jars + 3 zip wrappers,
   carrying 15 unique jar payloads + 1 jad). `nix run .#fetch-resources --
   <checkout-path-or-git-url>` (or `$GOTHIC_RESOURCES`) copies them into the
   git-ignored `_originals/` and runs `tools/originals/verify.py`. The resources
   location is never baked into this repository.
3. **Derived, regenerable** — `_reference/` (catalogs, fingerprints, decompiles)
   and web outputs, rebuilt from layers 1 and 2 and never committed.

## Boundary rules

- The root `Cargo.toml` is the only workspace manifest; one `target/`, one lock.
- `transliteration/` is an executable behavioral specification, not the shipped
  engine. Production code must not depend on it at runtime; tests may.
- `crates/` holds the shipped 2D engine libraries; `apps/` the frontends.
- `web/` owns page composition only; all parsing/simulation/rendering is Rust.
- Repository-owned ignored directories begin with `_`. `.gitignore` matches them
  by name (no trailing-slash globs) so symlinks are covered too (R2).
- `_originals` must be a real directory, never a symlink. A clone without the
  resources cannot build the parts that embed corpus fixtures.
