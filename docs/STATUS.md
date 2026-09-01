# Status

Living record of what is recovered and what is verified. Newest first.

## 2026-09-01 — reference environment pinned; dynamic, quest, restart, and NPC routes added

- The original-JAR oracle now fail-closes on the complete JDK tree, Java executable,
  platform, emulator revision/patches, and physical DejaVu font hashes. Its self-test
  proves both pixel-ratchet and environment-drift failures.
- Deterministic framebuffer-cycle synchronization makes the complete opening-world
  frame byte-identical, covering the live player model, portrait-adjacent health, and
  unarmed fist. Further shared routes display the real quest row, reach Buthomar's
  in-world warning, and save/relaunch through two actual runtime processes over RMS.
- Exact differential coverage is now **23/24 (95.8%)**, with 11 routes / 22 labels and
  zero unstable labels over two passes. The sole honest pixel gap is a naturally
  reached multi-NPC world frame.
- The corresponding in-world model risk has a corpus oracle: **193/193** model-bearing
  placements across all 144 retail maps, **48** descriptor identities, and **6** model
  slots must bind through the real NPC initialization path. All **15/15** reported
  high-risk behaviors therefore retain executable coverage while the one pixel gap
  remains explicitly visible.

## 2026-08-31 — reported runtime defects generalized and audit holes closed

- The native host now calls translated `boot_engine` as one contract. A real-JAR
  integration gate verifies every caller-owned effect, including QUESTS residency and
  both save timestamp peeks; the quest-menu test separately resolves a table-4 row
  through menu 25. Cross-session persistence exposes Continue through the fresh UI.
- NPC identity is covered at both render layers: six dialogue portrait/name descriptor
  classes remain distinct, and distinct NPC descriptors bind distinct in-world model
  slots. Health beside the portrait and the unarmed fist selector have direct tests.
- Native audio output now uses a stateful streaming resampler. A4 stays at 440 Hz at
  48 kHz, callback partitioning does not change samples, and a caused-by control
  reproduces the former ~449 Hz sharp pitch/tail-discard defect.
- Three newly found duplicate owners were removed: `c.b:I`
  (`interaction_mode_b`/`pick_object_kind`), `c.f:J`
  (`attract_timer_ms`/`slide_timer_ms`), and `a.b:I`
  (`animated_page_column_b`/`map_category`). The new inverse identity gate proves
  **428/428 canonical fields map uniquely**, with 4 reviewed call-local erasures,
  accounting for **432/432 original classfile fields**. Its negative controls reject
  both a ghost duplicate and an omitted original.
- Current closure: **515/515 bodies**, **240,425/240,425 semantic nodes**, **428/428
  canonical declarations**, and **663/663 reverse production functions accounted**.
  Exact raw-JADX alpha-relabeling remains a separate **122/515 (23.7%)** axis.
  Behavioral inventory: **15/15** high-risk regressions; exact frame oracle
  **18/24 (75%)**, with six named pending pixel checkpoints and executable substitutes.

## 2026-08-31 — post-closure semantic classification sweep

- Three classifications that were structurally complete but semantically stale were
  corrected. `load_fonts` now decodes the retail `f` descriptor instead of giving all
  three slots the same host default; `frame_counter` advances at retail's post-paint
  position; and all eleven gameplay `DeviceControl.startVibra` sites now emit typed host
  operations with their exact context gates, strengths, and durations.
- Focused regressions cover font flag decoding and caught partial loads, counter ordering
  and wrap, the nine cheat paths, the critical-hit buzz, and the once-only death buzz.
- Stale records were reconciled: G-162 is closed because equipment materialization and
  every corpse-loot linking arm are live and tested; obsolete model, font, paint, and
  initializer collapse notes no longer describe implemented code as absent.
- Current ledger: **515/515** strict bodies, **431/431** canonical declarations,
  **240,423/240,423** selected semantic nodes, and **663/663** reverse production
  functions accounted (**601 semantic + 62 reviewed adapters; 0 partial, 0 unmapped**).

## 2026-08-31 — exhaustive declaration and reverse-candidate closure

- The canonical declaration denominator is now **431/431**. Immutable retail
  tables are paired with their Rust constants, the nine parallel `.mdl` owners
  are paired with the corresponding `Model` members, cross-owner singleton/task
  handles are paired with the sole `Game` members, and 40 intentionally erased
  declarations are hash-locked in nine categorized canonical-only entries.
- The reverse production inventory is now **660/660 accounted**:
  **598** functions are semantic targets of canonical bodies and **62** are
  hash-locked Java/Java-ME, host, ownership, or extracted-helper adapters. There
  are **0 partial and 0 unmapped** production functions. A test accidentally
  placed outside the `cfg(test)` module was moved back under the test gate.
- **Quickslot name divergence (G-208).** Reverse inventory found two Rust
  implementations of the single retail `c.f:()V`. Keyboard input used the older
  copy, whose impossible category default invented localized id zero instead of
  preserving Java's null-table failure. All callers now use one audited function.
- **Action-row initializer hole (G-209).** `javap` proves retail `<clinit>` stores
  `c.al = c.d.length`; readable Java declared the field without that assignment.
  The canonical initializer is restored and crosswalked to Rust's derived
  `action_row_count(action_key_map.len())` view.
- Final live ledger: **515/515** strict bodies, **431/431** canonical
  declarations, **239,242/239,242** selected semantic nodes, and **660/660**
  reverse production functions accounted.

## 2026-08-31 — final recorded behavior boundaries retired

- **LP training (G-206).** Script opcodes 54/55 no longer terminate in a
  boundary panic. The port now derives the 1–4 stat tier, builds the affordable
  1/5/10 LP choices, handles item/gold pricing and refusal jumps, commits the
  stat/LP/currency changes, and loops through prompts 471/472. A real-dispatch
  regression drives 54 → conversation → 55 → 54 and proves the stat/LP debit
  and paid prompt.
- The same bytecode review found a canonical-source ghost: retail declares one
  `c.an:I`, shared by ordinary conversation and training, while the readable
  Java had invented `training_speaker_an` beside `conversation_speaker`.
  The duplicate is removed. All eight explicit retail training initializer
  stores are also restored in canonical Java and `class_init_c`.
- **Interaction speaker (G-207).** `start_conversation` now resolves
  `entity_descriptor(World.entities[interaction_target_id])[0]` when a world
  interaction opens a line without a preset name. Direct indexing preserves
  retail failure behavior; a null descriptor still falls through to name zero.
- The strict ledger remains **515/515 bodies**, **0 pending**, now
  **239,231/239,231** selected semantic nodes. Declaration closure improved to
  **362/431** (69 remaining), and reverse production-Rust coverage is
  **598/662** (64 remaining). No explicitly recorded production behavior
  boundary remains in these two formerly open sites.

## 2026-08-31 — reported UI/quit defects audited and closed; all 58 pending bodies promoted

- **Character health (G-181).** The health-bar body was already exhaustively
  matched; its still-pending caller was not. `paint_screen_chrome` had
  misidentified `c.m(Graphics)` as a portrait painter and replaced it with a
  no-op. The real health call and the final character item-slot/mana tail now
  paint; the complete 883-node caller is a strict per-node crosswalk (D50 retired).
- **Speaker portraits (G-37).** The pending `load_sprite_frame` omitted retail's
  metadata-field-10 alias fallback. Ghost slot 115 fails primary page 502 and
  aliases slot 114, so the port previously latched failure and drew no face. The
  full alias/copy/restore tail and Java exception paths are now ported; all 926
  Java nodes are crosswalked against the loader and four helpers. Two-pass frame
  oracle is stable across 8 routes / 18 labels; seven portrait-bearing labels
  improved with no regression.
- **Quit (G-182).** `menu_action(2)` already set retail state 4 and the translated
  destroy flag. The native winit loop now consumes `GameHost::exit_requested()`
  after redraw and exits; a headless test walks the real menu to Quit and asserts
  both signals.
- **Top-level paint closure (G-184/G-185).** Promoting `render_frame` and its
  splash/overworld callees found another real caller omission: `render_overworld`
  stopped before the no-menu status/quickslot and message-box tail. Those calls
  now paint, with a real-pack pixel regression. The same review narrowed the boot
  palette catch back to retail's slots 27/8; slots 3/5 again fail normally.
- **Tile-cache failure parity (G-186).** Exhausting `blit_tile_buffer` verified
  all four toroidal placements and found that an absent allocated cache returned
  silently in Rust where retail dereferences and throws. The port now preserves
  that invariant and a negative-path regression pins it.
- **Combat reticle (G-187).** The adjacent interaction-marker body was confirmed
  faithful, but the still-pending combat reticle was a real no-op boundary.
  Retail's four transformed sprite-151 corner brackets are now restored from the
  target's Mascot bounds, with active and dormant pixel controls.
- **Interaction prompt (G-188).** The reachable tooltip painter was also still a
  deliberate no-op. Its clamped palette bevel and region-6 text are restored;
  pixel controls prove both chrome and glyphs, plus retail null behavior.
- **Status-bar equipment icon (G-189).** The pending caller had collapsed the
  complete weapon/ammo/spell icon selector and added eager frame loads that
  retail never performs. The selector and retail draw order are restored; a
  regression pins both a class-0 icon and the absence of a frame-146 request.
- **Entity endpoint overlays (G-190).** The reviewed entity renderer still
  grouped all three overlay calls into one no-op boundary. Its live 0x800 arm
  and both leaf painters are restored: the four-colour tapered style and the
  two-colour doubled style, including independent endpoint heights.
- The continuing method audit has moved **457→515 / 515 reviewed**, pending
  **58→0**, and the strict per-node floor **439→515**. In addition to the defect-bearing bodies,
  the complete conversation overlay and choice-list painter (`c.u`/`c.s`) were
  recovered into canonical Java and promoted, verifying the portrait fix through
  the real reading/choice call chain. Focused regressions cover alias/no-alias,
  malformed `.off`/grid failures, health, item-slot/mana, the overworld quickslot
  tail, both endpoint-overlay styles, and native Quit.
- **Selective dialogue cache (G-198).** The final `c.o:()V` node audit rejected
  the earlier eager whole-table shortcut: it could fail on an unrelated malformed
  string retail never decodes. The raw per-ID cache, opcode scan, offset slicing,
  encoding selector, lookup decoder, and unload clear are now restored.
- **Deep item removal (G-199/G-200/G-201).** Exhausting `remove_item_slot`
  restored retail's category-3 pure-removal guard, the final interaction re-probe,
  and the master-row rebind's partial-state order. Focused tests pin both live
  behavioral differences; all 1,344 Java nodes are now accounted for.
- **Multi-line text painter.** The complete `draw_text_lines` body is now a strict
  per-node crosswalk: all 758 Java nodes are accounted for against the 870-node
  Rust body and its two offset-index helpers. No production hole was found;
  focused tests pin both vertical clamp directions and horizontal advancement.
- **Inventory use dispatcher.** All 787 Java nodes of `use_inventory_item` are
  accounted for against its 1,027-node Rust body, covering all five category
  arms and the post-equip requirement loop. No production hole was found; the
  existing real-content consumable/armor/weapon regressions cover its main paths.
- **Composed-model renderer (G-202/G-203).** The last pending body exposed two
  real omissions: an over-high image variant did not clamp to zero, and a null
  variant skipped retail's observable group-A channel write. Both are restored;
  explicit packed-channel word checks also preserve the whole-body Java catch on
  malformed short rows. All 915 Java nodes are now paired against the 1,176-node
  renderer and its 25-node catch-parity helper, with focused behavioral tests.
- **Final strict closure (G-204/G-205).** The last three coarse bodies
  (`pathfind_divert`, `player_move_tick`, and `run_script_action`) are now strict
  per-node crosswalks. The pass restored `melee_lock_target = -1` in `c.<clinit>`
  and corrected the world-render guard from `!lockpick_open` to
  `!in_conversation`. The script VM itself had no new production defect; its
  3,573 Java nodes and every selected Rust target node are individually owned.
- **Body-audit denominator closed.** The validator now counts only the selected
  semantic slice of a shared Rust target, rather than charging one Java body for
  nodes owned by another body. The live result is **515/515** strict bodies,
  **0 pending**, and **238,400/238,400** selected semantic AST nodes decided
  (**100.0%**). Declaration and reverse-Rust closure remain separate axes:
  **355/432** canonical declarations and **596/661** production Rust functions.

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
