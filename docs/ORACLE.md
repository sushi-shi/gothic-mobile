# Behavioral oracle strategy (decision #4 — RESOLVED)

R12: the differential oracle against the original is the primary correctness
gate for the transliteration. This records the approach and the decision.

## Resolution (2026-08-29) — the live java-me frame oracle is BUILT

Decision #4 is **resolved by approach 1** (external FreeJ2ME-Plus), reusing
stalker-mobile's `java-me-frames` harness the user directed gothic to adopt. The
two blockers the 2026-08-27 deferral named are gone: the transliteration now runs
a real frame loop (`GameHost`, boot→world), and JDK/Gradle/network are available.
Approach 2 (a hand-written headless MIDP host) is NOT pursued — it would be a
second device runtime, and an *independent* reimplementation (FreeJ2ME-Plus) is a
stronger second opinion than one we wrote.

**What runs.** `just java-me-frames` (heavy; not in `just check`):

1. `tools/transliteration/capture_java_me_reference.sh` clones FreeJ2ME-Plus at a
   pinned revision into git-ignored `_temp/`, applies the two determinism patches
   (`tools/transliteration/java-me/*.patch` — deterministic clock + input; the
   3D/M3G patches stalker needs do NOT apply to this pure-2D game), builds it with
   a non-headless JDK (probed for AWT font metrics), and drives the shared routes
   through a trimmed `HeadlessCapture` at the port's 240×320.
2. `tools/transliteration/capture_port_frames.sh` drives the SAME routes through
   `gothic-linux --script`/`--capture-dir` (a new mode over the existing headless
   `GameHost`), writing one RGB PNG per `shot`.
3. `tools/transliteration/compare_java_me_frames.py` pairs frames by label and
   compares **exactly** (pure 2D — no structural machinery). It is fail-closed on
   provenance (jar / route hashes / emulator patches must match the tree),
   checks per-side stability across 2 passes, writes diff-image panels, and
   ratchets `differing_pixels` per label in `java-me-frames/agreement.toml`. A run
   fails on any regression or unrecorded improvement. `--self-test` is the R3
   can-fail (green baseline, red on a perturbed frame); it is wired into
   `just check` as `java-me-frames-canfail`.

Nothing third-party or copied is committed (R1): the emulator source/jar and the
game jar live only in git-ignored paths, materialized by the capture script.

**Route/boot alignment.** `GameHost` boots straight to the main menu (state 5);
the real MIDlet shows an "Activate sound?" prompt + splash first. The one keystroke
that dismisses the prompt (SOFT1) *activates a row* on the port's menu, so the
emulator-only boot preamble is marked `port=skip` — the single declared boot-path
deviation. Every keystroke after the first shared `shot` drives both runtimes.

**Text is not byte-exact, by construction.** The game uses the LCDUI *system*
font, substituted differently by FreeJ2ME and the port, so any text-bearing frame
carries a stable nonzero pixel difference that is not itself a bug. The ratchet
records it; `differing_pixels = 0` (image/tile-only frames) is the clean state and
the goal.

**Divergences surfaced by the oracle** (see `docs/CROSSWALK_FINDINGS.md`, frame-oracle
section): **G-35** the main-menu list drawn over the logo (RESOLVED); **G-36** New
Game skipped the opening narrative (RESOLVED); **G-37** missing conversation
portraits because `load_sprite_frame` omitted retail's metadata-alias fallback
(RESOLVED); **G-38** a fresh in-game menu offered non-existent Load rows because
the two save-slot timestamp `<clinit>` sentinels were omitted (RESOLVED —
`class_init_c`).

**Current suite:** 8 routes, 18 labels, all compared (ratcheted); both sides stable
across 2 passes. The routes drive the game from boot through the main menu, New Game,
the multi-line opening cut-scene (`03-narrative`), a dialogue BRANCH (`04-dialogue-choice`,
the tutorial choice), into the WALKABLE world + the in-game system menu
(`05-ingame-menu`), the main-menu Help submenu (`06-help-menu`), and Settings
(`07-settings`). Conversation and full-screen-menu frames are static, so they
compare under wall-clock pacing; the port crosses time gates (the 500 ms conversation
grace) via a VirtualClock advanced by each command's ms budget. The live world's
per-frame animation (torch/idle) and the boot-divergent loop counter make in-world
frames with visible world content unstable on the free-running emulator, so those are
not yet captured pixel-exact (they would need whole-route deterministic frame-stepping
`fps` with aligned loop counters — a later increment); the static overlays reachable
in-world (the system menu, and via it save/settings) are the current in-world frontier.

### Coverage denominators (2026-08-31)

"All code paths have screenshot oracles" is not a measurable claim: loops, input
histories, save contents, and malformed resources make the path set unbounded. The
repository now reports separate, reproducible axes instead:

| Axis | Current coverage | What it proves |
| --- | ---: | --- |
| Original bytecode → Java/Rust semantic AST | **515/515 bodies; 240,425/240,425 selected nodes (100%)** | Every translated production body and selected operation is structurally accounted. |
| Original field identity → canonical Java/Rust owner | **428/428 mapped + 4/4 reviewed call-local erasures = 432/432 (100%)** | No canonical ghost field can duplicate an original field, and no original owner can disappear silently. |
| Exact original-vs-port frame checkpoints | **18/24 (75%)** | Pixel behavior for the finite, declared high-risk UI checkpoint set. |
| Executable regressions for reported high-risk surfaces | **15/15 (100%)** | Every reported quit/boot/quest/save/identity/model/HUD/audio/field-identity failure has a caused-by test today. |

`just oracle-coverage` validates those finite behavioral inventories and checks that
every route `shot` is represented. `just oracle-coverage-require-all` is the terminal
exact-frame gate and intentionally remains red for six declared checkpoints:
quest-journal text, fresh-session Continue, multi-NPC dialogue identity, multi-NPC
world models, a dynamic world frame, and controlled health/unarmed HUD. Each pending
pixel checkpoint has an executable semantic/integration substitute, so these are
specific differential-oracle gaps rather than untested regressions. The manifest is
[`transliteration/audits/oracle-coverage.toml`](../transliteration/audits/oracle-coverage.toml).

The raw-to-canonical *pure relabeling* check is a fourth, deliberately stricter source
trust axis: **122/515 (23.7%)** bodies currently satisfy it. This does not reduce the
100% semantic crosswalk coverage; it says 393 readable Java bodies contain reviewed
recovery/correction structure beyond a mechanically alpha-renamed JADX tree.

The 2026-08-31 G-37 fix was reviewed across a fresh two-pass capture. Seven
portrait-bearing labels improved with no regressions: `newgame-opening` and
`narrative-ghost` 4369→3171, `narrative-buthomar` 5505→4307,
`narrative-xardas` 3417→3257, and all three dialogue-choice labels by 160 pixels.
The remaining nonzero agreement is the recorded system-font/layout difference.

## Finding (2026-08-27)

No J2ME emulator is available in the environment: `freej2me`/`freej2me-plus`,
`microemulator`, `kemulator` are absent from nixpkgs and PATH. Only a JDK (17) is
present. So a frame-capture reference requires one of:

1. **External FreeJ2ME-Plus** — git-clone + gradle-build the emulator, script
   input, capture the framebuffer/state. Matches the stalker precedent
   (`java-me-frames`). Cost: an external build (network), and a pixel/state diff
   harness. Flaky to pin deterministically (timing, soundfont).
2. **A headless-JVM MIDP host we write** — a small Java (or Rust-via-classfile)
   MIDP/CLDC shim that loads the original baseline JAR, implements the exact API
   surface the game uses (`Graphics`, `DirectGraphics`, `Image`, `Font`, `Player`,
   `RecordStore`, `FullCanvas`, `DeviceControl`) over an offscreen ARGB buffer and
   a `VirtualClock`, drives scripted input, and dumps per-frame observable state.
   Full control, no external dependency, deterministic. Cost: it is effectively a
   second device runtime (parallels `gothic-me`), so it is real work.

## Decision (2026-08-27, SUPERSEDED by the 2026-08-29 resolution above)

**Defer the frame oracle.** It pays off only once the transliteration runs a
game loop (most of `c`), which is many Phase-3 increments away. Until then,
correctness is held by INDEPENDENT cross-checks that are genuine oracles at the
unit level:

- transliterated parsers vs `gothic-formats`' independent parsers on real corpus
  blobs (e.g. the `.lng` decoder agreement — two implementations, one truth);
- the R8 `numeric-shapes.json` authority (each method's arithmetic must match the
  bytecode opcode order);
- save/load round-trips and hand-computed numeric fixtures;
- adversarial review per `docs/TRANSLITERATION.md` ("find an input where this Rust
  differs from that Java").

## When the transliteration reaches a runnable frame

Prefer **approach 2** (the headless-JVM MIDP host) for determinism and
no-external-dependency, reusing the API-surface inventory in
`docs/DEVICE_RUNTIME.md`. Revisit with the user before committing the effort —
this is the one place a wrong choice is expensive.
