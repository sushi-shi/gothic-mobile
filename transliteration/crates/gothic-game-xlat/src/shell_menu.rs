//! `HG` (GameShell) — the MENU subsystem: constructing a menu screen's model
//! (`set_menu_state` -> `build_menu_strings`), the promo-URL load that also
//! patches the main menu, and the layout/geometry helpers they drive.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `HG` (jadx/cfr `HG.java`).
//!
//! Increment 5 builds the menu MODEL/STATE — the per-row item labels
//! (`menu_item_strings`, via the already-ported `localized_text_by_parts`), the
//! row count (`menu_row_count`), the default selection (`menu_selected_index`),
//! and the layout rectangle — and DEFERS pixel rendering. Three deep callees stay
//! recorded boundaries (they reach the text-metrics / per-screen-content / sprite
//! subsystems), never hit on the simple label-menu path this increment tests:
//! * the per-menu-id CONTENT builders in `menu_layout`'s switch (save slots,
//!   settings, dialogue — `m19b`/`m18a`/`m17b`/`p`/`m16f`/`n`/`i`/`f`/`k`/`o`);
//! * the list-content WORD-WRAP in `build_menu_strings` (`f44c`, measured against
//!   the device `Font`);
//! * the font-MEASURE rows in `measure_menu_height` (same `Font` metrics).

use gothic_jvm::{ishl, ishr, java_div, Clock, JavaError};

use crate::game::Game;

// The boundary! macro retired batch 9 — zero boundaries remain in the crate.

/// `HG.j:(I)I` (jadx `j(int)`) — `count_menu_rows` (symbols name; this Rust fn is
/// `menu_row_count` to read naturally — the semantic is distinct from the
/// `menu_row_count` FIELD it fills). The number of 4-short rows in menu `i2`
/// (`menus[i2].len() / 4`). Shape `[idiv, iadd, i2s, iinc]` (the body's `s2++`
/// widen/narrow and the loop counter; the count itself is the array length / 4).
pub fn menu_row_count(g: &Game, i2: i32) -> i32 {
    let mut s2: i16 = 0; // short s2 = 0
    let len = g.shell.menus[i2 as usize].len() as i32; // f38a[i2].length
    let mut i3 = 0i32;
    // for (i3 = 0; i3 < f38a[i2].length / 4; i3++) s2 = (short)(s2 + 1);
    while i3 < java_div(len, 4).unwrap() {
        s2 = (s2 as i32).wrapping_add(1) as i16; // (short)(s2 + 1)
        i3 = i3.wrapping_add(1);
    }
    s2 as i32 // returned int (stored into f45p:I)
}

/// `HG.d:(I)I` (jadx `m22d`) — `default_menu_index`. The row index of the FIRST
/// selectable entry (a row whose type field `menus[i2][(row<<2)+2]` is in
/// `100..=199`), or -1 if none. Shape `[ishl, iadd, iinc]`.
pub fn default_menu_index(g: &Game, i2: i32) -> i32 {
    let mut i3 = -1; // int i3 = -1
    let s_arr = &g.shell.menus[i2 as usize]; // sArr = f38a[i2]
    let mut z2 = false;
    let mut i4 = 0i32;
    while !z2 {
        let i5 = ishl(i4, 2).wrapping_add(2); // (i4 << 2) + 2
        if i5 <= s_arr.len() as i32 {
            let s2 = s_arr[i5 as usize] as i32; // sArr[i5] (widened)
            if s2 > 99 && s2 < 200 {
                i3 = i4;
                z2 = true;
            }
        } else {
            z2 = true;
        }
        i4 = i4.wrapping_add(1); // i4++
    }
    i3
}

/// `HG.a:(I)B` (jadx `m20a`) — `context_byte_for_row`. Map a toggle-row argument
/// to its current on/off byte by querying `test_context` (the radio slots).
/// Shape `[]`. A row argument outside the switch is off (0).
pub fn context_byte_for_row(g: &Game, i2: i32) -> i8 {
    // byte b2 = 0; switch (i2) { case k: if (m30b(slot)) b2 = 1; break; ... }
    let on = match i2 {
        0 => crate::shell_sound::test_context(g, 0),
        1 => crate::shell_sound::test_context(g, 1),
        2 => crate::shell_sound::test_context(g, 2),
        7 => crate::shell_sound::test_context(g, 5),
        8 => crate::shell_sound::test_context(g, 6),
        9 => !crate::shell_sound::test_context(g, 6),
        _ => false,
    };
    i8::from(on) // b2 (0, or 1 when the context test matched)
}

/// `HG.a:(II)I` — `find_menu_row_by_arg0`. The row index in menu `i2` whose
/// field-0 short equals `i3`, or -1 (menu index out of range also -1). Shape
/// `[iadd, idiv, iinc]`.
pub fn find_menu_row_by_arg0(g: &Game, i2: i32, i3: i32) -> i32 {
    if i2 < 0 || i2 >= g.shell.menus.len() as i32 {
        return -1;
    }
    let s_arr = &g.shell.menus[i2 as usize];
    let mut i4 = 0i32;
    while i4 < s_arr.len() as i32 {
        if s_arr[i4.wrapping_add(0) as usize] as i32 == i3 {
            // sArr[i4 + 0] == i3
            return java_div(i4, 4).unwrap(); // i4 / 4
        }
        i4 = i4.wrapping_add(4); // i4 += 4
    }
    -1
}

/// `HG.a:(IIIIII)V` — `insert_menu_row`. Splice a new 4-short row
/// `[i4,i5,i6,i7]` into menu `i2` at row position `i3` (growing the `short[]` by
/// 4 via three `arraycopy` cases). No-op if the menu index or byte offset is out
/// of range. Shape `[imul, iadd, iadd, isub, iadd, i2s, iadd, i2s, iadd, i2s,
/// iadd, i2s]`.
pub fn insert_menu_row(g: &mut Game, i2: i32, i3: i32, i4: i32, i5: i32, i6: i32, i7: i32) {
    if i2 < 0 || i2 >= g.shell.menus.len() as i32 {
        return;
    }
    let s_arr = g.shell.menus[i2 as usize].clone(); // short[] sArr = f38a[i2]
    let i8 = i3.wrapping_mul(4); // int i8 = i3 * 4
    if i8 < 0 || i8 > s_arr.len() as i32 {
        return;
    }
    // short[] sArr2 = new short[sArr.length + 4];
    let mut s_arr2 = vec![0i16; (s_arr.len() as i32).wrapping_add(4) as usize];
    if i8 == 0 {
        // arraycopy(sArr, 0, sArr2, 4, sArr.length)
        s_arr2[4..4 + s_arr.len()].copy_from_slice(&s_arr);
    } else if i8 == s_arr.len() as i32 {
        // arraycopy(sArr, 0, sArr2, 0, sArr.length)
        s_arr2[0..s_arr.len()].copy_from_slice(&s_arr);
    } else {
        let i8u = i8 as usize;
        s_arr2[0..i8u].copy_from_slice(&s_arr[0..i8u]); // arraycopy(sArr,0,sArr2,0,i8)
        let n = (s_arr.len() as i32).wrapping_sub(i8) as usize; // sArr.length - i8
        let dst = i8.wrapping_add(4) as usize; // i8 + 4
        s_arr2[dst..dst + n].copy_from_slice(&s_arr[i8u..i8u + n]);
    }
    s_arr2[i8.wrapping_add(0) as usize] = i4 as i16; // (short) i4
    s_arr2[i8.wrapping_add(1) as usize] = i5 as i16;
    s_arr2[i8.wrapping_add(2) as usize] = i6 as i16;
    s_arr2[i8.wrapping_add(3) as usize] = i7 as i16;
    g.shell.menus[i2 as usize] = s_arr2; // f38a[i2] = sArr2
}

/// `HG.j:()V` — `reset_font_offsets`. Reset the three menu font slots to their
/// default `(dx, dy)` offsets. Shape `[]` (constants passed to `set_font_slot`).
pub fn reset_font_offsets(g: &mut Game) {
    crate::canvas::set_font_slot(g, 0, 0, 0); // c.f(0, 0, 0)
    crate::canvas::set_font_slot(g, 1, -2, 0); // c.f(1, -2, 0)
    crate::canvas::set_font_slot(g, 2, -2, 0); // c.f(2, -2, 0)
}

/// `a.a:([I)Ljava/lang/String;` (jadx `a(int[])`) — `entity_display_name`. The display name
/// for an inventory slot: `localized_text(entity_descriptor(slot)[0])`, optionally
/// wrapped with a prefix and/or suffix modifier word
/// (`localized_text(def_g[(slot[7|6] & -65536) >> 16][0])`, `c.g` = `def_g`) when
/// the slot carries the `0x20000` modifier flag in `slot[3]`. Returns `None` (Java
/// `null`) when the slot resolves to no def row. The two concat separators are a
/// single SPACE (constant-pool Utf8 `#559` = `" "` — G-32: javap's comment column
/// renders it invisibly; the pool bytes are authoritative). Reached by the
/// item-row painter and the examine action. Shape `[iand, ishr, i2s]`.
pub fn entity_display_name(g: &mut Game, slot: &[i32]) -> Option<String> {
    // int[] iArr = c.a(slot); if (iArr == null) return null;  (entity_descriptor)
    let def0 = crate::world::entity_descriptor(g, slot)?[0];
    // String str = HG.a(iArr[0]);  (localized_text)
    let mut s = crate::shell_localization::localized_text(g, def0);
    // if ((slot[3] & 131072) != 0) { prefix (slot[7] >= 0) then suffix (slot[6] >= 0) }
    if (slot[3] & 131072) != 0 {
        if slot[7] >= 0 {
            // HG.a(c.g[(slot[7] & -65536) >> 16][0]) + " " + str
            let gi = ishr(slot[7] & (0xFFFF0000u32 as i32), 16) as usize;
            let id = g.canvas.def_g[gi][0];
            let word = crate::shell_localization::localized_text(g, id);
            s = format!("{word} {s}");
        }
        if slot[6] >= 0 {
            // str + " " + HG.a(c.g[(slot[6] & -65536) >> 16][0])
            let gi = ishr(slot[6] & (0xFFFF0000u32 as i32), 16) as usize;
            let id = g.canvas.def_g[gi][0];
            let word = crate::shell_localization::localized_text(g, id);
            s = format!("{s} {word}");
        }
    }
    Some(s)
}

/// Column-0 of the per-category item DEFINITION table indexed by `idx` — the row's
/// field-0 (a packed `localized_text` id). The category → table map `build_inventory_menu`
/// uses (0 `def_e`, 1 `def_p`, 2 `def_r`, 3 `def_h`, 4 `def_u`, 5 `def_c`); an
/// out-of-range category leaves `iArr2` null in Java (an NPE on an occupied slot),
/// mirrored here as a panic (the category is always cycled within 0..=5).
fn inventory_def_field0(g: &Game, category: i32, idx: i32) -> i32 {
    let i = idx as usize;
    match category {
        0 => g.canvas.def_e[i][0],
        1 => g.canvas.def_p[i][0],
        2 => g.canvas.def_r[i][0],
        3 => g.canvas.def_h[i][0],
        4 => g.canvas.def_u[i][0],
        5 => g.canvas.def_c[i][0],
        _ => panic!("build_inventory_menu: category {category} has no def table (Java NPE)"),
    }
}

/// `HG.b:()V` (jadx `b`) — `build_inventory_menu`. The menu id-19 (inventory /
/// character) CONTENT builder: rebuild `menus[19]`'s item rows in place from the
/// ONE inventory owner ([`Game::inventory`] = `c.a:[[[I`, R4/R6) for the current
/// [`crate::game::GameShell::inventory_category`] (`HG.a:I`, the increment-31 R10
/// disambiguation). Each occupied slot (`col 4 != -1`) becomes a type-105 item row
/// `[def[0], 12, 105, itemRef]` (the `itemRef` OR-ed with `0x8000` in categories
/// 0/1 when the player does not meet the slot's requirement, `item_requirement_met`
/// = `c.a:([I)Z`); each empty slot becomes a blank type-4 row `[-1, -1, 4, -1]`.
/// Side effects: the screen title (`info_title = localized_text(232 + category)`),
/// the tab strip (`screen_tabs_visible = true`), and the header sprite
/// (`screen_header_sprite = 126`, `c.am`); category 2 first reconciles its stacks
/// (`reconcile_category2_stacks`, `c.t()`). Also seeds the default selection
/// (`menu_selected_index`, `HG.j`). Reached only from `menu_layout` case 19 (which
/// returns keep-selection = true). Shape `[i2s, ior, iadd, iinc]`.
/// `HG.a:([SISS)V` — `set_menu_entry` (the ledger name): patch the two
/// continue/load save rows at offset `i2` of a menu's row table from the two save
/// timestamps (`c.d`/`c.a` = slot 3/slot 2): both present — the NEWER slot's row
/// (label 373 with action `s3` for slot 3, 374/`s2` for slot 2) first, the other
/// second; one present — that row then a type-4 filler; none — two fillers.
fn set_menu_entry(g: &mut Game, m: usize, i2: usize, s2: i16, s3: i16) {
    let d3 = g.canvas.save_time_slot3; // c.f265d
    let a2 = g.canvas.save_time_slot2; // c.f266a
    let row = &mut g.shell.menus[m];
    if d3 >= 0 && a2 >= 0 {
        if d3 > a2 {
            row[i2] = 373;
            row[i2 + 1] = s3;
        } else {
            row[i2] = 374;
            row[i2 + 1] = s2;
        }
        row[i2 + 2] = 101;
        row[i2 + 3] = -1;
        let i3 = i2 + 4;
        if d3 > a2 {
            row[i3] = 374;
            row[i3 + 1] = s2;
        } else {
            row[i3] = 373;
            row[i3 + 1] = s3;
        }
        row[i3 + 2] = 101;
        row[i3 + 3] = -1;
        return;
    }
    if a2 >= 0 {
        row[i2] = 374;
        row[i2 + 1] = s2;
        row[i2 + 2] = 101;
    } else if d3 >= 0 {
        row[i2] = 373;
        row[i2 + 1] = s3;
        row[i2 + 2] = 101;
    } else {
        row[i2] = -1;
        row[i2 + 1] = -1;
        row[i2 + 2] = 4;
    }
    row[i2 + 3] = -1;
    let i4 = i2 + 4;
    row[i4] = -1;
    row[i4 + 1] = -1;
    row[i4 + 2] = 4;
    row[i4 + 3] = -1;
}

/// `HG.b:(I)V` (jadx `m19b`) — `build_save_slot_menu`: the menu-1 (boot main menu)
/// content — the continue/load save pair at rows 4..11 with the boot actions 30/39.
fn build_save_slot_menu(g: &mut Game, i2: usize) {
    set_menu_entry(g, i2, 4, 30, 39); // a(f38a[i2], 4, 30, 39)
}

/// `HG.a:(I)V` (jadx `m18a`) — `build_ingame_menu`: the menu-14 (in-game menu)
/// content — the save-game row (247/37) gated on a live in-map player, then the
/// continue/load pair at 16..23 with the in-game actions 36/38.
fn build_ingame_menu(g: &mut Game, i2: usize) {
    let alive =
        g.canvas.player_state[11] != -1 && (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 > 0;
    {
        let row = &mut g.shell.menus[i2];
        if !alive {
            row[12] = -1;
            row[13] = -1;
            row[14] = 4;
            row[15] = -1;
        } else {
            row[12] = 247;
            row[13] = 37;
            row[14] = 101;
            row[15] = -1;
        }
    }
    set_menu_entry(g, i2, 16, 36, 38); // a(sArr, 16, 36, 38)
}

/// `HG.n:(I)V` — `build_entity_info_menu` (menu 22): the interaction menu — the
/// title from the snapshotted subject row's display name, tabs off, and the
/// row-4/7 action pair toggled by the interaction target: a non-creature or a
/// dead creature offers 250/43 (loot/inspect), a live one 218/45 (talk).
fn build_entity_info_menu(g: &mut Game, i2: usize) {
    let subject = g.shell.info_subject_item.clone().unwrap_or_default();
    g.shell.info_title = entity_display_name(g, &subject); // f26d = a.m50a(f32b)
    g.shell.screen_tabs_visible = false; // f27d = false
    let ai = g.canvas.interaction_target_id as usize;
    let target = crate::world::entity_row(g, g.world.entities[ai]).clone();
    let row = &mut g.shell.menus[i2];
    if (target[3] & 32) == 0 || (target[13] & 2) != 0 {
        row[4] = 250;
        row[7] = 43;
    } else {
        row[4] = 218;
        row[7] = 45;
    }
}

/// `HG.p:(I)V` — `build_item_info_menu` (menu 20): the inventory-item action
/// menu — the title from the subject row, tabs off; the first action row (4..7)
/// is EQUIP (217/14/109/40), flipping to UNEQUIP (222) when the selected slot is
/// the worn weapon/armor/rune/spell/ammo slot, staying 217 for the plain
/// categories, or — a consumable/spell (category 2/5) — USE (251) gated on the
/// def_r usability column (else the row blanks); the second row (12..15) blanks
/// for spells/ammo or off-map, shows the shop-context 223/248+22 pair under the
/// shop flag (v & 1), else DROP 226/13; the third row (16..19) blanks for
/// armor/spells, the shop flag, or an unusable consumable, else 246/15.
fn build_item_info_menu(g: &mut Game, i2: usize) {
    let subject = g.shell.info_subject_item.clone().unwrap_or_default();
    g.shell.info_title = entity_display_name(g, &subject); // f26d = a.m50a(f32b)
    g.shell.screen_tabs_visible = false; // f27d = false
    let f35a = g.shell.inventory_category;
    let f36c = g.shell.selected_item_ref;
    let w = &g.canvas.player_state;
    let equipped = (f35a == 0 && f36c == w[42])
        || (f35a == 1 && f36c == w[41])
        || (f35a == 3
            && (f36c == (w[43] & 0xFFFF) as i16 as i32
                || f36c == ((w[43] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32
                || f36c == w[44]))
        || (f35a == 4 && f36c == w[45]);
    // if (f35a == 5 || c.r[f32b[4]][3] == 0) — the USE row blanks for a spell
    // category (5) or an unusable consumable (def_r col 3 == 0).
    let use_blanks = if f35a == 2 || f35a == 5 {
        f35a == 5 || g.canvas.def_r[subject[4] as usize][3] == 0
    } else {
        false
    };
    let unusable2 = f35a == 2 && g.canvas.def_r[subject[4] as usize][3] == 0;
    let v1 = (g.shell.menu_flags & 1) != 0;
    let map0 = g.canvas.player_state[11] == 0;
    let ai_target_dead = {
        let ai = g.canvas.interaction_target_id;
        if ai >= 0 {
            let t = crate::world::entity_row(g, g.world.entities[ai as usize]);
            (t[3] & 32) == 0 || (t[13] & 2) != 0
        } else {
            true
        }
    };
    let row = &mut g.shell.menus[i2];
    row[4] = 217;
    row[5] = 14;
    row[6] = 109;
    row[7] = 40;
    if equipped {
        row[4] = 222;
    } else if f35a != 2 && f35a != 5 {
        row[4] = 217;
    } else if f35a == 2 || f35a == 5 {
        if use_blanks {
            row[4] = -1;
            row[5] = -1;
            row[6] = 4;
            row[7] = -1;
        } else {
            row[4] = 251;
        }
    }
    if f35a == 5 || f35a == 4 || map0 {
        row[12] = -1;
        row[13] = -1;
        row[14] = 4;
        row[15] = -1;
    } else if v1 {
        if ai_target_dead {
            row[12] = 223;
        } else {
            row[12] = 248;
        }
        row[13] = 22;
        row[14] = 109;
        row[15] = 44;
    } else {
        row[12] = 226;
        row[13] = 13;
        row[14] = 109;
        row[15] = 44;
    }
    if f35a == 1 || f35a == 5 || v1 || unusable2 {
        row[16] = -1;
        row[17] = -1;
        row[18] = 4;
        row[19] = -1;
        return;
    }
    row[16] = 246;
    row[17] = 15;
    row[18] = 109;
    row[19] = 47;
}

/// `HG.i:(I)V` — `build_stats_page` (menu 23): rebuild the info line/value
/// columns for the current stats page (`f28m`) — 0: gold/XP with the next level
/// threshold (or the max-level line 63), learning points; 1: HP/MP current/max
/// with the base-delta suffixes (against `w[54]`'s halves), the two `w[14]/w[15]`
/// split stats; 2: the four melee/ranged skill pairs (`w[20..23]`), the equipped
/// weapon's class routing `w[51]` into its skill's delta, and the `w[25]` split;
/// 3: the kills header and the two `w[27]/w[28]` counters (indented).
fn build_stats_page(g: &mut Game, _i2: usize) {
    g.shell.info_value_cursor = -1; // f31b = -1
    g.shell.screen_tabs_visible = true; // f27d = true
    g.shell.info_lines.clear(); // f29a.removeAllElements()
    g.shell.info_values.clear(); // f30b.removeAllElements()
    let m = g.shell.stats_page;
    let title = crate::shell_localization::localized_text(g, 51i32.wrapping_add(m));
    g.shell.info_title = Some(title); // f26d = m9a(51 + m)
    g.canvas.screen_header_sprite = 126; // c.am = 126
    match m {
        0 => {
            let l58 = crate::shell_localization::localized_text(g, 58);
            let v = g.canvas.player_state[18].to_string();
            append_info_lines(g, &l58, &v, false);
            let l51 = crate::shell_localization::localized_text(g, 51);
            let v = g.canvas.player_state[17].to_string();
            append_info_lines(g, &l51, &v, false);
            let i_f = crate::world::level_xp_threshold(g.canvas.player_state[18]); // c.f(w[18])
            if i_f >= 0 {
                let l66 = crate::shell_localization::localized_text(g, 66);
                append_info_lines(g, &l66, &i_f.to_string(), false);
            } else {
                let l63 = crate::shell_localization::localized_text(g, 63);
                append_info_lines(g, &l63, "", false);
            }
            let l57 = crate::shell_localization::localized_text(g, 57);
            let v = g.canvas.player_state[19].to_string();
            append_info_lines(g, &l57, &v, false);
        }
        1 => {
            let w12 = g.canvas.player_state[12];
            let w13 = g.canvas.player_state[13];
            let w54 = g.canvas.player_state[54];
            let hp = format!(
                "{}/{}{}",
                (w12 & 0xFFFF) as i16 as i32,
                ((w12 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
                format_signed_delta(
                    ((w12 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32
                        - (w54 & 0xFFFF) as i16 as i32
                )
            );
            let l55 = crate::shell_localization::localized_text(g, 55);
            append_info_lines(g, &l55, &hp, false);
            let mp = format!(
                "{}/{}{}",
                (w13 & 0xFFFF) as i16 as i32,
                ((w13 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
                format_signed_delta(
                    ((w13 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32
                        - ((w54 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32
                )
            );
            let l61 = crate::shell_localization::localized_text(g, 61);
            append_info_lines(g, &l61, &mp, false);
            for (id, col) in [(33, 14), (34, 15)] {
                let wv = g.canvas.player_state[col];
                let line = format!(
                    "{}{}",
                    (wv & 0xFFFF) as i16 as i32,
                    format_signed_delta(
                        (wv & 0xFFFF) as i16 as i32
                            - ((wv & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32
                    )
                );
                let label = crate::shell_localization::localized_text(g, id);
                append_info_lines(g, &label, &line, false);
            }
        }
        2 => {
            let d = |v: i32| {
                (v & 0xFFFF) as i16 as i32 - ((v & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32
            };
            let mut i3 = d(g.canvas.player_state[20]);
            let mut i4 = d(g.canvas.player_state[21]);
            let mut i5 = d(g.canvas.player_state[22]);
            let mut i6 = d(g.canvas.player_state[23]);
            let wk = {
                let eq = crate::npc::equipped_weapon(g); // c.a()
                crate::npc::weapon_class(g, eq.as_deref()) // c.l(...)
            };
            match wk {
                0 => i3 = i3.wrapping_add(g.canvas.player_state[51]),
                1 => i4 = i4.wrapping_add(g.canvas.player_state[51]),
                2 => i5 = i5.wrapping_add(g.canvas.player_state[51]),
                3 => i6 = i6.wrapping_add(g.canvas.player_state[51]),
                _ => {}
            }
            for (id, col, delta) in [(67, 20, i3), (72, 21, i4), (43, 22, i5), (44, 23, i6)] {
                let base = (g.canvas.player_state[col] & 0xFFFF) as i16 as i32;
                let line = format!("{}{}", base, format_signed_delta(delta));
                let label = crate::shell_localization::localized_text(g, id);
                append_info_lines(g, &label, &line, false);
            }
            let w25 = g.canvas.player_state[25];
            let line = format!(
                "{}{}",
                (w25 & 0xFFFF) as i16 as i32,
                format_signed_delta(
                    (w25 & 0xFFFF) as i16 as i32
                        - ((w25 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32
                )
            );
            let l46 = crate::shell_localization::localized_text(g, 46);
            append_info_lines(g, &l46, &line, false);
        }
        3 => {
            let l68 = crate::shell_localization::localized_text(g, 68);
            append_info_lines(g, &l68, "", false);
            let l47 = format!("  {}", crate::shell_localization::localized_text(g, 47));
            let v = g.canvas.player_state[27].to_string();
            append_info_lines(g, &l47, &v, false);
            let l70 = format!("  {}", crate::shell_localization::localized_text(g, 70));
            let v = g.canvas.player_state[28].to_string();
            append_info_lines(g, &l70, &v, false);
        }
        _ => {}
    }
}

/// `HG.f:(I)I` — `build_dialogue_menu` (the ledger name; menu 21 — the
/// container/trade/loot list, jadx m16f): resolve the item chain head — a plain
/// tile target walks its spatial chain past non-item entities (the 0x27C0
/// category mask), a creature/door holder reads its `c.Q` slot
/// (`resolve_container_slot_base + container_tab`) — then title the screen (a
/// live creature: the 232+tab trade tabs and header 113; a corpse: its display
/// name; else the 221 loot title) and build the 30 fixed rows: each present item
/// is a type-105 row (the descriptor's col-0 name id, sprite 21, the master
/// index in field 3 with the 0x8000 unusable bit from item_requirement_met),
/// the chain advanced past non-items; absent rows blank to type 4. An empty
/// door shows the 228 title. The selection seeds to the first item (f41j) and
/// falls back to the last filled row. Returns the item count (the caller pops
/// it).
pub(crate) fn build_dialogue_menu(g: &mut Game, i2: usize) -> i32 {
    let mut i4 = 0i32;
    let mut i5 = 4usize;
    g.shell.menu_flags |= 1; // v |= 1
    let ai = g.canvas.interaction_target_id as usize;
    let i6 = crate::world::entity_row(g, g.world.entities[ai])[3];
    let mut i3: i32;
    if (i6 & 32) == 0 && (i6 & 4096) == 0 {
        // The tile spatial chain, skipped past non-item categories.
        let t0 = crate::world::entity_row(g, g.world.entities[ai])[0];
        let tx = (t0 & 0xFFFF) as i16 as i32;
        let ty = ((t0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        let mut i7 = g.world.entity_spatial_grid[ty as usize][tx as usize];
        loop {
            i3 = i7;
            if i3 < 0 || (crate::world::entity_row(g, g.world.entities[i3 as usize])[3] & 10176) > 0
            {
                break;
            }
            i7 = (crate::world::entity_row(g, g.world.entities[i3 as usize])[1] & 0xFFFF) as i16
                as i32;
        }
    } else {
        let base = crate::canvas::resolve_container_slot_base(g, ai as i32, None);
        let slot = base.wrapping_add(g.shell.container_tab) as usize;
        i3 = (g.canvas.container_contents[slot] & 0xFFFF) as i16 as i32;
    }
    // z2/z3 read col 13 (the creature "corpse/alive" flag) ONLY under the (i6 & 32)
    // guard: Java's `&&` short-circuits and the bytecode loads q[ai][13] AFTER the `ifeq`
    // on (i6 & 32) (offsets 170→179 for z2, 200→209 for z3). A CONTAINER row is only 11
    // columns and has no col 13, so reading it EAGERLY panicked opening a chest
    // (i6 & 32 == 0). Inline the read into each short-circuit so the container path
    // (which is never a creature) never touches col 13.
    let z2 = (i6 & 32) != 0 && (crate::world::entity_row(g, g.world.entities[ai])[13] & 2) == 0;
    let z3 = (i6 & 32) != 0 && (crate::world::entity_row(g, g.world.entities[ai])[13] & 2) != 0;
    g.canvas.screen_header_sprite = 126; // c.am = 126
    if z2 {
        g.shell.screen_tabs_visible = true;
        let tab = g.shell.container_tab;
        g.shell.info_title = Some(crate::shell_localization::localized_text(
            g,
            232i32.wrapping_add(tab),
        ));
        g.canvas.screen_header_sprite = 113;
    } else if z3 {
        g.shell.screen_tabs_visible = false;
        let row = crate::world::entity_row(g, g.world.entities[ai]).clone();
        g.shell.info_title = entity_display_name(g, &row);
    } else {
        g.shell.screen_tabs_visible = false;
        g.shell.info_title = Some(crate::shell_localization::localized_text(g, 221));
    }
    let mut i8 = 0i32;
    for i9 in 0..30i32 {
        if i3 >= 0 {
            let row = crate::world::entity_row(g, g.world.entities[i3 as usize]).clone();
            let desc0 = crate::world::entity_descriptor(g, &row)
                .expect("build_dialogue_menu: an item row has a descriptor (Java NPEs otherwise)")
                [0];
            let mut s2 = i3 as i16;
            if ((row[3] & 64) != 0 || (row[3] & 128) != 0)
                && !crate::canvas::item_requirement_met(g, &row)
            {
                s2 |= i16::MIN; // | Short.MIN_VALUE — the unusable bit
            }
            {
                let rows = &mut g.shell.menus[i2];
                rows[i5] = desc0 as i16;
                rows[i5 + 1] = 21;
                rows[i5 + 2] = 105;
                rows[i5 + 3] = s2;
            }
            // Advance past the non-item chain entries.
            let mut i10 = row[1];
            loop {
                i3 = (i10 & 0xFFFF) as i16 as i32;
                if i3 < 0
                    || (crate::world::entity_row(g, g.world.entities[i3 as usize])[3] & 10176) > 0
                {
                    break;
                }
                i10 = crate::world::entity_row(g, g.world.entities[i3 as usize])[1];
            }
            i4 += 1;
            i8 = i9 + 1;
            if g.shell.menu_selected_index == -1 {
                g.shell.menu_selected_index = i9 + 1; // f41j = i9 + 1
            }
        } else {
            let rows = &mut g.shell.menus[i2];
            rows[i5] = -1;
            rows[i5 + 1] = -1;
            rows[i5 + 2] = 4;
            rows[i5 + 3] = -1;
            if g.shell.menu_selected_index == i9 + 1 {
                g.shell.menu_selected_index = -1;
            }
        }
        i5 += 4;
    }
    if i4 == 0 && (i6 & 4096) != 0 {
        g.shell.info_title = Some(crate::shell_localization::localized_text(g, 228));
        g.shell.screen_tabs_visible = false;
    }
    if g.shell.menu_selected_index == -1 {
        g.shell.menu_selected_index = i8;
    }
    i4
}

/// `HG.k:(I)V` — `build_quest_menu` (menu 25): title the screen from the quest
/// tab (`244 + (h - 1)`), set the header sprite 126 and the tabs visible, clear
/// every quest's col-3 row cursor, count the tab's quests (col-0 low == the tab)
/// and (re)size the row table to `(3 + count) * 4`, then build: a type-6 header
/// row, the tab's MAIN quests (col-0 high == 1) then the side quests (high == 0)
/// as label rows (the quest's col-1 text id, sprite 28, type 109, action 37 —
/// each stamping its 1-based list position back into col 3), and the two trailing
/// 136 rows (types 3 and 2).
fn build_quest_menu(g: &mut Game, i2: usize) {
    let h = g.shell.quest_tab;
    g.shell.info_title = Some(crate::shell_localization::localized_text(
        g,
        244i32.wrapping_add(h.wrapping_sub(1)),
    )); // f26d = m9a(244 + (h - 1))
    g.canvas.screen_header_sprite = 126; // c.am = 126
    g.shell.screen_tabs_visible = true; // f27d = true
    let mut i3 = 3i32;
    for i4 in 0..g.canvas.quest_table.len() {
        g.canvas.quest_table[i4][3] = -1;
        if (g.canvas.quest_table[i4][0] & 0xFFFF) as i16 as i32 == h {
            i3 += 1;
        }
    }
    let mut rows = std::mem::take(&mut g.shell.menus[i2]);
    if rows.len() as i32 != i3.wrapping_mul(4) {
        rows = vec![0i16; i3.wrapping_mul(4).max(0) as usize];
    }
    rows[0] = -1;
    rows[1] = -1;
    rows[2] = 6;
    rows[3] = 1;
    let mut i5 = 4usize;
    let mut i6 = 1i32;
    for i7 in 0..g.canvas.quest_table.len() {
        if (g.canvas.quest_table[i7][0] & 0xFFFF) as i16 as i32 == h
            && ((g.canvas.quest_table[i7][0] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 == 1
        {
            rows[i5] = g.canvas.quest_table[i7][1] as i16;
            rows[i5 + 1] = 28;
            rows[i5 + 2] = 109;
            rows[i5 + 3] = 37;
            i5 += 4;
            g.canvas.quest_table[i7][3] = i6;
            i6 += 1;
        }
    }
    for i8 in 0..g.canvas.quest_table.len() {
        if (g.canvas.quest_table[i8][0] & 0xFFFF) as i16 as i32 == h
            && ((g.canvas.quest_table[i8][0] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 == 0
        {
            rows[i5] = g.canvas.quest_table[i8][1] as i16;
            rows[i5 + 1] = 28;
            rows[i5 + 2] = 109;
            rows[i5 + 3] = 37;
            i5 += 4;
            g.canvas.quest_table[i8][3] = i6;
            i6 += 1;
        }
    }
    rows[i5] = 136;
    rows[i5 + 1] = 11;
    rows[i5 + 2] = 3;
    rows[i5 + 3] = 1;
    let i9 = i5 + 4;
    rows[i9] = 136;
    rows[i9 + 1] = 6;
    rows[i9 + 2] = 2;
    rows[i9 + 3] = 0;
    g.shell.menus[i2] = rows; // f38a[i2] = sArr
}

/// `HG.o:(I)V` — `build_quest_detail_menu` (menu 26): title from the selected
/// quest's col-1 text id; no tabs.
fn build_quest_detail_menu(g: &mut Game, _i2: usize) {
    let row = g.shell.quest_detail_row as usize; // C
    let id = g.canvas.quest_table[row][1];
    g.shell.info_title = Some(crate::shell_localization::localized_text(g, id));
    g.shell.screen_tabs_visible = false; // f27d = false
}

pub fn build_inventory_menu(g: &mut Game) {
    g.shell.menu_flags |= 2; // v |= 2
    let category = g.shell.inventory_category; // int[][] iArr = c.a[a:I]
                                               // d:String = a(232 + a:I) — the screen title
    let title = crate::shell_localization::localized_text(g, 232i32.wrapping_add(category));
    g.shell.info_title = Some(title);
    g.shell.screen_tabs_visible = true; // d:Z = true
    g.canvas.screen_header_sprite = 126; // c.am = 126
                                         // switch (a:I): category 2 refreshes its stacks before reading def_r.
    if category == 2 {
        crate::canvas::reconcile_category2_stacks(g); // c.t()
    }
    let n_slots = g.canvas.inventory[category as usize].len() as i32; // iArr.length
    let mut i3 = 4i32; // the row write cursor (byte offset; row 0 is the reserved header)
    let mut i4 = 0i32; // the default-selection fallback (i6 + 1 of the last occupied slot)
    let mut i6 = 0i32;
    while i6 < n_slots {
        // if (iArr[i6][4] != -1)
        if g.canvas.inventory[category as usize][i6 as usize][4] != -1 {
            let mut i7 = i6 as i16 as i32; // short i7 = (short) i6
            if category == 0 || category == 1 {
                // if (!c.a(iArr[i6])) i7 = (short)(i7 | 32768);
                let met = {
                    let slot = &g.canvas.inventory[category as usize][i6 as usize];
                    crate::canvas::item_requirement_met(g, slot)
                };
                if !met {
                    i7 = ((i7 | 32768) as i16) as i32;
                }
            }
            let slot_col4 = g.canvas.inventory[category as usize][i6 as usize][4];
            let field0 = inventory_def_field0(g, category, slot_col4); // iArr2[iArr[i6][4]][0]
            let base = i3 as usize;
            g.shell.menus[19][base] = field0 as i16; // sArr[i3+0]
            g.shell.menus[19][base + 1] = 12; // sArr[i3+1]
            g.shell.menus[19][base + 2] = 105; // sArr[i3+2]
            g.shell.menus[19][base + 3] = i7 as i16; // sArr[i3+3]
            i4 = i6.wrapping_add(1); // i4 = i6 + 1
            if g.shell.menu_selected_index == -1 {
                g.shell.menu_selected_index = i6.wrapping_add(1); // if (j == -1) j = i6 + 1
            }
        } else {
            let base = i3 as usize;
            g.shell.menus[19][base] = -1; // sArr[i3+0] = -1
            g.shell.menus[19][base + 1] = -1;
            g.shell.menus[19][base + 2] = 4; // an empty/blank row
            g.shell.menus[19][base + 3] = -1;
            if g.shell.menu_selected_index == i6.wrapping_add(1) {
                g.shell.menu_selected_index = -1; // if (j == i6 + 1) j = -1
            }
        }
        i3 = i3.wrapping_add(4); // i3 += 4
        i6 = i6.wrapping_add(1);
    }
    i3 = i3.wrapping_add(4); // the trailing skipped row
                             // if ((v & 1) != 0) sArr[i3+1] = 11; else sArr[i3+1] = 6;
    if (g.shell.menu_flags & 1) != 0 {
        g.shell.menus[19][(i3.wrapping_add(1)) as usize] = 11;
    } else {
        g.shell.menus[19][(i3.wrapping_add(1)) as usize] = 6;
    }
    // menus[19] = sArr — a no-op: we mutated the same array in place.
    if g.shell.menu_selected_index == -1 {
        g.shell.menu_selected_index = i4; // if (j == -1) j = i4
    }
}

/// `HG.b:(I)Ljava/lang/String;` (jadx `HG.m15b`) — `format_signed_delta`. The
/// parenthesised signed delta appended to an item-detail stat value: `" (+N)"` for a
/// non-negative delta, `" (N)"` (the minus sign is part of the number) for a negative
/// one. Reached only by [`build_item_compare_lines`]. Shape `[]` (pure string build).
fn format_signed_delta(i2: i32) -> String {
    if i2 < 0 {
        format!(" ({i2})")
    } else {
        format!(" (+{i2})")
    }
}

/// `HG.a:(Ljava/lang/String;Ljava/lang/String;Z)V` (jadx `HG.a(String,String,Z)`) —
/// `append_info_lines`. Append one label/value line to the item-DETAIL panel's two
/// parallel columns ([`crate::game::GameShell::info_lines`] = `HG.a:Vector` = the label
/// column `f29a`, [`crate::game::GameShell::info_values`] = `HG.b:Vector` = the value
/// column `f30b`). The label is word-wrapped ([`crate::shell_text::word_wrap`], the
/// ported `HG.a:(String,Font,II)[String`) to the content width `menu_layout_w - 16`
/// (`n - 16`) in font 2 (`c.f100a[2]`); a label that wraps to more than one line spreads
/// across that many label rows with the value on the LAST row (blank values above), and
/// one extra blank-label row carries a trailing value when the combined `"label value"`
/// wrap is taller than the label-only wrap. When `z2`, the just-added value line becomes
/// the highlighted cursor ([`crate::game::GameShell::info_value_cursor`] = `f31b`). Shape
/// (R8) `[isub, isub]` (the width, and `f31b = f30b.size() - 1`).
pub fn append_info_lines(g: &mut Game, str1: &str, str2: &str, z2: bool) {
    // int i2 = n - 16;  Font font = c.f100a[2];
    let i2 = g.shell.menu_layout_w.wrapping_sub(16);
    let font = g.canvas.fonts[2].expect("append_info_lines: font slot 2 (c.f100a[2]) is null");
    // String[] strArrA = str2.length() > 0 ? a(str+" "+str2, ...) : a(str, ...);
    let combined;
    let arr = if !str2.is_empty() {
        combined = format!("{str1} {str2}");
        crate::shell_text::word_wrap(&combined, font, i2, 0)
    } else {
        crate::shell_text::word_wrap(str1, font, i2, 0)
    };
    let length = arr.len() as i32;
    if arr.len() > 1 {
        // String[] strArrA2 = a(str, font, i2, 0);
        let arr2 = crate::shell_text::word_wrap(str1, font, i2, 0);
        let arr2_len = arr2.len() as i32;
        for (i3, line) in arr2.into_iter().enumerate() {
            g.shell.info_lines.push(line);
            if (i3 as i32) < length - 1 {
                g.shell.info_values.push(String::new()); // f30b.addElement("")
            } else {
                g.shell.info_values.push(str2.to_string()); // f30b.addElement(str2)
            }
        }
        if length > arr2_len {
            g.shell.info_lines.push(String::new());
            g.shell.info_values.push(str2.to_string());
        }
    } else {
        // Single line: the ORIGINAL label + value (not the wrapped copy).
        g.shell.info_lines.push(str1.to_string());
        g.shell.info_values.push(str2.to_string());
    }
    if z2 {
        // f31b = f30b.size() - 1;
        g.shell.info_value_cursor = g.shell.info_values.len() as i32 - 1;
    }
}

/// `HG.a:([I[I)V` (jadx `HG.a(int[],int[])`) — `build_item_compare_lines`. The weapon/armour
/// item-detail STAT-DELTA-vs-equipped comparison, appended to the detail panel (`item`
/// = the EXAMINE subject slot `f32b`, `def` = its `entity_descriptor` row `iArrA`). In
/// order: (1) for a weapon (64) or armour (128) whose use REQUIREMENT is unmet
/// ([`crate::canvas::item_requirement_met`], the `c.a:([I)Z` the bytecode also reaches
/// as `c.m64a`), a requirement header (`m9a(292)`) and the required attribute line
/// (`m9a(64 + reqKind)` = `def[10]` low short, value = high short) — else `z2` stays true;
/// (2) the item's socketed-rune (slot cols 6/7 via `def_g`) and inherent (def cols
/// 5..=9) attribute modifiers, each as a `m9a(29 + stat)` line with a `+N`/`N` value,
/// under a `m9a(60)` header; (3) for ARMOUR (128), the armour (`m9a(47)` = `w[27]`) and
/// protection (`m9a(70)` = `w[28]`) values WITH this item worn and their delta vs the
/// currently-worn armour — computed by temporarily removing the worn armour's effect
/// ([`crate::canvas::apply_equip_effect`], `c.m69a`), applying this item's
/// ([`crate::canvas::apply_item_stat_effect`], `c.c:([IZ)V`), reading `w[27]`/`w[28]`,
/// then reverting — under a `m9a(68)` header, plus (when `z2`) the requirement line.
///
/// For a WEAPON (64) the same temp-equip probe drives the six combat-stat lines — Maximum
/// / Minimum damage (`m9a(290)`/`m9a(291)` = [`crate::npc::damage_hi`]/[`damage_lo`]), Hit
/// chance (`m9a(289)` = [`crate::npc::hit_chance`]), Speed (`m9a(287)` = `c.v`), Range
/// (`m9a(69)` = `c.k`·10/4096) and Critical hits (`m9a(288)` = [`crate::npc::crit_chance`])
/// — each shown WITH this weapon wielded and its signed delta vs the currently-equipped
/// weapon ([`crate::npc::equipped_weapon`], `c.a:()[I`). The offence middle argument reads
/// `c.a(iL, c.w)` ([`crate::npc::offense_by_type`]) — the FAITHFUL bytecode quirk keeps the
/// equipped block's min/max-damage offence on THIS weapon's class `iL` (local slot 4),
/// while Hit-chance/Critical use the equipped weapon's class `l2`. Increment 37 retired the
/// former sub-boundary. R8: the shared requirement/modifier arithmetic and the combat math
/// (widen-before-op shorts, `wrapping_*`, arithmetic `>>`/`/`) are transliterated exactly.
pub fn build_item_compare_lines(g: &mut Game, item: &[i32], def: &[i32]) {
    // boolean z2 = true;
    let mut z2 = true;
    // if ((iArr[3] & 64) != 0 || (iArr[3] & 128) != 0) { requirement gate }
    if (item[3] & 64) != 0 || (item[3] & 128) != 0 {
        // boolean zM64a = c.m64a(iArr);  (== item_requirement_met, c.a:([I)Z)
        let met = crate::canvas::item_requirement_met(g, item);
        z2 = met;
        if !met {
            let hdr = format!("\n{}", crate::shell_localization::localized_text(g, 292));
            append_info_lines(g, &hdr, "", false);
            // a(m9a(64 + (short)(iArr2[10] & 65535)), "" + (short)((iArr2[10] & -65536) >> 16), true);
            let kind = (def[10] & 0xFFFF) as i16 as i32;
            let val = ishr(def[10] & (0xFFFF_0000u32 as i32), 16) as i16 as i32;
            let label = crate::shell_localization::localized_text(g, 64i32.wrapping_add(kind));
            append_info_lines(g, &label, &format!("{val}"), true);
        }
    }
    // The seven-entry modifier scratch (the `c` static int[7] `f33c`, cleared before use;
    // call-local here — it carries no cross-call state, R4).
    let mut scratch = [-1i32; 7];
    let mut i2 = 0i32;
    // for (i4 = 0; i4 < 2; i4++) — the two socketed-rune slots (item cols 6/7).
    for i4 in 0..2usize {
        if item[6 + i4] != -1 {
            let rune = ishr(item[6 + i4] & (0xFFFF_0000u32 as i32), 16) as i16 as i32;
            let stat = (g.canvas.def_g[rune as usize][3] as i16 as i32) & 0xFFFF;
            let mag = ishl((item[6 + i4] & 0xFFFF) as i16 as i32, 16) & (0xFFFF_0000u32 as i32);
            scratch[i4] = stat | mag;
            i2 = i2.wrapping_add(1);
        }
    }
    // for (i5 = 0; i5 < 5; i5++) — the def's inherent effects (def cols 5..=9).
    for i5 in 0..5usize {
        if def[5 + i5] != -1 {
            scratch[2 + i5] = def[5 + i5];
            i2 = i2.wrapping_add(1);
        }
    }
    if i2 != 0 {
        let hdr = format!("\n{}", crate::shell_localization::localized_text(g, 60));
        append_info_lines(g, &hdr, "", false);
        for entry in scratch {
            if entry != -1 {
                let stat = (entry & 0xFFFF) as i16 as i32;
                let mag = ishr(entry & (0xFFFF_0000u32 as i32), 16) as i16 as i32;
                let label = crate::shell_localization::localized_text(g, 29i32.wrapping_add(stat));
                if mag < 0 {
                    append_info_lines(g, &label, &format!("{mag}"), false);
                } else {
                    append_info_lines(g, &label, &format!("+{mag}"), false);
                }
            }
        }
    }
    // WEAPON (64): the six combat-stat values WITH this weapon wielded and their delta
    // vs the currently-equipped weapon — computed by temporarily removing the equipped
    // weapon's effect (`c.m69a(0, w[42], false)`), applying this item's (`c.c(iArr,
    // true)`), reading the cluster over the ONE owner, then reverting (`c.c(iArr, false)`,
    // `c.m69a(0, w[42], true)`) and reading the equipped weapon's cluster (`c.a()`).
    if (item[3] & 64) != 0 {
        let w42 = g.canvas.player_state[42];
        crate::canvas::apply_equip_effect(g, 0, w42, false); // c.m69a(0, w[42], false)
        crate::canvas::apply_item_stat_effect(g, item, true); // c.c(iArr, true)

        // This weapon's cluster (iArr temp-equipped).
        let il = crate::npc::weapon_class(g, Some(item)); // iL = c.l(iArr)
        let w14 = (g.canvas.player_state[14] & 0xFFFF) as i16 as i32;
        let w15 = (g.canvas.player_state[15] & 0xFFFF) as i16 as i32;
        let w26 = (g.canvas.player_state[26] & 0xFFFF) as i16 as i32;
        let off = crate::npc::offense_by_type(g, il, &g.canvas.player_state); // c.a(iL, w)
        let i_c = crate::npc::damage_hi(w14, off, crate::npc::weapon_damage(g, Some(item))); // c.c(III)
        let i_104 = crate::npc::damage_lo(w14, off, crate::npc::weapon_damage(g, Some(item))); // c.a(III)
        let i_v = crate::npc::weapon_speed(g, Some(item)); // c.v(iArr)
        let i_107 = crate::npc::hit_chance(off, w15); // c.c(iM102a, w15)
        let i_a = crate::npc::crit_chance(
            crate::npc::weapon_crit_bonus(g, Some(item)).wrapping_add(w26),
            w14,
            w15,
            off,
        ); // c.a(c.o(iArr) + w26, w14, w15, iM102a)
        let i_k = crate::npc::weapon_range(g, Some(item)).wrapping_mul(10) / 4096; // c.k(iArr)*10/4096
        crate::canvas::apply_item_stat_effect(g, item, false); // c.c(iArr, false)
        crate::canvas::apply_equip_effect(g, 0, w42, true); // c.m69a(0, w[42], true)

        // The equipped weapon's cluster (c.a()).
        let equipped = crate::npc::equipped_weapon(g); // c.a()
        let eq = equipped.as_deref();
        let l2 = crate::npc::weapon_class(g, eq); // c.l(c.a())
        let w14b = (g.canvas.player_state[14] & 0xFFFF) as i16 as i32;
        let w15b = (g.canvas.player_state[15] & 0xFFFF) as i16 as i32;
        let w26b = (g.canvas.player_state[26] & 0xFFFF) as i16 as i32;
        let off_eq = crate::npc::offense_by_type(g, l2, &g.canvas.player_state); // iM102a2 = c.a(l2, w)

        // FAITHFUL bytecode quirk (local slot 4 reused): iC2/iM104a2 read `c.a(iL, w)` —
        // THIS weapon's class `iL`, NOT the equipped `l2` — for their offence middle arg
        // (verified against `HG.a([I[I)V` @ offsets 656/687 `iload 4`).
        let off_il = crate::npc::offense_by_type(g, il, &g.canvas.player_state); // c.a(iL, w)
        let i_c2 = crate::npc::damage_hi(w14b, off_il, crate::npc::weapon_damage(g, eq));
        let i_104_2 = crate::npc::damage_lo(w14b, off_il, crate::npc::weapon_damage(g, eq));
        let i_v2 = crate::npc::weapon_speed(g, eq);
        let i_107_2 = crate::npc::hit_chance(off_eq, w15b);
        let i_a2 = crate::npc::crit_chance(
            crate::npc::weapon_crit_bonus(g, eq).wrapping_add(w26b),
            w14b,
            w15b,
            off_eq,
        );
        let i_k2 = crate::npc::weapon_range(g, eq).wrapping_mul(10) / 4096;
        // The six value+signed-delta lines, in bytecode order (290/291/289/287/69/288).
        let hdr = format!("\n{}", crate::shell_localization::localized_text(g, 290));
        append_info_lines(
            g,
            &hdr,
            &format!("{i_c}{}", format_signed_delta(i_c.wrapping_sub(i_c2))),
            false,
        );
        let l291 = crate::shell_localization::localized_text(g, 291);
        append_info_lines(
            g,
            &l291,
            &format!(
                "{i_104}{}",
                format_signed_delta(i_104.wrapping_sub(i_104_2))
            ),
            false,
        );
        let l289 = crate::shell_localization::localized_text(g, 289);
        append_info_lines(
            g,
            &l289,
            &format!(
                "{i_107}{}",
                format_signed_delta(i_107.wrapping_sub(i_107_2))
            ),
            false,
        );
        let l287 = crate::shell_localization::localized_text(g, 287);
        append_info_lines(
            g,
            &l287,
            &format!("{i_v}{}", format_signed_delta(i_v.wrapping_sub(i_v2))),
            false,
        );
        let l69 = crate::shell_localization::localized_text(g, 69);
        append_info_lines(
            g,
            &l69,
            &format!("{i_k}{}", format_signed_delta(i_k.wrapping_sub(i_k2))),
            false,
        );
        let l288 = crate::shell_localization::localized_text(g, 288);
        append_info_lines(
            g,
            &l288,
            &format!("{i_a}{}", format_signed_delta(i_a.wrapping_sub(i_a2))),
            false,
        );
        if z2 {
            let kind = (def[10] & 0xFFFF) as i16 as i32;
            let val = ishr(def[10] & (0xFFFF_0000u32 as i32), 16) as i16 as i32;
            let rlabel = format!(
                "\n{}",
                crate::shell_localization::localized_text(g, 64i32.wrapping_add(kind))
            );
            append_info_lines(g, &rlabel, &format!("{val}"), false);
        }
    }
    // ARMOUR (128): the armour/protection value + delta vs the currently-worn armour.
    if (item[3] & 128) != 0 {
        let w41 = g.canvas.player_state[41];
        crate::canvas::apply_equip_effect(g, 1, w41, false); // c.m69a(1, w[41], false)
        crate::canvas::apply_item_stat_effect(g, item, true); // c.c(iArr, true)
        let i7 = g.canvas.player_state[27]; // armour with this item
        let i8 = g.canvas.player_state[28]; // protection with this item
        crate::canvas::apply_item_stat_effect(g, item, false); // c.c(iArr, false)
        let w41b = g.canvas.player_state[41];
        crate::canvas::apply_equip_effect(g, 1, w41b, true); // c.m69a(1, w[41], true)
        let i9 = g.canvas.player_state[27]; // armour with the worn item
        let i10 = g.canvas.player_state[28]; // protection with the worn item
        let hdr = format!("\n{}", crate::shell_localization::localized_text(g, 68));
        append_info_lines(g, &hdr, "", false);
        let armour_label = crate::shell_localization::localized_text(g, 47);
        append_info_lines(
            g,
            &armour_label,
            &format!("{i7}{}", format_signed_delta(i7.wrapping_sub(i9))),
            false,
        );
        let prot_label = crate::shell_localization::localized_text(g, 70);
        append_info_lines(
            g,
            &prot_label,
            &format!("{i8}{}", format_signed_delta(i8.wrapping_sub(i10))),
            false,
        );
        if z2 {
            let kind = (def[10] & 0xFFFF) as i16 as i32;
            let val = ishr(def[10] & (0xFFFF_0000u32 as i32), 16) as i16 as i32;
            let rlabel = format!(
                "\n{}",
                crate::shell_localization::localized_text(g, 64i32.wrapping_add(kind))
            );
            append_info_lines(g, &rlabel, &format!("{val}"), false);
        }
    }
}

/// `HG.f:(I)V` (jadx `HG.f(int)`) — `build_item_detail_page`. The menu-24 (item-DETAIL)
/// CONTENT builder: rebuild the detail panel's label/value lines
/// ([`crate::game::GameShell::info_lines`]/[`info_values`]) for the EXAMINE subject item
/// ([`crate::game::GameShell::info_subject_item`], `HG.b:[I` = `f32b`), set the panel
/// title to the item's localized display name ([`entity_display_name`], `a.m50a`), reset
/// the value cursor (`info_value_cursor = -1`, `f31b`) and the tab flag
/// (`screen_tabs_visible = false`, `f27d`), and — by the item's flag bits (`item[3]`) —
/// emit the per-category lines: a WEAPON (64) / ARMOUR (128) / two-hand (8192) item shows
/// its type name, its value ([`crate::world::entity_value`], `m9a(252)`), and the
/// [`build_item_compare_lines`] stat cluster; a rune/spell (256) shows its attribute bonus and
/// value; a scroll (1024) / potion (512) shows its type name. Reached from `menu_layout`
/// case 24. The WEAPON stat cluster is ported end to end (increment 37, see
/// [`build_item_compare_lines`]). Shape `[iand, iadd, iand, iand, iand, iadd, iand, iadd, iand]`.
pub fn build_item_detail_page(g: &mut Game, _i2: i32) {
    g.shell.info_lines.clear(); // f29a.removeAllElements()
    g.shell.info_values.clear(); // f30b.removeAllElements()
    let subject = g
        .shell
        .info_subject_item
        .clone()
        .expect("build_item_detail_page: info_subject_item (f32b) is null (Java NPE)");
    // f26d = a.m50a(f32b);  (info_title = entity_display_name(subject))
    g.shell.info_title = entity_display_name(g, &subject);
    g.shell.info_value_cursor = -1; // f31b = -1
    g.shell.screen_tabs_visible = false; // f27d = false
                                         // int[] iArrA = c.a(f32b);  (entity_descriptor)
    let def = crate::world::entity_descriptor(g, &subject)
        .cloned()
        .expect("build_item_detail_page: subject (f32b) has no def row (Java NPE on iArrA)");
    let flags = subject[3];
    if (flags & 64) != 0 {
        // WEAPON
        let type_label = crate::shell_localization::localized_text(g, def[15].wrapping_add(73));
        append_info_lines(g, &type_label, "", false);
        let val = crate::world::entity_value(g, &subject);
        let value_label = crate::shell_localization::localized_text(g, 252);
        append_info_lines(g, &value_label, &format!("{val}"), false);
        build_item_compare_lines(g, &subject, &def);
        return;
    }
    if (flags & 128) != 0 {
        // ARMOUR
        let val = crate::world::entity_value(g, &subject);
        let value_label = crate::shell_localization::localized_text(g, 252);
        append_info_lines(g, &value_label, &format!("{val}"), false);
        build_item_compare_lines(g, &subject, &def);
        return;
    }
    if (flags & 8192) != 0 {
        // two-hand / bow
        let type_label = crate::shell_localization::localized_text(g, 77i32.wrapping_add(def[10]));
        append_info_lines(g, &type_label, "", false);
        let val = crate::world::entity_value(g, &subject);
        let value_label = crate::shell_localization::localized_text(g, 252);
        append_info_lines(g, &value_label, &format!("{val}"), false);
        build_item_compare_lines(g, &subject, &def);
    } else if (flags & 256) != 0 {
        // rune / spell
        let type_label = crate::shell_localization::localized_text(g, def[0].wrapping_add(1));
        append_info_lines(g, &type_label, "", false);
        if def[3] != 0 {
            let stat_label =
                crate::shell_localization::localized_text(g, 29i32.wrapping_add(def[6]));
            if def[3] > 0 {
                append_info_lines(g, &stat_label, &format!("+{}", def[3]), false);
            } else {
                append_info_lines(g, &stat_label, &format!("{}", def[3]), false);
            }
        }
        let val = crate::world::entity_value(g, &subject);
        let value_label = crate::shell_localization::localized_text(g, 252);
        append_info_lines(g, &value_label, &format!("{val}"), false);
    } else if (flags & 1024) != 0 {
        // scroll
        let type_label = crate::shell_localization::localized_text(g, def[10]);
        append_info_lines(g, &type_label, "", false);
    } else if (flags & 512) != 0 {
        // potion
        let type_label = crate::shell_localization::localized_text(g, def[3]);
        append_info_lines(g, &type_label, "", false);
    }
}

/// `HG.a:(S)Z` (jadx `a(short)`) — `menu_layout`. Compute the menu's content
/// rectangle (`menu_layout_x/y/w/h`) into the canvas scroll regions, then run the
/// per-menu-id content builder (a recorded boundary for the screens that reach
/// deeper subsystems). Returns whether the caller should keep the current
/// selection (true) rather than reset it to the default. Shape (all branches)
/// `[idiv,iadd,idiv,idiv,iadd,isub,iadd,iadd,idiv,iadd,iadd,iadd,iadd,isub,idiv,
/// iadd,iadd,iadd,iadd,iadd,imul,isub,isub,isub,isub,isub,iadd,isub,ishr,iand,
/// i2b,iadd,iadd,iadd,iadd,imul,isub,isub,iadd,iadd,isub,iadd,isub,iadd,iadd,
/// isub,ior,ior]`.
///
/// The three layout branches (a type-6 framed menu, the main menu id 0, and the
/// default titled menu) and the `c.a`/`c.c`/`c.f` scroll writes are geometry
/// (portable ints, no pixels). The per-id switch reaches the content builders.
pub fn menu_layout(g: &mut Game, s2: i16) -> bool {
    // short[] sArr = f38a[s2]; short s3 = sArr[3];
    let row0_type = g.shell.menus[s2 as usize][2]; // sArr[2]
    let s3 = g.shell.menus[s2 as usize][3]; // sArr[3]
                                            // boolean z2 = false — set true by the inventory (case 19, ported this
                                            // increment) and the still-boundary case-21 arm; every other reachable
                                            // path leaves it false (keep-selection = no).
    let mut z2 = false;
    if row0_type == 6 && s3 == 1 {
        // --- branch A: a full-screen framed menu ---
        let sm = |k: usize, g: &Game| g.canvas.sprite_meta[k] as i32;
        // F = f175b[1617] / f175b[1622];
        let f = java_div(sm(1617, g), sm(1622, g)).unwrap();
        g.shell.menu_layout_x = f;
        // A = m70a(true) + 3;
        let a_ = crate::canvas::menu_header_height(g, true).wrapping_add(3);
        g.shell.menu_layout_y = a_;
        // n = c.aC - ((f175b[1617]/f175b[1622]) + (f175b[1617]/f175b[1622]));
        let d = java_div(sm(1617, g), sm(1622, g)).unwrap();
        let n = g
            .canvas
            .screen_width
            .wrapping_sub(d.wrapping_add(java_div(sm(1617, g), sm(1622, g)).unwrap()));
        g.shell.menu_layout_w = n;
        // f34f = c.l - ((m70a(true)+3) + ((((f175b[1607]+f175b[1387]) +
        //         (f175b[1617]/f175b[1622])) + f175b[1640]) + 5));
        let inner = crate::canvas::menu_header_height(g, true)
            .wrapping_add(3)
            .wrapping_add(
                sm(1607, g)
                    .wrapping_add(sm(1387, g))
                    .wrapping_add(java_div(sm(1617, g), sm(1622, g)).unwrap())
                    .wrapping_add(sm(1640, g))
                    .wrapping_add(5),
            );
        let h = g.canvas.screen_height.wrapping_sub(inner);
        g.shell.menu_layout_h = h;
        // int i2 = (f175b[1650]/f175b[1655]) + 5;
        let i2 = java_div(sm(1650, g), sm(1655, g)).unwrap().wrapping_add(5);
        crate::canvas::set_scroll_region(g, 0, f.wrapping_add(i2), a_, n, h);
        crate::canvas::set_scroll_region(g, 1, f.wrapping_add(i2), a_, n, h);
    } else if g.shell.current_menu_id == 0 {
        // --- branch B: the main menu (id 0) ---
        let sm1750 = g.canvas.sprite_meta[1750] as i32;
        let sm1486 = g.canvas.sprite_meta[1486] as i32;
        let sm1640 = g.canvas.sprite_meta[1640] as i32;
        g.shell.menu_layout_x = 17; // F = 17
                                    // A = 20 + f175b[1750] + f175b[1486];
        let a_ = 20i32.wrapping_add(sm1750).wrapping_add(sm1486);
        g.shell.menu_layout_y = a_;
        let f = g.shell.menu_layout_x;
        // n = c.aC - (2 * F);
        let n = g.canvas.screen_width.wrapping_sub(2i32.wrapping_mul(f));
        g.shell.menu_layout_w = n;
        // f34f = ((((c.l - 10) - 5) - f175b[1486]) - A) - (f175b[1640] + 5);
        let h = g
            .canvas
            .screen_height
            .wrapping_sub(10)
            .wrapping_sub(5)
            .wrapping_sub(sm1486)
            .wrapping_sub(a_)
            .wrapping_sub(sm1640.wrapping_add(5));
        g.shell.menu_layout_h = h;
        crate::canvas::set_scroll_region(g, 0, f, a_, n, h);
        crate::canvas::set_scroll_region(g, 1, f, a_, n, h);
    } else {
        // --- branch C: a titled sub-menu ---
        // int i3 = ((byte)((c.f[2] >> 16) & 255)) + 5;
        let i3 =
            ((gothic_jvm::ishr(g.canvas.font_metrics[2], 16) & 255) as i8 as i32).wrapping_add(5);
        let sm1728 = g.canvas.sprite_meta[1728] as i32;
        let sm1486 = g.canvas.sprite_meta[1486] as i32;
        let sm1640 = g.canvas.sprite_meta[1640] as i32;
        g.shell.menu_layout_x = 17; // F = 17
                                    // A = f175b[1728] + 8 + i3 + f175b[1486];
        let a_ = sm1728.wrapping_add(8).wrapping_add(i3).wrapping_add(sm1486);
        g.shell.menu_layout_y = a_;
        let f = g.shell.menu_layout_x;
        // n = c.aC - (2 * F);
        let n = g.canvas.screen_width.wrapping_sub(2i32.wrapping_mul(f));
        g.shell.menu_layout_w = n;
        // f34f = ((c.l - 10) - ((A + f175b[1486]) + 4)) - (f175b[1640] + 5);
        let h = g
            .canvas
            .screen_height
            .wrapping_sub(10)
            .wrapping_sub(a_.wrapping_add(sm1486).wrapping_add(4))
            .wrapping_sub(sm1640.wrapping_add(5));
        g.shell.menu_layout_h = h;
        // c.c(2, F+2, f175b[1728]+6, n-4, i3, 28);
        crate::canvas::set_scroll_region_bounds(
            g,
            2,
            f.wrapping_add(2),
            sm1728.wrapping_add(6),
            n.wrapping_sub(4),
            i3,
            28,
        );
        crate::canvas::set_scroll_region(g, 0, f, a_, n, h);
        crate::canvas::set_scroll_region(g, 1, f, a_, n, h);
    }
    // switch (s2) — the per-menu-id content builder.
    match s2 {
        1 => build_save_slot_menu(g, s2 as usize), // b(s2) — the boot save rows
        14 => build_ingame_menu(g, s2 as usize),   // a(s2) — the in-game save rows
        18 => {
            g.shell.menu_flags = 0; // v = 0
        }
        19 => {
            // The inventory / character item list: build_inventory_menu (b()) then
            // keep-selection = true (the item list drives its own selection).
            build_inventory_menu(g); // b()
            z2 = true; // istore 4 (the boolean return) = 1
        }
        20 => build_item_info_menu(g, s2 as usize), // p(s2)
        21 => {
            // m16f(s2) — the result is popped; keep-selection = true.
            build_dialogue_menu(g, s2 as usize);
            z2 = true;
        }
        22 => build_entity_info_menu(g, s2 as usize), // n(s2)
        23 => {
            g.shell.menu_flags |= 8; // v |= 8
            build_stats_page(g, s2 as usize); // i(s2)
        }
        24 => build_item_detail_page(g, s2 as i32), // f((int) s2)
        25 => {
            g.shell.menu_flags |= 4; // v |= 4
            build_quest_menu(g, s2 as usize); // k(s2)
        }
        26 => build_quest_detail_menu(g, s2 as usize), // o(s2)
        _ => {} // 0 (main menu) and the rest: no per-id content builder.
    }
    reset_font_offsets(g); // j()
    z2
}

/// `HG.g:(I)I` (jadx `g(int)`) — `measure_menu_height`. Sum the pixel heights of
/// the menu's rows for the scroll extent. Simple label/decorative rows contribute
/// 0; a plain label row (100/101) measures to `paint_menu_item`'s height
/// (`font_metrics[2]`-based, no pixels drawn with a null graphics). The item row (105)
/// measures via `paint_item_row`, and the item-detail block (108) via
/// `paint_detail_lines` (increment 36-A). The remaining font-measured row types
/// (`50/102/103/104/109`) reach the list text-metrics subsystem and stay recorded
/// boundaries. Also refreshes
/// `menu_row_count`. Shape `[ishl, iadd, iinc, iadd, iadd, iinc, ishl, iadd, iand,
/// i2b, iadd, iadd, iadd, iadd, iadd, iinc]`.
pub fn measure_menu_height(g: &mut Game, i2: i32) -> i32 {
    let mut i_a = 0i32; // int iA = 0
    g.shell.menu_row_count = menu_row_count(g, i2); // f45p = j(i2)
    let f45p = g.shell.menu_row_count;
    let mut list_i = 0usize; // the f44c list-content cursor (Java i3)
    let mut i4 = 0i32;
    while i4 < f45p {
        let row_type = g.shell.menus[i2 as usize][(ishl(i4, 2).wrapping_add(2)) as usize];
        match row_type {
            // 100/101: iA += a(null, null, 0, false) — the label row height.
            100..=101 => {
                i_a =
                    i_a.wrapping_add(crate::shell_paint::paint_menu_item(g, None, None, 0, false));
            }
            // 105: iA += a(null, null, false, 0, 0) — the item-row height (measure path).
            105 => {
                i_a = i_a.wrapping_add(crate::shell_paint::paint_item_row(
                    g, None, None, false, 0, 0,
                ));
            }
            // 108: iA += a(null, 0) — the item-detail block height (measure path over
            // info_lines/info_values). The menu-24 EXAMINE screen's content row.
            108 => {
                i_a = i_a.wrapping_add(crate::shell_paint::paint_detail_lines(g, None, 0));
            }
            // 50: iA += a(null, f44c[i3++], 0) — the wrapped-line block.
            50 => {
                let lines: Vec<Option<String>> = g
                    .shell
                    .menu_list_content
                    .as_ref()
                    .and_then(|v| v.get(list_i))
                    .cloned()
                    .unwrap_or_default();
                list_i += 1;
                i_a = i_a.wrapping_add(crate::shell_paint::paint_list_block(g, None, &lines, 0));
            }
            // 102: iA += a(null, null, 0, false, 0) — the context-toggle row height.
            102 => {
                i_a = i_a.wrapping_add(crate::shell_paint::paint_radio_row(
                    g, None, None, 0, false, 0,
                ));
            }
            // 103/104: iA += a(null, f44c[i3++], 0, -1, (byte)(field3 & 255)).
            103..=104 => {
                let lines: Vec<Option<String>> = g
                    .shell
                    .menu_list_content
                    .as_ref()
                    .and_then(|v| v.get(list_i))
                    .cloned()
                    .unwrap_or_default();
                list_i += 1;
                let field3 =
                    g.shell.menus[i2 as usize][(ishl(i4, 2).wrapping_add(3)) as usize] as i32;
                let b2 = (field3 & 255) as i8 as i32;
                i_a = i_a.wrapping_add(crate::shell_paint::paint_scroll_list_block(
                    g, None, &lines, 0, -1, b2,
                ));
            }
            // 109: iA += a(null, null, 0, 0, false) — the icon-label row height.
            109 => {
                i_a = i_a.wrapping_add(crate::shell_paint::paint_shortcut_row(
                    g, None, None, 0, 0, false,
                ));
            }
            _ => {} // 106/107 items and 2..6 decorative rows: no measured height.
        }
        i4 = i4.wrapping_add(1);
    }
    i_a
}

/// `HG.a:(ILjavax/microedition/lcdui/Font;I)[Ljava/lang/String;` —
/// `wrap_localized_text`: build one of the six canned multi-line texts and
/// word-wrap it to `i3` pixels — 1: the About text ("(c) 2008" from the build
/// date literal, the 473/13 lines, and "v " + the host MIDlet-Version — Java's
/// null property appends the literal "null"); 2/3/6: the three keys/controls
/// help variants (localized label:value chains); 4: the selected quest's
/// description (`quest_table[C]` col-1 text + col-2 offset, only while its
/// col-0 low == 1); 5: the quest objective walk — REVERSE from
/// `col1 + col2 (- 1 when active)` down past `col1`, newest first, blank-line
/// separated. Returns None where Java leaves null (an inactive case 4 / an
/// empty case 5).
fn wrap_localized_text(
    g: &mut Game,
    i2: i32,
    font: gothic_me::Font,
    i3: i32,
) -> Option<Vec<String>> {
    let mut lines: Option<Vec<String>> = None;
    match i2 {
        1 => {
            // char[] of "11-01-2008": [8] = '0', [9] = '8'.
            let date: Vec<char> = "11-01-2008".chars().collect();
            let mut t = String::from("(c) 20");
            t.push(date[8]);
            t.push(date[9]);
            t.push_str(",\n");
            t.push_str(&crate::shell_localization::localized_text(g, 473));
            t.push('\n');
            t.push_str(&crate::shell_localization::localized_text(g, 13));
            t.push_str("\nv ");
            match &g.shell.midlet_version {
                Some(v) => t.push_str(v),
                None => t.push_str("null"), // Java appends the null literal
            }
            lines = Some(crate::shell_text::word_wrap(&t, font, i3, 0));
        }
        2 => {
            let pairs: [(&[i32], i32); 13] = [
                (&[303, 293], 201),
                (&[300, 297], 195),
                (&[302, 295], 199),
                (&[304, 296], 203),
                (&[306, 294], 207),
                (&[299], 193),
                (&[301], 197),
                (&[305], 205),
                (&[307], 209),
                (&[309], 213),
                (&[308], 189),
                (&[310], 191),
                (&[311], 211),
            ];
            lines = Some(canned_pairs(g, &pairs, "", font, i3));
        }
        3 => {
            let pairs: [(&[i32], i32); 9] = [
                (&[303, 293], 200),
                (&[300, 297], 194),
                (&[302, 295], 198),
                (&[304, 296], 202),
                (&[306, 294], 206),
                (&[309], 212),
                (&[310], 190),
                (&[311], 210),
                (&[298], 407),
            ];
            // The last pair joins with a TRIPLE newline in the original.
            lines = Some(canned_pairs(g, &pairs, "\n", font, i3));
        }
        4 => {
            let c = g.shell.quest_detail_row as usize;
            if (g.canvas.quest_table[c][0] & 0xFFFF) as i16 as i32 == 1 {
                let id = g.canvas.quest_table[c][1].wrapping_add(g.canvas.quest_table[c][2]);
                let t = crate::shell_localization::localized_text(g, id);
                lines = Some(crate::shell_text::word_wrap(&t, font, i3, 0));
            }
        }
        5 => {
            let c = g.shell.quest_detail_row as usize;
            let i4 = g.canvas.quest_table[c][1];
            let mut i5 = i4.wrapping_add(g.canvas.quest_table[c][2]);
            let active = (g.canvas.quest_table[c][0] & 0xFFFF) as i16 as i32 == 1;
            if active {
                i5 -= 1;
            }
            let mut t = String::new();
            let mut i6 = i5;
            while i6 > i4 {
                if active || i6 != i5 {
                    t.push('\n');
                }
                t.push_str(&crate::shell_localization::localized_text(g, i6));
                if i6 > i4.wrapping_add(1) {
                    t.push('\n');
                }
                i6 -= 1;
            }
            if !t.is_empty() {
                lines = Some(crate::shell_text::word_wrap(&t, font, i3, 0));
            }
        }
        6 => {
            let pairs: [(&[i32], i32); 5] = [
                (&[299], 192),
                (&[301], 196),
                (&[305], 204),
                (&[307], 208),
                (&[308], 188),
            ];
            lines = Some(canned_pairs(g, &pairs, "", font, i3));
        }
        _ => {}
    }
    lines
}

/// The shared label(:value) chain builder behind `wrap_localized_text` cases
/// 2/3/6: each pair is `label[, label2]:\nvalue`, pairs joined by a blank line
/// (`extra` adds case 3's third newline before its final pair). A canonical/Rust
/// factoring of the identical StringBuffer chains.
fn canned_pairs(
    g: &mut Game,
    pairs: &[(&[i32], i32)],
    extra: &str,
    font: gothic_me::Font,
    i3: i32,
) -> Vec<String> {
    let mut t = String::new();
    for (i, (labels, value)) in pairs.iter().enumerate() {
        if i > 0 {
            t.push_str("\n\n");
            if i == pairs.len() - 1 {
                t.push_str(extra);
            }
        }
        for (j, l) in labels.iter().enumerate() {
            if j > 0 {
                t.push_str(", ");
            }
            t.push_str(&crate::shell_localization::localized_text(g, *l));
        }
        t.push_str(":\n");
        t.push_str(&crate::shell_localization::localized_text(g, *value));
    }
    crate::shell_text::word_wrap(&t, font, i3, 0)
}

/// `HG.a:(S)V` (jadx `m24a`) — `build_menu_strings`. Construct the current menu's
/// row model: run `menu_layout`, then walk `menus[current_menu_id]` building each
/// selectable row's localized label (`localized_text_by_parts`), tallying the
/// list rows and 102 rows, capturing the decorative-row cursors, filling the
/// 102-row context flags, and finally the total height + default selection.
/// Shape (see the ledger) — pure index/counter arithmetic. The list-row
/// word-wrap (`f44c`) is a text-metrics boundary, hit only for a menu with
/// list rows.
pub fn build_menu_strings(g: &mut Game, s2: i16) {
    let z_a = menu_layout(g, s2); // boolean zA = a(s2)
    g.shell.menu_scroll_baseline = g.shell.menu_layout_y; // l = A
    let f45p = menu_row_count(g, s2 as i32); // f45p = j(s2)
    g.shell.menu_row_count = f45p;
    // if (f43b == null || f43b.length != f45p) f43b = new String[f45p];
    let realloc = match &g.shell.menu_item_strings {
        None => true,
        Some(v) => v.len() as i32 != f45p,
    };
    if realloc {
        g.shell.menu_item_strings = Some(vec![None; f45p.max(0) as usize]);
    }
    let mut i2 = 0i32; // list-row (50/103/104) count
    let mut i3 = 0i32; // 102-row count
    g.shell.menu_option_count = 0; // f46e = 0
    g.shell.menu_row3_f1 = -1; // E = -1
    g.shell.menu_row2_f1 = -1; // s = -1
    g.shell.menu_row3_f3 = -1; // z = -1
    g.shell.menu_row2_f3 = -1; // r = -1
    g.shell.menu_row3_f0 = -1; // y = -1
    g.shell.menu_row2_f0 = -1; // t = -1

    // for (short s3 = 0; s3 < f45p; s3++) — the row loop building f43b.
    let mut s3: i16 = 0;
    while (s3 as i32) < f45p {
        let s4 = s3; // short s4 = s3
        let base = ishl(s4 as i32, 2); // s4 << 2
        let row_type = g.shell.menus[s2 as usize][(base.wrapping_add(2)) as usize];
        let mut set_label = false; // default / case-102 fall-through
        match row_type {
            2 => {
                // s = sArr[+1]; r = sArr[+3]; t = sArr[+0];
                let row = &g.shell.menus[s2 as usize];
                let f1 = row[(base.wrapping_add(1)) as usize] as i32;
                let f3 = row[(base.wrapping_add(3)) as usize] as i32;
                let f0 = row[base as usize] as i32;
                g.shell.menu_row2_f1 = f1; // s
                g.shell.menu_row2_f3 = f3; // r
                g.shell.menu_row2_f0 = f0; // t
            }
            3 => {
                // E = sArr[+1]; z = sArr[+3]; y = sArr[+0];
                let row = &g.shell.menus[s2 as usize];
                let f1 = row[(base.wrapping_add(1)) as usize] as i32;
                let f3 = row[(base.wrapping_add(3)) as usize] as i32;
                let f0 = row[base as usize] as i32;
                g.shell.menu_row3_f1 = f1; // E
                g.shell.menu_row3_f3 = f3; // z
                g.shell.menu_row3_f0 = f0; // y
            }
            4..=6 => {} // cases 4, 5, 6: decorative, no label
            50 | 103 | 104 => {
                i2 = i2.wrapping_add(1);
            }
            102 => {
                i3 = i3.wrapping_add(1);
                set_label = true; // break -> falls through to f43b[s4] = a(s2, s4)
            }
            106 | 107 => {
                g.shell.menu_option_count = g.shell.menu_option_count.wrapping_add(1); // f46e++
                let label = crate::shell_localization::localized_text_by_parts(g, s2, s4);
                g.shell.menu_item_strings.as_mut().unwrap()[s4 as usize] = Some(label);
            }
            _ => {
                set_label = true;
            }
        }
        if set_label {
            let label = crate::shell_localization::localized_text_by_parts(g, s2, s4);
            g.shell.menu_item_strings.as_mut().unwrap()[s4 as usize] = Some(label);
        }
        s3 = (s4 as i32).wrapping_add(1) as i16; // s3 = (short)(s4 + 1)
    }

    // if (i3 > 0) { fill f47a from the 102 rows via m20a }
    if i3 > 0 {
        let realloc_ctx = match &g.shell.menu_context_flags {
            None => true,
            Some(v) => v.len() as i32 != i3,
        };
        if realloc_ctx {
            g.shell.menu_context_flags = Some(vec![0i8; i3.max(0) as usize]);
        }
        let mut i4 = 0i32;
        let mut i5 = 0i32;
        while i5 < f45p {
            let b = ishl(i5, 2);
            let rt = g.shell.menus[s2 as usize][(b.wrapping_add(2)) as usize];
            if rt == 102 {
                let arg1 = g.shell.menus[s2 as usize][(b.wrapping_add(1)) as usize] as i32;
                let flag = context_byte_for_row(g, arg1); // m20a(sArr[(i5<<2)+1])
                g.shell.menu_context_flags.as_mut().unwrap()[i4 as usize] = flag;
                i4 = i4.wrapping_add(1);
            }
            i5 = i5.wrapping_add(1);
        }
    }

    // if (i2 > 0) { f44c = new String[i2][]; per 50/103 row word-wrap the label,
    // per 104 row build the canned text (batch 6 — the text-metrics closure). }
    if i2 > 0 {
        // f44c = new String[i2][] — a null row (an inactive canned case) is the
        // empty Vec under the no-null-arrays representation (A-1).
        let mut content: Vec<Vec<Option<String>>> = vec![Vec::new(); i2.max(0) as usize];
        let mut i6 = 0usize;
        let mut s6: i16 = 0;
        while (s6 as i32) < f45p {
            let b = ishl(s6 as i32, 2);
            let s7 = g.shell.menus[s2 as usize][(b.wrapping_add(2)) as usize];
            if s7 == 103 || s7 == 50 {
                let label = crate::shell_localization::localized_text_by_parts(g, s2, s6);
                let font = g
                    .canvas
                    .fonts
                    .get(2)
                    .copied()
                    .flatten()
                    .unwrap_or(gothic_me::Font::get_default_font());
                let w = g.shell.menu_layout_w.wrapping_sub(6);
                let lines = crate::shell_text::word_wrap(&label, font, w, 0);
                content[i6] = lines.into_iter().map(Some).collect();
                i6 += 1;
            } else if s7 == 104 {
                let arg1 = g.shell.menus[s2 as usize][(b.wrapping_add(1)) as usize] as i32;
                let font = g
                    .canvas
                    .fonts
                    .get(2)
                    .copied()
                    .flatten()
                    .unwrap_or(gothic_me::Font::get_default_font());
                let w = g.shell.menu_layout_w.wrapping_sub(8).wrapping_sub(8);
                let lines = wrap_localized_text(g, arg1, font, w);
                content[i6] = lines
                    .map(|v| v.into_iter().map(Some).collect())
                    .unwrap_or_default();
                i6 += 1;
            }
            s6 = (s6 as i32).wrapping_add(1) as i16;
        }
        g.shell.menu_list_content = Some(content);
    }

    // q = g((int) s2);
    g.shell.menu_total_height = measure_menu_height(g, s2 as i32);
    // if (!zA) f41j = m22d((int) s2);
    if !z_a {
        g.shell.menu_selected_index = default_menu_index(g, s2 as i32);
    }
    // Validate the selection; snap back to the default if it is out of range or
    // not a selectable (100..=199) row. (`||` short-circuits before the array
    // read exactly as Java does.)
    let f41j = g.shell.menu_selected_index;
    let menu_len = g.shell.menus[s2 as usize].len() as i32; // f38a[s2].length
    let idx2 = f41j.wrapping_mul(4).wrapping_add(2); // (f41j * 4) + 2
    let out_of_range = f41j < 0 || idx2 >= menu_len || {
        let t = g.shell.menus[s2 as usize][idx2 as usize] as i32;
        t <= 99 || t >= 200
    };
    if out_of_range {
        g.shell.menu_selected_index = default_menu_index(g, s2 as i32);
    }
}

/// `HG.j:(I)V` (jadx `m25j`) — `clear_menu`. Drop the previous menu's row model
/// (its item/list arrays and count). The int arg (the caller passes the current
/// menu id, a side-effect-free field read) is unused. Shape `[]`.
pub fn clear_menu(g: &mut Game) {
    g.shell.menu_item_strings = None; // f43b = null
    g.shell.menu_list_content = None; // f44c = null
    g.shell.menu_row_count = 0; // f45p = 0
}

/// `HG.g:(I)V` (jadx `m27g`) — `set_menu_state`. Enter menu screen `i2`: clear
/// the previous menu, set the current id, and (re)build its row model. Shape
/// `[i2s]` (the `(short) i2` narrow).
pub fn set_menu_state(g: &mut Game, i2: i32) {
    let s2 = i2 as i16; // short s2 = (short) i2
    clear_menu(g); // m25j((int) f40a)
    g.shell.current_menu_id = s2; // f40a = s2
    build_menu_strings(g, s2); // m24a(s2)
}

/// `HG.g:()V` — `load_promo_url`. Read the `/mi` promo string (u16 length +
/// Latin-1 bytes) into `promo_url`; a missing/short/failed read leaves it null.
/// If a URL was found, patch the main menu (id 0): insert a promo row at the end
/// (or after the row tagged 383). Shape `[iand, ishl, iand, ior, idiv, isub,
/// iadd]`. The `getResourceAsStream`/`read`/`close` are wrapped in a swallowing
/// `try/catch` exactly as the original.
pub fn load_promo_url(g: &mut Game) {
    g.shell.promo_url = None; // b = null
    let _swallow: Result<(), JavaError> = (|| {
        // getResourceAsStream("/mi"): a missing resource makes the stream null,
        // so the first read NPEs (caught).
        let bytes = match g.shell.resources.get("/mi") {
            Some(b) => b.clone(),
            None => return Err(JavaError::NullPointer),
        };
        let mut src = crate::jio::ByteSource::new(bytes);
        let mut b_arr = [0i8; 2];
        src.read(&mut b_arr, 0, 2); // in.read(bArr, 0, 2)
                                    // int i2 = ((bArr[0] & 255) << 8) | (bArr[1] & 255);
        let i2 = ishl(b_arr[0] as i32 & 255, 8) | (b_arr[1] as i32 & 255);
        if i2 > 0 {
            let mut b_arr2 = vec![0i8; i2 as usize]; // new byte[i2]
            if src.read(&mut b_arr2, 0, i2 as usize) == i2 {
                g.shell.promo_url = Some(crate::jio::string_latin1(&b_arr2)); // new String(bArr2)
            }
        }
        Ok(())
    })();
    // if (b != null) { patch the main menu }
    if g.shell.promo_url.is_some() {
        let i_a = find_menu_row_by_arg0(g, 0, 383); // a(0, 383)
        let mut length = i_a;
        if i_a == -1 {
            // length = (f38a[0].length / 4) - 1;
            let len = g.shell.menus[0].len() as i32;
            length = java_div(len, 4).unwrap().wrapping_sub(1);
        }
        // a(0, length + 1, 388, 5, 101, -1);
        insert_menu_row(g, 0, length.wrapping_add(1), 388, 5, 101, -1);
    }
}

// ===========================================================================
// HG — menu navigation (driven by process_input_actions / c.Y)
//
// `navigate_down`/`navigate_up` move `menu_selected_index` over the current
// menu's selectable rows (type 100..=199), skipping decorative rows, and CONSUME
// the paint scroll-state cursors (D24, now promoted owners): `paint_can_scroll_*`
// / `paint_first_hidden_row` / `paint_scroll_marker_row`. `select_menu_row`
// activates the current row; `menu_back` pops the screen back-stack.
// ===========================================================================

/// The font-2 glyph height `(byte)((c.f[2] >> 16) & 255)` widened for arithmetic
/// (R8) — the vertical step the nav scrolls the menu baseline by.
fn glyph_height(g: &Game) -> i32 {
    (ishr(g.canvas.font_metrics[2], 16) & 255) as i8 as i32
}

/// `HG.i:(I)I` (jadx `m21i`) — `count_selectable_rows`. The number of selectable
/// rows in menu `i2` (type field `menus[i2][row*4+2]` in `100..=199`). Shape
/// `[idiv, iadd, iadd, i2s, iinc]`. Distinct from `HG.i:()V` (`select_menu_row`)
/// and `HG.i:(I)V`.
pub fn count_selectable_rows(g: &Game, i2: i32) -> i32 {
    let mut s2: i16 = 0; // short s2 = 0
    let s_arr = &g.shell.menus[i2 as usize]; // sArr = f38a[i2]
    let length = java_div(s_arr.len() as i32, 4).unwrap(); // sArr.length / 4
    let mut i3 = 0i32;
    let mut i4 = 0i32;
    while i4 < length {
        let s3 = s_arr[(i3 + 2) as usize] as i32; // sArr[i3 + 2] (widened compare)
        i3 = i3.wrapping_add(4); // i3 += 4
        if s3 > 99 && s3 < 200 {
            s2 = (s2 as i32).wrapping_add(1) as i16; // (short)(s2 + 1)
        }
        i4 = i4.wrapping_add(1);
    }
    s2 as i32
}

/// `HG.c:(I)I` (jadx `m23c`) — `last_selectable_row`. The index of the LAST
/// selectable row in menu `i2` (type in `100..=199`), or -1. `navigate_up` wraps
/// to it when stepping above the first selectable row. Shape `[idiv, isub, ishl,
/// iadd, iinc]`. Distinct from the `HG.c:(II)V`/`HG.c:(I)Z` methods.
pub fn last_selectable_row(g: &Game, i2: i32) -> i32 {
    let mut i3 = -1; // int i3 = -1
    let s_arr = &g.shell.menus[i2 as usize];
    let mut length = java_div(s_arr.len() as i32, 4).unwrap().wrapping_sub(1); // (len/4) - 1
    while length >= 0 {
        let s2 = s_arr[(ishl(length, 2).wrapping_add(2)) as usize] as i32; // sArr[(length<<2)+2]
        if s2 > 99 && s2 < 200 {
            i3 = length;
            break;
        }
        length = length.wrapping_sub(1);
    }
    i3
}

/// `HG.e:()V` — `navigate_down`. Advance `menu_selected_index` to the next
/// selectable row, wrapping to 0 (and resetting the scroll baseline `l` to
/// `menu_layout_y`), recursing past decorative rows. On a scroll row (103/104/108)
/// it instead nudges the scroll baseline / jumps to `paint_first_hidden_row` when
/// the paint reports more content below (`paint_can_scroll_down`), and returns
/// WITHOUT resetting the font offsets. Ends by `reset_font_offsets` (`j()`) on the
/// normal path. Shape `[imul, iadd, isub, isub, isub, ishr, iand, i2b, isub,
/// iinc]`.
pub fn navigate_down(g: &mut Game) {
    let cur = g.shell.current_menu_id as i32; // (int) f40a
    if count_selectable_rows(g, cur) > 0 {
        // short s2 = sArr[(f41j * 4) + 2]; int length = sArr.length / 4;
        let idx = (g.shell.menu_selected_index.wrapping_mul(4)).wrapping_add(2);
        let s2 = g.shell.menus[cur as usize][idx as usize] as i32;
        let length = java_div(g.shell.menus[cur as usize].len() as i32, 4).unwrap();
        if s2 == 103 || s2 == 104 || s2 == 108 {
            // if ((-l) < (q - A) - f34f) l -= glyphHeight;
            let neg_l = g.shell.menu_scroll_baseline.wrapping_neg();
            let limit = (g
                .shell
                .menu_total_height
                .wrapping_sub(g.shell.menu_layout_y))
            .wrapping_sub(g.shell.menu_layout_h);
            if neg_l < limit {
                g.shell.menu_scroll_baseline =
                    g.shell.menu_scroll_baseline.wrapping_sub(glyph_height(g));
            }
            if g.shell.paint_can_scroll_down {
                // f48i
                if g.shell.paint_first_hidden_row >= 0 {
                    g.shell.menu_selected_index = g.shell.paint_first_hidden_row; // f41j = f52o
                    return;
                } else {
                    g.shell.menu_selected_index = g.shell.menu_selected_index.wrapping_add(1);
                    return;
                }
            }
            return;
        }
        g.shell.menu_selected_index = g.shell.menu_selected_index.wrapping_add(1); // f41j++
        if g.shell.menu_selected_index >= length {
            g.shell.menu_selected_index = 0; // f41j = 0
            g.shell.menu_scroll_baseline = g.shell.menu_layout_y; // l = A
        }
        // short s3 = sArr[(f41j * 4) + 2]; if (s3 <= 99 || s3 >= 200) e();
        let idx3 = (g.shell.menu_selected_index.wrapping_mul(4)).wrapping_add(2);
        let s3 = g.shell.menus[cur as usize][idx3 as usize] as i32;
        if s3 <= 99 || s3 >= 200 {
            navigate_down(g);
        }
    }
    reset_font_offsets(g); // j()
}

/// `HG.o:()V` — `navigate_up`. Step `menu_selected_index` to the previous
/// selectable row, wrapping below the first selectable row to `last_selectable_row`
/// and recursing past decorative rows. On a scroll row it nudges the scroll
/// baseline (up to `menu_layout_y`) and, when the paint reported an up-scroll
/// (`paint_can_scroll_up` / `paint_scroll_marker_row` = `D`), jumps to the marker.
/// Does NOT reset the font offsets. Shape `[imul, iadd, ishr, iand, i2b, iadd,
/// isub, isub]`.
pub fn navigate_up(g: &mut Game) {
    let cur = g.shell.current_menu_id as i32;
    let z2 = count_selectable_rows(g, cur) > 0;
    let i2 = g.shell.menu_selected_index; // int i2 = f41j (captured before mutation)
    if z2 {
        let idx = (g.shell.menu_selected_index.wrapping_mul(4)).wrapping_add(2);
        let s2 = g.shell.menus[cur as usize][idx as usize] as i32;
        if s2 == 103 || s2 == 104 || s2 == 108 {
            if g.shell.menu_scroll_baseline < g.shell.menu_layout_y {
                g.shell.menu_scroll_baseline =
                    g.shell.menu_scroll_baseline.wrapping_add(glyph_height(g)); // l += glyphHeight
            } else {
                g.shell.menu_selected_index = g.shell.menu_selected_index.wrapping_sub(1);
            }
            // if (f49n && i2 == f41j) f41j--;
            if g.shell.paint_can_scroll_up && i2 == g.shell.menu_selected_index {
                g.shell.menu_selected_index = g.shell.menu_selected_index.wrapping_sub(1);
            }
        } else if g.shell.paint_scroll_marker_row < 0
            || g.shell.paint_scroll_marker_row >= g.shell.menu_selected_index
        {
            // D < 0 || D >= f41j
            g.shell.menu_selected_index = g.shell.menu_selected_index.wrapping_sub(1);
        } else {
            g.shell.menu_selected_index = g.shell.paint_scroll_marker_row; // f41j = D
        }
        let i_m22d = default_menu_index(g, cur); // m22d(f40a)
        let i_m23c = last_selectable_row(g, cur); // m23c(f40a)
        if g.shell.menu_selected_index < i_m22d {
            g.shell.menu_selected_index = i_m23c; // wrap to the last selectable row
        }
        let idx3 = (g.shell.menu_selected_index.wrapping_mul(4)).wrapping_add(2);
        let s3 = g.shell.menus[cur as usize][idx3 as usize] as i32;
        if s3 <= 99 || s3 >= 200 {
            navigate_up(g);
        }
    }
}

/// `HG.i:()V` — `select_menu_row`. Activate the current row. A submenu row
/// (100/107) pushes the screen back-stack `(current_menu_id, menu_selected_index)`
/// and enters the target submenu (`set_menu_state(field-1)`); an out-of-range
/// selection is a no-op. Shape `[imul, iadd]`.
///
/// The action rows (101/105/106/109 → `menu_action`) and the settings-radio row
/// (102) reach the unported menu-action dispatch (`HG.q:(I)V`) and the context
/// register — recorded boundaries (D26/increment-8 menu-action path).
pub fn select_menu_row(g: &mut Game, clock: &dyn Clock) {
    let cur = g.shell.current_menu_id as i32;
    let length = java_div(g.shell.menus[cur as usize].len() as i32, 4).unwrap();
    if g.shell.menu_selected_index < 0 || g.shell.menu_selected_index >= length {
        return;
    }
    let i2 = g.shell.menu_selected_index.wrapping_mul(4); // int i2 = f41j * 4
    let s2 = g.shell.menus[cur as usize][(i2 + 1) as usize] as i32; // sArr[i2 + 1]
    let s3 = g.shell.menus[cur as usize][(i2 + 3) as usize]; // sArr[i2 + 3] (the radio group)
    let kind = g.shell.menus[cur as usize][(i2 + 2) as usize] as i32; // sArr[i2 + 2]
    match kind {
        100 | 107 => {
            g.shell.screen_stack.push(g.shell.current_menu_id as i32); // f42a.push(f40a)
            g.shell.screen_stack.push(g.shell.menu_selected_index); // f42a.push(f41j)
            set_menu_state(g, s2); // m27g((int) s2)
        }
        101 | 105 | 106 | 109 => {
            menu_action(g, s2, clock); // q(s2)
        }
        102 => {
            // The settings-radio toggle (batch 6): find this row's ordinal among the
            // 102 rows, clear every flag in its radio group, set this one, and map the
            // row's field-1 to its context write (apply_context_choice, HG.c:(II)V).
            let menu = g.shell.current_menu_id as usize;
            let mut radio_ordinal = -1i32;
            for row in 0..=g.shell.menu_selected_index {
                let kind2 = g.shell.menus[menu][((row << 2) + 2) as usize];
                if kind2 == 102 {
                    radio_ordinal += 1;
                }
            }
            let count = menu_row_count(g, cur); // HG.j(f40a)
            let wanted_group = s3 as i32;
            if wanted_group >= 0 {
                let mut ordinal = 0usize;
                for row in 0..count {
                    let kind3 = g.shell.menus[menu][((row << 2) + 2) as usize];
                    if kind3 == 102 {
                        let other_group = g.shell.menus[menu][((row << 2) + 3) as usize];
                        if other_group as i32 == wanted_group {
                            g.shell
                                .menu_context_flags
                                .as_mut()
                                .expect("the radio screen built its context flags")[ordinal] = 0;
                        }
                        ordinal += 1;
                    }
                }
            }
            g.shell
                .menu_context_flags
                .as_mut()
                .expect("the radio screen built its context flags")[radio_ordinal as usize] = 1;
            apply_context_choice(g, s2, 1); // c(s2, 1)
        }
        _ => {} // no case
    }
}

/// `HG.c:(II)V` — `apply_context_choice` (batch 6): the tail of the
/// settings-radio arm — map the activated radio row's field-1 to its context
/// write (only when `value == 1`): rows 0/1/2 arm context slots 0/1/2, row 8
/// arms slot 6, row 9 CLEARS slot 6; rows 3..7 and every other argument are
/// no-ops. Distinct by descriptor from the many same-letter HG.c members (R10).
pub(crate) fn apply_context_choice(g: &mut Game, row_arg: i32, value: i32) {
    match row_arg {
        0 => {
            if value != 1 {
                return;
            }
            crate::shell_sound::set_context(g, 0, 1);
        }
        1 => {
            if value != 1 {
                return;
            }
            crate::shell_sound::set_context(g, 1, 1);
        }
        2 => {
            if value != 1 {
                return;
            }
            crate::shell_sound::set_context(g, 2, 1);
        }
        8 => {
            if value != 1 {
                return;
            }
            crate::shell_sound::set_context(g, 6, 1);
        }
        9 => {
            if value != 1 {
                return;
            }
            crate::shell_sound::set_context(g, 6, 0);
        }
        _ => {}
    }
}

/// `HG.n:()V` — `menu_back`. Pop the screen back-stack: restore the saved
/// selection and re-enter the saved menu (`set_menu_state`). Empty stack is a
/// no-op. Shape `[imul, iadd]`.
pub fn menu_back(g: &mut Game) {
    if g.shell.screen_stack.is_empty() {
        return; // f42a.empty()
    }
    let i_int_value = g.shell.screen_stack.pop().unwrap(); // saved selection
    let i_int_value2 = g.shell.screen_stack.pop().unwrap(); // saved menu id
    g.shell.menu_selected_index = i_int_value; // f41j = iIntValue
    set_menu_state(g, i_int_value2); // m27g(iIntValue2)
                                     // if (sArr[(iIntValue*4)+2] <= 99 || >= 200) return; else f41j = iIntValue;
    let cur = g.shell.current_menu_id as i32;
    let ty = g.shell.menus[cur as usize][((i_int_value.wrapping_mul(4)).wrapping_add(2)) as usize]
        as i32;
    if ty <= 99 || ty >= 200 {
        return;
    }
    g.shell.menu_selected_index = i_int_value;
}

/// `HG.q:(I)V` (jadx `q(int)`) — `menu_action`. The menu-action dispatch behind row
/// activation and the soft keys. **Case 1 — New Game — is ported** (the headline of
/// this increment): clear the menu overlay (`game_in_progress = true`,
/// `hud_overlay_active = false`, `menu_flags = 0`, `menu_selected_index = -1`), reset
/// the key-release edges ([`crate::canvas::reset_key_release_state`], `c.A`), reset the
/// character ([`crate::canvas::alloc_core_arrays`] `c.z` +
/// [`crate::canvas::init_new_game_player`] `c.l`), configure the fresh-map load
/// (`configure_map_load(map = 13, spawn = (7, 3), use_saved_spawn = false)`), and
/// **spawn the load task** — modeled by arming [`crate::game::Canvas::load_task_active`]
/// (Java `new Thread(c.a).start()`), which [`crate::canvas::main_loop_tick`] pumps to
/// completion (D6). The back / close arms (`6`/`11`) are ported too.
///
/// **Ported arms:** New Game (`1`), Play (`31`), USE item (`14`), EXAMINE item
/// (`27` → open the menu-24 item-detail screen, increment 36-A), back/close (`6`/`11`),
/// the message-box dialogue resume (`103`/`104`/`105`, increment 32), and — increment 34 —
/// the TRAVEL-CONFIRM box arms `100` (OK: resume the blocked slot + fire the map-teleport)
/// and `101` (Cancel: free the slot, no teleport, dismiss).
///
/// Every other arm — Continue / map-change (`30`/`39`, saved-spawn), the settings /
/// inventory / container / other confirm actions (incl. the sibling confirm OK `102`), the
/// exit (`2`) — reaches the unported `c` world/inventory simulation or a screen this
/// increment does not model, so it stays a precise boundary. Reached only by an action row
/// (101/105/106/109) or a soft key.
pub fn menu_action(g: &mut Game, i2: i32, clock: &dyn Clock) {
    match i2 {
        // case 14 — USE the selected item (over the one owner). c.d applies the
        // effect (category 2 = consumable, ported) and adjusts the stack, then the
        // inventory/container screen rebuilds its list (else pops back).
        14 => {
            crate::canvas::use_inventory_item(
                g,
                g.shell.inventory_category,
                g.shell.selected_item_ref,
                clock,
            ); // c.d(a:I, HG.c)
            if g.shell.current_menu_id == 19 || g.shell.current_menu_id == 21 {
                build_menu_strings(g, g.shell.current_menu_id); // a((int) f40a)
            } else {
                menu_back(g); // n()
            }
        }
        // case 1 — New Game.
        1 => {
            g.shell.game_in_progress = true; // HG.e = true
            g.shell.hud_overlay_active = false; // HG.l = false
            g.shell.menu_flags = 0; // HG.v = 0
            g.shell.menu_selected_index = -1; // HG.j = -1
            crate::canvas::reset_key_release_state(g); // c.A()
            crate::canvas::alloc_core_arrays(g); // c.z()
            crate::canvas::init_new_game_player(g); // c.l()
            crate::level_load_task::configure_map_load(g, 13, 7, 3, false); // c.a.a(HG.a, 13, 7, 3, false)
            g.canvas.load_task_active = true; // new Thread(c.a).start()
        }
        // case 31 — the main-menu "Play" row: resume from a save if one exists, else
        // start a New Game. With a save slot (2 or 3) openable, push the screen stack
        // and open the load-game submenu (`set_menu_state(1)`); otherwise fall through
        // to New Game (`menu_action(1)`).
        31 => {
            if crate::shell_serialization::save_slot_openable(g, 2)
                || crate::shell_serialization::save_slot_openable(g, 3)
            {
                g.shell.screen_stack.push(g.shell.current_menu_id as i32); // HG.a.push(HG.a)
                g.shell.screen_stack.push(g.shell.menu_selected_index); // HG.a.push(HG.j)
                set_menu_state(g, 1); // HG.g(1)
            } else {
                menu_action(g, 1, clock); // HG.q(1) — New Game
            }
        }
        // cases 103/104/105 — the message-box dialogue RESUME (opcode 2). The box that
        // blocked script slot `M` (dialog_resume_slot) is dismissed: push the player's
        // yes(103→1)/no(104→0) answer onto that slot's eval stack (at the stack pointer
        // k[M][9], bumped), then re-arm the slot (k[M][0] = 1) so the interpreter runs
        // the next opcode — which pops the answer (18/19) to branch. 105 acknowledges
        // with no answer pushed.
        103 | 104 => {
            let m = g.canvas.dialog_resume_slot as usize; // c.M
            let sp = g.canvas.active_scripts[m][9] as usize; // var1 = k[M][9]
            g.canvas.active_scripts[m][sp] = if i2 == 103 { 1 } else { 0 }; // k[M][var1++] = 1/0
            g.canvas.active_scripts[m][9] = (sp as i32).wrapping_add(1); // k[M][9] = var1
            g.canvas.active_scripts[m][0] = 1; // k[M][0] = 1 (re-arm)
        }
        105 => {
            let m = g.canvas.dialog_resume_slot as usize; // c.M
            g.canvas.active_scripts[m][0] = 1; // k[M][0] = 1 (re-arm)
        }
        // case 100 — the travel-confirm OK arm (opcode 41's box). Re-arm the blocked
        // resume slot (`[0]=1`) and RESUME its script ([`crate::canvas::run_script_action`],
        // Java `c.g(c.z, c.g)` — z aliases `active_scripts[travel_resume_slot]`, R4): the
        // deferred script continues past opcode 41. Clear the pending-resume owner, then
        // fire the SAME map-teleport as opcode 45 over the one M/R/ag owner: the type-10
        // leave triggers, the destination map load, and the load task.
        100 => {
            let slot = g.canvas.travel_resume_slot as usize; // c.g (z == active_scripts[slot])
            g.canvas.active_scripts[slot][0] = 1; // c.z[0] = 1 (re-arm)
            crate::canvas::run_script_action(g, slot as i32, clock); // c.g(c.z, c.g)
            g.canvas.travel_resume_slot = -1; // c.z = null; c.g = -1
            crate::canvas::dispatch_trigger(g, 10, 0, 0, 0, 0, true, clock); // c.a(10,0,0,0,0,true)
            let m = g.canvas.dialog_resume_slot; // c.M — dest map
            let r = g.canvas.dialog_resume_r; // c.R — spawn x
            let ag = g.canvas.dialog_resume_ag; // c.ag — spawn y
            crate::level_load_task::configure_map_load(g, m, r, ag, false); // c.a.a(HG.a, M, R, ag, false)
            g.canvas.load_task_active = true; // new Thread(c.a).start()
        }
        // case 101 — the travel-confirm Cancel arm (opcode 41's box, RIGHT soft key). If a
        // resume is pending, FREE the blocked slot (`[0]=0` — no resume) and clear the
        // pending-resume owner; then dismiss the box. NO teleport. Java
        // `if (c.z != null) { c.z[0]=0; c.z=null; c.g=-1; } c.t = false;`. (Case 102, the
        // sibling confirm's OK arm, stays a boundary — a different box arms it.)
        101 => {
            if g.canvas.travel_resume_slot != -1 {
                let slot = g.canvas.travel_resume_slot as usize;
                g.canvas.active_scripts[slot][0] = 0; // c.z[0] = 0 (free, no resume)
                g.canvas.travel_resume_slot = -1; // c.z = null; c.g = -1
            }
            g.canvas.in_message_box = false; // c.t = false
        }
        // case 27 — EXAMINE: open the item-DETAIL screen (menu 24). Push the current
        // screen (`current_menu_id`, `menu_selected_index`) onto the back-stack and enter
        // menu 24 (`set_menu_state(24)` → `build_menu_strings` → `menu_layout` case 24 →
        // `build_item_detail_page`). Same push+enter shape as a `select_menu_row` submenu row
        // (100/107). The subject item is `info_subject_item` (`HG.b:[I`), already resolved
        // by `c.Y`'s EXAMINE arm (`resolve_selected_item`) before this dispatch.
        27 => {
            g.shell.screen_stack.push(g.shell.current_menu_id as i32); // f42a.push(f40a)
            g.shell.screen_stack.push(g.shell.menu_selected_index); // f42a.push(f41j)
            set_menu_state(g, 24); // m27g(24)
        }
        // case 40 — open the SAVE menu (15) directly (batch 6).
        40 => set_menu_state(g, 15),
        // case 21 — the container-row DETAIL open (batch 6): resolve the row's masked
        // entity into info_subject_item, stamp shop_row_B, push the frame, screen 22.
        21 => {
            let subject = (g.shell.menus[g.shell.current_menu_id as usize]
                [((g.shell.menu_selected_index * 4) + 3) as usize]
                & 0x7FFF) as i32; // rows[j*4+3] & 32767
            g.shell.info_subject_item =
                Some(crate::world::entity_row(g, g.world.entities[subject as usize]).clone()); // HG.b = a.d[subject]
            g.shell.shop_row_b = g.shell.menu_selected_index - 1; // HG.B = HG.j - 1
            g.shell.screen_stack.push(g.shell.current_menu_id as i32);
            g.shell.screen_stack.push(g.shell.menu_selected_index);
            set_menu_state(g, 22);
        }
        // case 12 — the inventory-row DETAIL open (batch 6): resolve the row into
        // selected_item_ref / info_subject_item, push the frame, screen 20.
        12 => {
            g.shell.selected_item_ref = (g.shell.menus[g.shell.current_menu_id as usize]
                [((g.shell.menu_selected_index * 4) + 3) as usize]
                & 0x7FFF) as i32; // HG.c = rows[j*4+3] & 32767
            let cat = g.shell.inventory_category as usize;
            let iref = g.shell.selected_item_ref as usize;
            g.shell.info_subject_item = Some(g.canvas.inventory[cat][iref].clone()); // HG.b
            g.shell.screen_stack.push(g.shell.current_menu_id as i32);
            g.shell.screen_stack.push(g.shell.menu_selected_index);
            set_menu_state(g, 20);
        }
        // case 28 — the quest-detail open (batch 6): find the quest_table row whose
        // display index (col 3) is the selection, push the frame, screen 26.
        28 => {
            for quest in 0..g.canvas.quest_table.len() {
                if g.canvas.quest_table[quest][3] == g.shell.menu_selected_index {
                    g.shell.quest_detail_row = quest as i32; // HG.C
                    break;
                }
            }
            g.shell.screen_stack.push(g.shell.current_menu_id as i32);
            g.shell.screen_stack.push(g.shell.menu_selected_index);
            set_menu_state(g, 26);
        }
        // case 13 — the soft EQUIP-key DROP: MATERIALIZE the selected item into the world at
        // the player over the ONE inventory owner. The stackable (`0x100`) branch opens the
        // quantity-spinner prompt ([`crate::canvas::show_quantity_box`], confirm arm 26); the
        // non-stackable branch drops directly via `remove_item_slot` (`c.a:(IIIZZ)I`,
        // `bl2 = true` ⇒ placed at `w[0]`), then rebuilds the inventory / container list (menu
        // 19/21) or pops back. The subject is the row's item, already resolved into
        // `inventory_category` (`HG.a`) + `selected_item_ref` (`HG.c`) by the `c.Y` EQUIP arm
        // (`resolve_selected_item`) before this dispatch.
        13 => {
            let cat = g.shell.inventory_category; // HG.a
            let iref = g.shell.selected_item_ref; // HG.c
            let item = g.canvas.inventory[cat as usize][iref as usize].clone(); // c.a[HG.a][HG.c]
            if (item[3] & 0x100) != 0 {
                // STACKABLE DROP: open the quantity-spinner prompt (confirm arm 26).
                // body = HG.a(224) + "\n" + HG.a(242) + ": @x@@"; subtitle = the item name.
                let l224 = crate::shell_localization::localized_text(g, 224);
                let l242 = crate::shell_localization::localized_text(g, 242);
                let body = format!("{l224}\n{l242}: @x@@");
                let name = entity_display_name(g, &item).unwrap_or_default(); // a.a(var1_5)
                crate::canvas::show_quantity_box(g, &body, &name, 26, 101, 1, item[6], 0);
            } else {
                crate::canvas::remove_item_slot(g, cat, iref, 1, false, true); // c.a(HG.a, HG.c, 1, false, true)
                if g.shell.current_menu_id != 19 && g.shell.current_menu_id != 21 {
                    menu_back(g); // HG.n()
                } else {
                    build_menu_strings(g, g.shell.current_menu_id); // HG.a((int) f40a)
                }
            }
        }
        // case 15 — the soft DROP-key: close the menu overlay (`hud_overlay_active`,
        // `menu_flags`, `menu_selected_index`), rebuild the ACTIVE-quickslot info text
        // ([`build_quickslot_name`], `c.f()`), and raise the info overlay
        // (`quickslot_assign_open`, `c.r`). Mirrors case 11's close prefix.
        15 => {
            g.shell.hud_overlay_active = false; // HG.l = false
            g.shell.menu_flags = 0; // HG.v = 0
            g.shell.menu_selected_index = -1; // HG.j = -1
            build_quickslot_name(g); // c.f()
            g.canvas.quickslot_assign_open = true; // c.f137r = true
        }
        // case 22 — the soft EQUIP-key TRADE (`menu_flags & 1` set): SELL / GIVE the selected
        // item to the interaction target `a.d[c.ai]` (set by the ported 3×3 probe
        // `probe_interaction`, `c.c:(II)V`). Three branches on the target flags:
        //   A) a MERCHANT (creature `0x20`, non-full-container `col13 & 2 == 0`): show the
        //      40%-of-value SALE (`entity_value` rounded up to even, `× 40 / 100`) and confirm
        //      into `give_transfer(true)` — a stackable opens the value+quantity spinner (arm
        //      23), a single item a plain confirm box (arm 23);
        //   B) a CONTAINER-drop target (`flags & 0x27C0`): GIVE by dropping AT the target — a
        //      stackable opens the quantity spinner (arm 29), a single item gives 1 straight
        //      away (`spinner_value = 1; menu_action(29)`);
        //   C) otherwise GIVE into the target's list (`give_transfer(false)`) — a stackable
        //      opens the quantity spinner (arm 25), a single item transfers straight away.
        // The stackable box-opening paths fall to the shared tail (stay on menu 19/21, else
        // pop back); the single-item paths return early. Subject item + category are already
        // resolved into `HG.a`/`HG.c` by the `c.Y` TRADE arm.
        22 => {
            let cat = g.shell.inventory_category; // HG.a
            let iref = g.shell.selected_item_ref; // HG.c
            let item = g.canvas.inventory[cat as usize][iref as usize].clone(); // c.a[HG.a][HG.c]
            let ai = g.canvas.interaction_target_id as usize; // c.ai
            let tflags = crate::world::entity_row(g, g.world.entities[ai])[3]; // a.d[c.ai][3]
                                                                               // guard (G-42): Java's `&&` short-circuits — the bytecode loads a.d[c.ai][13]
                                                                               // only AFTER `(flags & 0x20) != 0` succeeds, so an 11-column container/loot row
                                                                               // (flag bit 0x20 clear) never reads col 13. The decompiler hoisted the read out
                                                                               // of the branch; inline it into the short-circuit (same fix as line 582).
            if (tflags & 0x20) != 0
                && (crate::world::entity_row(g, g.world.entities[ai])[13] & 2) == 0
            {
                // Branch A — SELL to a merchant.
                let l249 = crate::shell_localization::localized_text(g, 249);
                let l252 = crate::shell_localization::localized_text(g, 252);
                let name = entity_display_name(g, &item).unwrap_or_default(); // a.a(var2_13)
                let mut val = crate::world::entity_value(g, &item); // a.a(var2_13)
                if val % 2 != 0 {
                    val += 1; // round up to even
                }
                val = val.wrapping_mul(40) / 100; // 40% sale value
                if (item[3] & 0x100) != 0 {
                    let l242 = crate::shell_localization::localized_text(g, 242);
                    let body = format!("{l249}\n{l252}: @1@@\n{l242}: @x@@");
                    crate::canvas::show_quantity_box(g, &body, &name, 23, 101, 1, item[6], val);
                } else {
                    let body = format!("{l249}\n{l252}: {val}");
                    crate::canvas::show_message_box(g, &body, &name, 23, 101);
                }
            } else if (10176 & tflags) > 0 {
                // Branch B — GIVE by dropping at the container target.
                if (item[3] & 0x100) != 0 {
                    let l224 = crate::shell_localization::localized_text(g, 224);
                    let l242 = crate::shell_localization::localized_text(g, 242);
                    let body = format!("{l224}\n{l242}: @x@@");
                    let name = entity_display_name(g, &item).unwrap_or_default();
                    crate::canvas::show_quantity_box(g, &body, &name, 29, 101, 1, item[6], 0);
                } else {
                    g.canvas.spinner_value = 1; // c.O = 1
                    menu_action(g, 29, clock); // HG.q(29)
                    return;
                }
            } else {
                // Branch C — GIVE into the target's inventory list.
                if (item[3] & 0x100) != 0 {
                    let l224 = crate::shell_localization::localized_text(g, 224);
                    let l242 = crate::shell_localization::localized_text(g, 242);
                    let body = format!("{l224}\n{l242}: @x@@");
                    let name = entity_display_name(g, &item).unwrap_or_default();
                    let base = crate::world::entity_value(g, &item); // a.a(var2_13)
                    crate::canvas::show_quantity_box(g, &body, &name, 25, 101, 1, item[6], base);
                } else {
                    if g.shell.current_menu_id != 19 && g.shell.current_menu_id != 21 {
                        menu_back(g); // HG.n()
                    }
                    crate::canvas::give_transfer(g, false); // c.a(false)
                    return;
                }
            }
            // lbl150 — the shared tail after opening a box: stay on 19/21, else pop back.
            if g.shell.current_menu_id != 19 && g.shell.current_menu_id != 21 {
                menu_back(g); // HG.n()
            }
        }
        // case 19 — the shop/container ROW ACTIVATION (batch 6): resolve the row
        // list head (the holder's container slot for a container/creature
        // (0x20|0x1000), else the tile's spatial chain skipping non-item
        // categories (10176)), find the shop_row_b-th row's master index, then:
        // a MERCHANT (0x20 live, col-13 bit 2 clear) opens the BUY box (the
        // stackable quantity spinner confirm 24, else the plain 24-confirm
        // message box); a LOOT chain picks the item up directly and rebuilds
        // (status 0 -> close via 11; status 1 -> clear the head row's
        // 0x80000/0x100000); otherwise the free TAKE commits via
        // take_or_buy_container_item(false) (back on success, close-11 when
        // the tab empties).
        19 => {
            let ai = g.canvas.interaction_target_id as usize; // c.ai
            let target_flags = crate::world::entity_row(g, g.world.entities[ai])[3];
            let mut head: i32;
            if (target_flags & 32) != 0 || (target_flags & 4096) != 0 {
                let base = crate::canvas::resolve_container_slot_base(
                    g,
                    g.canvas.interaction_target_id,
                    None,
                ) + g.shell.container_tab;
                head = (g.canvas.container_contents[base as usize] & 0xFFFF) as i16 as i32;
            } else {
                let pos = crate::world::entity_row(g, g.world.entities[ai])[0];
                let lo = (pos & 0xFFFF) as i16 as i32;
                let hi = ((pos & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
                head = g.world.entity_spatial_grid[hi as usize][lo as usize];
                while head >= 0
                    && (crate::world::entity_row(g, g.world.entities[head as usize])[3] & 10176)
                        <= 0
                {
                    head = (crate::world::entity_row(g, g.world.entities[head as usize])[1]
                        & 0xFFFF) as i16 as i32;
                }
            }
            let first_head = head;
            let mut row = 0i32;
            let mut shop_item = -1i32;
            while head != -1 {
                if g.shell.shop_row_b == row {
                    shop_item = (crate::world::entity_row(g, g.world.entities[head as usize])[2]
                        & 0xFFFF) as i16 as i32;
                    break;
                }
                row += 1;
                head = (crate::world::entity_row(g, g.world.entities[head as usize])[1] & 0xFFFF)
                    as i16 as i32;
                while head >= 0
                    && (crate::world::entity_row(g, g.world.entities[head as usize])[3] & 10176)
                        <= 0
                {
                    head = (crate::world::entity_row(g, g.world.entities[head as usize])[1]
                        & 0xFFFF) as i16 as i32;
                }
            }
            let tflags = crate::world::entity_row(g, g.world.entities[ai])[3];
            // guard (G-42): Java's `&&` short-circuits — the bytecode loads a.d[c.ai][13]
            // only AFTER `(flags & 32) != 0` succeeds, so an 11-column container/loot row
            // (flag bit 32 clear) never reads col 13. The decompiler hoisted the read out of
            // the branch; inline it into the short-circuit (same fix as line 582).
            if (tflags & 32) != 0
                && (crate::world::entity_row(g, g.world.entities[ai])[13] & 2) == 0
            {
                // The merchant BUY box.
                let mut body = format!(
                    "{}
{}: ",
                    crate::shell_localization::localized_text(g, 219),
                    crate::shell_localization::localized_text(g, 252)
                );
                let item =
                    crate::world::entity_row(g, g.world.entities[shop_item as usize]).clone();
                let name = entity_display_name(g, &item).unwrap_or_default(); // a null name would NPE in retail
                let value = crate::world::entity_value(g, &item);
                if (item[3] & 256) != 0 {
                    body = format!(
                        "{}@1@@
{}: @x@@",
                        body,
                        crate::shell_localization::localized_text(g, 242)
                    );
                    crate::canvas::show_quantity_box(g, &body, &name, 24, 101, 1, item[6], value);
                } else {
                    body = format!("{}{}", body, value);
                    crate::canvas::show_message_box(g, &body, &name, 24, 101);
                }
                if g.shell.current_menu_id != 19 && g.shell.current_menu_id != 21 {
                    menu_back(g); // HG.n()
                }
                return;
            }
            if (10176 & tflags) > 0 {
                // The loot-chain direct pickup.
                let _ = crate::canvas::pick_up_object(g, shop_item, clock);
                let status = build_dialogue_menu(g, 21);
                if status == 0 {
                    menu_action(g, 11, clock);
                    return;
                }
                if status == 1 {
                    let erh = g.world.entities[first_head as usize];
                    crate::world::entity_row_mut(g, erh)[3] &= !0x80000;
                    crate::world::entity_row_mut(g, erh)[3] &= !0x100000;
                }
                if g.shell.current_menu_id != 19 && g.shell.current_menu_id != 21 {
                    let p0 = g.canvas.player_state[0];
                    crate::world::probe_interaction(
                        g,
                        (p0 & 0xFFFF) as i16 as i32,
                        ((p0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
                    );
                    menu_back(g); // HG.n()
                }
                return;
            }
            if crate::canvas::take_or_buy_container_item(g, false, clock) {
                menu_back(g); // HG.n()
                return;
            }
            menu_action(g, 11, clock);
        }
        // case 23 — the SELL confirm (the merchant value/quantity box OK): transfer the
        // item and pay the player (`give_transfer(true)`, `c.a:(Z)V`).
        23 => crate::canvas::give_transfer(g, true), // c.a(true) — the (Z)V overload
        // case 24 — the BUY confirm (the shop value/quantity box OK). Retail calls
        // `c.a:(Z)Z` `take_or_buy_container_item(true)` — a DIFFERENT `c.a(boolean)`
        // overload than case 23's give_transfer (`c.a:(Z)V`); the CFR renders both as
        // `c.a(true)` and this port had wired 24 to give_transfer (finding G-17).
        // Ported batch 6 — the G-17 regression test now asserts the buy debits gold
        // instead of paying the player.
        24 => {
            let _ = crate::canvas::take_or_buy_container_item(g, true, clock); // c.a(true), (Z)Z
        }
        // case 25 — the GIVE-into-list confirm (`give_transfer(false)`, `c.a(false)`).
        25 => crate::canvas::give_transfer(g, false), // c.a(false)
        // case 26 — the stackable-DROP quantity confirm: DROP `spinner_value` (`c.O`) units at
        // the player (`remove_item_slot(.., bl2 = true)`), then rebuild the list or pop back.
        26 => {
            let cat = g.shell.inventory_category; // HG.a
            let iref = g.shell.selected_item_ref; // HG.c
            crate::canvas::remove_item_slot(g, cat, iref, g.canvas.spinner_value, false, true); // c.a(HG.a, HG.c, c.O, false, true)
            if g.shell.current_menu_id != 19 && g.shell.current_menu_id != 21 {
                menu_back(g); // HG.n()
            } else {
                build_menu_strings(g, g.shell.current_menu_id); // HG.a(HG.a)
            }
        }
        // case 29 — the GIVE-at-target quantity confirm: temporarily move the player tile
        // (`w[0]`) TO the target's tile, DROP `spinner_value` units there
        // (`remove_item_slot(.., bl2 = true)` places at the "player" = the target), restore
        // `w[0]`, then rebuild the list or pop back.
        29 => {
            let ai = g.canvas.interaction_target_id as usize; // c.ai
            let saved = g.canvas.player_state[0]; // c.w[0]
            let tpos = crate::world::entity_row(g, g.world.entities[ai])[0]; // a.d[c.ai][0]
            let tx = (tpos & 0xFFFF) as i16 as i32; // (short)(a.d[c.ai][0] & 0xFFFF)
            let ty = ((tpos & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32; // (short)((a.d[c.ai][0] & 0xFFFF0000) >> 16)
            g.canvas.player_state[0] = (tx & 0xFFFF) | ((ty << 16) & (0xFFFF0000u32 as i32)); // w[0] = target tile
            let cat = g.shell.inventory_category; // HG.a
            let iref = g.shell.selected_item_ref; // HG.c
            crate::canvas::remove_item_slot(g, cat, iref, g.canvas.spinner_value, false, true); // c.a(HG.a, HG.c, c.O, false, true)
            g.canvas.player_state[0] = saved; // w[0] restored
            if g.shell.current_menu_id != 19 && g.shell.current_menu_id != 21 {
                menu_back(g); // HG.n()
            } else {
                build_menu_strings(g, g.shell.current_menu_id); // HG.a(HG.a)
            }
        }
        // case 102 — the sibling travel-confirm OK (batch 6): no blocked script to
        // resume — fire the leave triggers (10) and arm the dialog-resume map load
        // (slot/r/ag with the resume flag), run by the load task.
        102 => {
            let _ = crate::canvas::dispatch_trigger(g, 10, 0, 0, 0, 0, true, clock);
            let (m, x, y) = (
                g.canvas.dialog_resume_slot,
                g.canvas.dialog_resume_r,
                g.canvas.dialog_resume_ag,
            );
            crate::level_load_task::configure_map_load(g, m, x, y, true);
            g.canvas.load_task_active = true; // new Thread(c.a).start()
        }
        // case 9 — the language-radio accept over context 0 set (batch 6): arm
        // context 1 and persist only when none of 1/2/5 is set, then canvas state 2.
        9 => {
            if crate::shell_sound::test_context(g, 0) {
                crate::shell_sound::set_context(g, 1, 1); // a(1, 1)
                crate::shell_serialization::persist_context_register(g); // c()
            }
            crate::canvas::set_state(g, 2, clock); // HG.a.a(2)
        }
        // case 10 — the language-radio accept arming context 0 (batch 6).
        10 => {
            crate::shell_sound::set_context(g, 0, 1); // a(0, 1)
            crate::shell_serialization::persist_context_register(g);
            crate::canvas::set_state(g, 2, clock);
        }
        // case 7 — the SETTINGS APPLY (batch 6): persist the context register, then
        // the master-off / effects-only / in-game (combat vs region track) /
        // menu-song restart ladder over test_context (b:(I)Z) and sound_state
        // (b:(I)I) — the two same-letter b overloads the CFR conflates (R10).
        7 => {
            crate::shell_serialization::persist_context_register(g); // c()
            if crate::shell_sound::test_context(g, 0) {
                crate::shell_sound::stop_all_sounds(g); // o()
            } else if crate::shell_sound::test_context(g, 2) {
                if crate::shell_sound::sound_state(g, 0) != 0 {
                    crate::shell_sound::stop_all_sounds(g);
                }
            } else if g.shell.game_in_progress {
                if g.canvas.active_enemy_count > 0 {
                    if crate::shell_sound::sound_state(g, 2) != 0 {
                        crate::shell_sound::stop_all_sounds(g);
                        crate::shell_sound::request_sound(g, 2, clock);
                    }
                } else if crate::shell_sound::sound_state(g, g.canvas.region_music_track) != 0 {
                    crate::shell_sound::stop_all_sounds(g);
                    let track = g.canvas.region_music_track;
                    crate::shell_sound::request_sound(g, track, clock);
                }
            } else if crate::shell_sound::sound_state(g, 1) != 0
                && crate::shell_sound::sound_state(g, 0) != 0
            {
                crate::shell_sound::stop_all_sounds(g);
                crate::shell_sound::request_sound(g, 1, clock);
            }
            menu_back(g); // n()
        }
        // case 8 — the SETTINGS CANCEL (batch 6): reload the persisted context, back.
        8 => {
            crate::shell_serialization::load_context_register(g); // q()
            menu_back(g);
        }
        // case 30 — CONTINUE (batch 6): the load-game twin of New Game — flags, the
        // canvas load state 5, fresh core arrays + character, load_game(2), then the
        // saved-spawn map load (w[11], w[0] low/high) via the load task.
        30 => {
            g.shell.game_in_progress = true; // HG.e = true
            g.shell.hud_overlay_active = false; // HG.l = false
            g.shell.menu_flags = 0; // HG.v = 0
            g.shell.menu_selected_index = -1; // HG.j = -1
            g.canvas.game_state = 5; // c.I = 5
            crate::canvas::alloc_core_arrays(g); // c.z()
            crate::canvas::init_new_game_player(g); // c.l()
            let _ = crate::campaign_save::load_game(g, 2); // c.d(2)
            let p0 = g.canvas.player_state[0];
            crate::level_load_task::configure_map_load(
                g,
                g.canvas.player_state[11],
                (p0 & 0xFFFF) as i16 as i32,
                ((p0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
                false,
            );
            g.canvas.load_task_active = true; // new Thread(c.a).start()
        }
        // case 39 — the MAP-CHANGE continue (batch 6): the slot-3 twin of case 30.
        39 => {
            g.shell.game_in_progress = true;
            g.shell.hud_overlay_active = false;
            g.shell.menu_flags = 0;
            g.shell.menu_selected_index = -1;
            g.canvas.game_state = 5;
            crate::canvas::alloc_core_arrays(g);
            crate::canvas::init_new_game_player(g);
            let _ = crate::campaign_save::load_game(g, 3); // c.d(3)
            let p0 = g.canvas.player_state[0];
            crate::level_load_task::configure_map_load(
                g,
                g.canvas.player_state[11],
                (p0 & 0xFFFF) as i16 as i32,
                ((p0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
                false,
            );
            g.canvas.load_task_active = true;
        }
        // case 34 — EXIT to the main menu (batch 7): drop the game, unload the
        // world, canvas state 5, menu 0, the menu song.
        34 => {
            g.shell.game_in_progress = false; // HG.e = false
            g.shell.screen_stack.clear(); // f42a.removeAllElements()
            crate::world::unload_world(g); // a.q()
            crate::canvas::set_state(g, 5, clock); // HG.a.a(5)
            set_menu_state(g, 0);
            crate::shell_sound::stop_all_sounds(g); // o()
            crate::shell_sound::request_sound(g, 1, clock); // m(1) — the menu song
            g.shell.hud_overlay_active = true; // HG.l = true
        }
        // case 4 — SAVE-AND-EXIT (batch 7): save_game(2), FALLING THROUGH into 34.
        4 => {
            let _ = crate::campaign_save::save_game(g, 2, clock); // c.a(2)
            menu_action(g, 34, clock); // the retail fall-through
        }
        // case 3 — clear-to-HUD (batch 6): empty the screen stack, close the overlay.
        3 => {
            g.shell.screen_stack.clear(); // f42a.removeAllElements()
            g.shell.hud_overlay_active = false;
            g.shell.menu_flags = 0;
            g.shell.menu_selected_index = -1;
            crate::canvas::reset_key_release_state(g); // c.A()
        }
        // case 33 — the death/end-screen action (batch 6): dead exits to the main
        // menu (34 — still the loud exit boundary); alive pushes the frame and opens
        // the end screen 16 (no level) or the save menu 15.
        33 => {
            if (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 <= 0 {
                menu_action(g, 34, clock);
                return;
            }
            g.shell.screen_stack.push(g.shell.current_menu_id as i32);
            g.shell.screen_stack.push(g.shell.menu_selected_index);
            if g.canvas.player_state[11] == -1 {
                set_menu_state(g, 16);
                return;
            }
            set_menu_state(g, 15);
        }
        // case 32 — SAVE (batch 6): save_game(2).
        32 => {
            let _ = crate::campaign_save::save_game(g, 2, clock); // c.a(2)
        }
        // cases 38/36/37 — the three confirm-box openers (batch 6): the localized
        // 313/312/462 boxes wired to confirm arms 39/30/32.
        38 => crate::canvas::show_message_box_localized(g, 313, 238, 39, 6),
        36 => crate::canvas::show_message_box_localized(g, 312, 238, 30, 6),
        37 => crate::canvas::show_message_box_localized(g, 462, 247, 32, 6),
        // case 35 — the retail no-op arm (batch 6): an explicit empty body so it no
        // longer falls into the loud wildcard (the arm EXISTS in the tableswitch).
        35 => {}
        // case 6 — back one screen.
        6 => menu_back(g), // HG.n()
        // case 11 — close the menu overlay (clear + reset keys).
        11 => {
            g.shell.hud_overlay_active = false; // HG.l = false
            g.shell.menu_flags = 0; // HG.v = 0
            g.shell.menu_selected_index = -1; // HG.j = -1
            crate::canvas::reset_key_release_state(g); // c.A()
        }
        // case 2 — EXIT (batch 9): canvas state 4, then destroyApp(false) — the
        // host destroy flag (the D35 pattern).
        2 => {
            crate::canvas::set_state(g, 4, clock); // HG.a.a(4)
            g.canvas.app_destroy_requested = true; // HG.f55a.destroyApp(false)
        }
        // case 5 — the promo/about arm (batch 9): platformRequest the promo URL
        // (the modeled host call stashes the URL and reports no browser-forced
        // exit, so the arm falls to menu 0); no URL -> menu 13.
        5 => {
            if g.shell.promo_url.is_some() {
                if request_promo_url(g) {
                    crate::canvas::set_state(g, 4, clock);
                    return;
                }
                set_menu_state(g, 0);
                return;
            }
            set_menu_state(g, 13);
        }
        _ => {} // every arm of the retail tableswitch is ported; default = return.
    }
}

/// `HG.a:()Z` — `request_promo_url`: `platformRequest(promo_url)`. The host model
/// stashes the URL for the embedder ([`crate::game::GameCanvas::platform_request_url`])
/// and returns `false` (retail returns the MIDP "must exit for the browser" flag —
/// the hosts never force an exit; a reviewed host-capability decision, D35).
fn request_promo_url(g: &mut Game) -> bool {
    if let Some(url) = g.shell.promo_url.clone() {
        g.canvas.platform_request_url = Some(url);
    }
    false
}

// menu_action_boundary retired batch 9 — every retail arm is ported.

/// `c.f:()V` — `build_quickslot_name`. Rebuild the ACTIVE-quickslot info text
/// (`quickslot_info_text`, `f145a`): the display name of the item bound to the active
/// quickslot (`player_state[40]`, `w[40]`). When that slot is unbound (its bit is
/// clear in the occupancy mask `player_state[39]`, `w[39]`) the text is the localized
/// `429` "empty" line. Otherwise the binding `player_state[31 + slot]` packs the item
/// CATEGORY (low short) + REF (high short); the name is `localized(def_table[row[4]][0])`
/// for that category's def table (0 `def_e`, 1 `def_p`, 2 `def_r`, 3 `def_h`, 4
/// `def_u`), wrapped for weapons (category 0) with the affix prefix / suffix words
/// (`localized(def_g[gi][0])`, keyed by columns 6/7's high short; `def_g[gi][1] == 0`
/// ⇒ prefix, else suffix). A category outside 0..=4 is a Java NPE (the switch leaves
/// the def table null), mirrored as a panic — the active quickslot never binds a
/// container. Reached from `menu_action(15)`. Numeric shape (R8)
/// `[ishl, iand, iadd, iand, i2s, iadd, iand, ishr, i2s, (iand ishr i2s)×3, iinc]`:
/// the `1 << slot` mask, the `31 + slot` offset, the two `(short)` field unpacks, the
/// affix high-short unpacks, and the `i5++` loop counter.
fn build_quickslot_name(g: &mut Game) {
    let i2 = g.canvas.player_state[40]; // int i2 = w[40]
                                        // if ((w[39] & (1 << i2)) == 0) { f145a = HG.m9a(429); return; }
    if (g.canvas.player_state[39] & ishl(1, i2)) == 0 {
        g.canvas.quickslot_info_text = Some(crate::shell_localization::localized_text(g, 429));
        return;
    }
    let binding = g.canvas.player_state[(31 + i2) as usize]; // w[31 + i2]
    let s2 = (binding & 0xFFFF) as i16 as i32; // short s2 = (short)(w[31+i2] & 65535) — category
    let s3 = (((binding & (0xFFFF0000u32 as i32)) >> 16) as i16) as i32; // short s3 = (short)((w[31+i2] & -65536) >> 16) — ref
    let mut i3 = -1i32; // prefix name id
    let mut i4 = -1i32; // suffix name id
                        // switch (s2): a weapon (category 0) resolves its affix prefix/suffix from def_g,
                        // keyed by columns 6/7's high short; the other categories carry no affix.
    if s2 == 0 {
        for i5 in 6..=7usize {
            let col = g.canvas.inventory[s2 as usize][s3 as usize][i5]; // iArr[s3][i5]
            if col > 0 {
                // gi = (short)((iArr[s3][i5] & -65536) >> 16)
                let gi = ((((col & (0xFFFF0000u32 as i32)) >> 16) as i16) as i32) as usize;
                if g.canvas.def_g[gi][1] == 0 {
                    i3 = g.canvas.def_g[gi][0]; // f120g[gi][0] — prefix word id
                } else {
                    i4 = g.canvas.def_g[gi][0]; // f120g[gi][0] — suffix word id
                }
            }
        }
    }
    // f145a = ("" [+ prefix + " "]) + name [+ " " + suffix]
    let col4 = g.canvas.inventory[s2 as usize][s3 as usize][4]; // iArr[s3][4]
    let base_id = match s2 {
        0 => g.canvas.def_e[col4 as usize][0],
        1 => g.canvas.def_p[col4 as usize][0],
        2 => g.canvas.def_r[col4 as usize][0],
        3 => g.canvas.def_h[col4 as usize][0],
        4 => g.canvas.def_u[col4 as usize][0],
        _ => panic!(
            "build_quickslot_name: category {s2} not in the c.f switch (Java NPE on the null def table)"
        ),
    }; // iArr2[iArr[s3][4]][0]
    let mut name = String::new(); // f145a = ""
    if i3 >= 0 {
        let prefix = crate::shell_localization::localized_text(g, i3);
        name = format!("{name}{prefix} "); // f145a + HG.m9a(i3) + " "
    }
    let base = crate::shell_localization::localized_text(g, base_id);
    name = format!("{name}{base}"); // f145a + HG.m9a(iArr2[iArr[s3][4]][0])
    if i4 >= 0 {
        let suffix = crate::shell_localization::localized_text(g, i4);
        name = format!("{name} {suffix}"); // f145a + " " + HG.m9a(i4)
    }
    g.canvas.quickslot_info_text = Some(name);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;
    use crate::shell_localization::localized_text;

    /// Seed the layout inputs the menu build reads (sprite metrics up to index
    /// 1750, and the canvas dimensions).
    fn seed_layout_inputs(g: &mut Game) {
        g.canvas.sprite_meta = vec![0i16; 2000];
        g.canvas.screen_width = 240;
        g.canvas.screen_height = 320;
    }

    /// Install the localized MAIN table (id 0), with the given `(index, text)`
    /// entries — the labels the menu rows resolve to.
    fn seed_main_table(g: &mut Game, entries: &[(usize, &str)]) {
        let max = entries.iter().map(|(i, _)| *i).max().unwrap_or(0);
        let mut table = vec![None; max + 1];
        for (i, t) in entries {
            table[*i] = Some((*t).to_string());
        }
        g.shell.language_strings[0] = Some(table);
    }

    #[test]
    fn set_menu_state_builds_the_main_menu_model() {
        let mut g = Game::default();
        class_init_all(&mut g);
        seed_layout_inputs(&mut g);
        seed_main_table(
            &mut g,
            &[(10, "New Game"), (11, "Continue"), (12, "Options")],
        );
        // The main menu (id 0): three selectable type-107 rows, each field-0 the
        // label id (rows of 4 shorts: [labelId, arg1, type, arg3]).
        g.shell.menus = vec![vec![10, 0, 107, 0, 11, 0, 107, 0, 12, 0, 107, 0]];
        // Perturb the selection so the build's default-index computation is visible.
        g.shell.menu_selected_index = 99;
        g.shell.current_menu_id = -1;

        set_menu_state(&mut g, 0);

        // The current menu id is now 0.
        assert_eq!(g.shell.current_menu_id, 0);
        // Item count == the three rows.
        assert_eq!(g.shell.menu_row_count, 3);
        // The three item labels, taken from the localized MAIN table.
        let items = g
            .shell
            .menu_item_strings
            .clone()
            .expect("menu item strings built");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].as_deref(), Some("New Game"));
        assert_eq!(items[1].as_deref(), Some("Continue"));
        assert_eq!(items[2].as_deref(), Some("Options"));
        // Cross-check each label against localized_text directly (the labels are
        // resolved through the shared table, not hard-coded).
        assert_eq!(items[0], Some(localized_text(&mut g, 10)));
        assert_eq!(items[2], Some(localized_text(&mut g, 12)));
        // Default selection = the first selectable row (0).
        assert_eq!(g.shell.menu_selected_index, 0);
        // The layout ran (main-menu branch: x = 17) and the scroll baseline == top.
        assert_eq!(g.shell.menu_layout_x, 17);
        assert_eq!(g.shell.menu_scroll_baseline, g.shell.menu_layout_y);
    }

    #[test]
    fn opening_a_container_never_indexes_the_npc_only_col_13() {
        // G-41 regression: build_dialogue_menu's z2/z3 read col 13 (the creature
        // corpse-flag) ONLY under the (flags & 32) guard. A CONTAINER row is 11 columns
        // and has no col 13; the port used to read it EAGERLY and PANICKED opening a
        // chest. This drives the container branch on an 11-column row: it must build the
        // (empty) loot list and RETURN, never touching col 13.
        let mut g = Game::default();
        class_init_all(&mut g);
        seed_layout_inputs(&mut g);
        seed_main_table(&mut g, &[(221, "Loot"), (228, "Empty")]);

        // The chest: an 11-column placement row with the container bit (4096) set and
        // the creature bit (32) CLEAR. row[2] high = the exit-slot index s = 0.
        let mut chest = vec![0i32; 11];
        chest[3] = 4096;
        g.canvas.placement_objects = vec![chest];
        // The exit record the chest resolves its slot base from ([9] = base slot 0).
        g.canvas.placement_exits = vec![vec![0i32; 11]];
        g.world.entities = vec![crate::game::EntityRef {
            src: crate::game::EntitySource::Object,
            row: 0,
        }];
        g.canvas.interaction_target_id = 0;
        g.shell.container_tab = 0;
        // An EMPTY container: the head slot is -1, so every one of the 30 rows blanks.
        g.canvas.container_contents = vec![-1i32; 8];
        // The 30-row buffer (cursor starts at 4; 30 rows x 4 shorts).
        g.shell.menus = vec![vec![0i16; 4 + 30 * 4]];

        // Before the fix this panicked on `q[ai][13]`. Now it returns cleanly.
        let count = build_dialogue_menu(&mut g, 0);
        assert_eq!(count, 0, "an empty container has zero items");
        // The container branch (not a creature) was taken: an empty door titles to 228.
        assert_eq!(g.shell.info_title.as_deref(), Some("Empty"));
        assert!(
            !g.shell.screen_tabs_visible,
            "a container is not the trade screen"
        );
    }

    #[test]
    fn menu_action_on_a_container_never_indexes_the_npc_only_col_13() {
        // G-42 regression: menu_action's case 22 (SELL/GIVE) and case 19 (shop/container ROW
        // ACTIVATION) read the creature-only col 13 (`a.d[c.ai][13] & 2`) ONLY under the
        // `(flags & 32) != 0` guard — Java's `&&` short-circuits, and the bytecode loads col
        // 13 AFTER that ifeq. A CONTAINER/loot row is 11 columns and has no col 13; the port
        // hoisted the read OUT of the short-circuit and PANICKED activating a shop row on a
        // chest (shell_menu.rs:2428, "len is 11 but the index is 13"). Same class as the
        // build_dialogue_menu G-41 fix above. This drives case 19 on an 11-column container:
        // the `(flags & 32)` guard must short-circuit so col 13 is never touched.
        use std::panic::{catch_unwind, AssertUnwindSafe};
        let clock = gothic_jvm::VirtualClock::new(0);

        let mut g = Game::default();
        class_init_all(&mut g);
        seed_layout_inputs(&mut g);
        seed_main_table(&mut g, &[(219, "Buy"), (252, "Price"), (228, "Empty")]);

        // The chest: an 11-column placement row with the container bit (4096) set and the
        // creature bit (32) CLEAR — exactly the shape that used to panic on col 13.
        let mut chest = vec![0i32; 11];
        chest[3] = 4096;
        g.canvas.placement_objects = vec![chest];
        g.canvas.placement_exits = vec![vec![0i32; 11]];
        g.world.entities = vec![crate::game::EntityRef {
            src: crate::game::EntitySource::Object,
            row: 0,
        }];
        g.canvas.interaction_target_id = 0;
        g.shell.container_tab = 0;
        g.shell.shop_row_b = 0;
        // An EMPTY container: the head slot is -1, so no shop row resolves.
        g.canvas.container_contents = vec![-1i32; 8];
        g.shell.menus = vec![vec![0i16; 4 + 30 * 4]];

        // Before the fix, line 2428 read q[ai][13] eagerly and panicked (len 11, index 13).
        let outcome = catch_unwind(AssertUnwindSafe(|| menu_action(&mut g, 19, &clock)));
        assert!(
            outcome.is_ok(),
            "menu_action on an 11-column container must not eagerly index the creature-only col 13"
        );
    }

    #[test]
    fn build_skips_decorative_rows_and_selects_the_first_item() {
        // R3 control: a leading decorative (type-4) row is NOT an item — its label
        // slot stays null — and the default selection is the FIRST selectable row
        // (index 1), proving default_menu_index scans rather than returning 0 and
        // that the label loop skips decorative rows. Perturbing either would flip
        // this assertion.
        let mut g = Game::default();
        class_init_all(&mut g);
        seed_layout_inputs(&mut g);
        seed_main_table(&mut g, &[(11, "Continue")]);
        // Row 0: type 4 (decorative). Row 1: type 107 (item, label id 11).
        g.shell.menus = vec![vec![0, 0, 4, 0, 11, 0, 107, 0]];
        g.shell.menu_selected_index = 99;

        set_menu_state(&mut g, 0);

        assert_eq!(g.shell.menu_row_count, 2);
        let items = g.shell.menu_item_strings.clone().unwrap();
        assert!(items[0].is_none(), "the decorative row 0 has no label");
        assert_eq!(items[1].as_deref(), Some("Continue"));
        assert_eq!(
            g.shell.menu_selected_index, 1,
            "the first selectable row is index 1, not 0"
        );
    }

    #[test]
    fn load_promo_url_reads_mi_and_appends_the_promo_row() {
        let mut g = Game::default();
        class_init_all(&mut g);
        // Main menu with two rows, none tagged 383, so the promo row appends.
        g.shell.menus = vec![vec![1, 0, 100, 0, 2, 0, 100, 0]];
        // /mi = u16 length + Latin-1 URL bytes.
        let url = b"http://x";
        let mut mi: Vec<i8> = vec![((url.len() >> 8) & 0xFF) as i8, (url.len() & 0xFF) as i8];
        mi.extend(url.iter().map(|&b| b as i8));
        g.shell.resources.insert("/mi".to_string(), mi);

        load_promo_url(&mut g);

        assert_eq!(g.shell.promo_url.as_deref(), Some("http://x"));
        // find_menu_row_by_arg0(0,383) == -1 -> length = (8/4)-1 = 1 -> insert at
        // row 2 (the end): the menu grows by one 4-short row [388,5,101,-1].
        assert_eq!(g.shell.menus[0].len(), 12);
        assert_eq!(&g.shell.menus[0][8..12], &[388, 5, 101, -1]);
    }

    #[test]
    fn load_promo_url_without_mi_leaves_the_menu_untouched() {
        // R3 control: with no /mi resource the read NPEs (swallowed), promo_url
        // stays null, and the menu is NOT patched — proving the insert is gated on
        // a URL actually being read.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.menus = vec![vec![1, 0, 100, 0]];

        load_promo_url(&mut g);

        assert!(g.shell.promo_url.is_none());
        assert_eq!(g.shell.menus[0].len(), 4, "no promo URL -> no inserted row");
    }

    #[test]
    fn insert_menu_row_splices_at_the_front_middle_and_end() {
        // The three arraycopy cases: insert before, between, and after existing
        // rows, each growing the table by exactly one 4-short row.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.menus = vec![vec![1, 1, 1, 1, 2, 2, 2, 2]]; // two rows
        insert_menu_row(&mut g, 0, 1, 9, 9, 9, 9); // between row 0 and row 1
        assert_eq!(g.shell.menus[0], vec![1, 1, 1, 1, 9, 9, 9, 9, 2, 2, 2, 2]);
        insert_menu_row(&mut g, 0, 0, 7, 7, 7, 7); // at the front
        assert_eq!(&g.shell.menus[0][0..4], &[7, 7, 7, 7]);
        // Out-of-range row offset is a no-op (faithful guard).
        let before = g.shell.menus[0].len();
        insert_menu_row(&mut g, 0, 99, 0, 0, 0, 0);
        assert_eq!(g.shell.menus[0].len(), before);
    }

    #[test]
    fn menu_action_new_game_arms_the_load_task_and_builds_the_character() {
        // Case 1 (New Game) clears the menu overlay, resets the character to the
        // starting map/HP, configures the fresh-map load (map 13, spawn (7,3)), and
        // arms the load-task pump.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.hud_overlay_active = true;
        g.shell.menu_selected_index = 4;

        menu_action(&mut g, 1, &gothic_jvm::VirtualClock::new(0));

        assert!(g.shell.game_in_progress, "HG.e set");
        assert!(!g.shell.hud_overlay_active, "menu overlay cleared");
        assert_eq!(g.shell.menu_selected_index, -1);
        assert!(
            g.canvas.load_task_active,
            "the load task is armed (thread spawn)"
        );
        assert_eq!(g.level_load_task.map_id, 13);
        assert_eq!(g.level_load_task.spawn_x, 7);
        assert_eq!(g.level_load_task.spawn_y, 3);
        assert!(!g.level_load_task.use_saved_spawn, "New Game = fresh spawn");
        assert_eq!(g.canvas.player_state[11], 13, "start map 13");
        assert!(
            (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 > 0,
            "HP > 0"
        );
    }

    #[test]
    fn menu_action_exit_app_raises_the_host_destroy_flag() {
        // Batch 9 (the last host arm): Exit (2) enters state 4 and raises the
        // destroyApp host flag; the promo arm (5) without a URL opens menu 13.
        let mut g = Game::default();
        class_init_all(&mut g);
        menu_action(&mut g, 2, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(g.canvas.game_state, 4, "canvas state 4 (the exit screen)");
        assert!(g.canvas.app_destroy_requested, "destroyApp(false) raised");

        let mut g2 = Game::default();
        class_init_all(&mut g2);
        g2.shell.menus = vec![Vec::new(); 14];
        g2.shell.menus[13] = vec![-1i16, 0, 107, 0];
        g2.canvas.sprite_meta = vec![0i16; 2000];
        g2.canvas.font_metrics = vec![0i32; 3];
        g2.canvas.fonts = vec![Some(gothic_me::Font::get_default_font()); 3];
        g2.canvas.screen_width = 240;
        g2.canvas.screen_height = 320;
        menu_action(&mut g2, 5, &gothic_jvm::VirtualClock::new(0));
        assert_eq!(g2.shell.current_menu_id, 13, "no promo URL -> menu 13");
    }

    #[test]
    fn menu_action_exit_to_menu_unloads_the_world() {
        // Batch 7: arm 34 drops the game, unloads the world tables, enters the
        // main menu with the menu song. (The 4 arm saves then falls through here.)
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = 7;
        g.shell.game_in_progress = true;
        g.world.entities = vec![crate::world::PLAYER];
        g.canvas.table_j = vec![vec![0i32; 15]];
        // A minimal main-menu row model (set_menu_state(0) lays it out over
        // the sprite-metric table the boot supplies); with an EMPTY frame
        // table every warm-up load bounds-guards to false (no /i needed).
        g.shell.menus = vec![vec![-1i16, 0, 107, 0]];
        g.canvas.sprite_meta = vec![0i16; 273 * 11];
        menu_action(&mut g, 34, &gothic_jvm::VirtualClock::new(0));
        assert!(!g.shell.game_in_progress, "the game flag dropped");
        assert!(g.world.entities.is_empty(), "the master table freed");
        assert!(g.canvas.table_j.is_empty(), "the projectile table freed");
        assert_eq!(g.canvas.player_state[11], -1, "the map slot cleared");
        assert_eq!(g.shell.current_menu_id, 0, "the main menu entered");
        assert!(g.shell.hud_overlay_active, "the overlay raised");
    }

    // The G-17 buy-confirm guard graduated from a should-panic boundary test to the
    // behavioral round-trip `shop_buy_back_debits_gold_and_returns_the_weapon_over_the_
    // one_owner` (tests/drop_trade.rs): arm 24 must DEBIT via take_or_buy_container_item
    // (c.a:(Z)Z), never PAY via give_transfer (c.a:(Z)V).
}
