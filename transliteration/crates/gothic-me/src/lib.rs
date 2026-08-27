//! `gothic-me` — the Java ME / Nokia UI device runtime the strict
//! transliteration targets, as idiomatic Rust whose observable behavior matches
//! the Java ME contract. **2D only** (no M3G). See `docs/DEVICE_RUNTIME.md` for
//! the full API surface the official game uses and the ownership model.
//!
//! Implemented so far (the certain, unambiguous render core):
//! - [`Image`] — the ARGB pixel buffer behind `lcdui.Image` (re-exported from the
//!   neutral `gothic-canvas` crate);
//! - [`graphics::Graphics`] — `lcdui.Graphics` color/clip/translate/fillRect/
//!   drawLine/drawImage;
//! - [`direct`] — the Nokia `DirectGraphics` typed vocabulary (formats and
//!   manipulations reject unknown values; blit semantics pinned against the
//!   reference before implementation);
//! - [`media`] — the MMAPI `Player`/`Manager` state model the `HG` sound engine
//!   drives: lifecycle states, `setMediaTime`/`setLoopCount`/`start`/`stop`/
//!   `close`, emitting host operations rather than samples (single-channel
//!   state, R9).
//!
//! Not yet modeled (pinned against the transliteration reference as it reaches
//! them): `Font` metrics, RMS `RecordStore`, `FullCanvas`/`Display` and the MIDP
//! serialized paint/input queue (R9), and `DeviceControl` vibration (a host
//! capability).

pub mod direct;
pub mod graphics;
pub mod media;

// The ARGB pixel buffer lives in the neutral `gothic-canvas` crate so the
// production content pipeline can share it without depending on this
// transliteration crate. `gothic-me` surfaces it as `lcdui.Image`.
pub use gothic_canvas::{source_over, Argb, Image};
pub use graphics::Graphics;
