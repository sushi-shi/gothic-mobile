//! `gothic-me` — the Java ME / Nokia UI device runtime the strict
//! transliteration targets, as idiomatic Rust whose observable behavior matches
//! the Java ME contract. **2D only** (no M3G). See `docs/DEVICE_RUNTIME.md` for
//! the full API surface the official game uses and the ownership model.
//!
//! Implemented so far:
//! - [`Image`] — the ARGB pixel buffer behind `lcdui.Image` (re-exported from the
//!   neutral `gothic-canvas` crate), with the [`image`] module's
//!   `createImage(byte[])` / `createImage(byte[], off, len)` PNG-decode factories;
//! - [`graphics::Graphics`] — `lcdui.Graphics` color/clip/translate/fillRect/
//!   drawLine/drawImage, plus `setFont` and `drawString` anchor positioning
//!   (glyph rasterization deferred — the game draws text from the atlas);
//! - [`font`] — `lcdui.Font` metrics (`getFont`/`getDefaultFont`, `stringWidth`/
//!   `charWidth`/`charsWidth`, `getHeight`/`getBaselinePosition`) with typed,
//!   reject-unknown face/style/size constants (R10);
//! - [`canvas`] — `FullCanvas`/`Display`/`Displayable` and the MIDP serialized
//!   paint/input queue (R9): the host feeds `key_pressed`/`key_released`/
//!   `request_repaint`, and an owed paint is dispatched before the next key;
//! - [`direct`] — the Nokia `DirectGraphics` typed vocabulary (formats and
//!   manipulations reject unknown values; blit semantics pinned against the
//!   reference before implementation);
//! - [`device`] — `DeviceControl` vibration as a host capability (emits ops,
//!   never a real device poke);
//! - [`media`] — the MMAPI `Player`/`Manager` state model the `HG` sound engine
//!   drives: lifecycle states, `setMediaTime`/`setLoopCount`/`start`/`stop`/
//!   `close`, emitting host operations rather than samples (single-channel
//!   state, R9).
//!
//! `drawString` paints glyphs from a built-in substitute face
//! ([`font_glyphs`]) — the device ROM font is unrecoverable, so it is a
//! deterministic 5×7 bitmap (the same placeholder discipline as the `Font`
//! metrics), not the device's exact pixels.
//!
//! Not yet modeled (pinned against the transliteration reference as it reaches
//! them): RMS `RecordStore`; DirectGraphics blit/manipulation pixel semantics;
//! and non-ASCII (Latin-1 / Cyrillic) glyph cells (skipped, never guessed, R11).

pub mod canvas;
pub mod device;
pub mod direct;
pub mod font;
pub mod font_glyphs;
pub mod graphics;
pub mod image;
pub mod media;

// The ARGB pixel buffer lives in the neutral `gothic-canvas` crate so the
// production content pipeline can share it without depending on this
// transliteration crate. `gothic-me` surfaces it as `lcdui.Image`.
pub use canvas::{Canvas, CanvasEvent, Display, Displayable, Key};
pub use device::{DeviceControl, HostDeviceOp};
pub use font::Font;
pub use gothic_canvas::{source_over, Argb, Image};
pub use graphics::Graphics;
pub use image::{create_image, create_image_region};
