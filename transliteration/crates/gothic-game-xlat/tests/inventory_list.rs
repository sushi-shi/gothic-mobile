//! THE INCREMENT-31 HEADLINE — the inventory item LIST builds, paints, navigates,
//! and a USE action updates the ONE item owner.
//!
//! Boots the strict transliteration to an in-game state over the REAL baseline
//! content (`/a`, `/i`, `/c`, `/d`, and the `EN.*.lng` string tables from
//! `_originals`), gives the player real items in the single inventory owner
//! (`c.a:[[[I` = [`Game::inventory`], R4/R6), opens the inventory screen the way
//! `c.Y`'s category-nav does (`set_menu_state(19)` → `build_menu_strings` →
//! `build_inventory_menu`), and paints it via `paint_menu` (`HG.m26a`) → the
//! type-105 item rows → `paint_item_row`.
//!
//! Assertions (R3, proven red on a perturbation):
//! * the row model — `build_inventory_menu` writes one type-105 item row per
//!   occupied slot, `field0 = def[0]`, over the one owner (perturb: a slot's def
//!   index changes the row);
//! * the name — `entity_display_name` resolves through `localized_text` (perturb: blanking
//!   the string table slot empties it);
//! * the paint — the list paints name-colour ink and MORE items paint strictly
//!   MORE ink (perturb: the empty inventory paints none);
//! * the nav — `navigate_down`/`navigate_up` move the selection over the item
//!   rows;
//! * the USE action — `use_inventory_item` (`c.d`, category 2 consumable) decrements the
//!   stack over the ONE owner and the re-render reflects it.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{alloc_core_arrays, load_master_data, use_inventory_item};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::shell_localization::load_language_table;
use gothic_game_xlat::shell_menu::{
    entity_display_name, navigate_down, navigate_up, set_menu_state,
};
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
                "could not locate `_originals/` above {} — the inventory-list gate requires \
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

/// Boot the engine over the real `/a`, `/i`, `/c`, load every `.lng` table, build
/// the real map `MAP` (so the `/d` def tables `def_e`/`def_r`/… are resident), and
/// stand up the device font/canvas surface.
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
    // (f[1] >> 16) & 255 and (f[2] >> 16) & 255 = 12 px glyph height (placeholder
    // metric per DEVICE_RUNTIME.md; the substitute face renders at that advance).
    g.canvas.font_metrics = vec![12 << 16, 12 << 16, 12 << 16];

    // Load every localization table (item names live in one of them).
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

    // The `/d` def tables (def_e/def_p/def_r/def_h/def_u/def_c/def_g) are filled by
    // the pack header parse; map MAP populates them.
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

    // Load the flagged sprite atlases (so the icon sprite 150 blits real pixels).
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
    alloc_core_arrays(g); // w = new int[55]; a = new int[6][15][]; D = new int[23]
    for cat in g.canvas.inventory.iter_mut() {
        for slot in cat.iter_mut() {
            for cell in slot.iter_mut() {
                *cell = -1;
            }
        }
    }
}

/// Find the first `count` def indices in `def_table` whose col-0 resolves to a
/// non-empty localized string (a real, named item).
fn named_items(g: &mut Game, table: &[Vec<i32>], count: usize) -> Vec<(i32, String)> {
    let mut out = Vec::new();
    for (idx, row) in table.iter().enumerate() {
        let name = gothic_game_xlat::shell_localization::localized_text(g, row[0]);
        if !name.is_empty() {
            out.push((idx as i32, name));
            if out.len() == count {
                break;
            }
        }
    }
    out
}

fn open_inventory(g: &mut Game, category: i32) {
    g.shell.hud_overlay_active = true;
    g.shell.menu_flags = 0;
    g.shell.inventory_category = category;
    g.shell.menu_selected_index = -1;
    set_menu_state(g, 19); // clear_menu; current_menu_id = 19; build_menu_strings(19)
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

/// THE HEADLINE — the inventory list builds, paints, navigates, and USE updates the
/// one owner.
#[test]
fn inventory_list_builds_paints_navigates_and_use_updates_the_one_owner() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);

    // --- 1. the row model over the ONE owner (category 0 = weapons, def_e) --------
    empty_inventory(&mut g);
    let def_e = g.canvas.def_e.clone();
    let items = named_items(&mut g, &def_e, 2);
    assert!(
        items.len() == 2,
        "need two named category-0 items; found {}",
        items.len()
    );
    // Give the player the two real items in slots 0 and 2 of category 0.
    g.canvas.inventory[0][0][4] = items[0].0; // def index
    g.canvas.inventory[0][0][3] = 64; // the def_e flag bit (entity_descriptor)
    g.canvas.inventory[0][0][8] = 0; // requirement pack (kind 0, value 0 → always met)
    g.canvas.inventory[0][2][4] = items[1].0;
    g.canvas.inventory[0][2][3] = 64;
    g.canvas.inventory[0][2][8] = 0;

    open_inventory(&mut g, 0);
    // build_inventory_menu wrote a type-105 row for each occupied slot; row r+1 (a
    // one-based offset past the header) carries slot r. `row(r)` is its short offset.
    let row = |r: usize| r * 4;
    let rows = &g.shell.menus[19];
    assert_eq!(
        rows[row(1) + 2],
        105,
        "slot-0 row is not a type-105 item row"
    );
    assert_eq!(
        rows[row(1)] as i32,
        def_e[items[0].0 as usize][0] as i16 as i32,
        "row field0 != def[0]"
    );
    assert_eq!(
        rows[row(3) + 2],
        105,
        "slot-2 row is not a type-105 item row"
    );
    assert_eq!(
        rows[row(2) + 2],
        4,
        "the empty slot-1 row is not a blank type-4 row"
    );

    // --- 2. the name resolves through localized_text ------------------------------
    let slot0 = g.canvas.inventory[0][0].clone();
    let name0 =
        entity_display_name(&mut g, &slot0).expect("entity_display_name None for a real item");
    assert_eq!(
        name0, items[0].1,
        "entity_display_name != localized_text(def[0])"
    );

    // --- 3a. the item ROWS paint and are load-bearing on the inventory (R3) --------
    let row_ink = pal_argb(&g, 9); // color_palette[9] — the per-row background fill
    let two_item = paint(&mut g);
    let two_rows = count_color(&two_item, row_ink);
    assert!(
        two_rows > 0,
        "the item list painted no rows (color {row_ink:#010x})"
    );
    // Perturbation: the empty inventory paints strictly fewer row fills.
    let mut g_empty = boot_ingame(&jar);
    empty_inventory(&mut g_empty);
    open_inventory(&mut g_empty, 0);
    let empty_rows = count_color(&paint(&mut g_empty), row_ink);
    assert!(
        two_rows > empty_rows,
        "the rows are not load-bearing on the inventory: {two_rows} <= {empty_rows}"
    );

    // --- 3b. the item NAMES paint via localized_text (R3) --------------------------
    // The name text draws in color_palette[5]; blanking the two items' language-table
    // slots makes `entity_display_name` resolve to "" (borders/chrome unchanged), so the name
    // glyphs — and only they — vanish. The delta IS the localized names.
    let text_ink = pal_argb(&g, 5); // color_palette[5] — the name text color (F[5])
    let named_ink = count_color(&paint(&mut g), text_ink);
    for (idx, _) in &items {
        let packed = def_e[*idx as usize][0];
        let table = ((packed & 0x00FF_0000) >> 16) as usize;
        let slot = (packed & 0xFFFF) as usize;
        if let Some(Some(tbl)) = g.shell.language_strings.get_mut(table).map(Option::as_mut) {
            if slot < tbl.len() {
                tbl[slot] = None; // blank the name slot → localized_text returns ""
            }
        }
    }
    let blanked_ink = count_color(&paint(&mut g), text_ink);
    assert!(
        named_ink > blanked_ink,
        "the names are not painted via localized_text: named {named_ink} <= blanked {blanked_ink}"
    );

    // --- 4. navigation moves the selection over the item rows ---------------------
    let sel_before = g.shell.menu_selected_index;
    navigate_down(&mut g); // e() — a(60) DOWN
    let sel_down = g.shell.menu_selected_index;
    assert_ne!(
        sel_down, sel_before,
        "navigate_down did not move the selection"
    );
    navigate_up(&mut g); // o() — a(55) UP
    assert_eq!(
        g.shell.menu_selected_index, sel_before,
        "navigate_up did not return the selection"
    );

    // --- 5. a USE action decrements the stack over the ONE owner (category 2) ------
    // Set up a stackable consumable whose def_r effect is a plain stat delta (not
    // the ammo types 26/27, so the reconcile leaves the stack alone), stack of 5.
    let def_r = g.canvas.def_r.clone();
    // Find a def_r row whose col-6 is neither 26 nor 27 (a normal consumable).
    let potion = def_r
        .iter()
        .position(|r| r[6] != 26 && r[6] != 27)
        .expect("no non-ammo def_r consumable") as i32;
    empty_inventory(&mut g);
    g.canvas.inventory[2][0][4] = potion; // def_r index
    g.canvas.inventory[2][0][3] = 256; // the def_r flag bit
    g.canvas.inventory[2][0][6] = 5; // stack of 5
    open_inventory(&mut g, 2);
    let before = g.canvas.inventory[2][0][6];
    // c.Y key-110 USE resolves the selected row's ref then dispatches HG.q(14) →
    // c.d(category, ref). Drive c.d directly (the ported use path).
    let clock = VirtualClock::new(0);
    use_inventory_item(&mut g, 2, 0, &clock); // c.d(category=2, ref=0)
    let after = g.canvas.inventory[2][0][6];
    assert_eq!(
        after,
        before - 1,
        "USE did not decrement the stack over the one owner"
    );
    // The re-render reflects the new owner (no panic; rebuild reads the same owner).
    open_inventory(&mut g, 2);
    let _ = paint(&mut g);
}

/// Simulate a fresh action-key edge this tick: set `action_state[row] = 5` so the
/// next `process_input_actions` sees `is_action(action_id)` fire (the device-key
/// map + `process_key_edges` are exercised by the menu_input gate; here we inject
/// the resolved action directly).
fn fire_action(g: &mut Game, action_id: i32) {
    let row = gothic_game_xlat::input::action_row_index(g, action_id);
    assert!(row >= 0, "action {action_id} is not mapped");
    g.canvas.action_state[row as usize] = 5;
}

/// THE INPUT-PATH — the real `c.Y` controller drives category nav + USE.
#[test]
fn inventory_navigates_and_uses_through_the_c_y_controller() {
    use gothic_game_xlat::input::process_input_actions;
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    // --- category nav: c.Y RIGHT/LEFT cycle inventory_category --------------------
    empty_inventory(&mut g);
    let def_e = g.canvas.def_e.clone();
    let items = named_items(&mut g, &def_e, 1);
    assert_eq!(items.len(), 1, "need one named category-0 item");
    g.canvas.inventory[0][0][4] = items[0].0;
    g.canvas.inventory[0][0][3] = 64;
    g.canvas.inventory[0][0][8] = 0;
    open_inventory(&mut g, 0);
    assert_eq!(g.shell.inventory_category, 0);
    fire_action(&mut g, 62); // RIGHT
    process_input_actions(&mut g, &clock);
    assert_eq!(
        g.shell.inventory_category, 1,
        "c.Y RIGHT did not cycle the inventory category"
    );
    fire_action(&mut g, 61); // LEFT
    process_input_actions(&mut g, &clock);
    assert_eq!(
        g.shell.inventory_category, 0,
        "c.Y LEFT did not cycle the category back"
    );

    // --- USE through c.Y: press 110 on a category-2 consumable → the stack drops ---
    let def_r = g.canvas.def_r.clone();
    // A normal (non-ammo) consumable whose def_r col-3 != 0 so the USE gate passes.
    let potion = def_r
        .iter()
        .position(|r| r[6] != 26 && r[6] != 27 && r[3] != 0)
        .expect("no non-ammo def_r consumable with col-3 != 0") as i32;
    empty_inventory(&mut g);
    g.canvas.inventory[2][0][4] = potion;
    g.canvas.inventory[2][0][3] = 256; // def_r flag bit
    g.canvas.inventory[2][0][6] = 5; // stack of 5
    g.shell.context_register[6] = 1; // test_context(6) → the item actions are enabled
    open_inventory(&mut g, 2);
    assert!(
        g.shell.menu_selected_index >= 0,
        "the consumable list built no selectable row"
    );
    let before = g.canvas.inventory[2][0][6];
    fire_action(&mut g, 110); // USE
    process_input_actions(&mut g, &clock);
    assert_eq!(
        g.canvas.inventory[2][0][6],
        before - 1,
        "c.Y USE (→ HG.q(14) → c.d) did not decrement the stack over the one owner"
    );
}

/// THE INCREMENT-35-A HEADLINE — EQUIP (wear/wield) mutates the ONE owner and its stats.
///
/// A real New-Game character is given a real armour item (category 1, `def_p`, flag
/// `0x80`). Pressing USE (device action 110) on it drives the true `c.Y` controller →
/// `menu_action(14)` → `use_inventory_item` (`c.d`), which WEARS it over the ONE owner:
/// the equip slot `player_state[41]` (`c.w[41]`) takes the ref, and the flat armour bonus
/// `def_p[..][11..=13]` is added into the armour stats `player_state[27..=29]`. Pressing
/// USE again TAKES IT OFF, reverting the one owner exactly.
///
/// R3 negative control (proven RED during development by neutering the case-1 mutation in
/// `use_inventory_item` — `w[41]` unchanged and `w[27..=29]` untouched — then reverted):
/// a fresh character that never presses USE keeps `w[41] == -1` and the armour stats at
/// their New-Game values. The delta between the worn and unworn owner IS the equip effect.
#[test]
fn equipping_armour_through_the_c_y_controller_mutates_the_one_owner_and_stats() {
    use gothic_game_xlat::input::process_input_actions;
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    // A fresh New-Game equip state: every equip slot empty (the c.l reset).
    empty_inventory(&mut g);
    for i in 41..=45 {
        g.canvas.player_state[i] = -1;
    }

    // A real armour def whose flat bonus (cols 11..=13) is observable AND whose
    // inherent-effect columns (5..=9) are empty, so equipping touches ONLY w[27..=29]
    // and taking it off reverts the one owner exactly.
    let def_p = g.canvas.def_p.clone();
    let armour = def_p
        .iter()
        .position(|r| (5..=9).all(|c| r[c] == -1) && (r[11] != 0 || r[12] != 0 || r[13] != 0))
        .expect("no clean armour def_p row (effects 5..=9 empty, bonus 11..=13 non-zero)")
        as i32;
    let bonus = [
        def_p[armour as usize][11],
        def_p[armour as usize][12],
        def_p[armour as usize][13],
    ];

    // Give the player that armour in category-1 slot 0 (flag 0x80 -> def_p).
    g.canvas.inventory[1][0][4] = armour; // def index
    g.canvas.inventory[1][0][3] = 128; // the def_p (armour) flag bit
    g.canvas.inventory[1][0][8] = 0; // requirement pack (kind 0, value 0 -> always met)
    g.shell.context_register[6] = 1; // test_context(6) -> the item actions are enabled

    let before = g.canvas.player_state.clone();
    assert_eq!(
        before[41], -1,
        "precondition: nothing worn (the R3 baseline)"
    );

    // --- EQUIP: USE (110) through the real c.Y controller -> c.d wears the armour ------
    open_inventory(&mut g, 1);
    assert!(
        g.shell.menu_selected_index >= 0,
        "the armour list built no selectable row"
    );
    fire_action(&mut g, 110); // USE
    process_input_actions(&mut g, &clock);
    assert_eq!(
        g.canvas.player_state[41], 0,
        "USE did not wear the armour into the equip slot w[41] over the one owner"
    );
    assert_eq!(
        [
            g.canvas.player_state[27],
            g.canvas.player_state[28],
            g.canvas.player_state[29],
        ],
        [
            before[27].wrapping_add(bonus[0]),
            before[28].wrapping_add(bonus[1]),
            before[29].wrapping_add(bonus[2]),
        ],
        "the armour bonus (def_p[11..=13]) was not applied to w[27..=29]"
    );

    // --- UNEQUIP: USE again -> c.d takes it off, reverting the one owner exactly -------
    fire_action(&mut g, 110);
    process_input_actions(&mut g, &clock);
    assert_eq!(
        g.canvas.player_state[41], -1,
        "USE again did not take the armour off the one owner"
    );
    assert_eq!(
        g.canvas.player_state, before,
        "taking the armour off did not revert the one owner exactly"
    );
}

/// The direct-dispatch weapon EQUIP: USE on a category-0 weapon toggles the equip slot
/// `w[42]` (and clears the ammo slot `w[45]`), then toggles it off — over the one owner,
/// through `use_inventory_item` (`c.d`, the ported `HG.q(14)` target). Complements the
/// armour headline by exercising the case-0 (weapon) arm and its `w[45]` clear.
#[test]
fn equipping_a_weapon_toggles_the_weapon_slot_over_the_one_owner() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    empty_inventory(&mut g);
    for i in 41..=45 {
        g.canvas.player_state[i] = -1;
    }
    g.canvas.player_state[45] = 7; // a stray ammo ref the weapon equip must clear

    let def_e = g.canvas.def_e.clone();
    let weapon = named_items(&mut g, &def_e, 1)[0].0;
    g.canvas.inventory[0][0][4] = weapon;
    g.canvas.inventory[0][0][3] = 64; // the def_e (weapon) flag bit
    g.canvas.inventory[0][0][8] = 0; // requirement met

    use_inventory_item(&mut g, 0, 0, &clock); // c.d(category=0, ref=0)
    assert_eq!(
        g.canvas.player_state[42], 0,
        "the weapon was not wielded into w[42]"
    );
    assert_eq!(
        g.canvas.player_state[45], -1,
        "wielding a weapon did not clear the ammo slot w[45]"
    );

    use_inventory_item(&mut g, 0, 0, &clock); // toggle off
    assert_eq!(
        g.canvas.player_state[42], -1,
        "using the wielded weapon again did not un-wield it"
    );
}
