# Gates and the can-fail discipline (R3)

A gate that never fails is indistinguishable from a gate that always passes.
The single most recurring failure in the sibling `stalker-mobile` project was
gates that were green for weeks while asserting nothing. This project adopts one
house rule from commit 1:

> **No gate is trusted until it has been shown to go red on an injected defect.**

## Rules

1. **Every gate ships with a can-fail proof.** Either a `--self-test` mode (see
   `tools/originals/verify.py`) or an in-test negative control that perturbs the
   input by one unit and confirms the assertion fails. Wire it into `just` as
   `<gate>-canfail` where practical.
2. **Ban the four vacuous shapes:**
   - comparing against a quantity the tool never returns (e.g. `magick compare
     -metric AE` prints a channel-error sum, not a pixel count; scientific
     notation read by an int parser becomes `3`);
   - an assertion whose subject can vanish while it still holds;
   - a skip / self-skip that reads as a pass (no test may go green on a clean
     checkout because a resource is absent);
   - a ratio of a set against itself.
3. **Build the quantity you assert on.** For image comparisons, threshold to a
   0/1 mask and count differing pixels yourself; never parse an image tool's
   stdout numerically.
4. **Assert content, not proxies.** Distinct-color counts, differing-pixel
   counts, byte equality, sample counts reaching the audio graph — never file
   size, PNG length, or a "ready" label.
5. **Tooling hygiene.** `--strict` + a row count on checksum verification;
   `forbidOnly` in any browser runner; a numeric floor on any external-tool
   parser; isolate test servers/ports per worktree.
6. **Retired/ignored tests** carry an honest header (why + what covers it now),
   are counted by any coverage ledger, and run by named target — never bare
   `--ignored`.

## Current gates

| Gate | Command | Can-fail proof |
| --- | --- | --- |
| Originals provenance | `just originals-verify` | `just originals-verify-canfail` |
| Java classification | `just classify` | `just classify-canfail` |
| Resource catalog | `just catalog` | `just catalog-canfail` |
| Corpus tool tests | `python3 -m unittest discover -s tools/tests` | 24 tests, each paired with a negative control |
| Resource format parsers | `cargo test -p gothic-formats` | synthetic malformed-input tests, each perturbed to red (incl. `d`-pack tile encoding/plane-dims/trailing, `.mdl` body magic/negative-count/trailing, `a`-pack negative-length/trailing) |
| Format corpus acceptance | `just formats-corpus` | fails if `_originals` absent; perturbed terminator went red at offset 122103; `d`-map floor `>= 100000` went red (144 maps), `.mdl` part-count and `a`-pack `%11` invariants went red on perturbation |
| Content import | `just content-test` | synthetic malformed-input tests perturbed to red; corpus test red on baseline sprite count 158→159; fails if `_originals` absent |
| Numeric-shape authority (R8) | `just numeric-shape` | `just numeric-shape-canfail` |
| Symbols ledger integrity (R10/R14) | `just symbols` | `just symbols-canfail` |
| Transliteration unit/behavioral | `just xlat-test` | 27 unit tests, each with a negative control (RMS `-2` perturbation, RNG reference vectors, `null_3` guard, task-state) |
| `.lng` decoder oracle (R1/R3) | `just xlat-lng-oracle` | in-test rotation control (`lng_oracle_negative_control_rotation_breaks_agreement`); proven red by a one-unit offset perturbation during dev |
| `d`-pack loader oracle | `cargo test -p gothic-game-xlat --test dpack_oracle` | transliterated `a`-loader vs `gothic-formats::dpack`; distinct-map + header-count controls proven red |
| Sprite `/i` seek oracle | `cargo test -p gothic-game-xlat --test sprite_oracle` | stateful seek vs `gothic-formats::pack::ImagePack`, byte-identical PNGs; perturbation red |
| First rendered frame (menu) | `just first-frame` | real pixel assertion (distinct colours, fg vs bg); proven red on a blank framebuffer; fails if `_originals` absent |
| First in-game frame | `just first-ingame-frame` | New Game → world → paint; 23 distinct colours / ~53% painted; proven red on all-white (skipped) and all-black (clear-only) controls; fails if `_originals` absent |
| Native host headless loop | `just native-smoke` | drives `GameHost` from real `_originals` (no display) → menu/live-world frames, movement advances, and the real Quit row raises the native exit request/state 4; proven red on frozen/blank controls; `--exit-after-frames` exits 0; fails if `_originals` absent |

| Sprite `/i` seek oracle | `cargo test -p gothic-game-xlat --test sprite_oracle` | perturb `gothic-formats::pack::ImagePack` → red (independent side) |
| `.mdl` model oracle | `cargo test -p gothic-game-xlat --test model_oracle` | perturb `gothic-formats::mdl` `part_count` → red (independent side) |
| Retail NPC model-binding corpus | `cargo test -p gothic-game-xlat --test level_build every_retail_npc_descriptor_binds_its_own_in_world_model_slot` | each of 193 placement outputs must equal its independently derived descriptor slot; fixed 193-placement / 48-identity / 6-slot denominators reject a missing or collapse-to-one corpus |
| Finite reported-behavior inventory | `just oracle-coverage` | `just oracle-coverage-canfail` removes a route shot and a substitute regression; both must go red |
| Canonical named-Java typecheck | `just java-typecheck` | javac fails on any ill-formed canonical source (compiler as gate) |
| Named/obfuscated Java AST identity | `just named-java-ast-check` | `just named-java-ast-canfail` injects an operator change and a wrong call target into live AST evidence, then removes one exact-body claim; all three go red. Two-sided set ratchet is 122/515 exact; `just named-java-ast-require-all` remains intentionally red over the 393-body burn-down. |
| AST-crosswalk method audit | `just port-method-audit-check` | `just port-method-audit-canfail` — five manifest perturbations red on the live validator, plus one-operator Rust and canonical-Java source drifts breaking their locked digests; findings log: `docs/CROSSWALK_FINDINGS.md` |
| Live gameplay/render gates | `cargo test --workspace` (`game_loop_live`, `camera_follow_live`, `hud_live`, `first_ingame_creatures`/`_player`, `menu_text`, `menu_input`, `message_box`, `conversation`, `level_build`, `sound_ticker`) | each ships its own perturbation/caused-by control; all drive the real `main_loop_tick`/paint path; audited SOLID (see GATE_AUDIT.md) |

New gates append a row here and a can-fail proof beside them. The whole gate/oracle
surface was adversarially audited 2026-08-28 (27 SOLID, 0 vacuous, 0 tautological;
the four two-implementation oracles proven genuinely independent) — see
`docs/GATE_AUDIT.md`.
