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
//! TRADE (`menu_action(22)`) is now ported (increment 39-A) and exercised below:
//! `trade_sells_the_weapon_to_the_merchant_over_the_one_owner` sets the interaction target via
//! the ported probe (`probe_interaction`, `c.c:(II)V`) and sells over the one owner + the one
//! `container_contents` (`c.Q`) owner; `stackable_drop_spinner_drops_the_chosen_count` opens
//! the quantity spinner (`show_quantity_box`, `c.a:(String,String,IIIII)V`) and drives its
//! count through the REAL `+` input (`message_box_input`, `af`) before the DROP confirm.
//! `spinner_plus_minus_steps_and_wraps_within_the_ported_range` exercises the ported
//! `+`/`-` numeric entry (step + both range wraps), and
//! `menu_action_15_builds_the_active_quickslot_name_over_the_one_owner` exercises the now-
//! ported DROP-key quickslot USE (`menu_action(15)` → `build_quickslot_name`, `c.f:()V`) —
//! the last inventory-action boundary, now retired (increment 40-A).
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{alloc_core_arrays, load_master_data};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::game::{EntityRef, EntitySource};
use gothic_game_xlat::input::process_input_actions;
use gothic_game_xlat::shell_localization::{load_language_table, localized_text};
use gothic_game_xlat::shell_menu::{menu_action, set_menu_state};
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::sprite::init_sprite_atlas;
use gothic_game_xlat::world::{
    build_entity_table, probe_interaction, read_map_section, read_pack_header,
};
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

/// Fire `action_id` as a fresh edge and run ONE input tick through the real controller
/// `process_input_actions` — with a modal box up (`in_message_box`) this reaches
/// `message_box_input` (`af`), so the spinner `+`/`-`/digit entry runs the ported path.
fn tick_action(g: &mut Game, action_id: i32, clock: &VirtualClock) {
    fire_action(g, action_id);
    process_input_actions(g, clock); // Y() — dispatches to af() while in_message_box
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
    g.canvas.player_state[30] = 0;
    let player_pos = g.canvas.player_state[0];
    // Make the dropped weapon the only pickable object in the retail 3x3 re-probe window.
    for dy in -1..=1 {
        for dx in -1..=1 {
            g.world.entity_spatial_grid[(py + dy) as usize][(px + dx) as usize] = -1;
        }
    }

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
    assert_eq!(
        g.canvas.interaction_target_id, running,
        "remove_item_slot did not run retail's final interaction re-probe"
    );
}

/// Install a controlled MERCHANT — a hostile-typed creature the probe can pick — appended to
/// the real master list at the player's tile, with its own 4-slot inventory base carved out of
/// `container_contents` (`c.Q`, each sub-slot EMPTY: head `-1`, count `0`). The 3×3 grid
/// neighbourhood around the player is cleared first so the merchant is the ONLY pickable
/// object. Returns `(ai, q_base)` — the merchant's master index (what the probe stamps into
/// `interaction_target_id`) and its container base.
fn install_merchant(g: &mut Game, px: i32, py: i32) -> (i32, usize) {
    let (dim0, dim1) = (g.world.dim0, g.world.dim1);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (x, y) = (px + dx, py + dy);
            if x >= 0 && x < dim0 && y >= 0 && y < dim1 {
                g.world.entity_spatial_grid[y as usize][x as usize] = -1;
            }
        }
    }
    // A fresh hostile def (col 27 in {6..9}) so the probe's creature branch picks it.
    let di = g.canvas.npc_defs.len();
    let mut def = vec![0i32; 30];
    def[27] = 6;
    g.canvas.npc_defs.push(def);

    // Carve four EMPTY container sub-slots (one per inventory category) off the end of Q.
    let q_base = g.canvas.container_contents.len();
    g.canvas.container_contents.extend([0xFFFFi32; 4]); // head -1, count 0

    // Append the merchant instance row + its master-list entity, linked into the grid.
    let mi = g.canvas.npc_entities.len();
    let ei = g.world.entities.len();
    let mut row = vec![0i32; 32];
    row[3] = 0x20 | 0x2; // creature + LINKED (not hidden 0x10000, not culled 0x100000)
    row[13] = 0; // container-full bit (& 2) clear ⇒ TRADE branch A (sell)
    row[11] = di as i32; // npc_defs[di] (hostile)
    row[17] = q_base as i32; // its container base in Q
    row[2] = ((ei as i32) & 0xFFFF) | (((mi as i32) & 0xFFFF) << 16); // col2 low = running idx, high = the instance row (both the resolver's `s` and the pick's `ty`)
    row[0] = (px & 0xFFFF) | (py << 16); // at the player's tile
    row[1] = -1; // list next
    g.canvas.npc_entities.push(row);
    g.world.entities.push(EntityRef {
        src: EntitySource::Npc,
        row: mi,
    });
    g.world.entity_spatial_grid[py as usize][px as usize] = ei as i32;
    (ei as i32, q_base)
}

/// THE TRADE HEADLINE — a real booted character with an interaction target set BY THE PORTED
/// PROBE sells a weapon to a merchant: the item leaves the ONE inventory owner, links into the
/// merchant's container list over the ONE `container_contents` owner, and the player is paid
/// 40% of its value.
///
/// R3 NEGATIVE CONTROL (verified manually, reverted, tree clean): neutering `give_transfer`'s
/// container splice (`z3` link — the `Q[n4] |= (short)n3` write) leaves `Q[q_base]` at its
/// empty `-1` head → the "linked into the merchant" assertion fires RED; neutering the sell
/// payment (`add_gold`) leaves gold at 50 → the value assertion fires RED (`left 50 != right
/// 50 + sale`).
#[test]
fn trade_sells_the_weapon_to_the_merchant_over_the_one_owner() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    empty_inventory(&mut g);
    g.canvas.player_state[11] = MAP;
    for i in 41..=45 {
        g.canvas.player_state[i] = -1;
    }
    assert!(g.world.dim0 > 4 && g.world.dim1 > 4, "map too small");
    let (px, py) = (2i32, 2i32);
    g.canvas.player_state[0] = (px & 0xFFFF) | (py << 16); // w[0]
    g.canvas.player_state[30] = 2; // facing (any; the merchant sits on the centre tile)
    g.canvas.player_state[46] = 50; // starting gold (new-game w[46])

    // A real, valued category-0 weapon in slot 0 (non-stackable ⇒ TRADE opens the plain
    // confirm box, arm 23).
    let def_e = g.canvas.def_e.clone();
    let weapon = named_items(&mut g, &def_e, 1)
        .first()
        .copied()
        .expect("need one named category-0 weapon");
    g.canvas.inventory[0][0][4] = weapon;
    g.canvas.inventory[0][0][3] = 0x40; // the Cat0 flag (NOT stackable 0x100)
    g.canvas.inventory[0][0][8] = 0;
    g.shell.inventory_category = 0; // HG.a
    g.shell.selected_item_ref = 0; // HG.c

    // The expected 40%-of-value sale (no affix ⇒ value = def_e[weapon][4]).
    let base_val = g.canvas.def_e[weapon as usize][4];
    let rounded = if base_val % 2 != 0 {
        base_val + 1
    } else {
        base_val
    };
    let expected_sale = rounded * 40 / 100;

    let (merchant_ai, q_base) = install_merchant(&mut g, px, py);

    // --- set the interaction target VIA THE PORTED PROBE ---------------------------------
    probe_interaction(&mut g, px, py);
    assert_eq!(
        g.canvas.interaction_target_id, merchant_ai,
        "the probe did not target the merchant"
    );

    // Open the inventory (menu 19) so the TRADE tail stays on the list.
    open_inventory(&mut g, 0);
    g.shell.selected_item_ref = 0;

    // The row the sold weapon will materialize into.
    let cat0_row = first_free_row(&g.canvas.placement_category_0);
    let gold0 = g.canvas.player_state[46];

    // --- TRADE: open the sell confirm (arm 22 → box arm 23), then confirm (arm 23) --------
    menu_action(&mut g, 22, &clock); // HG.q(22)
    assert!(
        g.canvas.in_message_box,
        "TRADE did not raise the confirm box"
    );
    assert_eq!(
        g.canvas.soft_key_left_action, 23,
        "the confirm box does not fire the sell arm (23)"
    );
    menu_action(&mut g, 23, &clock); // HG.q(23) → give_transfer(true)

    // 1. the weapon LEFT the one inventory owner.
    assert_eq!(
        g.canvas.inventory[0][0][4], -1,
        "TRADE did not vacate the inventory slot over the one owner"
    );

    // 2. it materialized into the Cat0 instance row carrying the weapon's def id.
    let world = &g.canvas.placement_category_0[cat0_row];
    assert_eq!(world[4], weapon, "the sold item did not materialize");
    let master = (world[2] & 0xFFFF) as i16 as i32; // its a.d master index

    // 3. it is LINKED into the MERCHANT's container list (one Q owner): Q[q_base] heads that
    //    master index, count 1.
    let q = g.canvas.container_contents[q_base];
    assert_eq!(
        (q & 0xFFFF) as i16 as i32,
        master,
        "the sold item is not the head of the merchant's container list"
    );
    assert_eq!(
        ((q >> 16) & 0xFFFF) as i16 as i32,
        1,
        "the merchant's container count is not 1"
    );

    // 4. the player was PAID 40% of the value.
    assert_eq!(
        g.canvas.player_state[46],
        gold0 + expected_sale,
        "the sell did not pay 40% of the value"
    );
}

/// THE BUY-BACK ROUND TRIP (batch 6, the G-17 regression made behavioral) — after the sell,
/// the SHOP screen (menu 21) buys the weapon back through the REAL menu-21 input arm:
/// `fire_action(113)` → `process_input_actions` → the container-row TAKE arm → `menu_action(19)`
/// → the merchant branch opens the BUY confirm wired to arm 24 → `menu_action(24)` →
/// `take_or_buy_container_item(true)` (`c.a:(Z)Z` — the overload G-17 separated from
/// `give_transfer`). The buy DEBITS the full item value (a give_transfer here would PAY the
/// player 40% instead — the wrong-callee direction G-17 guarded against), returns the weapon
/// to the one inventory owner, and unlinks the merchant's container slot (head -1, count 0).
///
/// R3 NEGATIVE CONTROL (verified manually, reverted, tree clean): re-wiring arm 24 to
/// `give_transfer(true)` fires RED (give_transfer reads the INVENTORY selection against the
/// shop state and panics loudly in entity_descriptor — the wrong callee cannot pass);
/// neutering `take_or_buy_container_item`'s head unlink fires RED (the stale chain head
/// re-walks the voided row in the build_dialogue_menu rebuild and panics).
#[test]
fn shop_buy_back_debits_gold_and_returns_the_weapon_over_the_one_owner() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    empty_inventory(&mut g);
    g.canvas.player_state[11] = MAP;
    for i in 41..=45 {
        g.canvas.player_state[i] = -1;
    }
    let (px, py) = (2i32, 2i32);
    g.canvas.player_state[0] = (px & 0xFFFF) | (py << 16);
    g.canvas.player_state[30] = 2;
    g.canvas.player_state[46] = 50;

    let def_e = g.canvas.def_e.clone();
    let weapon = named_items(&mut g, &def_e, 1)
        .first()
        .copied()
        .expect("need one named category-0 weapon");
    g.canvas.inventory[0][0][4] = weapon;
    g.canvas.inventory[0][0][3] = 0x40; // Cat0 kind flag (NOT stackable)
    g.canvas.inventory[0][0][8] = 0;
    g.shell.inventory_category = 0;
    g.shell.selected_item_ref = 0;

    let (merchant_ai, q_base) = install_merchant(&mut g, px, py);
    probe_interaction(&mut g, px, py);
    assert_eq!(g.canvas.interaction_target_id, merchant_ai);

    // SELL the weapon (the ported 22 -> 23 flow, proven by the sell test above).
    open_inventory(&mut g, 0);
    g.shell.selected_item_ref = 0;
    menu_action(&mut g, 22, &clock);
    menu_action(&mut g, 23, &clock);
    assert_eq!(
        g.canvas.inventory[0][0][4], -1,
        "precondition: the sell vacated the slot"
    );

    // The merchant's stocked sub-slot (the case-7 shop open seeds container_tab from it).
    let slot = (0..4)
        .position(|i| ((g.canvas.container_contents[q_base + i] >> 16) & 0xFFFF) as i16 > 0)
        .expect("the sold weapon is not in any merchant sub-slot");
    g.shell.container_tab = slot as i32;

    // Open the SHOP screen the way the case-7 interaction arm does.
    g.shell.info_lines.clear();
    set_menu_state(&mut g, 21);
    g.shell.hud_overlay_active = true;
    g.canvas.in_message_box = false; // the sell confirm box is done
    g.shell.context_register[6] = 1; // test_context(6) -> the item actions are enabled

    // The per-level pickup bitmasks the level loader allocates (`new int[maps]`) — the
    // harness map build skips that arm; pick_up_object stamps level_bitmask_t[MAP].
    let maps = (MAP + 1) as usize;
    g.canvas.level_bitmask_t = vec![0; maps];
    g.canvas.level_bitmask_m = vec![0; maps];
    g.canvas.level_bitmask_o = vec![0; maps];
    g.canvas.level_bitmask_j = vec![0; maps];
    g.canvas.level_bitmask_k = vec![0; maps];
    g.canvas.level_bitmask_p = vec![0; maps];

    // Select the first item row (row 0 is the title) and fire the TAKE/BUY soft action
    // (113) through the REAL controller -> the menu-21 arm -> menu_action(19).
    g.shell.menu_selected_index = 1;
    tick_action(&mut g, 113, &clock);

    assert!(
        g.canvas.in_message_box,
        "the merchant BUY confirm box did not open"
    );
    assert_eq!(
        g.canvas.soft_key_left_action, 24,
        "the BUY confirm is not wired to arm 24"
    );
    assert_eq!(g.shell.shop_row_b, 0, "the row handler did not stamp HG.B");

    // The buy price is the FULL entity value (no 0x20000 affix flag on the sold
    // row, so entity_value = the def's base value col 4).
    let price = g.canvas.def_e[weapon as usize][4];
    assert!(price > 0, "the weapon has no value");

    g.canvas.player_state[46] = 100_000; // afford it
    let gold0 = g.canvas.player_state[46];

    // CONFIRM the buy (arm 24 -> take_or_buy_container_item(true), c.a:(Z)Z).
    menu_action(&mut g, 24, &clock);

    // 1. gold DEBITED by the full value (G-17: give_transfer would have PAID 40%).
    assert_eq!(
        g.canvas.player_state[46],
        gold0 - price,
        "the buy did not debit the full item value"
    );
    // 2. the weapon is BACK in the one inventory owner.
    assert!(
        g.canvas.inventory[0].iter().any(|r| r[4] == weapon),
        "the bought weapon did not return to the inventory owner"
    );
    // 3. the merchant's container sub-slot emptied: head -1, count 0.
    let q = g.canvas.container_contents[q_base + slot];
    assert_eq!(
        (q & 0xFFFF) as i16 as i32,
        -1,
        "the chain head did not clear"
    );
    assert_eq!(
        ((q >> 16) & 0xFFFF) as i16 as i32,
        0,
        "the container count did not reach 0"
    );
}

/// THE STACKABLE-DROP SPINNER — a stackable item's DROP opens the quantity prompt (arm 26),
/// seeded to the minimum; picking a count and confirming drops exactly that many at the player
/// and keeps the remainder in the one owner.
///
/// R3 NEGATIVE CONTROL (verified manually, reverted, tree clean): neutering
/// `show_quantity_box`'s `spinner_value = i4` seed makes the "spinner starts at the minimum"
/// assertion fire RED (`left 0 != right 1`); neutering the stackable-remainder write in
/// `remove_item_slot` makes the "remainder kept" assertion fire RED.
#[test]
fn stackable_drop_spinner_drops_the_chosen_count() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    empty_inventory(&mut g);
    g.canvas.player_state[11] = MAP;
    for i in 41..=45 {
        g.canvas.player_state[i] = -1;
    }
    let (px, py) = (2i32, 2i32);
    g.canvas.player_state[0] = (px & 0xFFFF) | (py << 16); // w[0]
    let player_pos = g.canvas.player_state[0];

    // A stackable category-2 object: flag 0x100 (stackable), a stack of 10, a real def_r id.
    g.canvas.inventory[2][0][4] = 0; // def_r[0]
    g.canvas.inventory[2][0][3] = 0x100; // stackable
    g.canvas.inventory[2][0][6] = 10; // stack count
    g.shell.inventory_category = 2; // HG.a
    g.shell.selected_item_ref = 0; // HG.c
    open_inventory(&mut g, 2);
    g.shell.selected_item_ref = 0;

    let obj_row = first_free_row(&g.canvas.placement_objects);

    // --- DROP the stackable item: opens the quantity spinner (arm 26) ---------------------
    menu_action(&mut g, 13, &clock); // HG.q(13)
    assert!(
        g.canvas.pause_key_armed,
        "the stackable DROP did not arm the quantity spinner"
    );
    assert_eq!(
        g.canvas.spinner_value, 1,
        "the spinner did not seed to its minimum (1)"
    );
    assert_eq!(
        g.canvas.soft_key_left_action, 26,
        "the spinner does not fire the DROP-count arm (26)"
    );
    assert_eq!(
        g.canvas.inventory[2][0][6], 10,
        "opening the prompt must not touch the stack yet"
    );

    // The player picks a count of 3 by pressing "+" twice through the REAL input path
    // (`process_input_actions` → `message_box_input`'s f207A entry): 1 -> 2 -> 3.
    assert!(
        !g.canvas.paused,
        "the quantity box must not be paused for the +/- entry"
    );
    tick_action(&mut g, 116, &clock); // "+"
    assert_eq!(
        g.canvas.spinner_value, 2,
        "the first + did not step the spinner"
    );
    tick_action(&mut g, 116, &clock); // "+"
    assert_eq!(
        g.canvas.spinner_value, 3,
        "the second + did not step the spinner"
    );
    menu_action(&mut g, 26, &clock); // HG.q(26) → remove_item_slot(2, 0, 3, false, true)

    // The remainder stays in the one owner; 3 were dropped.
    assert_eq!(
        g.canvas.inventory[2][0][6], 7,
        "the stackable DROP did not keep the remainder (10 - 3) in the one owner"
    );

    // A world object of exactly 3 materialized at the player, LINKED.
    let dropped = &g.canvas.placement_objects[obj_row];
    assert_eq!(dropped[6], 3, "the dropped stack count is not the chosen 3");
    assert_eq!(
        dropped[0], player_pos,
        "the dropped stack is not at the player"
    );
    assert_ne!(
        dropped[3] & 2,
        0,
        "the dropped stack is not LINKED into the world"
    );
}

/// THE SPINNER INPUT SIDE — the `+`/`-` numeric entry (`message_box_input`'s f207A
/// branch) steps `spinner_value` through the ported range, WRAPPING at both ends, all
/// over the one owner and through the real input controller.
///
/// R3 NEGATIVE CONTROL (verified manually, reverted, tree clean): neutering the `+`
/// step (`spinner_value = spinner_value.wrapping_add(1)`) in `message_box_input` makes
/// the first "+ steps up" assertion fire RED (`left 1 != right 2`); neutering the `+`
/// max-wrap (`spinner_value = spinner_min`) makes the "wrap to the min" assertion RED.
#[test]
fn spinner_plus_minus_steps_and_wraps_within_the_ported_range() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    empty_inventory(&mut g);
    g.canvas.player_state[11] = MAP;

    // A stackable category-2 object with a stack of 4 → spinner range [1, 4].
    g.canvas.inventory[2][0][4] = 0; // def_r[0]
    g.canvas.inventory[2][0][3] = 0x100; // stackable
    g.canvas.inventory[2][0][6] = 4; // stack count → spinner max
    g.shell.inventory_category = 2;
    g.shell.selected_item_ref = 0;
    open_inventory(&mut g, 2);
    g.shell.selected_item_ref = 0;

    menu_action(&mut g, 13, &clock); // open the spinner
    assert_eq!(g.canvas.spinner_min, 1, "the spinner min was not latched");
    assert_eq!(
        g.canvas.spinner_max, 4,
        "the spinner max was not latched from the stack"
    );
    assert_eq!(
        g.canvas.spinner_value, 1,
        "the spinner did not seed to the minimum"
    );

    // "+" climbs 1 -> 2 -> 3 -> 4.
    tick_action(&mut g, 116, &clock);
    assert_eq!(g.canvas.spinner_value, 2, "the + did not step up");
    tick_action(&mut g, 116, &clock);
    tick_action(&mut g, 116, &clock);
    assert_eq!(g.canvas.spinner_value, 4, "the + did not climb to the max");

    // "+" at the max WRAPS back to the min.
    tick_action(&mut g, 116, &clock);
    assert_eq!(
        g.canvas.spinner_value, 1,
        "the + at the max did not wrap to the min"
    );

    // "-" at the min WRAPS to the max.
    tick_action(&mut g, 117, &clock);
    assert_eq!(
        g.canvas.spinner_value, 4,
        "the - at the min did not wrap to the max"
    );

    // "-" steps down 4 -> 3.
    tick_action(&mut g, 117, &clock);
    assert_eq!(g.canvas.spinner_value, 3, "the - did not step down");

    // The prompt is still up and never touched the stack (the confirm arm does that).
    assert!(
        g.canvas.pause_key_armed,
        "the +/- entry dismissed the spinner"
    );
    assert_eq!(
        g.canvas.inventory[2][0][6], 4,
        "the +/- entry must not touch the stack"
    );
}

/// THE LAST INVENTORY-ACTION BOUNDARY — `menu_action(15)` (`c.f:()V`,
/// `build_quickslot_name`) builds the ACTIVE-quickslot info text from the binding over
/// the one inventory owner, and raises the info overlay.
///
/// R3 NEGATIVE CONTROL (verified manually, reverted, tree clean): neutering
/// `build_quickslot_name`'s name write (leaving `quickslot_info_text` untouched) makes
/// the "builds the item name" assertion fire RED (`None != Some(..)`); neutering the
/// `quickslot_assign_open = true` write in `menu_action(15)` makes the overlay assertion RED.
#[test]
fn menu_action_15_builds_the_active_quickslot_name_over_the_one_owner() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    let clock = VirtualClock::new(0);

    empty_inventory(&mut g);

    // A named category-0 weapon def, no affixes.
    let def_e = g.canvas.def_e.clone();
    let named = named_items(&mut g, &def_e, 1);
    assert!(!named.is_empty(), "no named weapon def in def_e");
    let def_idx = named[0];

    let iref = 1usize; // a non-zero ref so the packed binding is non-trivial
    g.canvas.inventory[0][iref][4] = def_idx; // col4 → def_e[def_idx]
    g.canvas.inventory[0][iref][6] = 0; // no suffix affix (col 6 <= 0)
    g.canvas.inventory[0][iref][7] = 0; // no prefix affix (col 7 <= 0)

    // Bind it to active quickslot 0: w[40] = slot, w[39] bit set, w[31+slot] = cat|ref<<16.
    let slot = 0i32;
    let category = 0i32; // category 0 (weapon)
    g.canvas.player_state[40] = slot; // w[40] — active slot
    g.canvas.player_state[39] = 1 << slot; // w[39] — occupancy mask
    g.canvas.player_state[(31 + slot) as usize] = (category & 0xFFFF) | ((iref as i32) << 16); // ref iref

    g.shell.hud_overlay_active = true;
    menu_action(&mut g, 15, &clock); // HG.q(15) → c.f() + f137r = true

    let name_id = g.canvas.def_e[def_idx as usize][0];
    let expected = localized_text(&mut g, name_id);
    assert_eq!(
        g.canvas.quickslot_info_text.as_deref(),
        Some(expected.as_str()),
        "menu_action(15) did not build the active-quickslot item name over the one owner"
    );
    assert!(
        g.canvas.quickslot_assign_open,
        "menu_action(15) did not raise the info overlay (f137r)"
    );
    assert!(
        !g.shell.hud_overlay_active,
        "menu_action(15) did not close the menu overlay"
    );

    // The UNBOUND slot: clear the occupancy bit → the localized 429 "empty" line.
    g.canvas.player_state[39] = 0;
    menu_action(&mut g, 15, &clock);
    let empty = localized_text(&mut g, 429);
    assert_eq!(
        g.canvas.quickslot_info_text.as_deref(),
        Some(empty.as_str()),
        "an unbound active quickslot did not yield the localized empty line (429)"
    );
}
