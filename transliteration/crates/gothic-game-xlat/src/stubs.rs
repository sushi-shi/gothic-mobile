//! Recorded stubs: callees the ported `b`/`d` tasks reach that this increment
//! does NOT yet port because they pull in the big `c` simulation or the MMAPI
//! sound engine. Each is listed in docs/PORT_PROGRESS.md with status `stubbed`.
//!
//! Implementation #1: strict transliteration. These exist so the FAITHFUL control
//! flow of `b.run`/`d.run` can be transliterated now (with real branch structure
//! and the R8 numeric sites) while the leaves are ported bottom-up. They panic if
//! executed — `b.run`/`d.run` are therefore not exercised until their callees
//! land (a later Phase-3 increment).

use crate::game::Game;

macro_rules! not_ported {
    ($name:literal) => {
        unimplemented!(concat!(
            "stub: ",
            $name,
            " not ported this increment (pulls in the c simulation / MMAPI sound engine)"
        ))
    };
}

/// `c.g:(I)V` — `set_state`.
pub fn set_state(_g: &mut Game, _state: i32) {
    not_ported!("c.set_state")
}

/// `c.i:(I)V` — `boot_engine` (the deferred boot op).
pub fn boot_engine(_g: &mut Game, _op: i32) {
    not_ported!("c.boot_engine")
}

/// `a.a:(III)Z` — `try_load_map`.
pub fn try_load_map(_g: &mut Game, _map: i32, _x: i32, _y: i32) -> bool {
    not_ported!("a.try_load_map")
}

/// `a.c:(III)V` — `load_map`.
pub fn load_map(_g: &mut Game, _map: i32, _x: i32, _y: i32) {
    not_ported!("a.load_map")
}

/// `HG.b:(I)I` — `sound_state`.
pub fn sound_state(_g: &mut Game, _logical_id: i32) -> i32 {
    not_ported!("HG.sound_state")
}

/// `HG.k:()V` — `stop_all_sounds`.
pub fn stop_all_sounds(_g: &mut Game) {
    not_ported!("HG.stop_all_sounds")
}

/// `HG.m:(I)V` — `request_sound`.
pub fn request_sound(_g: &mut Game, _logical_id: i32) {
    not_ported!("HG.request_sound")
}

/// `HG.s:(I)V` — `stop_sound`.
pub fn stop_sound(_g: &mut Game, _logical_id: i32) {
    not_ported!("HG.stop_sound")
}

/// `HG.a:(I)Z` — `advance_sound_chain`.
pub fn advance_sound_chain(_g: &mut Game, _channel: i32) -> bool {
    not_ported!("HG.advance_sound_chain")
}

/// `HG.u:(I)V` — `play_or_defer_sound`.
pub fn play_or_defer_sound(_g: &mut Game, _logical_id: i32) {
    not_ported!("HG.play_or_defer_sound")
}

/// `HG.p:()V` — `pause_all_sounds`.
pub fn pause_all_sounds(_g: &mut Game) {
    not_ported!("HG.pause_all_sounds")
}

/// `HG.t:(I)V` — `stop_player`.
pub fn stop_player(_g: &mut Game, _channel: i32) {
    not_ported!("HG.stop_player")
}

/// `Thread.sleep(ms)` — a host capability (the loop cadence). Not modeled this
/// increment; a no-op stand-in so the ticker's control flow is faithful.
pub fn host_sleep_ms(_ms: i64) {
    // Intentionally empty: the transliterated cadence is a host concern.
}
