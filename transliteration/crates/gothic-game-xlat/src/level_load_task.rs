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

use crate::canvas;
use crate::game::Game;
use crate::shell_sound;
use crate::world;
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
    g.canvas.load_task_constructed = true; // the `new b()` site: c.a is non-null (R4 host marker)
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
    g.canvas.load_task_constructed = true; // the `new b()` site: c.a is non-null (R4 host marker)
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
/// Faithful control flow. Since increment 3 `set_state` ([`canvas::set_state`])
/// and the map-load entries `try_load_map`/`load_map` ([`world`]) are ported, so
/// a full `run` executes end-to-end along the load path (states 3 and 6 have no
/// dispatch case; `load_map`'s guard returns before its `c`-simulation tail). The
/// music tail (`sound_state` / `stop_all_sounds` / `request_sound`) has been the
/// real sound engine since increment 2. `boot_engine` (the `deferred_op` branch)
/// is ported ([`canvas::boot_engine`]); it runs its language/version prefix then
/// reaches the menu/engine-build boundary. The deep `c`/generator callees remain
/// recorded boundaries.
/// `System.currentTimeMillis()` (reached via `request_sound`) routes through the
/// injected [`Clock`] (D9). The R8 site is the saved-spawn unpack (numeric shape
/// `[iand, i2s, iand, ishr, i2s]`).
pub fn run(g: &mut Game, clock: &dyn Clock) {
    if g.level_load_task.deferred_op > 0 {
        canvas::boot_engine(g, g.level_load_task.deferred_op); // this.a.i(this.c)
    } else {
        canvas::set_state(g, 3, clock); // this.a.g(3)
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
            if !crate::worldgen::try_load_map(g, map_id, spawn_x, spawn_y, clock) {
                // System.gc();  — no-op.
                world::load_map(g, 0, s as i32, s2 as i32, clock); // a.c(0, s, s2)
            }
        } else {
            let (map_id, spawn_x, spawn_y) = (
                g.level_load_task.map_id,
                g.level_load_task.spawn_x,
                g.level_load_task.spawn_y,
            );
            world::load_map(g, map_id, spawn_x, spawn_y, clock);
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
        canvas::set_state(g, 6, clock); // this.a.g(6)
    }
    g.level_load_task.progress_percent = 100; // a = 100
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;
    use crate::shell_sound::init_audio;
    use gothic_jvm::VirtualClock;

    /// A full `b.run` down the load path executes end-to-end: `set_state(3)`, the
    /// map load (`load_map`'s guard returns), the real sound-engine music tail, and
    /// `set_state(6)` — none of which panic now that the `a`/`c` loader stubs are
    /// retired. Proof the load path is wired, not bypassed.
    #[test]
    fn full_run_executes_the_load_path_end_to_end() {
        let clock = VirtualClock::new(0);
        let mut g = Game::default();
        class_init_all(&mut g);
        // Audio present so the music tail drives the real engine.
        g.shell
            .resources
            .insert("/20.mid".to_string(), vec![0i8; 4]);
        init_audio(&mut g);
        // Player record present; slot-12 low short 0 <= 0 makes load_map's guard
        // return before its c-simulation tail.
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.active_enemy_count = 0; // take the region-music branch
        g.canvas.region_music_track = 9; // logical 9 -> "/20.mid"

        configure_map_load(&mut g, 3, 10, 20, false); // else branch (not saved-spawn)
        g.canvas.game_state = 99; // prove set_state(6) writes it
        run(&mut g, &clock);

        assert_eq!(g.level_load_task.progress_percent, 100);
        assert_eq!(g.canvas.game_state, 6); // set_state(6) ran (dispatch no-op for 6)
    }

    /// R3 control: the load path is genuinely reached. With slot-12 positive,
    /// `load_map` proceeds past its guard: the map-transition arm stamps the
    /// slot-3 AUTOSAVE (G-28 — the ported `c.e(3)`, formerly a mislabeled
    /// boundary), the missing-"d" pack read fails soft, and the run completes
    /// into state 6 — proving `run` truly calls the loader.
    #[test]
    fn full_run_reaches_the_loader() {
        let clock = VirtualClock::new(777);
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[12] = 1; // low short 1 > 0 -> load_map proceeds
        configure_map_load(&mut g, 3, 10, 20, false);
        run(&mut g, &clock);
        assert_eq!(
            g.canvas.save_time_slot3, 777,
            "the transition autosave ran inside the load"
        );
        assert_eq!(g.canvas.player_state[11], 3, "the map slot advanced");
        assert_eq!(g.canvas.game_state, 6, "the load completed into state 6");
        assert_eq!(g.level_load_task.progress_percent, 100);
    }

    /// R3 control: the deferred-op branch is wired to the real `boot_engine`. With
    /// `deferred_op > 0`, `run` takes the boot branch, whose prefix runs and whose
    /// case-1 engine build (G-29) leaves its observables — proving the branch
    /// calls `canvas::boot_engine` (not the map-load path).
    #[test]
    fn deferred_op_runs_boot_engine() {
        let clock = VirtualClock::new(0);
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.sprite_meta = vec![0i16; 273 * 11]; // the /a table retail loads first
        configure_deferred_op(&mut g, 1); // deferred_op = 1 > 0
        run(&mut g, &clock);
        assert_eq!(g.canvas.models.len(), 8, "the engine build ran");
        assert_eq!(
            g.canvas.image_read_buffer.len(),
            32767,
            "the /i catch fallback"
        );
        assert_eq!(
            g.canvas.save_time_slot3, -1,
            "the map-load path did NOT run (save_time_slot3 stays at the c.<clinit> \
             -1 no-save sentinel; the boot-engine branch never stamps a timestamp)"
        );
    }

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
