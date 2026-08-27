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
//! Ported this increment (Phase 3, increment 1): the `Game` ownership backbone +
//! `<clinit>`s; classes `b`/`d` in full; and the `HG` leaf primitives (random,
//! resource access, the RMS/`ByteArray`-stream save serialization, and the `.lng`
//! localization system). Callees that would pull in the big `c` simulation or the
//! MMAPI sound engine are recorded stubs (see [`stubs`] and docs/PORT_PROGRESS.md).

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
pub mod stubs;

pub use class_init::class_init_all;
pub use game::Game;
