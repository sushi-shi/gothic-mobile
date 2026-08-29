# Status

Living record of what is recovered and what is verified. Newest first.

## 2026-08-30 — Phase-3 polish: four playtest defects fixed + Settings oracle route

Four defects from a live human playtest, all fixed (see `docs/CROSSWALK_FINDINGS.md`):

- **G-39 (Settings CRASH).** Opening Settings panicked: `paint_radio_row` /
  `paint_shortcut_row` read the toggle-icon indent as a single OUT-OF-BOUNDS `sprite_meta`
  index where the bytecode is a RATIO of two indices (`idiv`). Fixed, and BOTH bodies
  **re-crosswalked FINE-GRAINED** (one operation per statement) — the coarse blanket
  crosswalk is what let the bug through. Crosswalk holds 429/515. New oracle route
  `07-settings` opens the in-game Settings screen so it can't regress.
- **No sound on launch.** The host booted silent: it skipped `engine_build` (no sound
  bank, the ticker never started), never answered the skipped "Activate sound?" prompt
  (the context read "no sound"), and never pumped the sound ticker `d.run`. All three
  fixed; cpal now matches the device's real sample format (i16/u16, not only f32). New
  gate `just boot-audio-gate` proves the boot reaches AUDIBLE menu-song PCM.
- **G-40 (invisible player).** The hero didn't render in-world: the host never staged the
  `.mdl` model packs, never ran `alloc_model_slots`, and `teleport_player` collapsed its
  model-bind. Fixed — the player now paints where FreeJ2ME-Plus draws it. Per-NPC bind +
  the weapon/quest HUD remain collapsed (recorded follow-on).
- **Mobile keymap.** Added stalker-mobile's WASD + Q/E/X/F/R cluster (additive) and
  `just play` / `just play-ingame`.

## 2026-08-29 — live java-me frame oracle BUILT (ORACLE decision #4 resolved)

- The differential frame oracle is stood up (approach 1, external FreeJ2ME-Plus,
  reusing stalker's `java-me-frames` harness): `just java-me-frames` clones +
  patches (deterministic clock + input; the 3D patches don't apply — pure 2D) +
  builds the emulator into git-ignored `_temp`, drives the SAME routes through the
  real bytecode and through `gothic-linux --script` (a new capture mode over the
  headless `GameHost`), and compares frames EXACTLY. Per-label `differing_pixels`
  ratchet (`java-me-frames/agreement.toml`), fail-closed provenance, per-side
  2-pass stability, diff images. Nothing third-party/copied committed (R1).
- Can-fail (`just java-me-frames-canfail`, `--self-test`) proven and wired into
  `just check`; the heavy capture+compare runs separately (`just java-me-frames`
  / `-check` / `-update`), documented like stalker's heavier gate.
- Suite: 3 routes, 5 labels — 4 compared + 1 declared `port-unreachable`; both
  sides stable across 2 passes. Two real divergences surfaced and root-located,
  logged as frame-oracle findings **G-35** (main-menu list drawn over the logo —
  Help obscured, a `menu_layout` Y-origin divergence, NOT a missing row) and
  **G-36** (New Game skips the opening narrative). Both OPEN — the divergent code
  is in `gothic-game-xlat` (transliteration lane), so they are logged for that
  lane rather than fixed here. See `docs/ORACLE.md`, `docs/CROSSWALK_FINDINGS.md`.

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

## 2026-08-27 — Phase 2 + formats + Phase 4a MERGED

- Phase 1 formats (lane-b): `.lng` (encoded-string table, not glyph indices),
  `i` sprite atlas, `c` palette, `ldf`, `mi`, `.mdl` header → `gothic-formats`.
  Language reconciled from decoded content (R10): `pl_en_v10`=Polish, the
  `gothic3_zip` pair=Chinese (filenames AND ldf codes lie).
- Phase 2 (naming): `symbols.toml` (274 members, roles HG=GameShell, c=GameCanvas,
  a=World, b=LevelLoadTask, d=BackgroundTicker); `_reference/numeric-shapes.json`
  R8 authority (515 methods, `--check` byte-identical, `--self-test` red).
- Phase 4a (content): `gothic-content::ContentDatabase::import_jar` → typed
  arenas (sprites 158/256/159, strings with slot-count invariant, palette 30,
  models 8), newtyped ids, no panics, content-hash language reconciliation.
- 11 gate families wired into `just check`, each with a proven can-fail control.

## 2026-08-27 — Phase 3 increment 1 MERGED + boundary refactor

- `gothic-game-xlat`: the `Game` ownership backbone (5 sub-structs, one owner per
  static, R4); classes b/d fully ported; HG leaves (bit-exact `java.util.Random`
  LCG, RMS save layer, the whole `.lng` system). Headline oracle: the
  transliterated `.lng` decoder agrees with `gothic-formats`' independent parser
  on every slot of every real `.lng` (EN+RU), proven red on perturbation.
  Deviations D1–D11 in `docs/PORT_PROGRESS.md`.
- Boundary refactor DONE: `Image`/`source_over` relocated to a neutral
  `crates/gothic-canvas`; `gothic-me` and `gothic-content` both depend on it, so
  production no longer depends on `transliteration/` (boundary restored).

## 2026-08-27 — Phase 3 inc 2 (sound) + all formats decoded, MERGED

- Formats (formats-dpack): the `d` world pack (`dpack.rs`), `.mdl` body, and `a`
  master-data pack decoded from their consumers in the decompile, EOF-exact on
  all 5 builds; only `f` remains (no consumer). `gothic-formats` = 46 unit tests.
- Phase 3 inc 2 (phase3-sound): `gothic-me` MMAPI `Player` state model emitting a
  host-op sink (R9); all 8 HG sound stubs retired; single-channel = priority
  arbitration (loser ignored, never mixed). `d.run` runs end-to-end. 111 tests.
  Deviations D12–D15; D14 flags 5 sound statics for a `symbols.toml` naming pass.

## 2026-08-27 — MILESTONE: first runnable frame (Phase 3 through increment 6)

The game now boots through its state machine to a **rendered main menu**. Since
the last status: class `a` `d`-pack loader (inc 3, `dpack` oracle), class `c`
state machine + boot (inc 4), the menu subsystem (inc 5), and the render layer
(inc 6): `gothic-me` decodes sprite PNGs via `Image.createImage(byte[])`; the
`/i` atlas + `load_sprite_frame` + `paint_menu` paint menu 0 into a framebuffer.
`tests/first_frame.rs` asserts a real frame (5 rows, 42 distinct colours, 114/114
sprites, selection highlight) — proven red on a blank frame. FIVE independent
two-implementation oracles now guard correctness (`.lng`, `d`-pack, `/i` sprite
seek, plus per-method opcode authority). 186 workspace tests; `symbols.toml` 355
members. Reference-gated boundaries: D23 (Nokia flip/rotate sprites), D25
(bitmap-atlas label glyphs) — computed, not painted, pending the reference.

## 2026-08-27 — MILESTONE: the load completes and THE PLAYER WALKS

Phase 3 increments 7–12 landed: menu input (paint→input→paint loop), the level
build (placement decode → D16 retired byte-exact → the driver → runtime-live
construction), and the gameplay tick. A live `b.run` over real map 71 now
constructs the full world and completes the load to `game_state 6`; feeding a
movement key steps the player across the tile grid, blocked by the occupancy
grid (`live_player_walks_on_the_real_world`, proven red). `symbols.toml` 417;
~200 tests. Remaining transliteration frontier: `update_npcs` (the ~6k-line AI
switch, in progress, sliced), then combat/dialogue/screens/campaign, then the
reference-gated pixel bits (sprite flips D23, bitmap text D25).

## 2026-08-28 — MILESTONE: gameplay is VISIBLE (AI sim + in-game render)

Phase 3 increments 13–19 landed the AI sim and the in-game render. `update_npcs`'
common-creature path is essentially complete: init → predicates → acquire →
melee attack (damage → death → despawn) → pursue (A* divert) → leash/reposition
→ flee. And `render_frame` (`c.f`) now paints the in-world frame: the real tile
world (23 distinct colours over map 71) + the player sprite
(`tests/first_ingame_frame.rs`, proven red). So: boot → menu → New Game →
**rendered world** → walk → NPCs aggro/attack/die. `symbols.toml` 457; ~130 xlat
tests. Reference-gated/boundary remnants: the full NPC entity render + sprite-anim
tables (D37), tile & sprite flip/rotate blits (D38/D23), ranged/projectile
combat, HUD, player firing, dialogue, the pause/inventory screens, campaign.

## 2026-08-28 — a NATIVE WINDOW plays the transliteration + the world animates

`apps/gothic-linux` (winit + softbuffer, no wgpu): `GameHost` drives the strict
transliteration — the navigable main menu and a constructed in-game preview render
to a real window (`cargo run -p gothic-linux -- --jar _originals/<baseline>`;
headless gate `just native-smoke`). Meanwhile the in-game world renders fully:
tiles + the composed paper-doll player/creature characters (`render_model`, the
`.mdl` decoded with a 6th two-implementation oracle) walking their animation
cycles off a live New Game.

**RUNTIME-LIVE (inc 24):** `main_loop_tick(g, gfx, clock)` now drives a full frame
end to end — `new_game_walks_live_through_main_loop_tick` boots to the real menu,
selects New Game through the input path, pumps `b.run` over the real `d` pack into
map 13, and walks the player with the world compositing each frame; a live creature
acquires + melees the player. Player firing + player walk-anim are in (inc 23).
`engine_build` correctly stays a boot-only boundary. `symbols.toml` 482.

Remaining for a fully-featured game: camera-follow + HUD (in flight); the native
host adopting `main_loop_tick` (in flight); then dialogue + `run_script_action`,
the pause/inventory/message screens, campaign/quests, full save/load, endings,
ranged combat; and the reference-gated flip blits (D23/D38) once a frame oracle
is stood up. Then Phase 4 (the modern idiomatic engine) and Phase 5 (packaging).

## 2026-08-28 — PLAYABLE: the native window walks a live New Game

`apps/gothic-linux`'s `GameHost` drives `main_loop_tick` per frame: boot → real menu
→ New Game → enter map 13 → **hold a movement key and the character walks** through a
real, animated, camera-following, HUD'd world (`just native-smoke` proves the world
advances across frames + the player's world-X moves; proven red by a frozen host).
Run it: `cargo run -p gothic-linux -- --jar _originals/<baseline>`. The common
walk/fight path is fully live; pause/inventory/dialogue/save-load still hit
boundaries. Two cross-seam bugs from the camera+host merge were caught by the seam
gates and fixed (HUD reticle/marker now skip like D38 instead of panicking on
target-lock; `is_real_frame` keys on distinct-colour richness, not `white==0`).

Next: the bitmap-atlas TEXT layer (D25) — the game's own font-atlas string rendering
— which makes all text appear (menu labels, HUD numbers, tooltips, dialogue), then
the pause/message/inventory screens + `run_script_action` (dialogue/quests), ranged
combat, save/load, endings; then the reference-gated flip blits (D23/D38), Phase 4
(modern engine), Phase 5 (packaging).

## 2026-08-28 — the AST-crosswalk audit + the canonical named-Java tree (ast-crosswalk branch)

Ported the sibling project's three-AST method audit and stood up the canonical
Java it crosswalks against:

- `java/src/main/java/defpackage/` — the reviewed, readable, COMPILABLE
  de-obfuscation (GameShell/GameCanvas/World/LevelLoadTask so far; names
  verbatim from symbols.toml; bytecode-verified; `just java-typecheck`).
- `just port-method-audit-check` — every reviewed body hash-locked to the
  baseline Code attribute + the canonical javac AST + the Rust syn AST, with
  EVERY node paired under a semantic operation or categorized as an adaptation.
  Can-fail proven (`-canfail`): five manifest perturbations + one-operator
  Rust/Java source drifts all red. In `just check`.
- First batch crosswalked: 17/515 bodies — the whole campaign-save wire
  (c.e/c.d/c.o + nine HG RMS/stream primitives), the trigger byte-script VM
  `c.g:([II)V`, the level build `a.c:(II)V`, and the inventory trio.
- SEVEN findings, all fixed and logged with generalized lessons in
  `docs/CROSSWALK_FINDINGS.md`: save-path panics where retail catches
  (G-1/G-2/G-3), the opcode-81 operand-width desync with its test written to
  the bug (G-4), the unknown-opcode retail no-op (G-5), the split `c.Q` owner
  (G-6, R4), and the orphaned `compute_conversation_region` (G-7).

## 2026-08-28 — crosswalk batch 2: HG surface + input/paint + b/d whole + declaration groups (ast-crosswalk-2)

- 61/515 bodies exhaustively crosswalked (was 17): the whole .lng localization
  system, all 20 MMAPI sound bodies, the ticker class `d` and loader class `b`
  recovered WHOLE, the complete input machine (`c.Y` with every arm,
  keyPressed/keyReleased/P/b/a(I)Z/C), and the paint entry + message box.
- 142/163 canonical field declarations crosswalked via five inventory-locked
  declaration groups (the class-static owners), with every type conversion
  enumerated and every Rust-only field ratcheted.
- FIVE new findings, all fixed + logged in docs/CROSSWALK_FINDINGS.md:
  G-8 (the .lng table publishes BEFORE the decode loop — partial tables
  survive a malformed file), G-9 (mode-3 select_language's uncaught NPE was
  silently clamped), G-10 (the sound-alloc failure sweep's re-read comparand
  self-limits — the port hoisted it), G-12 (the audit emitter itself:
  statement-position macros were invisible nodes), N-1 (five naming
  misalignments locked as group renames). Plus a CFR-wrong/port-right i2b
  note and the retire-able input boundaries observation.

## Older next-notes (superseded)

- Phase 3 increment 3: class `a`'s `d`-pack loader (`read_pack_header`,
  `read_map_section`, `read_packed_int_table` — the R8 per-operand-widening site,
  `build_level`, `load_map`/`try_load_map`), reusing `gothic-formats::dpack` as
  the format reference — retiring the loader stubs so a full `b.run` executes.
- In parallel: complete `gothic-me` device runtime (`Font`, `FullCanvas`/`Display`
  + the MIDP serialized paint/input queue R9, `DeviceControl` vibra) for the `c`
  rendering/input transliteration.
- Then `c` in chunks (state → input → render → sim → `update_npcs` last); the
  behavioral frame oracle (`docs/ORACLE.md`); the modern engine + game; packaging.

## Open decisions (from the plan)

1. Baseline vs naming-reference build (provisional: `handygames_en_v10`).
2. `.mdl` semantics.
3. True per-build text language (some "EN" filenames ship RU `.lng`).
4. Reference oracle source (FreeJ2ME-Plus capture vs decompiled-Java).
   RESOLVED 2026-08-29: FreeJ2ME-Plus capture (`just java-me-frames`). See ORACLE.md.

## Next

- Phase 1 (lane A): corpus classification — class/method fingerprints across the
  15 unique payloads, cross-build variant deltas, lineage confirmation.
- Phase 1 (lane B): format triage — `.mdl`, `.lng`, extension-less packs into
  `gothic-formats` with malformed-input rejection tests over every unique blob.
