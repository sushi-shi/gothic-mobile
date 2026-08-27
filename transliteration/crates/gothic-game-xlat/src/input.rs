//! `c` (GameCanvas) — the **key-edge input machine** and the per-tick input
//! controller `process_input_actions` (`c.Y`).
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `c` (`c.java`) `keyPressed`/`keyReleased`/`keyRepeated`,
//! `process_key_edges` (`P`), `action_row_index` (`b:(I)I`), `is_action`
//! (`a:(I)Z`), `clear_action_state` (`C`), and `process_input_actions` (`Y`).
//!
//! ## The edge machine (how a device key becomes a logical action)
//! The game is event-driven and reads key **edges**, not `getKeyStates` (R10):
//! `keyPressed(code)` maps a Nokia code to a logical BUTTON `0..18` and stamps
//! `key_down_state[button] = 20` (a fresh press); `keyReleased` stamps
//! `key_up_state[button] = 10`. Each run-loop tick, `process_input_actions`
//! reads `is_action(id)` and then calls `process_key_edges` at the END, which
//! reconciles the 20 button states into `action_state[action]` via
//! `action_key_map` and promotes `20 -> 30` (held). So a fresh press becomes
//! `action_state = 5` on the tick AFTER the press was recorded, and `10` (held)
//! the tick after that — the game's inherent two-tick input latency, reproduced
//! faithfully. `is_action` returns true on a fresh edge (5) or, for an action
//! whose `action_key_map` row marks auto-repeat (`row[1] == 15`), while held (10).
//!
//! Numeric shapes (R8): `keyPressed`/`keyReleased` are pure `switch` + constant
//! array stores (no arithmetic); `process_key_edges` is `[iinc]` loop counters
//! plus `(e<<4)+i` in the paused cheat arm (a recorded boundary here);
//! `action_row_index` is `[iinc]`; `is_action` is `[]`.

use crate::game::Game;

/// A control-flow arm that reaches an unported subsystem (the world sim, a
/// dialogue/quick-menu/inventory screen, or the pause lifecycle). Panics with a
/// precise message if the menu-input path ever routes into it — none do for the
/// top-level menu (`hud_overlay_active`, `current_menu_id <= 17`).
macro_rules! input_boundary {
    ($name:literal) => {
        unimplemented!(concat!(
            "boundary: ",
            $name,
            " — unported input arm (a later increment)"
        ))
    };
}

/// `c.keyPressed:(I)V` — device key down. Reconcile the prior edges (`A(); P();`),
/// map the Nokia code to a logical button `0..18`, and — outside the boot/intro/
/// map-load states — stamp `key_down_state[button] = 20` (fresh press) and
/// `key_up_state[button] = 0`. In the boot (1) / intro (2) states a keypress only
/// resets the attract timer; in the map-load state (3) it is ignored. Shape `[]`
/// (a `switch` to constant stores; the `b2 >= 0` guard is a byte compare).
///
/// `A()` is `reset_key_release_state` (`crate::canvas`); `P()` is
/// [`process_key_edges`]. An unmapped code leaves `b2 = -1` and is dropped (R10).
pub fn key_pressed(g: &mut Game, i2: i32) {
    crate::canvas::reset_key_release_state(g); // A()
    process_key_edges(g); // P()
    let b2: i8 = match i2 {
        -7 => 17,
        -6 => 18,
        -5 => 4,
        -4 => 2,
        -3 => 1,
        -2 => 3,
        -1 => 0,
        35 => 15,
        42 => 16,
        48 => 5,
        49 => 6,
        50 => 7,
        51 => 8,
        52 => 9,
        53 => 10,
        54 => 11,
        55 => 12,
        56 => 13,
        57 => 14,
        _ => -1,
    };
    if b2 >= 0 {
        let i = g.canvas.game_state; // this.I
        if i == 2 || i == 1 {
            g.canvas.attract_timer_ms = 0; // f101f = 0L
        } else if i != 3 {
            g.canvas.key_down_state[b2 as usize] = 20; // f105d[b2] = 20
            g.canvas.key_up_state[b2 as usize] = 0; // f106c[b2] = 0
        }
    }
}

/// `c.keyReleased:(I)V` — device key up. Stamp `key_up_state[button] = 10` for
/// the released button; `process_key_edges` then retires the button next tick.
/// Shape `[]` (a `switch` to constant stores). An unmapped code hits no case.
pub fn key_released(g: &mut Game, i2: i32) {
    let b2: i8 = match i2 {
        -7 => 17,
        -6 => 18,
        -5 => 4,
        -4 => 2,
        -3 => 1,
        -2 => 3,
        -1 => 0,
        35 => 15,
        42 => 16,
        48 => 5,
        49 => 6,
        50 => 7,
        51 => 8,
        52 => 9,
        53 => 10,
        54 => 11,
        55 => 12,
        56 => 13,
        57 => 14,
        _ => return, // no case: unmapped code
    };
    g.canvas.key_up_state[b2 as usize] = 10; // f106c[button] = 10
}

/// `c.keyRepeated:(I)V` — empty (the game synthesizes auto-repeat through the
/// edge machine's `row[1] == 15` flag, not device key-repeat events).
pub fn key_repeated(_g: &mut Game, _i2: i32) {}

/// `al` — the number of populated `action_key_map` rows. In the recovered
/// `<clinit>` `al = d.length`; a derived view of the one owner (R4), never a
/// stored mirror.
fn action_row_count(g: &Game) -> i32 {
    g.canvas.action_key_map.len() as i32
}

/// `c.P:()V` — `process_key_edges`. Reconcile the 20 button `key_down_state` /
/// `key_up_state` edges into `action_state` via `action_key_map`, run once per
/// controller tick (at the END of `process_input_actions`):
/// 1. retire a held button whose release edge arrived (`down 30` + `up 10|40` →
///    `down 10`, `up 0`);
/// 2. for each action row, set `action_state = 5` if any of its buttons is a
///    fresh press (`down 20`), else `10` if any is held (`down 30`), else `0`;
/// 3. promote each fresh press `down 20 -> 30` (now held).
///
/// Shape `[iinc]` (loop counters; no data arithmetic). The `down`/`up` bytes hold
/// only the sentinels `{0,10,20,30,40}`, in `i8` range — compared directly.
#[allow(clippy::needless_range_loop)]
pub fn process_key_edges(g: &mut Game) {
    // 1. retire consumed press→release edges.
    for i2 in 0..20 {
        if g.canvas.key_down_state[i2] == 30
            && (g.canvas.key_up_state[i2] == 10 || g.canvas.key_up_state[i2] == 40)
        {
            g.canvas.key_down_state[i2] = 10;
            g.canvas.key_up_state[i2] = 0;
        }
    }
    // 2. fold the button edges into per-action state through action_key_map.
    let al = action_row_count(g);
    for i3 in 0..al {
        // byte[] bArr = d[i3]; int iB = b((int) bArr[0]);
        let action_id = g.canvas.action_key_map[i3 as usize][0] as i32; // (int) bArr[0]
        let i_b = action_row_index(g, action_id);
        let length = g.canvas.action_key_map[i3 as usize].len();
        let mut z2 = false; // any held (down 30)
        let mut z3 = false; // any fresh press (down 20)
        for i4 in 2..length {
            let b2 = g.canvas.action_key_map[i3 as usize][i4]; // byte b2 = bArr[i4]
            if g.canvas.key_down_state[b2 as usize] == 20 {
                z3 = true;
            } else if g.canvas.key_down_state[b2 as usize] == 30 {
                z2 = true;
            }
        }
        if z3 {
            g.canvas.action_state[i_b as usize] = 5;
        } else if z2 {
            g.canvas.action_state[i_b as usize] = 10;
        } else {
            g.canvas.action_state[i_b as usize] = 0;
        }
    }
    // 3. promote fresh presses to held.
    for i5 in 0..20 {
        if g.canvas.key_down_state[i5] == 20 {
            g.canvas.key_down_state[i5] = 30;
        }
    }
}

/// `c.b:(I)I` — `action_row_index`. The row in `action_key_map` whose field-0
/// action id equals `i2`, searched from the LAST row down (so a later duplicate
/// wins), else -1. Shape `[iinc]`.
pub fn action_row_index(g: &Game, i2: i32) -> i32 {
    let mut i3 = -1;
    let al = action_row_count(g);
    let mut i4 = al - 1;
    while i4 >= 0 {
        if i2 == g.canvas.action_key_map[i4 as usize][0] as i32 {
            i3 = i4;
            break;
        }
        i4 -= 1;
    }
    i3
}

/// `c.a:(I)Z` — `is_action`. Whether action `i2` fired this tick: true on a fresh
/// edge (`action_state == 5`), or — for an action whose `action_key_map` row marks
/// auto-repeat (`row[1] == 15`) — while held (`action_state == 10`). An unmapped
/// action id (`action_row_index < 0`) is never active. Shape `[]`.
pub fn is_action(g: &Game, i2: i32) -> bool {
    let mut z2 = false;
    let i_b = action_row_index(g, i2);
    if i_b >= 0 {
        let z3 = g.canvas.action_state[i_b as usize] == 5;
        z2 = z3;
        if !z3 {
            let b_arr = &g.canvas.action_key_map[i_b as usize]; // byte[] bArr = d[iB]
            if g.canvas.action_state[i_b as usize] == 10 {
                z2 = b_arr[1] == 15; // auto-repeat only
            }
        }
    }
    z2
}

/// `c.C:()V` — `clear_action_state`. Zero every `action_state` entry (drops all
/// pending action edges, e.g. when a screen closes). Shape `[iinc]`.
#[allow(clippy::needless_range_loop)]
pub fn clear_action_state(g: &mut Game) {
    let length = g.canvas.action_state.len();
    for i2 in 0..length {
        g.canvas.action_state[i2] = 0;
    }
}

/// `c.Y:()V` — `process_input_actions`. The per-tick input controller `main_loop`
/// runs before the state update: a pause-toggle probe, then a nest of modal locks
/// selecting exactly one input arm, then `process_key_edges` at the END.
///
/// **This increment ports the top-level MENU arm** (`hud_overlay_active` true):
/// directional nav (`navigate_up`/`navigate_down`) and row activation
/// (`select_menu_row`/`menu_back`) for the main-menu row kinds. The other arms —
/// the world case-6 gameplay dispatch, the dialogue/message/conversation/
/// quick-menu handlers (`af`/`U`/`B`/`y()`/`ae`), the paused cheat-code entry, and
/// the pause lifecycle (`enter_pause`/`resume`) — reach the unported `c`
/// simulation and stay precise boundaries (D26). The per-screen menu arms
/// (`current_menu_id` 19/21/23/24/25: inventory/settings) are boundaries too.
///
/// The nest is reproduced faithfully so the guard order and short-circuits match;
/// with every lock `false` at `<clinit>` and `hud_overlay_active` `true`, the menu
/// arm is what runs. Shape `[]` (the ported arms are control flow + is_action).
pub fn process_input_actions(g: &mut Game) {
    // if (a(90) && (!f207A || (f207A && y))) { y = !y; if (y) I() else m135a(); }
    if is_action(g, 90)
        && (!g.canvas.pause_key_armed || (g.canvas.pause_key_armed && g.canvas.paused))
    {
        input_boundary!("Y pause toggle: enter_pause / resume (a(90))");
    }
    if !g.canvas.paused {
        if !g.canvas.in_message_box {
            if !g.canvas.in_conversation {
                if !g.canvas.quick_menu_open || g.canvas.scripted_input_lock {
                    if !g.canvas.info_overlay_open || g.canvas.scripted_input_lock {
                        if !g.canvas.map_overlay_open || g.canvas.scripted_input_lock {
                            if !g.shell.hud_overlay_active {
                                // World / no-menu arm: the gameplay controller.
                                if !is_action(g, 50) {
                                    if !g.canvas.scripted_input_lock {
                                        input_boundary!(
                                            "Y world input (switch game_state, case 6 gameplay)"
                                        );
                                    }
                                } else {
                                    input_boundary!("Y a(50) world quick-menu open");
                                }
                            } else {
                                menu_input_arm(g);
                            }
                        } else {
                            input_boundary!("Y map/quest overlay handler (ae)");
                        }
                    } else {
                        input_boundary!("Y info/stats overlay handler (y())");
                    }
                } else {
                    input_boundary!("Y quick-item menu handler (B)");
                }
            } else {
                input_boundary!("Y conversation handler (U)");
            }
        } else {
            input_boundary!("Y message-box handler (af)");
        }
    } else {
        input_boundary!("Y paused cheat-code entry ((e<<4)+button)");
    }
    process_key_edges(g); // P()
}

/// The `hud_overlay_active` arm of `process_input_actions` (`c.Y`, jadx lines
/// 18638–18795): move the menu selection and activate rows. Ported for the
/// top-level menu; the per-screen inventory/settings arms
/// (`current_menu_id` ∈ {19,21,23,24,25}) reach unported sims and are boundaries.
fn menu_input_arm(g: &mut Game) {
    // if (f40a >= 0 && f41j >= 0) { directional nav on the current row's kind }
    if g.shell.current_menu_id >= 0 && g.shell.menu_selected_index >= 0 {
        let s7 = g.shell.menus[g.shell.current_menu_id as usize]
            [((g.shell.menu_selected_index << 2) + 2) as usize]; // menus[f40a][(f41j<<2)+2]
        if s7 == 107 || s7 == 106 {
            // Option rows: LEFT/RIGHT step the horizontal selector.
            if is_action(g, 61) {
                crate::shell_menu::navigate_up(g);
            }
            if is_action(g, 62) {
                crate::shell_menu::navigate_down(g);
            }
        } else {
            // List rows: DOWN/UP move the vertical selection.
            if is_action(g, 60) {
                crate::shell_menu::navigate_down(g);
            }
            if is_action(g, 55) {
                crate::shell_menu::navigate_up(g);
            }
        }
    }
    // Per-screen arms (inventory/settings) — unported sims (D26).
    if g.shell.current_menu_id == 19 {
        input_boundary!("Y menu 19 (inventory category) nav");
    } else if g.shell.current_menu_id == 21 {
        input_boundary!("Y menu 21 (container/shop) nav");
    } else if g.shell.current_menu_id == 24 {
        input_boundary!("Y menu 24 nav");
    } else if g.shell.current_menu_id == 23 {
        input_boundary!("Y menu 23 (settings paging f28m) nav");
    } else if g.shell.current_menu_id == 25 {
        input_boundary!("Y menu 25 (settings paging f37h) nav");
    }
    // Activation / back (soft keys + fire). HG.E / HG.s are the per-menu action
    // overrides (menu_row3_f1 / menu_row2_f1, init -1 -> the default select/back).
    if is_action(g, 80) {
        if g.shell.menu_row3_f1 >= 0 {
            crate::shell_menu::menu_action(g, g.shell.menu_row3_f1);
        } else {
            crate::shell_menu::select_menu_row(g);
        }
    }
    if is_action(g, 65) {
        crate::shell_menu::select_menu_row(g);
    }
    if is_action(g, 85) {
        if g.shell.menu_row2_f1 >= 0 {
            crate::shell_menu::menu_action(g, g.shell.menu_row2_f1);
        } else {
            crate::shell_menu::menu_back(g);
        }
    }
    // a(109): a submenu shortcut when a HUD flag is set (v & 1|2); v == 0 on the
    // main menu, so the &&-guard short-circuits false (m27g is set_menu_state).
    if is_action(g, 109) && ((g.shell.menu_flags & 2) != 0 || (g.shell.menu_flags & 1) != 0) {
        if g.shell.current_menu_id == 19 {
            crate::shell_menu::set_menu_state(g, 19);
        } else if (g.shell.menu_flags & 1) != 0 {
            crate::shell_menu::set_menu_state(g, 21);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::reset_key_release_state;
    use crate::class_init::class_init_all;

    /// Button indices from the `action_key_map` literal.
    const B_UP: i32 = -1;
    const B_DOWN: i32 = -2;
    const B_FIRE: i32 = -5;

    fn fresh() -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        // A steady menu state: not boot/intro/map-load, so keyPressed records.
        g.canvas.game_state = 5;
        reset_key_release_state(&mut g); // up_state = 10 (the run loop's steady state)
        g
    }

    #[test]
    fn key_pressed_maps_codes_to_buttons_and_records_the_press() {
        let mut g = fresh();
        key_pressed(&mut g, B_DOWN); // -2 -> button 3
        assert_eq!(g.canvas.key_down_state[3], 20);
        assert_eq!(g.canvas.key_up_state[3], 0);
        // An unmapped code (b2 = -1) records NO fresh press (R10) — though the
        // leading A()/P() still run, so a fresh game has no button at 20 after it.
        let mut g2 = fresh();
        key_pressed(&mut g2, 999);
        assert!(
            g2.canvas.key_down_state.iter().all(|&s| s != 20),
            "an unmapped code must record no fresh press"
        );
    }

    #[test]
    fn boot_and_intro_states_do_not_record_presses() {
        // I == 1 / 2 only reset the attract timer; I == 3 ignores the key.
        for state in [1, 2] {
            let mut g = fresh();
            g.canvas.game_state = state;
            g.canvas.attract_timer_ms = 12345;
            key_pressed(&mut g, B_DOWN);
            assert_eq!(g.canvas.attract_timer_ms, 0, "state {state} resets attract");
            assert_eq!(
                g.canvas.key_down_state[3], 0,
                "state {state} records nothing"
            );
        }
        let mut g = fresh();
        g.canvas.game_state = 3;
        key_pressed(&mut g, B_DOWN);
        assert_eq!(g.canvas.key_down_state[3], 0, "state 3 ignores the key");
    }

    #[test]
    fn a_press_becomes_a_fresh_action_edge_after_two_edge_passes() {
        // The two-tick latency: keyPressed records down=20; the FIRST P() arms the
        // action (action_state=5) and promotes down->30; is_action reads it true.
        let mut g = fresh();
        let down_row = action_row_index(&g, 60);

        key_pressed(&mut g, B_DOWN); // action 60's button 3 -> down=20
        assert!(!is_action(&g, 60), "not armed until the first P()");

        process_key_edges(&mut g); // arms it
        assert_eq!(g.canvas.action_state[down_row as usize], 5);
        assert_eq!(g.canvas.key_down_state[3], 30, "promoted to held");
        assert!(is_action(&g, 60), "fresh edge fires");

        process_key_edges(&mut g); // held now
        assert_eq!(g.canvas.action_state[down_row as usize], 10);
        // Action 60's row is repeatFlag 0, so a held key does NOT keep firing.
        assert!(
            !is_action(&g, 60),
            "action 60 has no auto-repeat while held"
        );
    }

    #[test]
    fn auto_repeat_action_keeps_firing_while_held() {
        // Action 15's row is {15, 15, 0, 7}: repeatFlag 15 -> fires while held.
        let mut g = fresh();
        key_pressed(&mut g, B_UP); // button 0 is in action 15's + 55's rows
        process_key_edges(&mut g); // fresh (5)
        assert!(is_action(&g, 15));
        process_key_edges(&mut g); // held (10)
        assert!(is_action(&g, 15), "repeatFlag 15 keeps firing while held");
        assert!(
            !is_action(&g, 55),
            "action 55 (repeatFlag 0) stops while held"
        );
    }

    #[test]
    fn release_retires_the_button_and_clears_the_action() {
        let mut g = fresh();
        let fire_row = action_row_index(&g, 65);
        key_pressed(&mut g, B_FIRE); // button 4
        process_key_edges(&mut g);
        assert!(is_action(&g, 65));
        key_released(&mut g, B_FIRE); // up=10
        process_key_edges(&mut g); // retire: down 30 + up 10 -> down 10; action 0
        assert_eq!(g.canvas.key_down_state[4], 10);
        assert_eq!(g.canvas.action_state[fire_row as usize], 0);
        assert!(!is_action(&g, 65));
    }

    #[test]
    fn is_action_rejects_unmapped_actions_and_clear_zeroes_state() {
        let mut g = fresh();
        assert_eq!(action_row_index(&g, 4242), -1);
        assert!(!is_action(&g, 4242)); // no row -> never active
                                       // clear_action_state zeroes everything.
        for s in g.canvas.action_state.iter_mut() {
            *s = 5;
        }
        clear_action_state(&mut g);
        assert!(g.canvas.action_state.iter().all(|&s| s == 0));
    }
}
