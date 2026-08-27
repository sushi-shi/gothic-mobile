# Project handoff — Gothic 3: The Beginning (J2ME) recovery

## Mission

Recover handy-games' 2008 J2ME game **Gothic 3: The Beginning** from its
surviving builds, document its behavior and formats, and produce:

1. a strict Rust **transliteration** that is provably the same program (the
   executable specification); and
2. a maintainable idiomatic **native Rust game** for Linux and WASM, validated
   frame-for-frame against the transliteration.

This is a game-preservation / clean-room reimplementation effort over builds the
maintainer owns. There is **no museum** (unlike the sibling `stalker-mobile`).

Treat original bytecode as the authority, reviewed decompiled Java as the
behavioral reference, and the strict Rust transliteration as an executable
spec — not as the architecture of the shipped game.

The full plan lives at `~/.claude/plans/harmonic-finding-matsumoto.md`.

## What this game is

Pure **2D** (Graphics2D; zero M3G/JSR-184). Whole game is ~4 substantial
obfuscated classes (`c`, `HG`, `a`, plus small `b`/`d`/`RMSBackup`). Corpus is a
modding tree: authentic handy-games base + fan ports/expansions. Resources:
`.mid` music, numbered `.png` sprites, `.mdl` models, `.lng` glyph-index
localization, extension-less packs (`a c d f ldf mi Name`).

## The standing rulebook (non-negotiable — see docs and the plan for detail)

- **R1** Resource-free, CC0, private remote. Never commit a copyrighted byte or a
  resource URL. Binaries live in the private `gothic-resources` sibling.
- **R2** Originals immutable; `builds.toml` is the tracked provenance authority;
  identity is content-hash. `_originals` is a real dir, never a symlink.
- **R3** **No gate is trusted until shown red on an injected defect.** Ban vacuous
  gates. Build pixel counts yourself; never parse an image-tool's stdout.
- **R4** One owner per datum; every view derives by reading, never stores a copy.
- **R5** One owner per stateful mechanic; it rides the save wire whole.
- **R6** Content is authored data (one owner); recovered vs shipped are two data
  sets discriminated by the bake, never a runtime flag over recovered values.
- **R7** No implicit derived flags; one setting owns one behavior.
- **R8** Faithful arithmetic: widen `byte`/`short` to `i32` before ops, narrow
  last; `wrapping_*`; check bytecode before believing a decompiled expression.
- **R9** Model MIDP paint/input serialization and MMAPI single-channel audio in
  the host; never rely on a retained framebuffer.
- **R10** Never infer a semantic fact from a name; newtype every id; reject
  malformed persisted data.
- **R11** Distrust filenames for language; pin text meaning with external
  cross-language evidence, reject-unknown encodings. (Correction from Phase 1:
  `.lng` STORAGE is an encoded-string table, not glyph indices — see FORMATS.md;
  the glyph-atlas concern applies to render-time text, not storage.)
- **R12** Differential oracle vs the transliteration is the primary correctness
  gate; oracle in a test-only crate; production never depends on it.
- **R13** Clean-slate bootstrap is a CI gate; playtest is a first-class gate.
- **R14** No dead surface / stale docs; pin deps at the workspace root; every
  doc-cited gate file must exist.

## Environment and gates

Enter the environment with `nix develop`. A fresh clone has no binaries:
`just bootstrap <gothic-resources checkout or git URL>` first.

```sh
just originals-verify          # reconcile _originals against builds.toml
just originals-verify-canfail  # prove that gate can fail (R3)
just test
just check                     # every gate the project has today
```

Before handing off Rust edits: `cargo fmt --all`,
`cargo clippy --workspace --all-targets -- -D warnings`, and the relevant tests.

## Repository boundaries

```text
_originals/            immutable surviving jars/zips (git-ignored, sha256-verified)
_reference/            generated catalogs & fingerprints (git-ignored, regenerable)
java/reconstruction/   builds.toml, symbols.toml, variants — reviewed naming ledgers
transliteration/       gothic-jvm, gothic-me, gothic-game-xlat, host, oracle, audits
crates/                gothic-formats, gothic-content, gothic-engine, gothic-present, gothic-audio
apps/                  gothic-desktop, gothic-play-export, web play frontend
web/                   thin Astro shell for the auto-play page (no game logic in JS)
tools/                 corpus/, java/, transliteration/ workflows
docs/                  FORMATS, TRANSLITERATION, GATES, ONE_DATA_OWNER, STATUS
```

Repository-owned ignored directories begin with `_`. The binary resources live
only in the private `gothic-resources` repo and are fetched by explicit argument.
