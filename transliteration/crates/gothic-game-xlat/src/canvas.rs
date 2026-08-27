//! `c` (GameCanvas) — the state machine: `set_state` and its state-enter dispatch.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `c` (jadx/cfr `c.java`), `set_state` (`c.g:(I)V`) and its
//! state-enter dispatch `c.g:()V` (semantic `enter_state`).
//!
//! Increment 4 retires the three dispatch boundary arms increment 3 left:
//! * **state 2** (menu reset) is now fully transliterated — clear the splash
//!   image, reset the three HG menu statics, `reset_key_release_state` (`c.A`),
//!   and the menu-music `request_sound(0)` (the real sound engine since inc 2).
//! * **state 1** (`c.b()` = `load_master_data`, the `/a` pack) and **state 5**
//!   (`HG.set_menu_state(0)` + `c.load_sprite_frame(159)`) still reach later-
//!   increment subsystems (the master-data loader; the menu-string builder
//!   `HG.m24a` and the sprite atlas), so those calls stay recorded boundaries
//!   (D17). The tested load path (states 3/6) never dispatches, so a full `b.run`
//!   still executes end-to-end.
//!
//! `set_state`/`enter_state` now take a `&dyn Clock`: state 2's `request_sound`
//! reaches `System.currentTimeMillis()` (D9), the same host clock `b.run`/`d.run`
//! already thread. Both methods have an EMPTY numeric shape (R8) — pure control
//! flow and array stores.

use gothic_jvm::Clock;

use crate::game::Game;

macro_rules! boundary {
    ($name:literal) => {
        unimplemented!(concat!(
            "boundary: ",
            $name,
            " — reaches the c simulation / sprite atlas (a later increment)"
        ))
    };
}

/// `c.g:(I)V` — `set_state`. Set the current state id, then run the state-enter
/// dispatch. Shape `[]`.
pub fn set_state(g: &mut Game, n: i32, clock: &dyn Clock) {
    g.canvas.game_state = n; // this.I = n
    dispatch_state(g, clock); // this.g()
}

/// `c.g:()V` — `enter_state` (the state-enter dispatch). A `switch (I)` over the
/// newly-entered state. Shape `[]`. States 3, 4, 6 and every other value have no
/// case and fall through to a no-op — so the load-task transitions (3, 6) are pure
/// `game_state` writes.
pub fn dispatch_state(g: &mut Game, clock: &dyn Clock) {
    match g.canvas.game_state {
        1 => {
            // b(); — load_master_data (the `/a` master-data pack). Self-contained
            // but its own increment (reuses sprite_meta/menus + a new LUT home).
            boundary!("c.enter_state(1): load_master_data (c.b, /a pack)")
        }
        2 => {
            // Faithful case-2 body: reset the intro/menu state, then menu music.
            g.canvas.splash_image = None; // b = null
            g.shell.hud_overlay_active = false; // HG.f39l = false
            g.shell.menu_flags = 0; // HG.v = 0
            g.shell.menu_selected_index = -1; // HG.f41j = -1
            reset_key_release_state(g); // A()
            crate::shell_sound::request_sound(g, 0, clock); // HG.m(0)
        }
        5 => {
            // HG.m27g(0); l(159); — set the menu screen (which builds the menu
            // strings via HG.m24a) then load the loading-screen sprite frame 159.
            // Both reach later-increment subsystems: recorded boundary.
            boundary!("c.enter_state(5): HG.set_menu_state(0) + c.load_sprite_frame(159)")
        }
        _ => {} // 3, 4, 6, and the rest: no case, no-op.
    }
}

/// `c.A:()V` — `reset_key_release_state`. Reset all 20 slots of `key_up_state`
/// (`c.c: [B`, jadx `f106c = new byte[20]`) to 10. Shape `[iinc]` (the loop
/// counter only). Called on entering state 2 and at the top of `keyPressed`.
///
/// NOTE: the stored value 10 (and the `10/40/30` states `P()` compares) reads
/// more like a per-slot FSM than raw key-release state — the high-confidence
/// `key_up_state` name may be a Phase-2 misnomer (flagged in NAMING.md open
/// questions). The *owner* (`c.c: [B`) is authoritative for R4, so this reuses it.
pub fn reset_key_release_state(g: &mut Game) {
    // for (int i = 0; i < 20; i++) f106c[i] = 10;
    for i2 in 0..20 {
        g.canvas.key_up_state[i2] = 10; // f106c[i2] = 10 (constant store; no widening)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;
    use gothic_jvm::VirtualClock;

    #[test]
    fn set_state_writes_game_state_for_the_load_task_transitions() {
        let mut g = Game::default();
        class_init_all(&mut g);
        let clock = VirtualClock::new(0);
        g.canvas.game_state = 99;
        set_state(&mut g, 3, &clock);
        assert_eq!(g.canvas.game_state, 3);
        set_state(&mut g, 6, &clock);
        assert_eq!(g.canvas.game_state, 6);
    }

    #[test]
    fn enter_state_2_resets_the_menu_and_key_release_state() {
        let mut g = Game::default();
        class_init_all(&mut g);
        let clock = VirtualClock::new(0);

        // Perturb every field state 2 must reset, away from its target value.
        g.canvas.splash_image = Some(crate::game::Unmodeled);
        g.shell.hud_overlay_active = true; // <clinit> value; state 2 clears it
        g.shell.menu_flags = 0b111;
        g.shell.menu_selected_index = 7;
        for slot in g.canvas.key_up_state.iter_mut() {
            *slot = 0;
        }

        set_state(&mut g, 2, &clock);

        assert_eq!(g.canvas.game_state, 2);
        assert!(g.canvas.splash_image.is_none()); // b = null
        assert!(!g.shell.hud_overlay_active); // HG.f39l = false
        assert_eq!(g.shell.menu_flags, 0); // HG.v = 0
        assert_eq!(g.shell.menu_selected_index, -1); // HG.f41j = -1
                                                     // A(): all 20 key-release slots set to 10.
        assert_eq!(g.canvas.key_up_state.len(), 20);
        assert!(g.canvas.key_up_state.iter().all(|&s| s == 10));
        // request_sound(0) with no sound bank loaded is a safe no-op (no channel).
    }

    #[test]
    fn enter_state_2_is_the_arm_that_runs_reset() {
        // R3 control: prove the reset is the state-2 arm specifically, not a blanket
        // side effect. Entering state 6 (a no-op arm) must NOT touch key_up_state.
        let mut g = Game::default();
        class_init_all(&mut g);
        let clock = VirtualClock::new(0);
        for slot in g.canvas.key_up_state.iter_mut() {
            *slot = 3;
        }
        set_state(&mut g, 6, &clock);
        assert!(
            g.canvas.key_up_state.iter().all(|&s| s == 3),
            "state 6 has no dispatch case; it must not run the reset"
        );
    }

    #[test]
    #[should_panic(expected = "boundary")]
    fn enter_state_1_reaches_the_master_data_boundary() {
        // R3 control: state 1 is a real arm reaching load_master_data — proof that
        // the fall-through arms (3/6) are genuinely case-less, not a blanket no-op.
        let mut g = Game::default();
        class_init_all(&mut g);
        let clock = VirtualClock::new(0);
        set_state(&mut g, 1, &clock);
    }

    #[test]
    #[should_panic(expected = "boundary")]
    fn enter_state_5_reaches_the_loading_screen_boundary() {
        let mut g = Game::default();
        class_init_all(&mut g);
        let clock = VirtualClock::new(0);
        set_state(&mut g, 5, &clock);
    }
}
