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
