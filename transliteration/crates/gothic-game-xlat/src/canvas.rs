//! `c` (GameCanvas) — the first sliver of the engine: the state setter.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `c` (jadx/cfr `c.java`), `set_state` (`c.g:(I)V`) and its
//! dispatch `c.g:()V`.
//!
//! This is the only `c` surface increment 3 needs: `b.run` calls `set_state(3)`
//! then `set_state(6)`, and neither state has a case in the dispatch switch (only
//! 1/2/5 do), so both are pure `game_state` writes here. The 1/2/5 arms drive
//! deep into the `c` simulation and are recorded boundaries (D17) — unreached on
//! the load-task path, so a full `b.run` executes end-to-end.

use crate::game::Game;

macro_rules! boundary {
    ($name:literal) => {
        unimplemented!(concat!(
            "boundary: ",
            $name,
            " — c state-enter body pulls in the c simulation (increment 4+)"
        ))
    };
}

/// `c.g:(I)V` — `set_state`. Set the current state id, then run the state-enter
/// dispatch. States 3 and 6 (the load-task transitions) have no dispatch case, so
/// this is a faithful `game_state = n` for them.
pub fn set_state(g: &mut Game, n: i32) {
    g.canvas.game_state = n; // this.I = n
    dispatch_state(g); // this.g()
}

/// `c.g:()V` — the state-enter dispatch. A `switch (I)` over the newly-entered
/// state; only 1/2/5 have bodies (recorded boundaries), every other state
/// (including 3 and 6) falls through to a no-op.
pub fn dispatch_state(g: &mut Game) {
    match g.canvas.game_state {
        1 => boundary!("c.enter_state(1)"), // c.b()
        5 => boundary!("c.enter_state(5)"), // HG.g(0); c.l(159)
        2 => boundary!("c.enter_state(2)"), // teardown: c.A(); HG.m(0); …
        _ => {}                             // 3, 6, and the rest: no-op
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;

    #[test]
    fn set_state_writes_game_state_for_the_load_task_transitions() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.game_state = 99;
        set_state(&mut g, 3);
        assert_eq!(g.canvas.game_state, 3);
        set_state(&mut g, 6);
        assert_eq!(g.canvas.game_state, 6);
    }

    #[test]
    #[should_panic(expected = "boundary")]
    fn set_state_dispatch_has_a_case_for_state_1() {
        // R3 control: the dispatch is not a blanket no-op — state 1 reaches the
        // recorded c-simulation boundary, proving states 3/6 are genuinely the
        // fall-through arm.
        let mut g = Game::default();
        class_init_all(&mut g);
        set_state(&mut g, 1);
    }
}
