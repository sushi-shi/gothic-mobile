# Gate & oracle integrity audit (R3 adversarial)

Auditor pass on branch `gate-audit`. Goal (the sibling `stalker-mobile` lesson):
prove that **no gate or oracle is green while asserting nothing** — every gate can
actually go red, no oracle's two sides are secretly one implementation, and no
`_originals`-dependent test skips-as-pass when the corpus is absent.

Method: for each gate, state what it asserts, then either confirm its shipped
can-fail control or perturb one input by one unit (a reversible edit), run it,
confirm RED, and reverse the exact edit (never `git checkout`). All perturbations
below were reversed; the tree is clean.

## Executive summary

- **Baseline:** 44 Rust tests + 24 Python tool tests, **0 failed, 0 ignored**
  (no hidden `--ignored` retirements). `just check` passes end-to-end (fmt,
  clippy `-D warnings`, all gates, all `-canfail`).
- **Verdicts:** **SOLID 27, WEAK 3, VACUOUS 0, TAUTOLOGICAL 0.**
- **The four format oracles are genuinely independent** (`gothic-formats` is a
  *dev-dependency only* of the transliteration; the transliteration `src/`
  references it only in doc comments). Proven by perturbing **one side** of each
  and watching agreement break — see the oracle table.
- **No test skips-as-pass on missing `_originals`.** Every corpus-dependent test
  panics loudly (`originals_dir()` panics; `unzip`/`read_member` assert; the
  Python path raises `CorpusError`). Verified by code path, not by deleting
  `_originals`.
- **No image-tool stdout parsing and no PNG-length / file-size frame proxies**
  anywhere — pixel quantities are built in-process (`distinct_colors`, `count`,
  `pixel_diff`), exactly per R3.

### Most concerning findings (lead)

1. **`palette[3]` (the pause-overlay fill F[3]) == the black screen-clear**
   (verified: `_originals` baseline `c` pack, color[3] low-24 = `0x000000`).
   Consequence: any paused-frame assertion of the shape "the overlay filled the
   screen with F[3]" / "the paused frame is uniform" is **blank-tolerant** — an
   all-black or blank frame satisfies it. Two tests lean on this:
   - `apps/gothic-linux/tests/headless_smoke.rs` pause test — had **no** state
     assertion behind its `distinct <= 2` frame check. **FIXED** (below): added a
     `GameHost::paused()` accessor and a before/after `host.paused()` state
     assertion; proven red-then-green.
   - `transliteration/.../tests/game_loop_live.rs` pause test (`dc_paused <= 2`,
     `f3_paused >= 99%`, lines 304–311) — **not fully vacuous** because it *does*
     assert `g.canvas.paused` at line 297, but the two frame-content assertions
     are decorative given F[3]==black. This crate is the **parallel lane's**;
     **RECORDED for the orchestrator**, not edited.
2. **`just numeric-shape`'s `--check` step is near-tautological in the gate
   sequence** (`generate` writes the file that `--check` then regenerates and
   compares to — both from the same bytecode, and the authority lives in
   git-ignored `_reference/`, so there is nothing committed for `--check` to
   protect). The gate is **not** vacuous: its real teeth is `_assert_non_vacuous`
   inside `generate()` (proven red below). WEAK sub-step, SOLID gate.
3. **`docs/GATES.md` under-documents the gate surface (R14-adjacent).** Its table
   omits the whole `model_oracle` and every live/frame test except three
   (`first_frame`, `first_ingame_frame`, native `headless_smoke`): missing
   `model_oracle`, `game_loop_live`, `camera_follow_live`, `hud_live`,
   `first_ingame_creatures`, `first_ingame_player`, `menu_text`, `menu_input`,
   `message_box`, `conversation`, `level_build`, `sound_ticker`. These all run
   under `cargo test --workspace` (part of `just check`), so they are executed —
   the gap is documentation/discoverability, not un-run gates. RECORDED.

## The four format oracles — independence + can-fail

Each oracle cross-checks the **strict transliteration** (`gothic-game-xlat`,
implementation #1) against the **independent reversed parser** (`gothic-formats`,
implementation #2) on real `_originals` blobs. To prove genuine independence *and*
that the oracle can go red, I perturbed **only the `gothic-formats` side** by one
unit, ran the oracle, and confirmed disagreement — then reversed.

| Oracle (test) | Perturbation (parser side only) | Result | Verdict |
| --- | --- | --- | --- |
| `.lng` (`lng_oracle`) | `lng.rs` slot start `offsets[i] + 2` → `+ 3` | RED — per-slot equality fails at `lng_oracle.rs:179` | SOLID / independent |
| `d`-pack (`dpack_oracle`) | `dpack.rs` tile value `(lo\|(hi<<8))` → `^ 0x01` | RED — tile grid differs at `dpack_oracle.rs:196` | SOLID / independent |
| `/i` sprite (`sprite_oracle`) | `pack.rs` `get()` returns `images[0].png` for every id | RED — extracted PNG length differs at `sprite_oracle.rs:147` | SOLID / independent |
| `.mdl` model (`model_oracle`) | `mdl.rs` `part_count()` → `wrapping_add(1)` | RED — stream count vs `part_count` at `model_oracle.rs:100` | SOLID / independent |

Because perturbing the parser makes the two sides **disagree**, they cannot be the
same code path — the agreement is meaningful, not tautological. Each oracle also
ships its own in-test negative controls that run green in the suite
(`lng_oracle_negative_control_rotation_breaks_agreement`,
`d_oracle_negative_control_distinct_maps_disagree`,
`d_oracle_negative_control_corrupt_header_desyncs`, `extracted_png_is_page_specific`,
`load_model_rejects_a_corrupt_magic`).

## Full gate / test ledger

### `just` gates and their can-fail proofs

| Gate | Asserts | Can-fail proof | Verdict |
| --- | --- | --- | --- |
| `originals-verify` | every `_originals` file hashes to a `builds.toml` payload/container; coverage complete; fails loud if `_originals` absent (`verify.py:85`) | `-canfail` self-test corrupts a nested payload byte → detected (ran: PASS) | SOLID |
| `classify` (via `classify-canfail`) | base==pl and base!=ru game-class shape-sets; fingerprints load-bearing | self-test perturbs `pl/c.class` one byte → base==pl breaks (ran: PASS) | SOLID |
| `catalog` (via `catalog-canfail`) | cross-build blob dedup keys on **content**, not name; ≥1 shared blob exists | self-test perturbs one carrier → carrier count drops by one (ran: PASS) | SOLID |
| `numeric-shape` | extractor finds a non-vacuous opcode set (≥400 methods, ≥1000 ops, ≥100 with ops); render deterministic | perturbed extractor to return `[]` → `_assert_non_vacuous` raised, exit 1 (ran: RED, reversed). `--check` step itself near-tautological in-sequence | SOLID (guard); WEAK `--check` sub-step |
| `numeric-shape-canfail` | a one-opcode swap is caught by the byte-identical compare | self-test (ran: PASS) | SOLID |
| `symbols` | every named member is a real `(obf,descriptor)` in the baseline bytecode; roles/confidences well-formed | `-canfail` injects a bogus descriptor → flagged (ran: PASS) | SOLID |
| `named-java-ast-check` | each body in the exact-set ratchet is the same parsed javac AST as fresh JADX of the hash-verified obfuscated body, modulo binding-consistent relabeling/import qualification; the exact identity set is two-sided | `named-java-ast-canfail` mutates an operator, mutates a call target, and removes a recorded exact body; all are rejected by the live validator (ran: PASS) | SOLID for 122/515 exact bodies; 393-body terminal burn-down remains explicit |
| `formats-corpus` (`corpus_acceptance.rs`) | every real blob of every kind parses + structural invariants (9 header sections, 17 groups, 5-byte records, non-empty grids); per-kind **minimum counts** guard vacuity (≥25 lng, ≥40 mdl, …); fails loud if `_originals` absent | parser perturbation (see oracle table) also reddens this; synthetic malformed-input unit tests per parser | SOLID |
| `content-test` (`import_corpus.rs`) | exact counts (sprite 158/256/159, palette 30, 8 models, lng slot counts) **and real decoded strings** (MAIN[0] EN/RU); content-hash identity; fails loud if absent | exact-count assertions (a count drift reddens) | SOLID |
| `xlat-test` | 27 behavioral unit tests, each with a negative control | in-crate controls | SOLID (parallel lane's crate; not re-perturbed) |
| `xlat-lng-oracle` / `dpack_oracle` / `sprite_oracle` / `model_oracle` | see oracle table | proven RED by one-sided perturbation | SOLID |
| `first-frame` | menu paint: white==0, bg>¼ & <full, ≥5 colours, highlight bar present, fg inside content rect | in-test blank-framebuffer control asserts the same checks fail on a blank frame | SOLID |
| `first-ingame-frame` | region-scoped painted-pixel count > ¼ of the map rect, white==0, ≥8 colours | in-test all-white (skipped) and all-black (clear-only) controls fail the assertions | SOLID |
| `native-smoke` (`headless_smoke.rs`) | live `main_loop_tick`: New Game reaches state 6, frame **changes** across ticks, player walks; real main-menu Quit drives state 4 + `app_destroy_requested` for the native loop; `--exit-after-frames` binary exits 0 (gated on `is_real_frame`, `main.rs:87`) | `a_frozen_ingame_host_neither_repaints_nor_walks` caused-by control; `a_blank_framebuffer_is_rejected`; the Quit test walks the actual menu rows before FIRE | SOLID |

### Integration tests run by `cargo test --workspace` (not individually `just`-wired)

| Test | Asserts / control | Verdict |
| --- | --- | --- |
| `game_loop_live.rs` | real `main_loop_tick`; New Game → state 6, entity table built, **player position changes**; creature test has an R3 no-tick control | SOLID; **WEAK** pause-frame sub-checks (F[3]==black, backed by `g.canvas.paused` at :297); weak `distinct>=3` frame sanity |
| `camera_follow_live.rs` | real `main_loop_tick`; player + camera advance, scroll `pixel_diff > W*H/4`; **still-run caused-by control**; guards `camera_x==0` | SOLID |
| `hud_live.rs` | real `render_frame`; HUD-on vs HUD-off differentials; health-bar RED colour scales with HP, `red_nohud==0` guards vanish | SOLID (render_frame, not the full tick; synthetic frame-139 fixture) |
| `first_ingame_creatures.rs` | white==0, ≥8 tile colours, entity delta `full_vs_tiles>500`; **proven-red grid-cleared control** (`skipped_vs_tiles==0`) | SOLID |
| `first_ingame_player.rs` | model loaded; character delta `>100`, localized `<½`; **two proven-red model-off controls** (`diff==0`) | SOLID (no explicit `require_unzip`, but still fails loud via `read_member` panic) |
| `menu_text.rs` | glyph ink > blank-label ink, ≥ glyph-count floors; word-wrap width invariant + **explicit wrong-width RED proof** | SOLID |
| `menu_input.rs` | exact selection index/highlight-band deltas; two dedicated negative-control tests (non-nav key; no-key ticks) | SOLID |
| `message_box.rs` | real `render_frame`; box-panel differential vs no-box world; body-glyph ink vs blanked control; ≥8 colours | SOLID |
| `conversation.rs` | real render + input path; script-block state, name id, glyph ink vs blanked control, `line2 != line1` advance | SOLID |
| `level_build.rs` | **byte-exact `dis.pos == placement_end`** vs independent dpack framing; creature/entity counts vs dpack; multiple `_negative_control` tests + per-test R3 no-tick/no-fire controls; self-documented avoidance of a vacuous occupancy check | SOLID (exemplary) |
| `sound_ticker.rs` | synthetic (no `_originals` by design); exact started/stopped track lists; every assertion R3-paired | SOLID |

### Python tool self-tests (`tools/tests/`, 24 tests)

Each "these agree / this is stable" claim is paired with a byte-perturbation
negative control (`test_fingerprint_reacts_to_a_single_byte`,
`test_base_equals_pl_is_falsifiable`, `test_dedup_is_falsifiable`,
`test_ldf_decoder_reacts_to_code_bytes`). All require `_originals` and fail loud
via `CorpusError`. **SOLID.** Minor note: `DeterminismTest` compares `f(x)` to
`f(x)` — a determinism-only check (cannot catch a wrong-but-stable output), which
is exactly its stated purpose, not a defect.

## What was fixed vs recorded

### Fixed (with demonstrated red), in safe scope

- **`apps/gothic-linux/tests/headless_smoke.rs` pause test was blank-tolerant.**
  Its only pause discriminator was `distinct <= 2`, which — because F[3]==black —
  a blank/black frame satisfies, with no state assertion behind it. Added
  `GameHost::paused()` (`apps/gothic-linux/src/host.rs`) and a before/after
  `host.paused()` state assertion (`!paused` before the key, `paused` after entry,
  `!paused` after resume). **Proven red:** swapping the pause key for a benign nav
  key made `assert!(host.paused())` fail at `headless_smoke.rs:159` ("the pause key
  did not enter pause mode"); reversed → green. fmt/clippy clean.

### Recorded for the orchestrator (out of my edit scope)

- **`transliteration/crates/gothic-game-xlat/tests/game_loop_live.rs`** (parallel
  lane's crate): the pause test's `f3_paused >= 99%` / `dc_paused <= 2` frame
  assertions (lines 304–311) are decorative given F[3]==black. The test is saved
  by `assert!(g.canvas.paused)` (line 297), so it is **WEAK, not vacuous**.
  *Suggested fix:* keep line 297; either drop the two frame-content asserts or
  replace them with a `pixel_diff(world_frame, paused_frame) > 0` differential
  (the paused frame must at least *differ* from the varied world frame), which is
  not blank-tolerant. Also `distinct_colors(&fb) >= 3` (lines 223/247/287) is a
  weak sanity floor; the real teeth are the state/entity/player-position asserts.
- **`Justfile` / `docs/GATES.md`** (orchestrator-owned): (a) `docs/GATES.md`'s
  ledger should add rows for `model_oracle` and the twelve live/frame tests listed
  above (R14 — every gate documented and its can-fail cited). (b) Consider dropping
  the redundant `--check` line from the `numeric-shape` recipe, or annotate that
  `_assert_non_vacuous` (not the byte-compare) is the load-bearing assertion in the
  regenerate-then-check sequence.

## Reproduction notes

- Oracle perturbations edited only `crates/gothic-formats/src/{lng,dpack,pack,mdl}.rs`,
  one line each, and were reversed to the exact original text.
- The numeric-shape perturbation edited `tools/java/validate_numeric_shape.py`
  (`_numeric_shape` → `return []`) and was reversed.
- The only surviving change on this branch is the `headless_smoke` fix above.
- No `_originals` file was read-mutated, moved, or deleted; no `git checkout` was
  used to revert.
