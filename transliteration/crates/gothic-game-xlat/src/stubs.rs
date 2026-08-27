//! Recorded host capabilities the ported tasks reach that are not game logic.
//!
//! Implementation #1: strict transliteration. Increment 2 retired the whole MMAPI
//! sound engine, increment 3 the `a` world-loader stubs (`set_state`, `load_map`,
//! `try_load_map`), and increment 4 the `boot_engine` stub (now
//! [`crate::canvas::boot_engine`], transliterated up to its menu/engine-build
//! boundary). What remains here is the single host capability the ticker uses.

/// `Thread.sleep(ms)` — a host capability (the loop cadence). Not modeled this
/// increment; a no-op stand-in so the ticker's control flow is faithful (D10).
pub fn host_sleep_ms(_ms: i64) {
    // Intentionally empty: the transliterated cadence is a host concern.
}
