# Status

Living record of what is recovered and what is verified. Newest first.

## 2026-08-27 — Phase 0 foundation

- Repo initialized resource-free (R1): CC0 `LICENSE`, `.gitignore` written first
  (matches `_originals`/`_builds`/`_reference` by name, no trailing-slash globs).
- Corpus protected (R2): full sha256 provenance captured; verified byte-identical
  copy in the private sibling `gothic-resources/originals/`; `_originals/`
  materialized from it. Three verified copies exist. `_builds/` left in place
  (redundant; git-ignored) pending explicit cleanup.
- `java/reconstruction/builds.toml` — provenance authority: 15 unique jar
  payloads + 1 jad + 3 zip wrappers, with MIDlet metadata, aliases, lineage.
  Corpus is a modding tree (handy-games base + fan ports/expansions), 2D only.
- `tools/originals/verify.py` + `fetch.py`: verify gate **proven able to fail**
  (`just originals-verify-canfail`). `flake.nix` (pinned nixpkgs, resource-free
  `fetch-resources` app). Workspace `Cargo.toml` + `crates/gothic-formats`
  bounded-reader skeleton (rejects truncation, tested).

## 2026-08-27 — Phase 2/3 groundwork (master, while Phase 1 lanes run)

- `tools/java/decompile.py` (`just decompile`): jadx (primary) + cfr
  (cross-check) into git-ignored `_reference/`. Baseline `handygames_en_v10`
  decompiles to **5 classes**: `c` (~19k lines, `extends FullCanvas`, 519 static
  fields / ~306 methods — the game), `a` (~4k), `HG` (~3.7k, the MIDlet), tiny
  `b`/`d`. No `RMSBackup` in the base build.
- `transliteration/crates/gothic-jvm`: faithful JVM primitive semantics (R8) —
  JavaError, `java_div`/`java_rem`, shift masking, `Clock`, `jget!`/`jset!`.
  Tests pin the exact Java-vs-Rust divergence points.
- `docs/DEVICE_RUNTIME.md`: the evidence-driven `gothic-me` spec — the exact
  Java ME / Nokia UI surface the official game uses (Graphics, DirectGraphics,
  Image, Font, MMAPI Player, RMS, FullCanvas, vibra). All 2D.

## 2026-08-27 — Phase 1 corpus classification MERGED (lane-a → master)

- `tools/corpus/{classfile,corpus,classify,catalog_resources}.py` + 15 gate
  tests (each with a negative control, R3). Findings: baseline confirmed;
  `pl_en_v10` = base code + revised EN text (official, not a repack); RU is a
  genuine fork (FullCanvas→GameCanvas); DE `gothic3_zip` pair; **transliteration
  surface = 515 methods** across a/b/c/d/HG, 400 common to all official builds;
  obfuscated names stable; no `RMSBackup` in official builds. `builds.toml`
  refined with content-derived language + lineage. Gates wired into `just`.
- `transliteration/crates/gothic-me`: 2D render core — `Image` (ARGB, source-
  over) + `Graphics` (color/clip/translate/fillRect/drawLine/drawImage anchors),
  pixel-tested; `DirectGraphics` typed formats/manipulations reject-unknown (R10).

## In flight (two lanes)

- Lane B: format reverse-engineering & bounded parsers (branch `lane-b`).
- Phase 2: reviewed Java naming + numeric-shape authority (branch `phase2-naming`).

## Open decisions (from the plan)

1. Baseline vs naming-reference build (provisional: `handygames_en_v10`).
2. `.mdl` semantics.
3. True per-build text language (some "EN" filenames ship RU `.lng`).
4. Reference oracle source (FreeJ2ME-Plus capture vs decompiled-Java).

## Next

- Phase 1 (lane A): corpus classification — class/method fingerprints across the
  15 unique payloads, cross-build variant deltas, lineage confirmation.
- Phase 1 (lane B): format triage — `.mdl`, `.lng`, extension-less packs into
  `gothic-formats` with malformed-input rejection tests over every unique blob.
