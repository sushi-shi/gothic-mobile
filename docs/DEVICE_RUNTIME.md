# Device runtime spec (`gothic-me`)

The Java ME / Nokia UI API surface the **official** game actually uses, extracted
from the baseline bytecode (`handygames_en_v10`). `gothic-me` implements these as
idiomatic Rust whose *observable behavior* matches the Java ME contract; it is a
**2D** runtime (no M3G/JSR-184). Object references become handles into arenas
held by the runtime (R10), reproducing Java aliasing/null without `Rc<RefCell>`.

Usage counts (baseline) in parentheses.

## Graphics & rendering
- `javax.microedition.lcdui.Graphics` (75) — the core 2D API: clip, translate,
  `drawImage`, `drawRegion`, `fillRect`, `drawLine`, `setColor`, `drawString`.
  This is the hot path; model it over an ARGB framebuffer. **IMPLEMENTED**
  (`graphics.rs`): color/translate/clip (`setClip`/`clipRect` + the `getClipX/Y/
  Width/Height` accessors), `fillRect`, `drawLine`, `drawRect` (inclusive-edge
  `w+1 × h+1` outline), `drawImage` (anchor-resolved source-over blit), `setFont`,
  and `drawString` anchor positioning. The sprite blit clips to a frame rectangle
  then `drawImage`s the atlas page — the identity (`manipulation 0`) form of the
  Nokia `DirectGraphics.drawImage`. `drawRegion` and the DirectGraphics
  flip/rotate/scale blits stay reference-gated (D23).
- `com.nokia.mid.ui.DirectGraphics` (36) + `DirectUtils.getDirectGraphics` (12)
  — Nokia extended drawing: `drawPixels`/`getPixels` with explicit pixel formats,
  `drawTriangle`, `fillPolygon`, manipulated-image draw (flips/rotations). Model
  the exact TYPE_* pixel formats the game passes; reject unknown formats (R10).
- `javax.microedition.lcdui.Image` (13) + `createImage` (7) — immutable and
  mutable images; `createImage(w,h)` (offscreen buffer), from bytes (PNG), and
  the region/transform createImage overloads. **IMPLEMENTED**: `createImage(w,h)`
  (mutable, `gothic_canvas::Image::create_mutable`); `createImage(byte[])` and
  `createImage(byte[], off, len)` (`image.rs`, `create_image` /
  `create_image_region`) decode PNG to ARGB via `EXPAND | STRIP_16` exactly as the
  production `gothic-content` importer — the paletted/`tRNS` corpus shape — and
  reject malformed bytes / out-of-range regions as typed `IllegalArgument` /
  `ArrayIndexOutOfBounds` (R10), never a panic. The `Image`-to-`Image` region/
  transform overload (a sub-image with a Nokia flip/rotate) stays deferred with
  the DirectGraphics blit semantics. **The offscreen render-to-texture path is
  exercised (increment 19):** the in-world tile cache (`c.K`
  `alloc_camera_tile_buffer`) is a `createImage(w, h)` mutable Image; the tile
  renderer (`c.c`) paints into it through a transient `Graphics` created over it
  (Java's retained `getGraphics()`), and the world paint (`c.p`) blits it back
  onto the screen `Graphics` with the identity `drawImage(image, x, y, TOP|LEFT)`
  — no new API, just the existing mutable-Image / Graphics / `drawImage` surface.
- `javax.microedition.lcdui.Font` (10) + `getFont`/`getDefaultFont` — the system
  font. NOTE: the game draws all its text with `Graphics.drawString` over these
  system fonts (there is no `.lng` glyph-index atlas — the `.lng` files are plain
  string tables, see `docs/FORMATS.md`); the device-ROM glyph bitmaps are
  unrecoverable, so `Font` models the metrics and `font_glyphs.rs` supplies a
  substitute glyph face for `drawString` (R11). **IMPLEMENTED**
  (`font.rs`): `getDefaultFont`, `getFont(face, style, size)`, `stringWidth`,
  `charWidth`, `charsWidth`, `getHeight`, `getBaselinePosition`, with typed
  face/style/size constants that reject unknown values (R10). `HG.a()` builds a
  `Font[3]` from a `"f"` resource selecting `face ∈ {SYSTEM, MONOSPACE(32),
  PROPORTIONAL(64)}`, a `BOLD|ITALIC|UNDERLINED` style bitmask, and
  `size ∈ {MEDIUM(0), SMALL(8), LARGE(16)}`; `c`/`HG` then call `stringWidth`,
  `charWidth`, `charsWidth`, `getHeight`, and `Graphics.setFont`.
  - Metric VALUES are a documented placeholder: MIDP fixes the *relationships*
    (`stringWidth` = Σ `charWidth`; `getBaselinePosition` < `getHeight`) but the
    exact pixel advances are device-specific and unrecoverable from bytecode.
    The model uses a fixed per-`size` advance (a monospace metric) — it satisfies
    additivity exactly and is deterministic. The substitute glyph face renders at
    exactly this advance, so metrics and rendered glyphs stay consistent. Pin the
    advance/height/baseline table against the FreeJ2ME-Plus reference only if
    pixel-exact `Font`-drawn chrome ever needs validating (same discipline as
    DirectGraphics blit).
  - The per-font PACKED metrics `c.f: [I` (`font_metrics`, `[x_off, y_off,
    line_height]` per font in bytes 0/1/2) are no longer a hand-picked constant:
    the ported builder `HG.d` (`build_font_metrics`, increment 27) MEASURES them
    by rendering the probe `"(Fg)"` with each font over the palette and scanning
    the glyph bounding box — the same code path the original ran. Because the
    builder and `drawString` share the substitute face, the measured offsets make
    the region-text draw self-consistent: the substitute ink is drawn TOP-anchored
    at the pen, and the measured `y_off` vertically centres that ink inside the
    line height (the interaction the inc-26 TOP-anchored placement is aligned to).
    The host/native and the text/HUD tests now call `build_font_metrics` in place
    of the former `[0, 0, 12 << 16]` placeholder injection.
  - `Graphics.setFont`/`Graphics.drawString`: **IMPLEMENTED** (`graphics.rs`) —
    `setFont`, the drawString anchor positioning, AND glyph painting from the
    built-in substitute face (`font_glyphs.rs`, increment 26). The face is a
    deterministic 5×7 bitmap for printable ASCII (`0x20..=0x7E`); the char→glyph
    map **refuses** any other code point (Latin-1 / Cyrillic accents skip their
    cell — no guessed pixels, R11), and every char advances by `charWidth` so the
    pen matches `stringWidth`. Text now paints instead of only positioning. The
    device's exact glyph pixels remain a documented substitute (same discipline
    as the metric placeholder); non-ASCII glyph cells are a recorded text
    boundary.

## Canvas, display, input
**IMPLEMENTED** (`canvas.rs`).
- `com.nokia.mid.ui.FullCanvas` — the game canvas base (fullscreen, no soft-key
  labels). `c extends FullCanvas implements Runnable`. Modeled as [`Canvas`]:
  `getWidth`/`getHeight` (read into `aC`/`l` in `c`'s constructor),
  `showNotify`/`hideNotify`, and the serial queue below.
- Key codes (closed set, R10) — from `c.keyPressed`'s switch: `KEY_UP`=-1,
  `KEY_DOWN`=-2, `KEY_LEFT`=-3, `KEY_RIGHT`=-4, fire/select=-5, `KEY_SOFTKEY1`=-6,
  `KEY_SOFTKEY2`=-7, plus the ASCII `'0'..'9'` (48–57), `'#'` (35), `'*'` (42);
  `KEY_SEND`/-10, `KEY_END`/-11 resolve too though the game ignores them.
  `key_pressed`/`key_released` reject any other code. The game is event-driven —
  it does NOT call `getKeyStates`/`getGameAction`.
- `Display.getDisplay(midlet).setCurrent(canvas)` (used by `HG`) — modeled as
  [`Display`]: `set_current` shows the canvas (`showNotify` + an initial owed
  paint) so the first serviced event is the paint. `Displayable` is the base
  trait ([`Canvas`] is the sole implementor). `Command`/`CommandListener` are not
  reached by `c` (a `FullCanvas` has no soft-key commands).
- **The MIDP serialized paint/input queue (R9).** A `Canvas` has a single serial
  event queue. The host feeds `key_pressed(code)` / `key_released(code)` /
  `request_repaint()` and pulls `poll_event()`. Repaints coalesce to one owed
  paint (`repaint()` is idempotent). **`poll_event()` returns an owed
  `CanvasEvent::Paint` BEFORE any queued key** — an owed repaint is serviced
  before the next key is routed, so a host can never deliver a key ahead of the
  pending paint (the #1 J2ME-port bug). `service_repaints()` consumes the owed
  paint synchronously (the game's run loop does `repaint(); serviceRepaints();`).
  Nothing retains a framebuffer between paints — every `Paint` must fully redraw.
- `com.nokia.mid.ui.DeviceControl.startVibra` (11) — vibration. **IMPLEMENTED**
  (`device.rs`): `startVibra(freq, duration_ms)` / `stopVibra` as a host
  capability that emits `HostDeviceOp`s (like `media`), never a real device poke;
  rejects `freq ∉ 0..=100` / negative duration (R10). The game calls
  `startVibra(50, 500)` (and one `1000`).

## Audio (MMAPI)
- `javax.microedition.media.Player` (8) + `Manager.createPlayer` +
  `PlayerListener` — MMAPI playback of the `.mid` tracks. Model the SINGLE
  CHANNEL as state (R9): a `play()` that opens with `stop()`+`setMediaTime(0)`
  rewinds; reproduce that as buffer-replacement, not a process kill. Decode
  in-process; verify by samples reaching the graph, never a "ready" label.

## Persistence (RMS)
- `javax.microedition.rms.RecordStore` (6) + `openRecordStore` /
  `deleteRecordStore` / `RecordStoreNotFoundException` — the save system. `HG`
  serializes game state through `DataOutputStream`/`ByteArrayOutputStream` into
  named record stores. The modern engine will NOT keep RMS compatibility, but the
  transliteration reproduces it exactly.

## MIDlet
- `javax.microedition.midlet.MIDlet` — `HG` is the MIDlet: `startApp` / `pauseApp`
  / `destroyApp`, `CommandListener`, `PlayerListener`. Owns the language tables
  (`{MAIN, DIALOGUE_INITRIA, DIALOGUE_KHORINIS, DIALOGUE_MISC, QUESTS}` — the
  `.lng` families) and a special-glyph char array (bitmap-font punctuation).

## Ownership
Java statics on `HG`, `c`, and `a` become fields on one `Game` struct (R4);
methods become free functions `fn f(g: &mut Game)`. `c` alone has ~519 static
fields and ~306 methods — the bulk of the transliteration surface.
