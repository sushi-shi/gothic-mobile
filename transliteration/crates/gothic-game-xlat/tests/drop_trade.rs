//! THE INCREMENT-38-A HEADLINE — the inventory DROP arm materializes an item into the
//! world at the player over the ONE inventory owner.
//!
//! Boots the strict transliteration to an in-game state over the REAL baseline content
//! (`/a`, `/i`, `/c`, `/d`, and the `EN.*.lng` string tables from `_originals`), gives the
//! player a real weapon in the single inventory owner (`c.a:[[[I` = [`Game::inventory`],
//! R4/R6), opens the inventory screen the way `c.Y`'s category-nav does
//! (`set_menu_state(19)` → `build_inventory_menu`), then DROPs the selected item through the
//! REAL input controller: `fire_action(111)` (the soft EQUIP-key) → `process_input_actions`
//! (`c.Y`) → its soft-action arm → `menu_action(13)` → `remove_item_slot` (`c.a:(IIIZZ)I`).
//!
//! Assertions (R3):
//! * the item LEAVES the one inventory owner — `inventory[0][ref][4]` becomes `-1`;
//! * a WORLD ENTITY appears at the player — the first free runtime-instance row (the Cat0 /
//!   `c.i` table) now carries the dropped weapon's def id, its packed position equals the
//!   player's (`w[0]`), and it is LINKED into the entity spatial grid (`0x2`) at the player
//!   tile.
//!
//! R3 NEGATIVE CONTROL (verified manually, reverted, tree clean): neutering
//! `remove_item_slot`'s slot-vacate (`a[n][n2][4] = -1`) leaves `inventory[0][ref][4]` at the
//! def id → assertion 1 fires RED; neutering the `place_at_player` call leaves the world
//! row's position at the copied `-1` (not the player) and unlinked → assertion 2 fires RED.
//!
//! TRADE (`menu_action(22)`) and the DROP-key `c.f()` quickslot use (`menu_action(15)`) stay
//! precise boundaries — they reach the unported interaction probe (`c.ai`, `c.c:(II)V`) and
//! the unported quickslot subsystem (`c.f:()V`) respectively — so this gate does not exercise
//! them.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{alloc_core_arrays, load_master_data};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::input::process_input_actions;
use gothic_game_xlat::shell_localization::{load_language_table, localized_text};
use gothic_game_xlat::shell_menu::set_menu_state;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::sprite::init_sprite_atlas;
use gothic_game_xlat::world::{build_entity_table, read_map_section, read_pack_header};
use gothic_game_xlat::Game;

use gothic_jvm::VirtualClock;

use gothic_me::Font;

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
                "could not locate `_originals/` above {} — the drop-trade gate requires the \
                 materialized originals (run `just bootstrap`)",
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

/// Boot the engine over the real `/a`, `/i`, `/c`, load every `.lng` table, build the real
/// map `MAP` (so the `/d` def tables `def_e`/… are resident and the entity spatial grid is
/// allocated), and stand up the device font/canvas surface. (Same harness as the
/// inventory-list / examine-detail gates.)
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

/// Clear every inventory slot to `-1` (the new-game reset), then reallocate a fresh player
/// record (the ONE owner, empty). `alloc_core_arrays` sizes the inventory rows `[9,9,7,8,6,6]`
/// (`c.z`) — the widths the drop's arraycopy into the instance tables relies on.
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
/// `is_action(action_id)` fire (the device-key map is exercised by the menu_input gate; here
/// the resolved action is injected directly, as the inventory-list / examine gates do).
fn fire_action(g: &mut Game, action_id: i32) {
    let row = gothic_game_xlat::input::action_row_index(g, action_id);
    assert!(row >= 0, "action {action_id} is not mapped");
    g.canvas.action_state[row as usize] = 5;
}

/// The first `count` def indices in `def_table` whose col-0 resolves to a non-empty
/// localized string (a real, named item).
fn named_items(g: &mut Game, table: &[Vec<i32>], count: usize) -> Vec<i32> {
    let mut out = Vec::new();
    for (idx, row) in table.iter().enumerate() {
        if !localized_text(g, row[0]).is_empty() {
            out.push(idx as i32);
            if out.len() == count {
                break;
            }
        }
    }
    out
}

/// The first runtime-instance row of `table` whose key col-4 is free (`< 0`) — the row the
/// drop's `free_instance_row` (`c.a:([[I)I`) will materialize into.
fn first_free_row(table: &[Vec<i32>]) -> usize {
    table
        .iter()
        .position(|r| r[4] < 0)
        .expect("no free instance row (col-4 < 0) in the Cat0 table")
}

/// THE HEADLINE — DROP through the real input path removes the item from the one owner and
/// materializes it as a world entity at the player.
#[test]
fn drop_materializes_the_item_into_the_world_at_the_player() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    // A fresh New-Game state: empty inventory, nothing equipped, a valid in-bounds player
    // tile. The area (`w[11]`) must be non-zero or the soft EQUIP-key resolves to i = -1.
    empty_inventory(&mut g);
    g.canvas.player_state[11] = MAP;
    for i in 41..=45 {
        g.canvas.player_state[i] = -1;
    }
    assert!(
        g.world.dim0 > 2 && g.world.dim1 > 2,
        "map {MAP} is too small for the drop tile ({}x{})",
        g.world.dim0,
        g.world.dim1
    );
    let (px, py) = (2i32, 2i32);
    g.canvas.player_state[0] = (px & 0xFFFF) | (py << 16); // w[0] — the player packed tile
    let player_pos = g.canvas.player_state[0];

    // Give the player a real category-0 weapon (def_e) in slot 0. The flag bit 0x40 is the
    // Cat0 category bit the drop stamps and `alloc_master_slot` (`c.e`) partitions on.
    let def_e = g.canvas.def_e.clone();
    let weapon = named_items(&mut g, &def_e, 1)
        .first()
        .copied()
        .expect("need one named category-0 weapon def_e row");
    g.canvas.inventory[0][0][4] = weapon; // def index (key)
    g.canvas.inventory[0][0][3] = 64; // the def_e (weapon) flag bit
    g.canvas.inventory[0][0][8] = 0; // requirement pack (kind 0, value 0 -> always met)
    g.shell.context_register[6] = 1; // test_context(6) -> the item actions are enabled

    // Open the inventory (category 0); build_inventory_menu selects the weapon row.
    open_inventory(&mut g, 0);
    assert!(
        g.shell.menu_selected_index >= 0,
        "the weapon list built no selectable row"
    );

    // The row the drop will materialize into (before it happens).
    let target_row = first_free_row(&g.canvas.placement_category_0);

    // --- DROP (soft EQUIP-key 111) through the real c.Y controller -> menu_action(13) ------
    fire_action(&mut g, 111);
    process_input_actions(&mut g, &clock);

    // The c.Y arm resolved the selected row to inventory ref (HG.c) before dispatching.
    let dropped_ref = g.shell.selected_item_ref as usize;

    // 1. the item LEFT the one inventory owner.
    assert_eq!(
        g.canvas.inventory[0][dropped_ref][4], -1,
        "DROP did not vacate the inventory slot (col-4) over the one owner"
    );

    // 2. a WORLD ENTITY appeared at the player: the dropped weapon materialized into the Cat0
    //    instance row, at the player's tile, LINKED into the entity spatial grid.
    let world = &g.canvas.placement_category_0[target_row];
    assert_eq!(
        world[4], weapon,
        "the materialized world row does not carry the dropped weapon's def id"
    );
    assert_eq!(
        world[0], player_pos,
        "the materialized world entity is not at the player's tile"
    );
    assert_ne!(
        world[3] & 2,
        0,
        "the materialized world entity is not LINKED into the world"
    );

    // 3. and it HEADS the player tile's spatial-grid list — `link_entity` splices a freshly
    //    placed entity to the front, so the grid cell now holds its running index in a.d (the
    //    col-2 low half the materialize stamped).
    let running = (world[2] & 0xFFFF) as i16 as i32;
    assert_eq!(
        g.world.entity_spatial_grid[py as usize][px as usize], running,
        "the dropped entity does not head the player tile's spatial-grid list"
    );
}
