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
