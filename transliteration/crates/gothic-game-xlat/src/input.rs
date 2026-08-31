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
//! plus `(e<<4)+i` in the paused cheat arm;
//! `action_row_index` is `[iinc]`; `is_action` is `[]`.

use gothic_jvm::{ishr, Clock};

use crate::game::Game;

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
            g.canvas.slide_timer_ms = 0; // f101f = 0L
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
/// The complete modal tree is represented: menu navigation and activation, world
/// controls and interaction, pause and cheat entry, message boxes, conversation,
/// lockpicking, both quickslot modes, and the inventory/container/detail/stats/
/// quest menu-specific controls.
///
/// The nest is reproduced faithfully so the guard order and short-circuits match.
/// Takes a `&dyn Clock` (D40 pattern): the pause toggle's sound pause/resume
/// (`HG.p`/`HG.f`) reaches `System.currentTimeMillis()` through it. Shape `[]` (the
/// ported arms are control flow + is_action).
pub fn process_input_actions(g: &mut Game, clock: &dyn Clock) {
    // if (a(90) && (!f207A || (f207A && y))) { y = !y; if (y) I() else m135a(); }
    if is_action(g, 90)
        && (!g.canvas.pause_key_armed || (g.canvas.pause_key_armed && g.canvas.paused))
    {
        g.canvas.paused = !g.canvas.paused; // y = !y
        if g.canvas.paused {
            crate::canvas::enter_pause(g, clock); // I()
        } else {
            crate::canvas::resume(g, clock); // m135a()
        }
    }
    if !g.canvas.paused {
        if !g.canvas.in_message_box {
            if !g.canvas.in_conversation {
                if !g.canvas.lockpick_open || g.canvas.scripted_input_lock {
                    if !g.canvas.quickslot_assign_open || g.canvas.scripted_input_lock {
                        if !g.canvas.quickslot_use_open || g.canvas.scripted_input_lock {
                            if !g.shell.hud_overlay_active {
                                // World / no-menu arm: the gameplay controller.
                                if !is_action(g, 50) {
                                    if !g.canvas.scripted_input_lock {
                                        // switch (I) — only state 6 (the in-world
                                        // tick) has a case; the rest fall through.
                                        if g.canvas.game_state == 6 {
                                            world_case6_input(g, clock);
                                        }
                                    }
                                } else {
                                    // a(50): open the in-game menu 14 (batch 6).
                                    g.shell.info_lines.clear(); // removeAllElements()
                                    crate::shell_menu::set_menu_state(g, 14);
                                    g.shell.hud_overlay_active = true;
                                }
                            } else {
                                menu_input_arm(g, clock);
                            }
                        } else {
                            quickslot_use_input(g, clock); // ae() (batch 6)
                        }
                    } else {
                        quickslot_assign_input(g, clock); // y() (batch 6)
                    }
                } else {
                    lockpick_input(g, clock); // B() (batch 6)
                }
            } else {
                conversation_input(g, clock); // U()
            }
        } else {
            message_box_input(g, clock); // af()
        }
    } else {
        // Paused: accumulate a cheat code from fresh button presses
        // (`e = (e << 4) + i7`), and reset it when a code matches (`if (d()) e = 0`).
        // Numeric shape `[lshl, i2l, ladd]` (R8) — long-wrapping, faithful.
        for i7 in 0..20usize {
            if g.canvas.key_down_state[i7] == 20 {
                g.canvas.cheat_code_accum = g
                    .canvas
                    .cheat_code_accum
                    .wrapping_shl(4)
                    .wrapping_add(i7 as i64);
                if check_cheat_code(g) {
                    g.canvas.cheat_code_accum = 0; // e = 0L
                }
            }
        }
    }
    process_key_edges(g); // P()
}

/// The `hud_overlay_active` arm of `process_input_actions` (`c.Y`, jadx lines
/// 18638–18795): move the menu selection and activate rows. The top-level nav and
/// the **inventory arm (menu 19)** are ported; the remaining per-screen arms
/// (`current_menu_id` ∈ {21,23,24,25}) handle the container/shop, detail,
/// stats-page, and quest-tab controls.
fn menu_input_arm(g: &mut Game, clock: &dyn Clock) {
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
    // Per-screen arms. The inventory (menu 19) is ported this increment.
    if g.shell.current_menu_id == 19 {
        inventory_input_arm(g, clock);
    } else if g.shell.current_menu_id == 21 {
        // The CONTAINER/SHOP screen (batch 6): examine/take rows + the tab cycle.
        if crate::shell_sound::test_context(g, 6) {
            if is_action(g, 112) && g.shell.menu_selected_index >= 0 {
                let entry_kind = (g.shell.menus[g.shell.current_menu_id as usize]
                    [((g.shell.menu_selected_index * 4) + 3) as usize]
                    & 0x7FFF) as i32; // menus[21][j*4+3] & Short.MAX_VALUE
                g.shell.info_subject_item = Some(
                    crate::world::entity_row(g, g.world.entities[entry_kind as usize]).clone(),
                ); // HG.b = a.d[entry]
                g.shell.shop_row_b = g.shell.menu_selected_index - 1; // HG.B = HG.j - 1
                crate::shell_menu::menu_action(g, 27, clock);
            }
            if is_action(g, 113) && g.shell.menu_selected_index >= 0 {
                let entry_kind = (g.shell.menus[g.shell.current_menu_id as usize]
                    [((g.shell.menu_selected_index * 4) + 3) as usize]
                    & 0x7FFF) as i32;
                g.shell.info_subject_item = Some(
                    crate::world::entity_row(g, g.world.entities[entry_kind as usize]).clone(),
                );
                g.shell.shop_row_b = g.shell.menu_selected_index - 1;
                crate::shell_menu::menu_action(g, 19, clock);
            }
        }
        if g.shell.screen_tabs_visible {
            if is_action(g, 61) {
                crate::world::cycle_menu_slot_back(g); // a.d()
                g.shell.menu_selected_index = -1;
                crate::shell_menu::build_menu_strings(g, g.shell.current_menu_id);
            }
            if is_action(g, 62) {
                crate::world::cycle_menu_slot_forward(g); // a.g()
                g.shell.menu_selected_index = -1;
                crate::shell_menu::build_menu_strings(g, g.shell.current_menu_id);
            }
        }
    } else if g.shell.current_menu_id == 24 {
        // The detail/confirm screen (batch 6): the 112 soft action backs out one
        // screen (twice when the pop lands on the value-box screen 20).
        if crate::shell_sound::test_context(g, 6) && is_action(g, 112) {
            crate::shell_menu::menu_action(g, 6, clock);
            if g.shell.current_menu_id == 20 {
                crate::shell_menu::menu_action(g, 6, clock);
            }
        }
    } else if g.shell.current_menu_id == 23 {
        // The stats-page cycle (batch 6): LEFT/RIGHT page 0..3, rebuilding.
        if is_action(g, 61) {
            g.shell.stats_page -= 1;
            if g.shell.stats_page < 0 {
                g.shell.stats_page = 3;
            }
            let id = g.shell.current_menu_id;
            crate::shell_menu::build_menu_strings(g, id);
        }
        if is_action(g, 62) {
            g.shell.stats_page += 1;
            if g.shell.stats_page >= 4 {
                g.shell.stats_page = 0;
            }
            let id = g.shell.current_menu_id;
            crate::shell_menu::build_menu_strings(g, id);
        }
    } else if g.shell.current_menu_id == 25 {
        // The quest-tab cycle (batch 6): LEFT/RIGHT tab 1..2, rebuilding.
        if is_action(g, 61) {
            g.shell.quest_tab -= 1;
            if g.shell.quest_tab < 1 {
                g.shell.quest_tab = 2;
            }
            let id = g.shell.current_menu_id;
            crate::shell_menu::build_menu_strings(g, id);
        }
        if is_action(g, 62) {
            g.shell.quest_tab += 1;
            if g.shell.quest_tab >= 3 {
                g.shell.quest_tab = 1;
            }
            let id = g.shell.current_menu_id;
            crate::shell_menu::build_menu_strings(g, id);
        }
    }
    // Activation / back (soft keys + fire). HG.E / HG.s are the per-menu action
    // overrides (menu_row3_f1 / menu_row2_f1, init -1 -> the default select/back).
    if is_action(g, 80) {
        if g.shell.menu_row3_f1 >= 0 {
            crate::shell_menu::menu_action(g, g.shell.menu_row3_f1, clock);
        } else {
            crate::shell_menu::select_menu_row(g, clock);
        }
    }
    if is_action(g, 65) {
        crate::shell_menu::select_menu_row(g, clock);
    }
    if is_action(g, 85) {
        if g.shell.menu_row2_f1 >= 0 {
            crate::shell_menu::menu_action(g, g.shell.menu_row2_f1, clock);
        } else {
            crate::shell_menu::menu_back(g);
        }
    }
    // a(109): a submenu shortcut when a HUD flag is set (v & 1|2); v == 0 on the
    // main menu, so the &&-guard short-circuits false (m27g is set_menu_state).
    // Bytecode c.Y@1178: getstatic HG.a:S (current_menu_id); bipush 21; if_icmpne
    // — the container/shop screen (menu 21) toggles to the inventory (menu 19).
    if is_action(g, 109) && ((g.shell.menu_flags & 2) != 0 || (g.shell.menu_flags & 1) != 0) {
        if g.shell.current_menu_id == 21 {
            crate::shell_menu::set_menu_state(g, 19);
        } else if (g.shell.menu_flags & 1) != 0 {
            crate::shell_menu::set_menu_state(g, 21);
        }
    }
}

/// The `current_menu_id == 19` inventory arm of `process_input_actions` (`c.Y`):
/// LEFT/RIGHT (`a(61)`/`a(62)`) cycle the inventory CATEGORY
/// ([`crate::game::GameShell::inventory_category`], `HG.a:I`) with wraparound 0..=5,
/// reset the selection, and rebuild the list; then — when the game context permits
/// (`test_context(6)`, `HG.b(6)`) — the four soft actions USE (110) / EQUIP (111) /
/// EXAMINE (112) / DROP (114) resolve the selected row's item over the ONE owner
/// ([`resolve_selected_item`]) and dispatch via `menu_action`. USE (`HG.q(14)`) is fully
/// ported (inc 35-A): a consumable decrements the one owner, and a weapon/off-hand/spell/
/// ammo is WORN/wielded — mutating the equip slots and stats over the one owner. The soft
/// EQUIP-key arms (`HG.q(13|22)`, the drop/materialize + trade), EXAMINE (`HG.q(27)`, the
/// menu-24 item-detail screen) and DROP (`HG.q(15)`) reach the world-entity / detail
/// subsystems and stay `menu_action` boundaries.
fn inventory_input_arm(g: &mut Game, clock: &dyn Clock) {
    let cmid = g.shell.current_menu_id; // f40a
                                        // category LEFT: if (a(61)) { a:I--; if (<0) =5; j=-1; a((int)f40a); }
    if is_action(g, 61) {
        g.shell.inventory_category = g.shell.inventory_category.wrapping_sub(1);
        if g.shell.inventory_category < 0 {
            g.shell.inventory_category = 5;
        }
        g.shell.menu_selected_index = -1; // HG.j = -1
        crate::shell_menu::build_menu_strings(g, cmid); // a((int) f40a)
    }
    // category RIGHT: if (a(62)) { a:I++; if (>=6) =0; j=-1; a((int)f40a); }
    if is_action(g, 62) {
        g.shell.inventory_category = g.shell.inventory_category.wrapping_add(1);
        if g.shell.inventory_category >= 6 {
            g.shell.inventory_category = 0;
        }
        g.shell.menu_selected_index = -1;
        crate::shell_menu::build_menu_strings(g, cmid);
    }
    // if (HG.b(6)) { the four soft actions }
    if !crate::shell_sound::test_context(g, 6) {
        return;
    }
    let category = g.shell.inventory_category;
    // USE (110): gated (category 2 needs def_r[slot[4]][3] != 0) → HG.q(14).
    if is_action(g, 110) && g.shell.menu_selected_index >= 0 {
        resolve_selected_item(g);
        let mut z = true;
        if category == 2 {
            let slot4 = g.shell.info_subject_item.as_ref().unwrap()[4];
            if g.canvas.def_r[slot4 as usize][3] == 0 {
                z = false;
            }
        }
        if z {
            crate::shell_menu::menu_action(g, 14, clock); // HG.q(14)
        }
    }
    // EQUIP (111): i = -1 for cat 5/4 or no map (w[11]==0); else 22 if (v&1) else 13.
    if is_action(g, 111) {
        let i = if category == 5 || category == 4 || g.canvas.player_state[11] == 0 {
            -1 // the three Java branches that all fall to i = -1
        } else if (g.shell.menu_flags & 1) != 0 {
            22
        } else {
            13
        };
        if g.shell.menu_selected_index >= 0 && i >= 0 {
            resolve_selected_item(g);
            crate::shell_menu::menu_action(g, i, clock); // HG.q(13|22) — boundary
        }
    }
    // EXAMINE (112): set info_title = entity_display_name(slot) → HG.q(27).
    if is_action(g, 112) && g.shell.menu_selected_index >= 0 {
        resolve_selected_item(g);
        let slot = g.shell.info_subject_item.clone().unwrap();
        g.shell.info_title = crate::shell_menu::entity_display_name(g, &slot); // HG.d = a.a(HG.b)
        crate::shell_menu::menu_action(g, 27, clock); // HG.q(27) — boundary
    }
    // DROP (114): gated (not cat 1/5, not v&1, cat-2 needs def_r[slot[4]][3] != 0).
    if is_action(g, 114) && g.shell.menu_selected_index >= 0 {
        resolve_selected_item(g);
        let slot4 = g.shell.info_subject_item.as_ref().unwrap()[4];
        let cat2_blocked = category == 2 && g.canvas.def_r[slot4 as usize][3] == 0;
        if category != 1 && category != 5 && (g.shell.menu_flags & 1) == 0 && !cat2_blocked {
            crate::shell_menu::menu_action(g, 15, clock); // HG.q(15) — boundary
        }
    }
}

/// `HG.c = menus[f40a][(f41j<<2) + 3] & 0x7FFF; HG.b = inventory[a:I][HG.c]` — the
/// c.Y inventory action preamble: resolve the selected row's item REFERENCE
/// ([`crate::game::GameShell::selected_item_ref`], `HG.c`) and the slot record it
/// names ([`crate::game::GameShell::info_subject_item`], `HG.b`), over the one owner.
fn resolve_selected_item(g: &mut Game) {
    let cmid = g.shell.current_menu_id as usize;
    let sel = g.shell.menu_selected_index;
    let field3 = g.shell.menus[cmid][((sel << 2) + 3) as usize] as i32;
    g.shell.selected_item_ref = field3 & 0x7FFF; // HG.c = ... & 32767
    let category = g.shell.inventory_category as usize;
    g.shell.info_subject_item =
        Some(g.canvas.inventory[category][g.shell.selected_item_ref as usize].clone());
    // HG.b
}

/// `c.h:(I)V` — `open_lockpick` (batch 6; nee the placeholder
/// interact_target_h): open the lockpick minigame on the door `entity_index` —
/// count the inventory lockpicks (the category-2 stacks whose `def_r` col-6 is
/// 20); none shows the 239 box; else latch the start count, the pattern
/// length/bits, reset the progress, raise the modal, and build the caption.
pub(crate) fn open_lockpick(g: &mut Game, entity_index: i32) {
    g.canvas.lockpick_count = 0;
    for slot in 0..g.canvas.inventory[2].len() {
        let def = g.canvas.inventory[2][slot][4];
        if def >= 0 && g.canvas.def_r[def as usize][6] == 20 {
            g.canvas.lockpick_count += g.canvas.inventory[2][slot][6];
        }
    }
    if g.canvas.lockpick_count <= 0 {
        crate::canvas::show_message_box_localized(g, 239, 230, 101, 106);
        return;
    }
    g.canvas.lockpick_start_count = g.canvas.lockpick_count;
    let row8 = crate::world::entity_row(g, g.world.entities[entity_index as usize])[8];
    g.canvas.lockpick_pattern_len = ((row8 >> 24) & 0xFF) as i8 as i32;
    let row9 = crate::world::entity_row(g, g.world.entities[entity_index as usize])[9];
    g.canvas.lockpick_pattern = ((((row9 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32) & 0xFFFF)
        | (((entity_index as i16 as i32) << 16) & (0xFFFF0000u32 as i32));
    g.canvas.lockpick_progress = 0;
    g.canvas.lockpick_open = true; // j = true
    g.canvas.lockpick_caption = Some(format!(" x {}", g.canvas.lockpick_count));
}

/// `c.c:()Z` — `lockpick_break_roll` (batch 6): whether the current pick
/// BREAKS on a wrong step — threshold `100 - (short)(w[25] & 0xFFFF)`; breaks
/// when it is non-negative and `random_below(100)` is at most it.
pub(crate) fn lockpick_break_roll(g: &mut Game) -> bool {
    let threshold = 100 - ((g.canvas.player_state[25] & 0xFFFF) as i16 as i32);
    threshold >= 0 && crate::shell_random::random_below(g, 100) <= threshold
}

/// `c.M:()V` — `commit_lockpick_use` (batch 6): consume the used picks —
/// `take_item((def & 0xFFFF) | 0x20000, used)` on the first category-2
/// def-class-20 stack.
pub(crate) fn commit_lockpick_use(g: &mut Game) {
    let used = g.canvas.lockpick_start_count - g.canvas.lockpick_count;
    for slot in 0..g.canvas.inventory[2].len() {
        let def = g.canvas.inventory[2][slot][4];
        if def >= 0 && g.canvas.def_r[def as usize][6] == 20 {
            crate::canvas::take_item(g, ((def as i16 as i32) & 0xFFFF) | 0x20000, used);
            return;
        }
    }
}

/// `c.B:()V` — `lockpick_input` (batch 6; nee the N-3 mislabel
/// quick_menu_input): the LOCKPICK minigame input — 61/62 walk the pattern
/// bits (a wrong step resets the progress and may break a pick with sound 32),
/// 85 closes with the pick commit; completing the pattern opens the door
/// (trigger 12, the type-5 hide + occupancy re-register, the door-mask bit,
/// the anim-dirty mark, sound 9, the commit, the re-probe); running out of
/// picks shows the 239 box and closes.
pub(crate) fn lockpick_input(g: &mut Game, clock: &dyn Clock) {
    if is_action(g, 61) {
        if (g.canvas.lockpick_pattern & 1i32.wrapping_shl(g.canvas.lockpick_progress as u32)) != 0 {
            g.canvas.lockpick_progress = 0;
            if lockpick_break_roll(g) {
                g.canvas.lockpick_count -= 1;
                crate::shell_sound::request_sound(g, 32, clock);
                g.canvas.lockpick_caption = Some(format!(" x {}", g.canvas.lockpick_count));
            }
        } else {
            g.canvas.lockpick_progress += 1;
        }
    } else if is_action(g, 62) {
        if (g.canvas.lockpick_pattern & 1i32.wrapping_shl(g.canvas.lockpick_progress as u32)) == 0 {
            g.canvas.lockpick_progress = 0;
            if lockpick_break_roll(g) {
                g.canvas.lockpick_count -= 1;
                crate::shell_sound::request_sound(g, 32, clock);
                g.canvas.lockpick_caption = Some(format!(" x {}", g.canvas.lockpick_count));
            }
        } else {
            g.canvas.lockpick_progress += 1;
        }
    } else if is_action(g, 85) {
        g.canvas.lockpick_open = false; // j = false
        commit_lockpick_use(g); // M()
    }
    if g.canvas.lockpick_progress >= g.canvas.lockpick_pattern_len {
        let door = ((g.canvas.lockpick_pattern & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        let er = g.world.entities[door as usize];
        let row8 = crate::world::entity_row(g, er)[8];
        let bit = ((row8 >> 8) & 0xFF) as i8 as i32;
        let kind = (row8 & 0xFF) as i8 as i32;
        let hi2 =
            ((crate::world::entity_row(g, er)[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        let _ = crate::canvas::dispatch_trigger(g, 12, 7, hi2, kind, 0, false, clock);
        if kind == 5 {
            crate::world::entity_row_mut(g, er)[3] |= 0x8000;
            crate::world::register_in_occupancy_grid(g, er, true);
            g.canvas.world_flag_n = true;
        }
        let mask = crate::world::door_mask_read(g) | 1i32.wrapping_shl(bit as u32);
        crate::world::door_mask_write(g, mask);
        crate::world::mark_entity_anim_dirty(g, er, false);
        crate::shell_sound::request_sound(g, 9, clock);
        g.canvas.lockpick_open = false;
        commit_lockpick_use(g);
        let p0 = g.canvas.player_state[0];
        crate::world::probe_interaction(
            g,
            (p0 & 0xFFFF) as i16 as i32,
            ((p0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
        );
    }
    if g.canvas.lockpick_count <= 0 {
        crate::canvas::show_message_box_localized(g, 239, 230, 101, 106);
        commit_lockpick_use(g);
        g.canvas.lockpick_open = false;
    }
}

/// `c.d:(I)I` — `navigate_selection` (batch 6): the 2x4 quickslot-grid
/// navigation — 61/62 step within the row (the 0/4 column guards), 55/60 jump
/// between the rows, and the digit actions 101..108 pick a slot directly,
/// setting [`crate::game::GameCanvas::quickslot_digit_pick`] (cleared on
/// entry). Shared by both quickslot overlay handlers.
#[allow(clippy::manual_range_contains)] // the Java-shaped row guards pair node for node
pub(crate) fn navigate_selection(g: &mut Game, mut slot: i32) -> i32 {
    g.canvas.quickslot_digit_pick = false; // z = false
    if is_action(g, 61) && ((slot < 4 && slot > 0) || slot > 4) {
        slot -= 1;
    }
    if is_action(g, 62) && (slot < 3 || (slot >= 4 && slot < 7)) {
        slot += 1;
    }
    if is_action(g, 55) && slot >= 4 {
        slot -= 4;
    }
    if is_action(g, 60) && slot < 4 {
        slot += 4;
    }
    if is_action(g, 101) {
        slot = 0;
        g.canvas.quickslot_digit_pick = true;
    }
    if is_action(g, 102) {
        slot = 1;
        g.canvas.quickslot_digit_pick = true;
    }
    if is_action(g, 103) {
        slot = 2;
        g.canvas.quickslot_digit_pick = true;
    }
    if is_action(g, 104) {
        slot = 3;
        g.canvas.quickslot_digit_pick = true;
    }
    if is_action(g, 105) {
        slot = 4;
        g.canvas.quickslot_digit_pick = true;
    }
    if is_action(g, 106) {
        slot = 5;
        g.canvas.quickslot_digit_pick = true;
    }
    if is_action(g, 107) {
        slot = 6;
        g.canvas.quickslot_digit_pick = true;
    }
    if is_action(g, 108) {
        slot = 7;
        g.canvas.quickslot_digit_pick = true;
    }
    slot
}

/// `c.d:()I` — `active_quickslot_category` (batch 6): the active quickslot's
/// (`w[40]`) bound inventory category — -1 when the `w[39]` bound bit is
/// clear, else the LOW short of `w[31 + slot]`.
pub(crate) fn active_quickslot_category(g: &Game) -> i32 {
    let slot = g.canvas.player_state[40];
    if (g.canvas.player_state[39] & 1i32.wrapping_shl(slot as u32)) == 0 {
        return -1;
    }
    (g.canvas.player_state[(31 + slot) as usize] & 0xFFFF) as i16 as i32
}

/// `c.c:()I` — `active_quickslot_index` (batch 6): the HIGH-short twin of
/// [`active_quickslot_category`].
pub(crate) fn active_quickslot_index(g: &Game) -> i32 {
    let slot = g.canvas.player_state[40];
    if (g.canvas.player_state[39] & 1i32.wrapping_shl(slot as u32)) == 0 {
        return -1;
    }
    ((g.canvas.player_state[(31 + slot) as usize] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32
}

/// `c.y:()V` — `quickslot_assign_input` (batch 6; nee the N-3 mislabel
/// info_overlay_input): the quickslot ASSIGN overlay — navigate the grid, bind
/// the selected inventory item on fire/digit-pick (deduping the binding from
/// the other seven slots), close on 95/85/assigned with the 19/21 list rebuild
/// else back, then refresh the active slot + caption.
pub(crate) fn quickslot_assign_input(g: &mut Game, clock: &dyn Clock) {
    let slot = navigate_selection(g, g.canvas.player_state[40]);
    let mut assigned = false;
    if is_action(g, 65) || g.canvas.quickslot_digit_pick {
        let binding = ((g.shell.inventory_category as i16 as i32) & 0xFFFF)
            | (((g.shell.selected_item_ref as i16 as i32) << 16) & (0xFFFF0000u32 as i32));
        g.canvas.player_state[(31 + slot) as usize] = binding;
        g.canvas.player_state[39] |= 1i32.wrapping_shl(slot as u32);
        for other in 0..8i32 {
            if other != slot && binding == g.canvas.player_state[(31 + other) as usize] {
                g.canvas.player_state[(31 + other) as usize] = -1;
                g.canvas.player_state[39] &= !(1i32.wrapping_shl(other as u32));
            }
        }
        assigned = true;
    }
    if is_action(g, 95) || is_action(g, 85) || assigned {
        g.canvas.quickslot_assign_open = false; // r = false
        crate::canvas::reset_key_release_state(g); // A()
        if g.shell.current_menu_id == 19 || g.shell.current_menu_id == 21 {
            crate::shell_menu::build_menu_strings(g, g.shell.current_menu_id);
        } else {
            crate::shell_menu::menu_back(g); // HG.n()
        }
        g.shell.hud_overlay_active = true; // HG.l = true
    }
    g.canvas.player_state[40] = slot;
    crate::canvas::build_quickslot_name(g); // f()
    let _ = clock; // the Java handler reads no clock; kept for the modal-arm signature
}

/// `c.ae:()V` — `quickslot_use_input` (batch 6; nee the N-3 mislabel
/// map_overlay_input): the quickslot USE overlay — 95/85 closes; fire (65)
/// closes and USES the active slot BEFORE the nav; then the nav + caption
/// refresh; a digit pick closes and uses the NEWLY navigated slot.
pub(crate) fn quickslot_use_input(g: &mut Game, clock: &dyn Clock) {
    let slot = g.canvas.player_state[40];
    if is_action(g, 95) || is_action(g, 85) {
        g.canvas.quickslot_use_open = false; // h = false
        crate::canvas::reset_key_release_state(g);
    }
    if is_action(g, 65) {
        g.canvas.quickslot_use_open = false;
        let (cat, idx) = (active_quickslot_category(g), active_quickslot_index(g));
        crate::canvas::use_inventory_item(g, cat, idx, clock); // d(d(), c())
        crate::canvas::reset_key_release_state(g);
    }
    g.canvas.player_state[40] = navigate_selection(g, slot);
    crate::canvas::build_quickslot_name(g); // f()
    if g.canvas.quickslot_digit_pick {
        g.canvas.quickslot_use_open = false;
        let (cat, idx) = (active_quickslot_category(g), active_quickslot_index(g));
        crate::canvas::use_inventory_item(g, cat, idx, clock);
        crate::canvas::reset_key_release_state(g);
    }
}

/// The shared movement-intent mapping + the a(95) overlay open — the bytecode
/// duplicates this block in both the no-fire and fire arms of the case-6
/// controller; the Rust shares one fn (a recorded structural split).
fn move_intent_mapping(g: &mut Game) {
    // The MOVEMENT-INTENT mapping: each action edge sets its intent flag(s).
    if is_action(g, 35) {
        g.canvas.move_intent_walk = true;
    }
    if is_action(g, 15) {
        g.canvas.move_intent_up = true;
    }
    if is_action(g, 20) {
        g.canvas.move_intent_down = true;
    }
    if is_action(g, 25) {
        g.canvas.move_intent_left = true;
    }
    if is_action(g, 30) {
        g.canvas.move_intent_right = true;
    }
    if is_action(g, 33) {
        g.canvas.move_intent_left = true;
        g.canvas.move_intent_up = true;
    }
    if is_action(g, 34) {
        g.canvas.move_intent_left = true;
        g.canvas.move_intent_down = true;
    }
    if is_action(g, 31) {
        g.canvas.move_intent_right = true;
        g.canvas.move_intent_up = true;
    }
    if is_action(g, 32) {
        g.canvas.move_intent_right = true;
        g.canvas.move_intent_down = true;
    }
    if is_action(g, 100) {
        g.canvas.move_intent_action = true;
    }
    if is_action(g, 95) && (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 > 0 {
        g.canvas.quickslot_use_open = true;
        crate::canvas::build_quickslot_name(g); // c.f() (batch 6)
    }
}

/// The world case-6 arm of `process_input_actions` (`c.Y`, jadx lines
/// 18397–18630): the in-game per-tick controller. **This increment ports the
/// movement-intent mapping** — the `!a(65)` (no-fire) arm that folds the
/// directional / diagonal / walk action edges into the write-only movement-intent
/// flags `move_intent_up` … which the player-movement sim `Z`
/// (`crate::world::player_move_tick`) consumes and clears each tick. It also
/// handles menu opening, quest-marker teleport, and the complete FIRE interaction
/// switch selected by `f148b`.
fn world_case6_input(g: &mut Game, clock: &dyn gothic_jvm::Clock) {
    if is_action(g, 45) {
        // Menu / map open (soft-menu key), batch 6: the quest-marker teleport
        // (trigger 10, the configured load task run synchronously — the D6
        // thread collapse) or the in-game menu 18.
        if g.canvas.hud_action_id >= 0 {
            let _ = crate::canvas::dispatch_trigger(g, 10, 0, 0, 0, 0, true, clock);
            let (mx, sx, sy) = (
                g.canvas.hud_action_id,
                g.canvas.quest_marker_spawn_x,
                g.canvas.quest_marker_spawn_y,
            );
            crate::level_load_task::configure_map_load(g, mx, sx, sy, false);
            crate::level_load_task::run(g, clock); // new Thread(load_task).start()
        } else if (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 > 0 {
            g.shell.info_lines.clear(); // removeAllElements()
            crate::shell_menu::set_menu_state(g, 18);
            g.shell.hud_overlay_active = true;
        }
    } else if !is_action(g, 65) {
        move_intent_mapping(g);
    } else if g.canvas.hud_action_id >= 0 {
        // The a(65)-fire teleport twin of the a(45) arm (batch 6).
        let _ = crate::canvas::dispatch_trigger(g, 10, 0, 0, 0, 0, true, clock);
        let (mx, sx, sy) = (
            g.canvas.hud_action_id,
            g.canvas.quest_marker_spawn_x,
            g.canvas.quest_marker_spawn_y,
        );
        crate::level_load_task::configure_map_load(g, mx, sx, sy, false);
        crate::level_load_task::run(g, clock); // new Thread(load_task).start()
    } else {
        // a(65) fire (batch 6): the interaction switch over the probe result
        // (`f148b` = pick_object_kind), then the movement mapping repeats
        // (the bytecode duplicates the block; the Rust shares move_intent_mapping).
        if g.canvas.pick_object_kind >= 0 && g.canvas.combat_target == -1 {
            match g.canvas.pick_object_kind {
                0 => {
                    // PICK UP, then re-probe under the player.
                    let idx = g.canvas.interaction_target_id;
                    let _ = crate::canvas::pick_up_object(g, idx, clock);
                    g.canvas.pick_object_kind = -1;
                    g.canvas.interaction_target_id = -1;
                    let p0 = g.canvas.player_state[0];
                    crate::world::probe_interaction(
                        g,
                        (p0 & 0xFFFF) as i16 as i32,
                        ((p0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
                    );
                }
                1 => {
                    // TALK: face the NPC toward the player, run its type-9
                    // trigger, else open its stock line (the def-13 class picks
                    // the line pool + speaker; the def-0 149 guard overrides).
                    let ti = g.canvas.interaction_target_id as usize;
                    let npc = ((crate::world::entity_row(g, g.world.entities[ti])[2]
                        & (0xFFFF0000u32 as i32))
                        >> 16) as i16 as i32;
                    let p0 = g.canvas.player_state[0];
                    let px = (p0 & 0xFFFF) as i16 as i32;
                    let py = ((p0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
                    let n0 = g.canvas.npc_entities[npc as usize][0];
                    let nx = (n0 & 0xFFFF) as i16 as i32;
                    let ny = ((n0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
                    let face = if py > ny {
                        2
                    } else if py < ny {
                        0
                    } else if px < nx {
                        3
                    } else {
                        1
                    };
                    g.canvas.npc_entities[npc as usize][27] &= 0xFFFF0000u32 as i32;
                    g.canvas.npc_entities[npc as usize][27] |= face;
                    if !crate::canvas::dispatch_trigger(g, 9, npc, 0, 0, 0, false, clock) {
                        let target = crate::world::entity_row(g, g.world.entities[ti]).clone();
                        let def_flags = crate::world::entity_descriptor(g, &target)
                            .expect("talk: the target has a descriptor")[13];
                        let mut line = 0i32;
                        let mut speaker = 114i32;
                        g.canvas.conversation_name_id = -1;
                        if (def_flags & 8) != 0 {
                            line = crate::shell_random::random_in_range(g, 114, 116);
                            speaker = 125;
                        } else if (def_flags & 4) != 0 {
                            line = crate::shell_random::random_in_range(g, 111, 113);
                            speaker = 114;
                        } else if (def_flags & 2) != 0 {
                            line = crate::shell_random::random_in_range(g, 108, 110);
                            speaker = 116;
                        } else if (def_flags & 1) != 0 {
                            line = crate::shell_random::random_in_range(g, 104, 107);
                            speaker = 116;
                        }
                        let npc_row = g.canvas.npc_entities[npc as usize].clone();
                        if crate::world::entity_descriptor(g, &npc_row)
                            .expect("talk: the npc has a descriptor")[0]
                            == 149
                        {
                            speaker = 123;
                        }
                        g.canvas.dialogue_from_world_e = true; // e = true
                        crate::canvas::start_conversation(g, speaker, line, None, clock);
                    }
                }
                3..=6 => {
                    // DOOR/LOCK: the key-item try, the lockpick minigame, or the
                    // plain open — then re-probe.
                    let ti = g.canvas.interaction_target_id as usize;
                    let mut mask = crate::world::door_mask_read(g);
                    let door8 = crate::world::entity_row(g, g.world.entities[ti])[8];
                    let bit = ((door8 >> 8) & 0xFF) as i8 as i32;
                    if (mask & (1i32 << bit)) == 0 {
                        let key_item = ((door8 >> 16) & 0xFF) as i8 as i32;
                        let mut pick_item = ((door8 >> 24) & 0xFF) as i8 as i32;
                        if (mask & (1i32 << (bit + 1))) != 0 {
                            if key_item > 0 {
                                let inv_len = g.canvas.inventory[5].len();
                                for i in 0..inv_len {
                                    let slot_ref = g.canvas.inventory[5][i][4];
                                    if slot_ref < 0
                                        || g.canvas.def_c[slot_ref as usize][4] != key_item
                                    {
                                        continue;
                                    }
                                    mask |= 1i32 << bit;
                                    let hi2 = ((crate::world::entity_row(g, g.world.entities[ti])
                                        [2]
                                        & (0xFFFF0000u32 as i32))
                                        >> 16) as i16
                                        as i32;
                                    let kind = (crate::world::entity_row(g, g.world.entities[ti])
                                        [8]
                                        & 0xFF) as i8
                                        as i32;
                                    let _ = crate::canvas::dispatch_trigger(
                                        g, 12, 7, hi2, kind, 0, false, clock,
                                    );
                                    crate::world::mark_entity_anim_dirty(
                                        g,
                                        g.world.entities[ti],
                                        false,
                                    );
                                    if kind == 5 {
                                        crate::world::entity_row_mut(g, g.world.entities[ti])[3] |=
                                            0x8000;
                                        crate::world::register_in_occupancy_grid(
                                            g,
                                            g.world.entities[ti],
                                            true,
                                        );
                                        g.canvas.world_flag_n = true;
                                    }
                                    crate::shell_sound::request_sound(g, 9, clock);
                                    pick_item = 0;
                                    crate::world::door_mask_write(g, mask);
                                    break;
                                }
                                if (mask & (1i32 << bit)) == 0 {
                                    crate::shell_sound::request_sound(g, 31, clock);
                                    let hi2 = ((crate::world::entity_row(g, g.world.entities[ti])
                                        [2]
                                        & (0xFFFF0000u32 as i32))
                                        >> 16) as i16
                                        as i32;
                                    let _ = crate::canvas::dispatch_trigger(
                                        g, 12, 7, hi2, 1, 0, false, clock,
                                    );
                                }
                            }
                            if pick_item > 0 {
                                open_lockpick(g, g.canvas.interaction_target_id); // h(ai)
                                if g.canvas.lockpick_start_count == 0 {
                                    crate::shell_sound::request_sound(g, 31, clock);
                                }
                            }
                        } else if key_item > 0 || pick_item > 0 {
                            mask |= 1i32 << (bit + 1);
                            let hi2 = ((crate::world::entity_row(g, g.world.entities[ti])[2]
                                & (0xFFFF0000u32 as i32))
                                >> 16) as i16 as i32;
                            let _ =
                                crate::canvas::dispatch_trigger(g, 12, 7, hi2, 1, 0, false, clock);
                            crate::shell_sound::request_sound(g, 31, clock);
                        } else {
                            mask |= 1i32 << bit;
                            let hi2 = ((crate::world::entity_row(g, g.world.entities[ti])[2]
                                & (0xFFFF0000u32 as i32))
                                >> 16) as i16 as i32;
                            let kind = (crate::world::entity_row(g, g.world.entities[ti])[8] & 0xFF)
                                as i8 as i32;
                            let _ = crate::canvas::dispatch_trigger(
                                g, 12, 7, hi2, kind, 0, false, clock,
                            );
                            crate::world::mark_entity_anim_dirty(g, g.world.entities[ti], false);
                            if kind == 5 {
                                crate::world::entity_row_mut(g, g.world.entities[ti])[3] |= 0x8000;
                                crate::world::register_in_occupancy_grid(
                                    g,
                                    g.world.entities[ti],
                                    true,
                                );
                                g.canvas.world_flag_n = true;
                            }
                            crate::shell_sound::request_sound(g, 9, clock);
                        }
                    }
                    crate::world::door_mask_write(g, mask);
                    let p0 = g.canvas.player_state[0];
                    crate::world::probe_interaction(
                        g,
                        (p0 & 0xFFFF) as i16 as i32,
                        ((p0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
                    );
                }
                7 => {
                    // SHOP/TRADE: the type-12/8 trigger override, else open the
                    // menu-21 container list on the first stocked tab.
                    let ti = g.canvas.interaction_target_id as usize;
                    let hi2 = ((crate::world::entity_row(g, g.world.entities[ti])[2]
                        & (0xFFFF0000u32 as i32))
                        >> 16) as i16 as i32;
                    if !crate::canvas::dispatch_trigger(g, 12, 7, hi2, 8, 0, false, clock) {
                        let target = crate::world::entity_row(g, g.world.entities[ti]).clone();
                        g.shell.container_tab = if (target[3] & 0x20) != 0 && (target[13] & 2) == 0
                        {
                            crate::world::first_occupied_q_slot(g)
                        } else {
                            0
                        };
                        g.shell.info_lines.clear();
                        crate::shell_menu::set_menu_state(g, 21);
                        g.shell.hud_overlay_active = true;
                    }
                }
                _ => {}
            }
            crate::canvas::reset_key_release_state(g); // A()
            clear_action_state(g); // the action-state fold
        }
        move_intent_mapping(g); // the repeated movement block
    }
}

/// `c.af:()V` — `message_box_input`. The `Y` arm taken while a modal message box is
/// up (`in_message_box`). The two soft keys dismiss the box: pressing LEFT (`a(80)`)
/// with a real left action (`soft_key_left_action != 106`) clears the box
/// (`in_message_box`/`pause_key_armed`) and runs that action via
/// [`crate::shell_menu::menu_action`]; RIGHT (`a(85)`) is the mirror with
/// `soft_key_right_action`. The `pause_key_armed` (jadx `f207A`) branch — the
/// QUANTITY-SPINNER numeric entry: the `+`/`-` step (`a(116)`/`a(117)`) that wraps
/// `spinner_value` around `[spinner_min, spinner_max]`, digit accumulation into
/// `spinner_input_buffer` (parsed + clamped), and the clear (`a(95)`) — is ported
/// (inc-40-A); a plain box never sets `pause_key_armed`. Always ends with
/// `reset_key_release_state` (`A()`). Numeric shape (R8): `[iadd, isub]` — the
/// `f216O++`/`--`; the dismiss path is arithmetic-free.
/// `c.U:()V` — `conversation_input`, the `Y` conversation arm. Reading-mode controls
/// (a choiceless narration line — the increment-29 headline): FIRE / soft
/// (`a(80)`/`a(65)`) advances the line ([`conversation_advance`](crate::canvas::conversation_advance),
/// `c.H`) once the grace timer (`conversation_advance_after`) has elapsed; UP
/// (`a(55)`) / DOWN (`a(60)`) scroll the text (`font_offset_table[29]` = `g[29]`, ±
/// the font-2 line height); LEFT (`a(61)`) / RIGHT (`a(62)`) leave / enter the choice
/// list when the script offered choices. Choice mode scrolls through the list and
/// FIRE selects the indexed branch. Ends with
/// `reset_key_release_state` (`c.A`).
fn conversation_input(g: &mut Game, clock: &dyn Clock) {
    // if (a(80) || a(65)) { if (B || a.isEmpty()) { if (b<0 || now>=b) H(); } else B=true; }
    if is_action(g, 80) || is_action(g, 65) {
        if g.canvas.conversation_choice_mode || g.canvas.conversation_choices.is_empty() {
            if g.canvas.conversation_advance_after < 0
                || clock.current_time_millis() >= g.canvas.conversation_advance_after
            {
                crate::canvas::conversation_advance(g); // c.H()
            }
        } else {
            g.canvas.conversation_choice_mode = true; // B = true (enter the choice list)
        }
    }
    // if (a(55)) { if (B) {choice-up} else { g[29] += lineH; } }
    if is_action(g, 55) {
        if g.canvas.conversation_choice_mode {
            conversation_choice_up(g);
        } else {
            let by = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32;
            g.canvas.font_offset_table[29] =
                (g.canvas.font_offset_table[29] as i32).wrapping_add(by) as i16;
        }
    }
    // if (a(60)) { if (B) {choice-down} else { g[29] -= lineH; } }
    if is_action(g, 60) {
        if g.canvas.conversation_choice_mode {
            conversation_choice_down(g);
        } else {
            let by = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32;
            g.canvas.font_offset_table[29] =
                (g.canvas.font_offset_table[29] as i32).wrapping_sub(by) as i16;
        }
    }
    // if (B && a(61)) B = false;
    if g.canvas.conversation_choice_mode && is_action(g, 61) {
        g.canvas.conversation_choice_mode = false;
    }
    // if (!B && a(62) && !a.isEmpty()) B = true;
    if !g.canvas.conversation_choice_mode
        && is_action(g, 62)
        && !g.canvas.conversation_choices.is_empty()
    {
        g.canvas.conversation_choice_mode = true;
    }
    crate::canvas::reset_key_release_state(g); // A()
}

/// The `c.U` UP arm (`a(55)`) while in choice mode (`B`): move the choice selection
/// (`conversation_choice_index`, `az`) toward the top of the list, scrolling the
/// window (`conversation_scroll_i`, `i`) when the content overflows the region
/// (`conversation_content_height > conversation_region_h`, `G > z`). When the content
/// fits, it is a plain `--az`. Wraps to the last choice at the top. A faithful
/// transliteration of `c.U`'s `a(55)` `B` branch; `az` is the one owner opcode 51
/// reads to take the chosen branch (R4).
fn conversation_choice_up(g: &mut Game) {
    let by = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32; // (byte)(f[2]>>16&0xFF)
    let z = g.canvas.conversation_region_h; // z
    let scroll = g.canvas.conversation_content_height > z; // bl2 = G > z
    if scroll {
        let mut n4 = g
            .canvas
            .conversation_region_y
            .wrapping_add(g.canvas.conversation_scroll_i); // au + i
        let mut bl = false;
        let az = g.canvas.conversation_choice_index;
        if az - 1 < 0 {
            for n in 0..az {
                n4 = n4.wrapping_add(choice_lines(g, n).wrapping_mul(by).wrapping_add(10));
            }
            if n4 >= g.canvas.conversation_region_y {
                g.canvas.conversation_choice_index -= 1;
            }
            bl = true;
        } else {
            for n in 0..az {
                n4 = n4.wrapping_add(choice_lines(g, n).wrapping_mul(by).wrapping_add(10));
            }
            // a.elementAt(az); — the discarded bounds probe: retail throws when az
            // is out of range (in-range by this arm's guard), kept as an index.
            let _ = &g.canvas.conversation_choices[az as usize];
            if n4 > z / 2 {
                g.canvas.conversation_choice_index -= 1;
                bl = true;
            }
        }
        g.canvas.conversation_scroll_i = g.canvas.conversation_scroll_i.wrapping_add(by); // i += by
        if g.canvas.conversation_scroll_i > 0 {
            g.canvas.conversation_scroll_i = 0;
            if !bl {
                g.canvas.conversation_choice_index -= 1;
            }
        }
    } else {
        g.canvas.conversation_choice_index -= 1; // --az
    }
    if g.canvas.conversation_choice_index < 0 {
        g.canvas.conversation_choice_index = g.canvas.conversation_choices.len() as i32 - 1;
        if scroll {
            g.canvas.conversation_scroll_i = z.wrapping_sub(g.canvas.conversation_content_height);
            // i = z - G
        }
    }
}

/// The `c.U` DOWN arm (`a(60)`) while in choice mode (`B`): move the selection down,
/// scrolling the window when the content overflows the region. When the content fits,
/// a plain `++az`. Wraps to the first choice at the bottom. The DOWN twin of
/// [`conversation_choice_up`].
fn conversation_choice_down(g: &mut Game) {
    let by = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32;
    let z = g.canvas.conversation_region_h;
    let scroll = g.canvas.conversation_content_height > z; // bl2 = G > z
    if scroll {
        let mut n4 = g
            .canvas
            .conversation_region_y
            .wrapping_add(g.canvas.conversation_scroll_i); // au + i
        let mut bl = false;
        let az = g.canvas.conversation_choice_index;
        let n2 = az + 1;
        if n2 >= g.canvas.conversation_choices.len() as i32 {
            for n in 0..az {
                n4 = n4.wrapping_add(choice_lines(g, n).wrapping_mul(by).wrapping_add(10));
            }
            // n3 = n4 + a[az].length*by + 20 + b[1695]
            let n3 = n4
                .wrapping_add(choice_lines(g, az).wrapping_mul(by))
                .wrapping_add(20)
                .wrapping_add(g.canvas.sprite_meta[1695] as i32);
            if n3 <= g.canvas.conversation_region_y.wrapping_add(z) {
                g.canvas.conversation_choice_index += 1;
            }
            bl = true;
        } else {
            for n in 0..n2 {
                n4 = n4.wrapping_add(choice_lines(g, n).wrapping_mul(by));
            }
            // a.elementAt(n2); — the discarded bounds probe (in-range by the
            // branch condition), kept as an index like retail's throwing read.
            let _ = &g.canvas.conversation_choices[n2 as usize];
            if n4 < g.canvas.conversation_region_y.wrapping_add(z / 2) {
                g.canvas.conversation_choice_index += 1;
                bl = true;
            }
        }
        g.canvas.conversation_scroll_i = g.canvas.conversation_scroll_i.wrapping_sub(by); // i -= by
        if g.canvas.conversation_scroll_i < z.wrapping_sub(g.canvas.conversation_content_height) {
            g.canvas.conversation_scroll_i = z.wrapping_sub(g.canvas.conversation_content_height);
            if !bl {
                g.canvas.conversation_choice_index += 1;
            }
        }
    } else {
        g.canvas.conversation_choice_index += 1; // ++az
    }
    if g.canvas.conversation_choice_index >= g.canvas.conversation_choices.len() as i32 {
        g.canvas.conversation_choice_index = 0;
        g.canvas.conversation_scroll_i = 0;
    }
}

/// The number of word-wrapped lines in choice `n` (`((String[])a.elementAt(n)).length`).
fn choice_lines(g: &Game, n: i32) -> i32 {
    g.canvas.conversation_choices[n as usize].len() as i32
}

fn message_box_input(g: &mut Game, clock: &dyn Clock) {
    // if (a(80) && L != 106) { f206t = false; f207A = false; HG.q(L); }
    if is_action(g, 80) && g.canvas.soft_key_left_action != 106 {
        g.canvas.in_message_box = false;
        g.canvas.pause_key_armed = false;
        crate::shell_menu::menu_action(g, g.canvas.soft_key_left_action, clock);
    }
    // if (a(85) && aB != 106) { f206t = false; f207A = false; HG.q(aB); }
    if is_action(g, 85) && g.canvas.soft_key_right_action != 106 {
        g.canvas.in_message_box = false;
        g.canvas.pause_key_armed = false;
        crate::shell_menu::menu_action(g, g.canvas.soft_key_right_action, clock);
    }
    if g.canvas.pause_key_armed {
        // f207A: the QUANTITY-SPINNER numeric entry — the `+`/`-` step, digit
        // accumulation, and clear, all over `spinner_value` (`f216O`) within the
        // range `[spinner_min, spinner_max]` (`ar`/`f215K`).
        let mut z2 = false; // boolean z2 = false;
        if is_action(g, 116) {
            // "+" (a(116)): step up, WRAPPING past the max back to the min.
            g.canvas.spinner_value = g.canvas.spinner_value.wrapping_add(1); // f216O++
            if g.canvas.spinner_value > g.canvas.spinner_max {
                g.canvas.spinner_value = g.canvas.spinner_min; // f216O = ar
            }
            g.canvas.spinner_input_buffer = String::new(); // f210b = ""
        }
        if is_action(g, 117) {
            // "-" (a(117)): step down, WRAPPING below the min back to the max.
            g.canvas.spinner_value = g.canvas.spinner_value.wrapping_sub(1); // f216O--
            if g.canvas.spinner_value < g.canvas.spinner_min {
                g.canvas.spinner_value = g.canvas.spinner_max; // f216O = f215K
            }
            g.canvas.spinner_input_buffer = String::new(); // f210b = ""
        }
        // The digit keys append to the buffer (Java `a(118)`=0, `a(101..104)`=1..4,
        // `a(115)`=5, `a(105..108)`=6..9), in that order, and raise `z2` to reparse.
        for (code, digit) in [
            (118, '0'),
            (101, '1'),
            (102, '2'),
            (103, '3'),
            (104, '4'),
            (115, '5'),
            (105, '6'),
            (106, '7'),
            (107, '8'),
            (108, '9'),
        ] {
            if is_action(g, code) {
                g.canvas.spinner_input_buffer.push(digit); // f210b += "<digit>"
                z2 = true;
            }
        }
        if is_action(g, 95) {
            // clear (a(95)): empty the buffer and zero the value.
            g.canvas.spinner_input_buffer = String::new(); // f210b = ""
            g.canvas.spinner_value = 0; // f216O = 0
        }
        if z2 {
            // f216O = Integer.parseInt(f210b) (0 on failure), clamped to [ar, f215K].
            g.canvas.spinner_value = g.canvas.spinner_input_buffer.parse::<i32>().unwrap_or(0);
            if g.canvas.spinner_value < g.canvas.spinner_min {
                g.canvas.spinner_value = g.canvas.spinner_min;
                g.canvas.spinner_input_buffer = String::new();
            } else if g.canvas.spinner_value > g.canvas.spinner_max {
                g.canvas.spinner_value = g.canvas.spinner_max;
                g.canvas.spinner_input_buffer = String::new();
            }
        }
    }
    crate::canvas::reset_key_release_state(g); // A()
}

/// `c.d:()Z` — `check_cheat_code`. The paused cheat-code matcher: compares the
/// accumulated code (`cheat_code_accum`, jadx `e`) against the nine magic
/// constants and applies the matched cheat (batch 9 — the collapse is retired):
/// god-mode toggle `v`, HP-to-zero, the four stat grants + the two 10-point
/// grants via [`crate::world::apply_stat_delta`] over the one `player_state`
/// owner, the kill-locked-target 10000-damage hit
/// ([`crate::npc::apply_hp_damage`] on `combat_target`), and the 1000-gold
/// grant ([`crate::canvas::add_gold`]). Retail then buzzes the Nokia
/// `DeviceControl.startVibra(50, 500)` when the vibra setting is on
/// (`test_context(3)`); the device adapter records the corresponding host op.
/// Every matched code returns `true` so the caller resets the
/// accumulator — EXCEPT the `41297607096` (stat-24) code, which returns
/// `false` in retail (a faithful quirk: that code re-applies on every
/// following keypress until the accumulator shifts it out).
fn check_cheat_code(g: &mut Game) -> bool {
    let e = g.canvas.cheat_code_accum;
    if e == 2579220938 {
        g.canvas.god_mode = !g.canvas.god_mode; // v = !v
        if crate::shell_sound::test_context(g, 3) {
            let _ = g.shell.device_control.start_vibra(50, 500);
        }
        return true;
    }
    if e == 2578033336 {
        // w[12] = (w[12] & -65536) | 0 — current HP to zero.
        g.canvas.player_state[12] &= 0xFFFF0000u32 as i32;
        if crate::shell_sound::test_context(g, 3) {
            let _ = g.shell.device_control.start_vibra(50, 500);
        }
        return true;
    }
    if e == 41284439224 {
        let god = g.canvas.god_mode;
        crate::world::apply_stat_delta(4, 5, true, false, &mut g.canvas.player_state, god);
        if crate::shell_sound::test_context(g, 3) {
            let _ = g.shell.device_control.start_vibra(50, 500);
        }
        return true;
    }
    if e == 659427265720 {
        let god = g.canvas.god_mode;
        crate::world::apply_stat_delta(5, 5, true, false, &mut g.canvas.player_state, god);
        if crate::shell_sound::test_context(g, 3) {
            let _ = g.shell.device_control.start_vibra(50, 500);
        }
        return true;
    }
    if e == 10555380766664 {
        let god = g.canvas.god_mode;
        crate::world::apply_stat_delta(2, 10, true, false, &mut g.canvas.player_state, god);
        if crate::shell_sound::test_context(g, 3) {
            let _ = g.shell.device_control.start_vibra(50, 500);
        }
        return true;
    }
    if e == 41297607096 {
        let god = g.canvas.god_mode;
        crate::world::apply_stat_delta(24, 10, true, false, &mut g.canvas.player_state, god);
        if crate::shell_sound::test_context(g, 3) {
            let _ = g.shell.device_control.start_vibra(50, 500);
        }
        return false; // the retail quirk: this code does NOT reset the accumulator.
    }
    if e == 41217071517 {
        let god = g.canvas.god_mode;
        crate::world::apply_stat_delta(3, 10, true, false, &mut g.canvas.player_state, god);
        if crate::shell_sound::test_context(g, 3) {
            let _ = g.shell.device_control.start_vibra(50, 500);
        }
        return true;
    }
    if e == 659437426872 {
        if g.canvas.combat_target >= 0 {
            let target = crate::game::EntityRef {
                src: crate::game::EntitySource::Npc,
                row: g.canvas.combat_target as usize,
            };
            let attacker = g.canvas.player_state.clone();
            let _ = crate::npc::apply_hp_damage(g, 10000, target, &attacker);
        }
        if crate::shell_sound::test_context(g, 3) {
            let _ = g.shell.device_control.start_vibra(50, 500);
        }
        return true;
    }
    if e != 41230911865 {
        return false;
    }
    let _ = crate::canvas::add_gold(g, 1000); // k(1000)
    if crate::shell_sound::test_context(g, 3) {
        let _ = g.shell.device_control.start_vibra(50, 500);
    }
    true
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
    fn matched_cheat_emits_vibration_only_when_context_three_is_enabled() {
        let mut enabled = fresh();
        enabled.shell.context_register[3] = 1;
        enabled.canvas.cheat_code_accum = 2579220938;
        assert!(check_cheat_code(&mut enabled));
        assert_eq!(
            enabled.shell.device_control.ops(),
            &[gothic_me::HostDeviceOp::StartVibra {
                freq: 50,
                duration_ms: 500,
            }]
        );

        let mut disabled = fresh();
        disabled.canvas.cheat_code_accum = 2579220938;
        assert!(check_cheat_code(&mut disabled));
        assert!(disabled.shell.device_control.ops().is_empty());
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
            g.canvas.slide_timer_ms = 12345;
            key_pressed(&mut g, B_DOWN);
            assert_eq!(g.canvas.slide_timer_ms, 0, "state {state} resets attract");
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
    fn menu_109_shortcut_on_container_toggles_to_inventory_g120() {
        // G-120: c.Y@1178 is `getstatic HG.a:S (current_menu_id); bipush 21;
        // if_icmpne` then `bipush 19; invokestatic HG.g (set_menu_state)`. The
        // a(109) shortcut on the CONTAINER/SHOP screen (menu 21) toggles to the
        // inventory (menu 19). The port had tested `current_menu_id == 19`, so it
        // wrongly took the `else if (menu_flags & 1)` arm and re-opened menu 21.
        //
        // set_menu_state assigns current_menu_id BEFORE (re)building the row model,
        // so the target id is observable even though the rebuild needs real content
        // (build_menu_strings panics on a bare Game); catch that and read the id.
        let target = |menu: i16| -> i16 {
            let mut g = fresh();
            g.shell.menu_selected_index = -1; // skip the directional-nav preamble
            let row109 = action_row_index(&g, 109) as usize;
            g.canvas.action_state[row109] = 5; // arm a(109) as a fresh edge
            g.shell.current_menu_id = menu;
            g.shell.menu_flags = 1; // a HUD flag set (the &&-guard passes)
            let prev = std::panic::take_hook();
            std::panic::set_hook(Box::new(|_| {})); // silence the rebuild panic
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                menu_input_arm(&mut g, &gothic_jvm::VirtualClock::new(0));
            }));
            std::panic::set_hook(prev);
            g.shell.current_menu_id
        };
        // On the container/shop screen (21): the fixed guard toggles to inventory 19.
        assert_eq!(
            target(21),
            19,
            "a(109) on the container screen (21) must set_menu_state(19)"
        );
        // Control — any other screen with (menu_flags & 1) takes the else arm to 21.
        assert_eq!(
            target(23),
            21,
            "a(109) off the container screen takes the else arm to set_menu_state(21)"
        );
    }

    /// Drive a device key through the edge machine into an armed action, then run
    /// the world case-6 arm once and return the game. `world_state6` puts the game
    /// in the in-world state with no menu/lock so `process_input_actions` reaches
    /// `world_case6_input`.
    fn world_state6() -> Game {
        let mut g = fresh();
        g.canvas.game_state = 6; // I == 6 (in-world tick)
        g.shell.hud_overlay_active = false; // f39l = false -> world arm, not menu
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[12] = 1; // (short) w[12] > 0 (a live map)
        g
    }

    /// Run the real world TALK arm for one synthetic NPC definition and return
    /// `(portrait sprite, resolved name id, selected stock line)`.
    fn talk_identity(def_flags: i32, name_id: i32) -> (i32, i32) {
        use crate::game::{EntityRef, EntitySource};

        let mut g = world_state6();
        g.canvas.screen_width = 240;
        g.canvas.screen_height = 320;
        g.canvas.conversation_region_x = 10;
        g.canvas.conversation_region_y = 20;
        g.canvas.conversation_region_w = 200;
        g.canvas.conversation_region_h = 100;
        g.canvas.sprite_meta = vec![0i16; 1700];
        g.canvas.fonts = vec![Some(gothic_me::Font::get_default_font()); 3];
        g.canvas.font_metrics = vec![0, 0, 8 << 16];
        g.shell.language_strings[0] = Some(vec![Some(String::new()); 500]);

        let mut def = vec![0i32; 30];
        def[0] = name_id;
        def[13] = def_flags;
        g.canvas.npc_defs = vec![def];

        let mut npc = vec![0i32; 32];
        npc[2] = 0; // high short is this NPC's index in c.q
        npc[3] = 0x20; // creature descriptor -> npc_defs[row[11]]
        npc[11] = 0;
        g.canvas.npc_entities = vec![npc];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Npc,
            row: 0,
        }];
        g.canvas.pick_object_kind = 1;
        g.canvas.interaction_target_id = 0;
        g.canvas.combat_target = -1;
        let fire_row = action_row_index(&g, 65) as usize;
        g.canvas.action_state[fire_row] = 5;

        world_case6_input(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert!(
            g.canvas.in_conversation,
            "the TALK arm did not open dialogue"
        );
        (g.canvas.conversation_speaker, g.canvas.conversation_name_id)
    }

    #[test]
    fn generic_talk_keeps_each_npc_name_and_portrait_class_distinct() {
        // This is the missing multi-NPC behavioral oracle: all five retail flag
        // classes plus the name-149 portrait override pass through the same
        // descriptor chain. A constant portrait or a split name field makes at
        // least two rows collapse and fails this matrix.
        for (flags, name, portrait) in [
            (0, 300, 114),
            (1, 301, 116),
            (2, 302, 116),
            (4, 303, 114),
            (8, 304, 125),
            (8, 149, 123),
        ] {
            let (actual_portrait, actual_name) = talk_identity(flags, name);
            assert_eq!(
                actual_portrait, portrait,
                "wrong portrait for flags {flags:#x}"
            );
            assert_eq!(actual_name, name, "NPC descriptor name was not preserved");
        }
    }

    #[test]
    fn world_case6_maps_direction_keys_to_movement_intent_flags() {
        // A DOWN key (device -2 -> button 3) fires action 20 (move down). After the
        // two-tick latency the world case-6 arm sets move_intent_down and no other.
        let mut g = world_state6();
        key_pressed(&mut g, B_DOWN); // records button 3 press
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0)); // tick 1: arms the edges (no flag yet)
        assert!(
            !g.canvas.move_intent_down,
            "not armed until the edge pass completes"
        );
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0)); // tick 2: is_action(20) fires -> flag set
        assert!(g.canvas.move_intent_down, "DOWN sets move_intent_down");
        // R3: a DOWN key must not set any orthogonal intent.
        assert!(!g.canvas.move_intent_up, "DOWN must not set move_intent_up");
        assert!(!g.canvas.move_intent_left);
        assert!(!g.canvas.move_intent_right);
    }

    #[test]
    fn world_case6_up_key_maps_to_move_intent_up() {
        // The UP key (device -1 -> button 0) fires action 15 (move up).
        let mut g = world_state6();
        key_pressed(&mut g, B_UP);
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0));
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert!(g.canvas.move_intent_up, "UP sets move_intent_up");
        assert!(
            !g.canvas.move_intent_down,
            "UP must not set move_intent_down"
        );
    }

    #[test]
    fn world_case6_no_key_leaves_intent_clear() {
        // A control: ticking the world arm with no key pressed sets no intent.
        let mut g = world_state6();
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0));
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0));
        assert!(!g.canvas.move_intent_up);
        assert!(!g.canvas.move_intent_down);
        assert!(!g.canvas.move_intent_left);
        assert!(!g.canvas.move_intent_right);
        assert!(!g.canvas.move_intent_walk);
    }

    #[test]
    fn a_soft_key_dismisses_the_message_box() {
        // A message box is up (in-world, not paused): the LEFT soft key (device -6
        // -> button 18 -> action 80) dismisses it and runs its close action.
        let mut g = world_state6();
        g.canvas.in_message_box = true; // f206t
        g.canvas.soft_key_left_action = 11; // L = 11 (close the overlay)
        g.canvas.soft_key_right_action = 106; // aB = none

        key_pressed(&mut g, -6); // left soft key down
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0)); // arms the edge (no dismiss yet)
        assert!(g.canvas.in_message_box, "dismissed before the edge armed");
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0)); // is_action(80) fires -> dismiss

        assert!(
            !g.canvas.in_message_box,
            "the left soft key did not dismiss the message box"
        );
    }

    #[test]
    fn the_pause_key_toggles_pause_through_the_input_path() {
        // The PAUSE key (device 48 -> button 5 -> action 90) enters pause, and a
        // second press resumes — both through the real controller, no boundary panic
        // (the paused cheat-code arm accumulates but never matches).
        let mut g = world_state6();
        let clock = gothic_jvm::VirtualClock::new(0);

        key_pressed(&mut g, 48); // pause key down
        process_input_actions(&mut g, &clock); // arm action 90
        assert!(!g.canvas.paused, "not paused until the edge fires");
        process_input_actions(&mut g, &clock); // is_action(90) -> enter pause
        assert!(g.canvas.paused, "the pause key did not enter pause");

        // Resume: release then re-press the pause key.
        key_released(&mut g, 48);
        process_input_actions(&mut g, &clock); // retire the held button
        key_pressed(&mut g, 48);
        process_input_actions(&mut g, &clock); // arm
        process_input_actions(&mut g, &clock); // fire -> resume
        assert!(!g.canvas.paused, "the pause key did not resume");
    }

    #[test]
    fn a_no_action_soft_key_leaves_the_message_box_open() {
        // R3 control: with L == 106 (no action) the soft key does NOT dismiss —
        // proving the dismiss is gated on a real action id.
        let mut g = world_state6();
        g.canvas.in_message_box = true;
        g.canvas.soft_key_left_action = 106; // no action
        g.canvas.soft_key_right_action = 106;

        key_pressed(&mut g, -6);
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0));
        process_input_actions(&mut g, &gothic_jvm::VirtualClock::new(0));

        assert!(
            g.canvas.in_message_box,
            "a no-action soft key must leave the box open"
        );
    }

    /// A synthetic locked door + two lockpicks: the ported minigame walks the
    /// pattern to completion and opens the door over the one owners.
    fn lockpick_world() -> Game {
        use crate::game::{EntityRef, EntitySource};
        let mut g = fresh();
        crate::canvas::alloc_core_arrays(&mut g);
        // Two lockpicks: def_r[3] col-6 = 20 (the lockpick def class).
        g.canvas.def_r = vec![vec![0i32; 8]; 4];
        g.canvas.def_r[3][6] = 20;
        g.canvas.inventory[2][0][4] = 3;
        g.canvas.inventory[2][0][3] = 0x100;
        g.canvas.inventory[2][0][6] = 2;
        // The locked door: kind 3, mask bit 2, pick difficulty 3 (col 8);
        // pattern bits 0b101 (col 9 HIGH: pins 0/2 step RIGHT, pin 1 LEFT).
        let mut door = vec![0i32; 32];
        door[8] = (3 << 24) | (2 << 8) | 3;
        door[9] = 0b101 << 16;
        door[2] = 5 << 16; // the master id the trigger dispatch reads
        g.canvas.placement_category_0 = vec![door];
        g.world.entities.push(EntityRef {
            src: EntitySource::Cat0,
            row: 0,
        });
        // The world the completion tail touches: area 0's door mask + the probe.
        g.canvas.player_state[11] = 0;
        g.canvas.level_bitmask_n = vec![0];
        g.canvas.player_state[0] = (2 & 0xFFFF) | (2 << 16);
        g.world.dim0 = 5;
        g.world.dim1 = 5;
        g.world.entity_spatial_grid = vec![vec![-1; 5]; 5];
        g.canvas.trigger_table = vec![vec![0i32; 7]]; // the c.t guard
        g.canvas.player_state[25] = 200; // skill: threshold < 0 -> a pick never breaks
        g
    }

    fn step(g: &mut Game, action: i32, clock: &gothic_jvm::VirtualClock) {
        let row = action_row_index(g, action);
        assert!(row >= 0, "action {action} unmapped");
        g.canvas.action_state[row as usize] = 5;
        lockpick_input(g, clock);
        g.canvas.action_state[row as usize] = 0;
    }

    #[test]
    fn lockpick_pattern_walk_opens_the_door_over_the_one_owners() {
        let mut g = lockpick_world();
        let clock = gothic_jvm::VirtualClock::new(0);
        open_lockpick(&mut g, 0);
        assert!(g.canvas.lockpick_open, "the modal did not open");
        assert_eq!(g.canvas.lockpick_count, 2);
        assert_eq!(g.canvas.lockpick_pattern_len, 3);
        assert_eq!(g.canvas.lockpick_caption.as_deref(), Some(" x 2"));

        // Pattern 0b101: pin 0 RIGHT (62), pin 1 LEFT (61), pin 2 RIGHT (62).
        step(&mut g, 62, &clock);
        assert_eq!(g.canvas.lockpick_progress, 1);
        step(&mut g, 61, &clock);
        assert_eq!(g.canvas.lockpick_progress, 2);
        step(&mut g, 62, &clock); // completes: the door opens

        assert!(!g.canvas.lockpick_open, "the modal did not close");
        assert_ne!(
            g.canvas.level_bitmask_n[0] & (1 << 2),
            0,
            "the door-consumed mask bit did not set"
        );
        assert_eq!(
            g.canvas.inventory[2][0][6], 2,
            "a clean open must not consume picks"
        );
    }

    #[test]
    fn lockpick_wrong_step_burns_a_pick_when_the_roll_breaks() {
        let mut g = lockpick_world();
        let clock = gothic_jvm::VirtualClock::new(0);
        g.canvas.player_state[25] = 0; // threshold 100 -> the roll always breaks
        open_lockpick(&mut g, 0);
        step(&mut g, 61, &clock); // pin 0 wants RIGHT: wrong -> reset + break
        assert_eq!(g.canvas.lockpick_progress, 0, "the wrong step must reset");
        assert_eq!(g.canvas.lockpick_count, 1, "the broken pick must burn");
        assert_eq!(g.canvas.lockpick_caption.as_deref(), Some(" x 1"));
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
