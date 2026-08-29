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

**Divergences already surfaced** (see `docs/CROSSWALK_FINDINGS.md`, frame-oracle
section): **G-35** the main-menu list is drawn over the logo (Help obscured, not
missing — a `menu_layout` Y-origin divergence); **G-36** New Game skips the
opening narrative and enters the world directly. Both are OPEN (the divergent code
is in `gothic-game-xlat`, the transliteration lane's).

**Current suite:** 3 routes, 5 labels — 4 compared (ratcheted) + 1 declared
`port-unreachable` (G-36). Both sides stable across 2 passes.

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
