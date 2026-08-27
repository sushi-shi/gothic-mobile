# Behavioral oracle strategy (open decision #4)

R12: the differential oracle against the original is the primary correctness
gate for the transliteration. This records the approach and the current decision.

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

## Decision (current)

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
