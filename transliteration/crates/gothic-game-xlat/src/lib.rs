//! `gothic-game-xlat` — the STRICT transliteration of Gothic 3: The Beginning
//! (J2ME), implementation #1.
//!
//! This crate exists to be **provably the same program** as the recovered Java —
//! the executable spec the idiomatic engine is validated against — NOT good Rust.
//! Do not refactor it. Every rule it follows is in `docs/TRANSLITERATION.md`:
//!
//! - **R4 (one owner):** every Java static across the five game classes lives on
//!   the single [`Game`] struct (grouped into per-class sub-structs); ported
//!   methods are FREE FUNCTIONS `fn f(g: &mut Game)`, never `impl` methods. The
//!   cross-linked Java singletons collapse into `Game`.
//! - **R8 (Java arithmetic):** `byte`/`short` widen to `i32` before arithmetic
//!   and narrow last; `wrapping_*`, `java_div`/`java_rem`, and the shift helpers
//!   from `gothic-jvm`; each method's opcode order is checked against
//!   `_reference/numeric-shapes.json`.
//! - **Preserved defects / exceptions:** faithful `try/catch` → `Result`;
//!   unguarded throws → panic.
//!
//! Ported through Phase 3 increment 2: the `Game` ownership backbone +
//! `<clinit>`s; classes `b`/`d` in full; the `HG` leaf primitives (random,
//! resource access, RMS/`ByteArray`-stream save serialization, `.lng`
//! localization); and the whole `HG` **MMAPI sound engine** ([`shell_sound`], on
//! the `gothic-me` `Player` state model, R9) — so `d.run` runs end-to-end. The
//! remaining stubs pull in the big `c` simulation and the `a` world loader (see
//! [`stubs`] and docs/PORT_PROGRESS.md).

pub mod background_ticker;
pub mod class_init;
pub mod game;
pub mod jio;
pub mod jrandom;
pub mod level_load_task;
pub mod rms;
pub mod shell_localization;
pub mod shell_random;
pub mod shell_resource;
pub mod shell_serialization;
pub mod shell_sound;
pub mod stubs;

pub use class_init::class_init_all;
pub use game::Game;
