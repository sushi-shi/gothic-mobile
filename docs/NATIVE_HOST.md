# Native host — `apps/gothic-linux`

A native desktop window that plays the strict transliteration. It is deliberately
thin: **all** game behaviour lives in `gothic-game-xlat` (the transliteration)
driven through the `gothic-me` device runtime; this crate only constructs the game
from a real `_originals` JAR, runs its frame loop, routes keyboard input through the
`gothic-me` serial paint/input queue (R9), and presents the resulting ARGB
framebuffer.

## Structure

```
apps/gothic-linux/
  src/
    host.rs    GameHost — the windowless game driver (unit-testable headless)
    jar.rs     in-process JAR member reader (the `zip` crate; no `unzip` subprocess)
    keymap.rs  winit KeyCode -> Nokia FullCanvas code
    shell.rs   the winit event loop + softbuffer CPU presenter (the ONLY windowing)
    frame.rs   framebuffer analysis shared by the CLI smoke and the R3 test
    main.rs    the CLI (windowed vs. headless)
    lib.rs     exposes the modules to the integration test
  tests/
    headless_smoke.rs   the R3 gate (drives GameHost with no display)
```

`GameHost` (in `host.rs`) carries **no** window, so it can be driven headless. The
`shell` module is the only code that touches `winit`/`softbuffer`.

## What actually runs (the port's current reach)

The strict transliteration is **not yet runtime-live end to end**: `c.run`'s
`main_loop_tick` tail and the state-6 `world_step` wrappers are `unimplemented!()`
boundaries (the deep `c` simulation is a later increment). So the host does **not**
call `main_loop_tick`. It drives the *ported* pieces the crate's own integration
tests drive — `paint_menu` / `render_frame` (the real paint entries),
`key_pressed`/`key_released`, and `process_input_actions` (`c.Y`) — exactly the
harness pattern of `tests/menu_input.rs` and `tests/first_ingame_frame.rs`.

Two scenes:

- **`menu`** (default) — the real main menu, live and **interactive**: the arrows
  move the highlight bar. Activating an item, or the pause key, reaches an unported
  subsystem (`engine_build`, `enter_pause`, …) and will panic on that boundary — a
  known limit of the current *port*, not of the host.
- **`ingame`** — a constructed-map **preview**: a real gameplay map (map 71) built
  from the packs and painted through the true state-6 entry (`c.f` / `render_frame`).
  The real "New Game" path (`engine_build`) is itself a boundary, so this scene
  stands in for it: the tile world renders, but the movement sim is not wired, so the
  preview takes no input.

## Running it

Windowed (needs a display):

```sh
cargo run -p gothic-linux -- --jar _originals/Gothic-3-The-Beginning_J2ME_EN_v10.jar
cargo run -p gothic-linux -- --scene ingame          # the map preview
cargo run -p gothic-linux -- --scale 4               # integer window scale (default 3)
```

`--jar` may be omitted when running inside the repo — the host walks up to
`_originals/` and picks the baseline EN v10 JAR. Content is read at runtime and the
host **fails loudly** if the JAR is absent (R1/R2); nothing binary is committed.

### Key map (`keymap.rs`)

| keyboard                              | Nokia key      | code    |
| ------------------------------------- | -------------- | ------- |
| Arrow Up / Down / Left / Right        | D-pad          | −1…−4   |
| Enter, Space, Numpad Enter, Numpad 5  | Fire / select  | −5      |
| F1 / F2                               | soft keys      | −6 / −7 |
| 0–9 (top row or numpad)               | number keys    | 48–57   |
| Numpad `*` / `[`                      | star `*`       | 42      |
| `]` / `\`                             | pound `#`      | 35      |
| Escape                                | quit the window | —      |

Codes outside this vocabulary are rejected by the device queue (R10); an unmapped
key is simply dropped. Input is delivered to `GameHost`, which services the owed
paint **before** routing the key (R9).

## The gate — headless loop smoke (R3)

`cargo test -p gothic-linux` runs `tests/headless_smoke.rs`, which constructs
`GameHost` from the real `_originals` game, runs N frames with **no display**, and
asserts the framebuffer is a real non-blank frame — several distinct colours, no
leftover unpainted white, not one flat fill — proven **red** against a blank
framebuffer, which fails the very same predicate. A separate check runs the
`--exit-after-frames` binary and asserts it exits cleanly (0).

The gate deliberately does **not** open a window (a `winit` window needs a display
the CI/agent lacks): it drives the windowless `GameHost` directly. The same headless
loop is available on the command line:

```sh
cargo run -p gothic-linux -- --exit-after-frames 8              # menu, exit 0/1
cargo run -p gothic-linux -- --scene ingame --exit-after-frames 4
```

Observed (baseline EN v10): the menu frame carries **42 distinct colours**, 0 white,
dominant fill 43416/76800 px; the map-71 preview carries **29 distinct colours**,
0 white (a small 6×6-tile room over the black clear). The red proof: skipping the
paint leaves the initial all-white framebuffer, which fails the predicate (verified
during development by temporarily neutering `GameHost::paint`).

### Wiring a `just` recipe (owned by the Justfile lane)

Add to the `Justfile` (kept out of this lane's edits):

```make
# Native host headless loop smoke (R3): drive GameHost from real _originals with
# no display, assert a real non-blank frame, exit 0.
native-smoke:
    cargo test -p gothic-linux --test headless_smoke
```

and a GATES.md row:

| Native host headless loop (R3) | `just native-smoke` | real pixel assertion (≥5 distinct colours, no unpainted white, not one flat fill); proven red on a blank framebuffer; `--exit-after-frames` binary exits 0; fails if `_originals` absent |
