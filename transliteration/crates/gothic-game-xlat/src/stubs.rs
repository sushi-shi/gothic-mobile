//! Recorded stubs: callees the ported `b`/`d` tasks reach that a later increment
//! ports because they pull in the big `c` simulation or the `a` world loader.
//! Each is listed in docs/PORT_PROGRESS.md with status `stubbed`.
//!
//! Implementation #1: strict transliteration. These exist so the FAITHFUL control
//! flow of `b.run`/`d.run` can be transliterated (with real branch structure and
//! the R8 numeric sites) while the leaves are ported bottom-up. They panic if
//! executed.
//!
//! Increment 2 retired the whole MMAPI sound engine (now in
//! [`crate::shell_sound`]), so `d.run` runs end-to-end and `b.run`'s music tail
//! is backed by the real methods.
//!
//! Increment 3 retired the `a` world-loader stubs: `set_state` is ported in
//! [`crate::canvas`], and `load_map`/`try_load_map` in [`crate::world`] (their
//! deep `c`-simulation callees are recorded boundaries there). What remains here
//! is `boot_engine` (the deferred boot op, reached only by `b.run`'s
//! `deferred_op` branch) and the host sleep capability.

use crate::game::Game;

macro_rules! not_ported {
    ($name:literal) => {
        unimplemented!(concat!(
            "stub: ",
            $name,
            " not ported this increment (pulls in the c simulation / a world loader)"
        ))
    };
}

/// `c.i:(I)V` — `boot_engine` (the deferred boot op). Reached only when
/// `b.run` runs `deferred_op` > 0; the c engine boot is increment 4+.
pub fn boot_engine(_g: &mut Game, _op: i32) {
    not_ported!("c.boot_engine")
}

/// `Thread.sleep(ms)` — a host capability (the loop cadence). Not modeled this
/// increment; a no-op stand-in so the ticker's control flow is faithful.
pub fn host_sleep_ms(_ms: i64) {
    // Intentionally empty: the transliterated cadence is a host concern.
}
