//! `b` (LevelLoadTask) — the one-shot `Runnable` that loads a map off the paint
//! thread (or runs one deferred canvas op) and reports 0→100 progress.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `b` (jadx `b.java`): `configure_map_load` (`a:(Lc;IIIZ)V`),
//! `configure_deferred_op` (`a:(Lc;I)V`), `run` (`run:()V`).
//!
//! R4 collapse: the `canvas` handle (`b.a: Lc;`) and the `load_lock` monitor
//! (`b.a: Ljava/lang/Object;`) are gone — `run()` reaches the peer sub-structs
//! through `Game`, and the `synchronized` block / `Thread.yield` / `System.gc`
//! are single-threaded no-ops (recorded deviations).

use crate::game::Game;
use crate::shell_sound;
use crate::stubs;
use gothic_jvm::{ishr, Clock};

/// `b.a:(Lc;IIIZ)V` — `configure_map_load`. Set the map/spawn fields, clear the
/// deferred op, and reset `PROGRESS_PERCENT` to 0.
pub fn configure_map_load(
    g: &mut Game,
    map_id: i32,
    spawn_x: i32,
    spawn_y: i32,
    use_saved_spawn: bool,
) {
    let t = &mut g.level_load_task;
    // this.a = canvas — collapsed into Game (R4).
    t.map_id = map_id; // this.e = n
    t.spawn_x = spawn_x; // this.b = n2
    t.spawn_y = spawn_y; // this.d = n3
    t.deferred_op = -1; // this.c = -1
    t.use_saved_spawn = use_saved_spawn; // this.a = bl
    t.progress_percent = 0; // a = 0
}

/// `b.a:(Lc;I)V` — `configure_deferred_op`. Set the deferred canvas op, clear the
/// map fields, and reset `PROGRESS_PERCENT`.
pub fn configure_deferred_op(g: &mut Game, deferred_op: i32) {
    let t = &mut g.level_load_task;
    // this.a = canvas — collapsed into Game (R4).
    t.deferred_op = deferred_op; // this.c = i
    t.map_id = -1; // this.e = -1
    t.spawn_x = -1; // this.b = -1
    t.spawn_y = -1; // this.d = -1
    t.use_saved_spawn = false; // this.a = false
    t.progress_percent = 0; // a = 0
}

/// `b.run:()V` — either the deferred canvas op, or: state 3, load the map (with
/// the saved-spawn fallback that unpacks `player_state[0]`), pick region-vs-combat
/// music, state 6; `PROGRESS_PERCENT = 100`.
///
/// Faithful control flow. Since increment 2 the music tail (`sound_state` /
/// `stop_all_sounds` / `request_sound`) is the real sound engine; the map-load
/// callees (`set_state`, `try_load_map`, `load_map` — the `c`/`a` classes)
/// remain stubs, so a full `run` still panics at the loader until they land.
/// `System.currentTimeMillis()` (reached via `request_sound`) routes through the
/// injected [`Clock`] (D9). The R8 site is the saved-spawn unpack (numeric shape
/// `[iand, i2s, iand, ishr, i2s]`).
pub fn run(g: &mut Game, clock: &dyn Clock) {
    if g.level_load_task.deferred_op > 0 {
        stubs::boot_engine(g, g.level_load_task.deferred_op); // this.a.i(this.c)
    } else {
        stubs::set_state(g, 3); // this.a.g(3)
                                // Thread.yield();  — single-threaded no-op.
                                // synchronized (load_lock) { — single-threaded no-op.
                                // System.gc();  — no-op.
        if g.level_load_task.use_saved_spawn {
            // short s  = (short)(c.w[0] & 0xFFFF);
            // short s2 = (short)((c.w[0] & 0xFFFF0000) >> 16);
            let s: i16 = (g.canvas.player_state[0] & 0xFFFF) as i16;
            let s2: i16 = ishr(g.canvas.player_state[0] & (0xFFFF0000u32 as i32), 16) as i16;
            let (map_id, spawn_x, spawn_y) = (
                g.level_load_task.map_id,
                g.level_load_task.spawn_x,
                g.level_load_task.spawn_y,
            );
            if !stubs::try_load_map(g, map_id, spawn_x, spawn_y) {
                // System.gc();  — no-op.
                stubs::load_map(g, 0, s as i32, s2 as i32); // a.c(0, s, s2)
            }
        } else {
            let (map_id, spawn_x, spawn_y) = (
                g.level_load_task.map_id,
                g.level_load_task.spawn_x,
                g.level_load_task.spawn_y,
            );
            stubs::load_map(g, map_id, spawn_x, spawn_y);
        }
        if g.canvas.active_enemy_count > 0 {
            if shell_sound::sound_state(g, 2) != 0 {
                shell_sound::stop_all_sounds(g);
                shell_sound::request_sound(g, 2, clock);
            }
        } else {
            let track = g.canvas.region_music_track;
            if shell_sound::sound_state(g, track) != 0 {
                shell_sound::stop_all_sounds(g);
                shell_sound::request_sound(g, track, clock);
            }
        }
        // } end synchronized
        stubs::set_state(g, 6); // this.a.g(6)
    }
    g.level_load_task.progress_percent = 100; // a = 100
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;

    #[test]
    fn configure_map_load_sets_fields_and_resets_progress() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.level_load_task.progress_percent = 55;
        configure_map_load(&mut g, 7, 100, 200, true);
        let t = &g.level_load_task;
        assert_eq!(t.map_id, 7);
        assert_eq!(t.spawn_x, 100);
        assert_eq!(t.spawn_y, 200);
        assert_eq!(t.deferred_op, -1);
        assert!(t.use_saved_spawn);
        assert_eq!(t.progress_percent, 0);
    }

    #[test]
    fn configure_deferred_op_clears_map_fields() {
        let mut g = Game::default();
        class_init_all(&mut g);
        configure_map_load(&mut g, 7, 1, 2, true); // dirty it first
        configure_deferred_op(&mut g, 3);
        let t = &g.level_load_task;
        assert_eq!(t.deferred_op, 3);
        assert_eq!(t.map_id, -1);
        assert_eq!(t.spawn_x, -1);
        assert_eq!(t.spawn_y, -1);
        assert!(!t.use_saved_spawn);
        assert_eq!(t.progress_percent, 0);
    }

    #[test]
    fn saved_spawn_unpack_widens_before_narrowing() {
        // Reproduce the R8 site directly: player_state[0] packs spawn_y<<16 | spawn_x.
        // Using a value whose high short is negative proves the arithmetic (not
        // logical) shift and the short narrowing.
        let packed: i32 = ((-3i32) << 16) | 0x1234; // y = -3, x = 0x1234
        let s: i16 = (packed & 0xFFFF) as i16;
        let s2: i16 = ishr(packed & (0xFFFF0000u32 as i32), 16) as i16;
        assert_eq!(s, 0x1234);
        assert_eq!(s2, -3);
    }
}
