//! THE INCREMENT-36-A HEADLINE — EXAMINE opens the menu-24 item-DETAIL screen.
//!
//! Boots the strict transliteration to an in-game state over the REAL baseline
//! content (`/a`, `/i`, `/c`, `/d`, and the `EN.*.lng` string tables from
//! `_originals`), gives a fresh New-Game character a real ARMOUR item in the single
//! inventory owner (`c.a:[[[I` = [`Game::inventory`], R4/R6), opens the inventory the
//! way `c.Y`'s category-nav does (`set_menu_state(19)` → `build_inventory_menu`), and
//! then presses EXAMINE (device action 112) through the TRUE input path
//! ([`process_input_actions`] → `c.Y`'s soft-action arm → `menu_action(27)`).
//!
//! `menu_action(27)` pushes the screen stack and enters **menu 24, the item-DETAIL
//! screen** (`set_menu_state(24)` → `build_menu_strings` → `menu_layout` case 24 →
//! `item_detail_builder` = `HG.f`), which builds the detail lines
//! (`append_info_lines` / `build_item_compare_lines`) and the panel title from the ONE owner,
//! and `paint_menu` (`HG.m26a`) renders them via the type-108 row → `paint_detail_lines`.
//!
//! Assertions (R3, proven RED on a perturbation — see the negative control below):
//! * EXAMINE enters menu state **24** (the core of the increment);
//! * the panel TITLE (`info_title` = `HG.d` = `f26d`) is the item's localized display
//!   name (`entity_display_name` = `a.m50a`);
//! * the ARMOUR **stat-delta-vs-equipped** line (`build_item_compare_lines`): the armour value
//!   `m9a(47)` reads the flat bonus over the ONE owner and its delta vs the (empty)
//!   worn slot is exactly `+bonus` (`info_delta_suffix` = `m15b`), and the protection
//!   line `m9a(70)` likewise;
//! * the detail screen PAINTS the value column (`color_palette[5]` ink) and clearing
//!   the values paints strictly less (the render is load-bearing on `info_values`).
//!
//! ### R3 NEGATIVE CONTROL (proven RED during development, then reverted; tree clean)
//! Two perturbations were each run once to confirm this gate can FAIL:
//! 1. neuter `menu_action` case 27 to `set_menu_state(19)` instead of `24` → the
//!    `current_menu_id == 24` assert fires (`19 != 24`);
//! 2. neuter the armour arm of `build_item_compare_lines` (skip `apply_item_stat_effect`, so
//!    `i7 == 0` and the delta is `+0`) → the armour stat-delta assert fires
//!    (`0 (+0)` != the expected `bonus (+bonus)`).
//!
//! Both were reverted; the committed tree is clean.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{alloc_core_arrays, load_master_data};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::input::process_input_actions;
use gothic_game_xlat::shell_localization::{load_language_table, localized_text};
use gothic_game_xlat::shell_menu::{entity_display_name, set_menu_state};
use gothic_game_xlat::shell_paint::{load_palette, paint_menu};
use gothic_game_xlat::sprite::init_sprite_atlas;
use gothic_game_xlat::world::{build_entity_table, read_map_section, read_pack_header};
use gothic_game_xlat::Game;

use gothic_jvm::VirtualClock;

use gothic_me::graphics::Graphics;
use gothic_me::{Font, Image};

const W: i32 = 240;
const H: i32 = 320;
const MAP: i32 = 8;
const SPRITE_SLOTS: usize = 273;

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the examine-detail gate requires \
                 the materialized originals (run `just bootstrap`)",
                env!("CARGO_MANIFEST_DIR")
            );
        }
    }
}

fn read_member(jar: &Path, member: &str) -> Vec<u8> {
    let out = Command::new("unzip")
        .arg("-p")
        .arg(jar)
        .arg(member)
        .output()
        .unwrap_or_else(|e| panic!("unzip -p {} {member}: {e}", jar.display()));
    assert!(
        out.status.success(),
        "unzip -p {} {member} failed",
        jar.display()
    );
    out.stdout
}

fn en_jar() -> PathBuf {
    let jar = originals_dir().join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(jar.is_file(), "missing baseline EN jar {}", jar.display());
    jar
}

fn to_i8(bytes: &[u8]) -> Vec<i8> {
    bytes.iter().map(|&b| b as i8).collect()
}

/// Boot the engine over the real `/a`, `/i`, `/c`, load every `.lng` table, build the
/// real map `MAP` (so the `/d` def tables `def_e`/`def_p`/… are resident), and stand up
/// the device font/canvas surface. (Same harness as the inventory-list gate.)
fn boot_ingame(jar: &Path) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    for m in ["a", "i", "c"] {
        g.shell
            .resources
            .insert(format!("/{m}"), to_i8(&read_member(jar, m)));
    }
    assert!(
        !load_master_data(&mut g),
        "load_master_data failed on real /a"
    );
    init_sprite_atlas(&mut g);
    g.canvas.color_palette = load_palette(&mut g);
    g.canvas.screen_width = W;
    g.canvas.screen_height = H;
    g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    // (f[k] >> 16) & 255 = 12 px line height; (f[k] & 255) / ((f[k] >> 8) & 255) = 0 pen
    // offsets (placeholder metric per DEVICE_RUNTIME.md; the substitute face renders at
    // that advance).
    g.canvas.font_metrics = vec![12 << 16, 12 << 16, 12 << 16];

    g.shell.language_mode = 1;
    g.shell.current_language_code = "EN".to_string();
    let names: Vec<String> = g.shell.language_table_names.clone();
    for (i, name) in names.iter().enumerate() {
        let key = format!("/EN.{name}.lng");
        g.shell
            .resources
            .insert(key, to_i8(&read_member(jar, &format!("EN.{name}.lng"))));
        let rc = load_language_table(&mut g, i as i32);
        assert_eq!(rc, 0, "load_language_table({name}) rc {rc}");
    }

    g.canvas.player_state = vec![0i32; 55];
    g.canvas.player_state[11] = MAP;
    let mut dis = gothic_game_xlat::jio::ByteSource::new(to_i8(&read_member(jar, "d")));
    read_pack_header(&mut g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(&mut g, MAP, &mut dis)
        .expect("read_map_section")
        .expect("map present");
    g.world.tile_map = grid;
    gothic_game_xlat::world::alloc_entity_spatial_grid(&mut g);
    build_entity_table(&mut g);

    for i in 0..SPRITE_SLOTS {
        if (g.canvas.sprite_meta[i * 11 + 9] & 4) != 0 {
            gothic_game_xlat::sprite::load_sprite_frame(&mut g, i as i32, 0);
        }
    }
    g
}

/// Clear every inventory slot to `-1` (the new-game reset), then reallocate a fresh
/// player record — the ONE owner, empty.
fn empty_inventory(g: &mut Game) {
    alloc_core_arrays(g);
    for cat in g.canvas.inventory.iter_mut() {
        for slot in cat.iter_mut() {
            for cell in slot.iter_mut() {
                *cell = -1;
            }
        }
    }
}

fn open_inventory(g: &mut Game, category: i32) {
    g.shell.hud_overlay_active = true;
    g.shell.menu_flags = 0;
    g.shell.inventory_category = category;
    g.shell.menu_selected_index = -1;
    set_menu_state(g, 19);
}

/// Simulate a fresh action-key edge this tick so `process_input_actions` sees
/// `is_action(action_id)` fire (the device-key map is exercised by the menu_input gate;
/// here we inject the resolved action directly, as the inventory-list gate does).
fn fire_action(g: &mut Game, action_id: i32) {
    let row = gothic_game_xlat::input::action_row_index(g, action_id);
    assert!(row >= 0, "action {action_id} is not mapped");
    g.canvas.action_state[row as usize] = 5;
}

fn paint(g: &mut Game) -> Image {
    let mut fb = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut fb);
        paint_menu(g, &mut gfx);
    }
    fb
}

fn pal_argb(g: &Game, i: usize) -> u32 {
    0xFF00_0000 | (g.canvas.color_palette[i] as u32 & 0x00FF_FFFF)
}

fn count_color(img: &Image, c: u32) -> usize {
    img.pixels().iter().filter(|&&p| p == c).count()
}

/// The armour value line's expected value string, exactly as `build_item_compare_lines` builds
/// it: `"<value><info_delta_suffix(delta)>"`, with the base stat 0 so value == delta ==
/// bonus.
fn expected_stat_value(bonus: i32) -> String {
    let suffix = if bonus < 0 {
        format!(" ({bonus})")
    } else {
        format!(" (+{bonus})")
    };
    format!("{bonus}{suffix}")
}

/// One weapon stat line's expected value string, exactly as `build_item_compare_lines`
/// builds it: `"<value><info_delta_suffix(value - equipped)>"`.
fn expected_delta_value(value: i32, equipped: i32) -> String {
    let delta = value - equipped;
    let suffix = if delta < 0 {
        format!(" ({delta})")
    } else {
        format!(" (+{delta})")
    };
    format!("{value}{suffix}")
}

/// The value string paired with the info line whose label equals `localized_text(id)`.
fn value_for_label(g: &mut Game, id: i32) -> String {
    let label = localized_text(g, id);
    let idx = g
        .shell
        .info_lines
        .iter()
        .position(|l| l == &label)
        .unwrap_or_else(|| panic!("no detail line for label id {id} ({label:?})"));
    g.shell.info_values[idx].clone()
}

#[test]
fn examine_armour_opens_the_menu_24_detail_screen_with_name_and_stat_delta() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    // A fresh New-Game equip state: nothing worn (the c.l reset baseline).
    empty_inventory(&mut g);
    for i in 41..=45 {
        g.canvas.player_state[i] = -1;
    }

    // A CLEAN armour def (inherent effects 5..=9 empty, flat bonus 11..=13 non-zero) so
    // the stat-delta is exactly the bonus and the temp-equip reverts the one owner.
    let def_p = g.canvas.def_p.clone();
    let armour = def_p
        .iter()
        .position(|r| (5..=9).all(|c| r[c] == -1) && (r[11] != 0 || r[12] != 0 || r[13] != 0))
        .expect("no clean armour def_p row (effects 5..=9 empty, bonus 11..=13 non-zero)")
        as i32;
    let bonus = [
        def_p[armour as usize][11], // -> armour stat w[27]
        def_p[armour as usize][12], // -> protection stat w[28]
    ];

    // Give the player that armour in category-1 slot 0 (flag 0x80 -> def_p).
    g.canvas.inventory[1][0][4] = armour;
    g.canvas.inventory[1][0][3] = 128; // the def_p (armour) flag bit
    g.canvas.inventory[1][0][8] = 0; // requirement pack (kind 0, value 0 -> always met)
    g.shell.context_register[6] = 1; // test_context(6) -> the item actions are enabled

    // The name the detail builder will resolve for the subject item, from the ONE owner.
    let slot = g.canvas.inventory[1][0].clone();
    let expected_name =
        entity_display_name(&mut g, &slot).expect("the armour resolves a localized name");

    // Open the inventory (category 1); build_inventory_menu selects the armour row.
    open_inventory(&mut g, 1);
    assert!(
        g.shell.menu_selected_index >= 0,
        "the armour list built no selectable row"
    );

    // --- EXAMINE (112) through the real c.Y controller -> menu_action(27) -> menu 24 ---
    fire_action(&mut g, 112);
    process_input_actions(&mut g, &clock);

    // 1. EXAMINE entered the item-DETAIL screen (menu state 24).
    assert_eq!(
        g.shell.current_menu_id, 24,
        "EXAMINE did not enter the menu-24 item-detail screen"
    );

    // 2. the panel title is the item's localized display name (f26d = a.m50a).
    assert_eq!(
        g.shell.info_title.as_deref(),
        Some(expected_name.as_str()),
        "the detail title is not the localized item name"
    );

    // 3. the ARMOUR stat-delta-vs-equipped lines (build_item_compare_lines over the one owner).
    let armour_label = localized_text(&mut g, 47); // m9a(47) — the armour stat label
    let armour_idx = g
        .shell
        .info_lines
        .iter()
        .position(|l| l == &armour_label)
        .expect("no armour stat line (m9a(47)) in the detail panel");
    assert_eq!(
        g.shell.info_values[armour_idx],
        expected_stat_value(bonus[0]),
        "the armour stat-delta value is wrong (value + delta vs the empty worn slot)"
    );

    let prot_label = localized_text(&mut g, 70); // m9a(70) — the protection stat label
    let prot_idx = g
        .shell
        .info_lines
        .iter()
        .position(|l| l == &prot_label)
        .expect("no protection stat line (m9a(70)) in the detail panel");
    assert_eq!(
        g.shell.info_values[prot_idx],
        expected_stat_value(bonus[1]),
        "the protection stat-delta value is wrong"
    );

    // The examine temp-equip reverted the ONE owner exactly (armour stats back to base).
    assert_eq!(
        (g.canvas.player_state[27], g.canvas.player_state[28]),
        (0, 0),
        "build_item_compare_lines did not revert the one owner after the stat probe"
    );

    // 4. the detail screen PAINTS the value column, load-bearing on info_values (R3).
    let value_ink = pal_argb(&g, 5); // color_palette[5] — the value text color (F[5])
    let full_ink = count_color(&paint(&mut g), value_ink);
    assert!(
        full_ink > 0,
        "the detail screen painted no value ink (color {value_ink:#010x}) — \
         the menu-24 type-108 detail row did not render"
    );
    // Perturbation: blank every value string -> the value glyphs (and only they) vanish.
    let n_values = g.shell.info_values.len();
    g.shell.info_values = vec![String::new(); n_values];
    let blank_ink = count_color(&paint(&mut g), value_ink);
    assert!(
        full_ink > blank_ink,
        "the value column is not load-bearing on info_values: {full_ink} <= {blank_ink}"
    );
}

/// THE INCREMENT-37 HEADLINE — EXAMINE a WEAPON shows the six combat-stat lines with the
/// signed delta vs the equipped weapon, and the temp-equip probe reverts the ONE owner.
///
/// Boots exactly as the armour headline (real `_originals` content). A fresh player with
/// the player flag (`w[3] & 0x10`) and NOTHING worn (`w[41..=45] = -1`, so the equipped
/// weapon `c.a()` is null ⇒ the bare-fists baseline: class 5, damage 2, speed 100, crit 0,
/// range 1024). A `def_e` weapon fixture is configured with controlled stat columns and ONE
/// inherent effect — stat 16 ("Weapon skill" ⇒ `w[51]`) magnitude 8 — so that temp-equipping
/// it perturbs the offence (`w[51] 0→8→0`) and the probe's revert is load-bearing.
///
/// With `w` all zero except the injected `w[51]=8` while wielded, the six lines are closed
/// forms of the def columns and the fists defaults (all hand-derived from `HG.a([I[I)V`):
///   Maximum damage (`m9a 290`) = `damage_hi(0, 8, 5)  = 9`,  vs `damage_hi(0,0,2)=2`  ⇒ `9 (+7)`
///   Minimum damage (`m9a 291`) = `damage_lo(0, 8, 5)  = 7`,  vs `damage_lo(0,0,2)=1`  ⇒ `7 (+6)`
///   Hit chance     (`m9a 289`) = `hit_chance(8, 0)    = 54`, vs `hit_chance(10,0)=55` ⇒ `54 (-1)`
///   Speed          (`m9a 287`) = `c.v = 40`,                 vs fists `100`           ⇒ `40 (-60)`
///   Range          (`m9a 69`)  = `2048*10/4096 = 5`,         vs `1024*10/4096 = 2`     ⇒ `5 (+3)`
///   Critical hits  (`m9a 288`) = `crit_chance(3,0,0,8) = 3`, vs `crit_chance(0,0,0,10)=1` ⇒ `3 (+2)`
/// The equipped-block offence uses the FAITHFUL `iL` quirk (min/max damage read `c.a(iL,w)`
/// with THIS weapon's class; hit/crit read the equipped class), preserved from the bytecode.
///
/// Revert: `w[51]` (perturbed to 8 mid-probe) is back to 0 after EXAMINE — the temp-equip
/// reverted the ONE owner exactly (the weapon analogue of the armour `w[27]/w[28]` check).
///
/// ### R3 NEGATIVE CONTROL (proven RED during development, then reverted; tree clean)
/// 1. skip `apply_item_stat_effect(g, item, true)` in the weapon arm ⇒ the this-weapon
///    offence loses the +8 ⇒ Maximum damage VALUE becomes `damage_hi(0,0,5)=5` ⇒ the line
///    reads `"5 (+7)"`, so the `"9 (+7)"` assert fires (`left "5 (+7)" != right "9 (+7)"` —
///    the "skipping the weapon apply → wrong value/delta" control);
/// 2. skip `apply_item_stat_effect(g, item, false)` (the revert) ⇒ `w[51]` stays 8 into the
///    equipped block ⇒ `i_c2 = damage_hi(0,8,2)=6` ⇒ Maximum damage reads `"9 (+3)"`, firing
///    the `"9 (+7)"` assert (`left "9 (+3)"`); the trailing `w[51] == 0` revert assert would
///    likewise fire.
///
/// Both were reverted; the committed tree is clean.
#[test]
fn examine_weapon_shows_combat_stat_deltas_vs_the_equipped_weapon() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    empty_inventory(&mut g);
    // A fresh player: the player entity flag (w[3] & 0x10, so offense_by_type reads the
    // player arm w[20..24]/[51]) and NOTHING worn (fists baseline for the c.a() compare).
    g.canvas.player_state[3] = 16 | 4 | 8;
    for i in 41..=45 {
        g.canvas.player_state[i] = -1;
    }

    // A weapon def_e fixture: controlled stat columns + one inherent "Weapon skill" (stat
    // 16 ⇒ w[51]) effect so the temp-equip perturbs the offence and the revert is real.
    const WSKILL: i32 = 8;
    const N: i32 = 5; // c.n weapon_damage  (def_e col 11)
    const V: i32 = 40; // c.v weapon_speed   (def_e col 12)
    const K: i32 = 2048; // c.k weapon_range   (def_e col 13) -> 2048*10/4096 = 5
    const O: i32 = 3; // c.o weapon_crit    (def_e col 14)
    assert!(g.canvas.def_e.len() > 1, "need a def_e weapon row");
    let b_row = 1i32;
    {
        let row = &mut g.canvas.def_e[b_row as usize];
        assert!(row.len() >= 16, "def_e row too short");
        row[5] = 16 | (WSKILL << 16); // inherent effect: stat 16 (Weapon skill), +8
        for cell in &mut row[6..=9] {
            *cell = -1; // no other inherent effects
        }
        row[10] = 0; // requirement kind 0, value 0 (always met)
        row[11] = N;
        row[12] = V;
        row[13] = K;
        row[14] = O;
        row[15] = 0; // weapon class 0 (damage type 0; m9a(73) type label)
    }

    // Give the player that weapon in category-0 slot 0 (flag 0x40 -> def_e).
    g.canvas.inventory[0][0][4] = b_row;
    g.canvas.inventory[0][0][3] = 64; // the def_e (weapon) flag bit
    g.canvas.inventory[0][0][6] = -1; // no socketed rune
    g.canvas.inventory[0][0][7] = -1; // no socketed rune
    g.canvas.inventory[0][0][8] = 0; // requirement pack (kind 0, value 0 -> always met)
    g.shell.context_register[6] = 1; // test_context(6) -> the item actions are enabled

    open_inventory(&mut g, 0);
    assert!(
        g.shell.menu_selected_index >= 0,
        "the weapon list built no selectable row"
    );

    // Snapshot the perturbed owner column before the probe.
    assert_eq!(
        g.canvas.player_state[51], 0,
        "precondition: the offence bonus w[51] starts at 0"
    );

    // --- EXAMINE (112) through the real c.Y controller -> menu_action(27) -> menu 24 ---
    fire_action(&mut g, 112);
    process_input_actions(&mut g, &clock);

    assert_eq!(
        g.shell.current_menu_id, 24,
        "EXAMINE did not enter the menu-24 item-detail screen"
    );

    // The six combat-stat lines, value + signed delta vs the equipped (fists) weapon.
    assert_eq!(
        value_for_label(&mut g, 290),
        expected_delta_value(9, 2),
        "Maximum damage line wrong (damage_hi(0,8,5)=9 vs fists damage_hi(0,0,2)=2)"
    );
    assert_eq!(
        value_for_label(&mut g, 291),
        expected_delta_value(7, 1),
        "Minimum damage line wrong (damage_lo(0,8,5)=7 vs fists damage_lo(0,0,2)=1)"
    );
    assert_eq!(
        value_for_label(&mut g, 289),
        expected_delta_value(54, 55),
        "Hit chance line wrong (hit_chance(8,0)=54 vs fists hit_chance(10,0)=55)"
    );
    assert_eq!(
        value_for_label(&mut g, 287),
        expected_delta_value(V, 100),
        "Speed line wrong (c.v=40 vs fists 100)"
    );
    assert_eq!(
        value_for_label(&mut g, 69),
        expected_delta_value(5, 2),
        "Range line wrong (2048*10/4096=5 vs fists 1024*10/4096=2)"
    );
    assert_eq!(
        value_for_label(&mut g, 288),
        expected_delta_value(3, 1),
        "Critical hits line wrong (crit_chance(3,0,0,8)=3 vs fists crit_chance(0,0,0,10)=1)"
    );

    // The examine temp-equip reverted the ONE owner exactly: the offence column w[51]
    // (perturbed to 8 while the weapon was wielded) is back to its base 0.
    assert_eq!(
        g.canvas.player_state[51], 0,
        "build_item_compare_lines did not revert the one owner (w[51]) after the weapon probe"
    );
}

/// Boot in-game, seed a clean armour into the ONE inventory owner, and EXAMINE it
/// through the real `c.Y` controller so the shell sits on the menu-24 item-detail
/// screen with `info_title` = the item's localized name. Returns the ready state.
fn examine_first_armour_to_menu24(jar: &Path) -> Game {
    let clock = VirtualClock::new(0);
    let mut g = boot_ingame(jar);
    empty_inventory(&mut g);
    for i in 41..=45 {
        g.canvas.player_state[i] = -1;
    }
    let def_p = g.canvas.def_p.clone();
    let armour = def_p
        .iter()
        .position(|r| (5..=9).all(|c| r[c] == -1) && (r[11] != 0 || r[12] != 0 || r[13] != 0))
        .expect("no clean armour def_p row") as i32;
    g.canvas.inventory[1][0][4] = armour;
    g.canvas.inventory[1][0][3] = 128; // def_p (armour) flag
    g.canvas.inventory[1][0][8] = 0; // requirement always met
    g.shell.context_register[6] = 1; // item actions enabled
    open_inventory(&mut g, 1);
    fire_action(&mut g, 112); // EXAMINE
    process_input_actions(&mut g, &clock);
    assert_eq!(g.shell.current_menu_id, 24, "EXAMINE did not open menu 24");
    assert!(
        g.shell.info_title.is_some(),
        "menu 24 resolved no info_title"
    );
    g
}

/// THE TITLE-CHROME HEADLINE (increment 39-B) — the menu-24 EXAMINE frame now PAINTS the
/// panel title. `paint_scroll_tab_header` (`c.a(HG.f26d, 2, 2, graphics)`) draws
/// `info_title` into scroll region 2; the D50 collapse left it a no-op. R3: the painted
/// frame CHANGES when `info_title` is set vs cleared — the title glyphs are load-bearing.
/// Negative control: clearing `info_title` leaves the frame identical to a no-title paint.
#[test]
fn examine_menu24_frame_paints_the_panel_title() {
    let jar = en_jar();
    let mut g = examine_first_armour_to_menu24(&jar);

    // Paint the real menu-24 frame with the title set, then with it cleared (nothing
    // else in the frame changes, so any pixel difference is the title chrome).
    let with_title = paint(&mut g);
    let title = g.shell.info_title.take();
    assert!(title.is_some(), "precondition: info_title was set");
    let no_title = paint(&mut g);

    let diff = with_title
        .pixels()
        .iter()
        .zip(no_title.pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        diff > 0,
        "clearing info_title did not change the menu-24 frame — the title chrome \
         (paint_scroll_tab_header) did not paint the panel title"
    );

    // The removed pixels are the title glyphs: restoring the title paints them back
    // identically (idempotent, load-bearing purely on info_title).
    g.shell.info_title = title;
    let restored = paint(&mut g);
    assert_eq!(
        with_title.pixels(),
        restored.pixels(),
        "restoring info_title did not reproduce the same title glyphs"
    );
}
