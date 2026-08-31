# Native host — `apps/gothic-linux`

A native desktop window that plays the strict transliteration. It is deliberately
thin: **all** game behaviour lives in `gothic-game-xlat` (the transliteration)
driven through the `gothic-me` device runtime; this crate only constructs the game
from a real `_originals` JAR, drives its frame loop through the single entry
`main_loop_tick`, routes keyboard input through the `gothic-me` serial paint/input
queue (R9), and presents the resulting ARGB framebuffer.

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

## What actually runs — the loop is now LIVE

The strict transliteration's game loop is runtime-live end to end. The host drives
the game through **one** entry each frame:

```rust
main_loop_tick(game, gfx, clock)   // c.run, one iteration
```

which runs a full frame: it pumps the spawned level-load task, services the input
controller (`c.Y` `process_input_actions`), steps the in-world sim (`c.ag` →
`world_step`: the trigger scripts, the creature AI `c.w`, the player move `c.Z`, and
the camera/projectile/particle/spell drivers), flushes a deferred sound, and paints
the composed canvas frame (`c.paint` → `world_paint::paint`, the world under any
HUD/menu overlay). The host adds only the loop-wrapper concerns the transliteration
leaves to it (canvas.rs, D40): the per-tick `frame_counter` advance (`c.y`, the
animation clock — `y = (y + 1) % 100000`) and the R9 serial key delivery, plus an
injected `Clock` (a `WallClock` for the window, a `VirtualClock` for the smoke) that
threads `System.currentTimeMillis()` into the sound flush and the load task's music
tail.

Two scenes:

- **`menu`** (default) — the real main menu (state 5), booted with the overlay flag
  and driven by the loop: the arrows move the highlight bar and every frame paints
  through the same `c.paint`. Activating a *non-New-Game* item (settings, a save
  slot, pause) reaches an unported subsystem and hits a recorded boundary — a limit
  of the current *port*, not of the host.
- **`ingame`** — a **live New Game**. The host boots to the menu, then drives the
  real New Game selection through the input controller (FIRE on the default Play row
  → `menu_action` 31 → 1), pumps the level-load over the real `d` map pack, and
  enters the playable start map (13). From there every `GameHost::tick` runs
  `main_loop_tick`, so a **held movement key WALKS the player** and the world
  advances and repaints live.

### Boundaries the host avoids

The common walk/fight path is fully live. These still reach a deep-`c` increment and
are **not** on the host's path:

- the **pause** overlay (`c.n`), the **quick-menu** / **inventory** / **container**
  / **dialogue** screens, and the **save/load** slots — activating them (the pause
  key, a menu item beyond New Game) hits a recorded `menu_action` / paint boundary;
- the **trigger-script interpreter** (`c.g`) — reached only once a map trigger fires
  (an armed active-script slot). The New Game start map arms none on the common path.

So the host keeps the in-game scene on the walk/fight path. The old caveat — "the
loop tail is `unimplemented!()`, so the host drives the ported pieces piecemeal and
activating New Game panics" — is **resolved** for the common path: New Game, walking,
and the creature sim all run live through `main_loop_tick`.

## Running it

Windowed (needs a display):

```sh
cargo run -p gothic-linux -- --jar _originals/Gothic-3-The-Beginning_J2ME_EN_v10.jar
cargo run -p gothic-linux -- --scene ingame          # a live New Game — walk with the arrows
cargo run -p gothic-linux -- --scale 4               # integer window scale (default 3)
```

`--jar` may be omitted when running inside the repo — the host walks up to
`_originals/` and picks the baseline EN v10 JAR. Content is read at runtime and the
host **fails loudly** if the JAR is absent (R1/R2); nothing binary is committed.

### Key map (`keymap.rs`)

| keyboard                              | Nokia key      | code    |
| ------------------------------------- | -------------- | ------- |
| Arrow Up / Down / Left / Right        | D-pad          | −1…−4   |
| **W / S / A / D**                     | D-pad (move)   | −1/−2/−3/−4 |
| Enter, Space, Numpad Enter, Numpad 5  | Fire / select  | −5      |
| **X**                                 | Fire / select  | −5      |
| F1 / F2                               | soft keys      | −6 / −7 |
| **Q / E**                             | soft keys      | −6 / −7 |
| **R / F**                             | star `*` / pound `#` | 42 / 35 |
| 0–9 (top row or numpad)               | number keys    | 48–57   |
| Numpad `*` / `[`                      | star `*`       | 42      |
| `]` / `\`                             | pound `#`      | 35      |
| Escape                                | quit the window | —      |

The **W/A/S/D + Q/E/X/F/R** cluster mirrors stalker-mobile's keymap (one left hand:
move on WASD, soft keys on Q/E, fire on X, the `*`/`#` quickslot keys on R/F) so the
two ports feel the same. It is purely additive — it maps to the exact Nokia codes the
phone sent, so the game is driven identically whether you use it or the arrow keys.

Codes outside this vocabulary are rejected by the device queue (R10); an unmapped
key is dropped. The shell delivers one `keyPressed` on the physical press and one
`keyReleased` on the physical release (OS auto-repeat is filtered), so a **held**
direction key stays "down" in the game across frames and the per-frame
`main_loop_tick` walks the player until it is released — in-world, an arrow key held
down walks the character. Input is delivered to `GameHost`, which services any owed
paint **before** routing the key (R9).

## The gate — headless LIVE-loop smoke (R3)

`cargo test -p gothic-linux` (also `just native-smoke`) runs
`tests/headless_smoke.rs`, which drives the windowless `GameHost` through
`main_loop_tick` with **no display** and asserts the loop is genuinely live:

- the **menu** boots to a real, interactive, non-blank frame and stays real while
  DOWN/UP route through the R9 serial queue;
- a **New Game** reaches the in-world state through the loop, paints a real world,
  and — with a movement key HELD — the world **advances across frames** (the painted
  frame changes AND the player's world-X moves) with no panic;
- the real main-menu **Quit** row drives `menu_action(2)` to retail state 4,
  raises `app_destroy_requested`, and the native redraw loop consumes that signal
  with `event_loop.exit()` (G-182);
- the `--exit-after-frames` binary runs the headless loop for both `--scene menu`
  and `--scene ingame` and exits **0**.

Proven **red**:

- a *frozen* in-game host (constructed, never driven) neither repaints nor walks —
  the exact predicate the live test asserts is false without the loop (R3 caused-by
  control), and neutering the drive turns the live gate red;
- a blank all-white framebuffer fails the same `is_real_frame` predicate the live
  frame passes.

The gate deliberately does **not** open a window (a `winit` window needs a display
the CI/agent lacks): it drives the windowless `GameHost` directly. The same headless
loop is available on the command line:

```sh
cargo run -p gothic-linux -- --exit-after-frames 12              # menu, exit 0/1
cargo run -p gothic-linux -- --scene ingame --exit-after-frames 12   # live New Game walk
```

Observed (baseline EN v10, 12 frames): the menu frame carries **42 distinct
colours**, 0 white, dominant fill 43416/76800 px; the live New Game map-13 frame
carries **155 distinct colours**, 0 white, dominant 70499/76800 px, and the painted
frame changes across frames while the player's world-X advances by ~9000 fixed-point
over a held-right walk. The red proof: freezing the loop (no `main_loop_tick`) leaves
New Game unable to reach the world and turns the gate red.

### The `just` recipe (owned by the Justfile lane)

```make
# The native host headless loop: drive GameHost from real _originals with no
# display, assert a real non-blank frame + clean exit. Fails on a blank frame (R3).
native-smoke:
    cargo test -p gothic-linux --test headless_smoke
```

and the GATES.md row:

| Native host headless loop (R3) | `just native-smoke` | live-loop pixel assertion (New Game reaches in-world, the frame is real and CHANGES across frames, the player walks); proven red on a frozen loop and a blank framebuffer; `--exit-after-frames` binary exits 0 (menu + ingame); fails if `_originals` absent |
