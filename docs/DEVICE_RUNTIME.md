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
  This is the hot path; model it over an ARGB framebuffer.
- `com.nokia.mid.ui.DirectGraphics` (36) + `DirectUtils.getDirectGraphics` (12)
  — Nokia extended drawing: `drawPixels`/`getPixels` with explicit pixel formats,
  `drawTriangle`, `fillPolygon`, manipulated-image draw (flips/rotations). Model
  the exact TYPE_* pixel formats the game passes; reject unknown formats (R10).
- `javax.microedition.lcdui.Image` (13) + `createImage` (7) — immutable and
  mutable images; `createImage(w,h)` (offscreen buffer), from bytes (PNG), and
  the region/transform createImage overloads.
- `javax.microedition.lcdui.Font` (10) + `getFont`/`getDefaultFont` — the system
  font. NOTE: game text is drawn from the BITMAP glyph atlas via the `.lng`
  glyph-index tables (R11), not from `Font.drawString`; `Font` is used for
  metrics/UI chrome. Confirm during transliteration.

## Canvas, display, input
- `com.nokia.mid.ui.FullCanvas` — the game canvas base (fullscreen, no soft-key
  labels). `c extends FullCanvas implements Runnable`.
- `Display.getDisplay`, `Displayable`, `Command`, `CommandListener` — lifecycle
  and command routing. Model the MIDP serialized paint/input queue here (R9):
  service owed repaints before routing key input; do not rely on a retained
  framebuffer.
- `com.nokia.mid.ui.DeviceControl.startVibra` (11) — vibration; a host capability
  (honest no-op / evdev on desktop, navigator.vibrate on web).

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
