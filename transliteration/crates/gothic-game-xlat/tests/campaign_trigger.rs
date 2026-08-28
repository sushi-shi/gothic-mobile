//! THE CAMPAIGN-TRIGGER HEADLINE — a real trigger byte-script advances the story
//! over a REAL world (increment 33). A script `[64 reward, 80 quest-start,
//! 45 map-teleport]` run through the TRUE dispatch (`run_scripts` / `c.L` →
//! `run_script_action` / `c.g`) on the real map-71 build produces three observable
//! campaign effects over their ONE owners:
//!
//!   1. REWARD (opcode 64) — a player stat rises over the single `player_state`
//!      owner (`apply_stat_delta`).
//!   2. QUEST (opcode 80) — the quest-table row is stamped active over the single
//!      `quest_table` owner (`c.s:[[I`, R6).
//!   3. MAP TELEPORT (opcode 45) — the load task is armed for a DIFFERENT map than
//!      the one the player is standing on (the level genuinely changes), reusing the
//!      ported `configure_map_load` + load-task path.
//!
//! Each effect is proven caused by its opcode: a control run with the campaign
//! opcodes NEUTERED (reward magnitude 0, no quest write, no teleport) leaves every
//! owner untouched (R3). The teleport also proves a distinct-map change
//! (`map_id != player_state[11]`).
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{
    alloc_core_arrays, init_new_game_player, load_master_data, run_scripts,
};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::world::{
    alloc_entity_spatial_grid, build_entity_table, read_map_section, read_pack_header,
};
use gothic_game_xlat::Game;

use gothic_jvm::VirtualClock;

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the campaign-trigger gate \
                 requires the materialized originals (run `just bootstrap`)",
                env!("CARGO_MANIFEST_DIR")
            );
        }
    }
}

fn require_unzip() {
    let ok = Command::new("unzip")
        .arg("-v")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    assert!(ok, "`unzip` is required by the campaign-trigger gate");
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

/// A real New-Game character built from the real master data: the player record, the
/// six-category inventory, and the quest table (19x4), with the starting stats (HP
/// 50/50, gold 50, w[11] = 13). No tile/entity world is built — the character owners
/// (`player_state`, `inventory`, `quest_table`) are all that the pure-query opcodes
/// need.
fn real_character(jar: &Path) -> Game {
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
    alloc_core_arrays(&mut g); // c.z()
    init_new_game_player(&mut g); // c.l()
    g
}

/// A real New-Game character (see [`real_character`]) standing on the real map 71 — the
/// character's owners are preserved; only the tile/entity world is built for map 71
/// (NOT the player_state reset `build_map71` does, so the character survives the build).
fn character_on_map71(jar: &Path) -> Game {
    let mut g = real_character(jar);

    // Build the real map-71 tile world + entity table over the character (no
    // player_state reset).
    let d_i8 = to_i8(&read_member(jar, "d"));
    let mut dis = ByteSource::new(d_i8);
    read_pack_header(&mut g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(&mut g, 71, &mut dis)
        .expect("read_map_section")
        .expect("map 71 present in the directory");
    g.world.tile_map = grid;
    alloc_entity_spatial_grid(&mut g);
    build_entity_table(&mut g);
    g.canvas.player_state[11] = 71; // now standing ON map 71
    g.canvas.game_state = 6;
    g
}

/// Encode a value the interpreter reads as a 3-byte operand (`i24`): the high byte,
/// then the low-16 short (hi, lo). Matches `script_rd_i24`.
fn i24(v: i32) -> [i8; 3] {
    [
        ((v >> 16) & 0xFF) as u8 as i8,
        ((v >> 8) & 0xFF) as u8 as i8,
        (v & 0xFF) as u8 as i8,
    ]
}

/// Encode a value the interpreter reads as a 2-byte operand (`short`): (hi, lo).
fn short_bytes(v: i32) -> [i8; 2] {
    [((v >> 8) & 0xFF) as u8 as i8, (v & 0xFF) as u8 as i8]
}

/// Build the campaign script. `reward` = the gold reward magnitude (opcode 64);
/// `teleport` = whether to append the map-teleport (opcode 45) to `dest_map`;
/// `quest` = whether to append the quest-start (opcode 80). With everything off the
/// script is inert (the R3 control).
fn campaign_script(reward: i32, quest: bool, teleport: bool, dest_map: i32) -> Vec<i8> {
    let mut s: Vec<i8> = Vec::new();
    // 64: reward — selector 21 (gold, w[46]), magnitude `reward` (short).
    s.push(64);
    s.push(21);
    s.extend_from_slice(&short_bytes(reward));
    if quest {
        // 80: quest idx 3, current value 2 (i24), max 8 (i24), objective id 9 (byte).
        s.push(80);
        s.push(3);
        s.extend_from_slice(&i24(2));
        s.extend_from_slice(&i24(8));
        s.push(9);
    }
    if teleport {
        // 45: dest map (short), spawn (4, 6) (bytes).
        s.push(45);
        s.extend_from_slice(&short_bytes(dest_map));
        s.push(4);
        s.push(6);
    }
    s
}

/// Arm a fresh active-script slot with `script` and run it through the TRUE dispatch.
/// A non-empty (dummy) trigger table passes the `c.L` guard; its single row is type
/// 0, so opcode 45's type-10 `dispatch_trigger` scan matches nothing (no inline run).
fn run_campaign(g: &mut Game, script: Vec<i8>) {
    g.canvas.trigger_table = vec![vec![0i32; 7]];
    let script_id = g.canvas.placement_blobs.len() as i32;
    g.canvas.placement_blobs.push(script);
    g.canvas.active_scripts[0] = vec![0i32; 20];
    g.canvas.active_scripts[0][0] = 1; // armed
    g.canvas.active_scripts[0][1] = 0; // trigger row 0
    g.canvas.active_scripts[0][2] = script_id;
    g.canvas.active_scripts[0][9] = 16; // stack base
    run_scripts(g, &VirtualClock::new(0));
}

/// THE HEADLINE — one scripted trigger advances the campaign: a reward, a quest flag,
/// and a map change, each over its one owner, on the real world.
#[test]
fn a_trigger_script_rewards_flags_a_quest_and_changes_the_map() {
    require_unzip();
    let jar = en_jar();

    let start_map = 71;
    let dest_map = 5; // a different map — the level genuinely changes

    let mut g = character_on_map71(&jar);
    let gold0 = g.canvas.player_state[46];
    assert_eq!(gold0, 50, "the real New-Game character starts with 50 gold");
    assert_eq!(
        g.canvas.quest_table[3][0] & 0xFFFF,
        0,
        "quest 3 starts with no status over the one owner"
    );
    assert!(
        !g.canvas.load_task_active,
        "the load task is idle before the teleport"
    );
    assert_eq!(g.canvas.player_state[11], start_map, "standing on map 71");

    // Run the real dispatch: reward +25 gold, start quest 3, teleport to map 5.
    run_campaign(&mut g, campaign_script(25, true, true, dest_map));

    // (1) REWARD over the one player owner.
    let gold1 = g.canvas.player_state[46];
    assert!(
        gold1 > gold0,
        "opcode 64 did not raise gold over the one owner: {gold0} -> {gold1}"
    );

    // (2) QUEST FLAG over the one quest-table owner.
    assert_eq!(
        g.canvas.quest_table[3][0] & 0xFFFF,
        1,
        "opcode 80 did not flag quest 3 active over the one owner"
    );
    assert_eq!(
        g.canvas.quest_table[3][1], 2,
        "opcode 80 did not record the quest's current value"
    );

    // (3) MAP TELEPORT — the load task is armed for a DIFFERENT map (the level
    // changes), reusing the ported load path.
    assert!(
        g.canvas.load_task_active,
        "opcode 45 did not arm the load task — the map did not change"
    );
    assert_eq!(
        g.level_load_task.map_id, dest_map,
        "opcode 45 did not set the destination map"
    );
    assert_ne!(
        g.level_load_task.map_id, start_map,
        "the teleport target must differ from the current map (a real level change)"
    );
    assert_eq!(
        g.level_load_task.spawn_x, 4,
        "spawn X configured from the script"
    );
    assert_eq!(
        g.level_load_task.spawn_y, 6,
        "spawn Y configured from the script"
    );
    assert_eq!(
        g.canvas.active_scripts[0][0], 0,
        "the script ran off the end (opcode 45 `bl`) and retired the slot"
    );

    eprintln!(
        "campaign trigger: gold {gold0}->{gold1}, quest3 status {}, map {}->{} (load_task {})",
        g.canvas.quest_table[3][0] & 0xFFFF,
        start_map,
        g.level_load_task.map_id,
        g.canvas.load_task_active,
    );

    // R3 CONTROL — the same driver over a NEUTERED script (reward 0, no quest, no
    // teleport) leaves every owner untouched, proving each effect is caused by its
    // opcode and not the harness.
    let mut c = character_on_map71(&jar);
    let cgold0 = c.canvas.player_state[46];
    run_campaign(&mut c, campaign_script(0, false, false, dest_map));
    assert_eq!(
        c.canvas.player_state[46], cgold0,
        "R3: reward magnitude 0 must leave gold unchanged"
    );
    assert_eq!(
        c.canvas.quest_table[3][0] & 0xFFFF,
        0,
        "R3: no opcode 80 must leave the quest status clear"
    );
    assert!(
        !c.canvas.load_task_active,
        "R3: no opcode 45 must leave the load task idle"
    );
    assert_eq!(
        c.level_load_task.map_id, -1,
        "R3: no opcode 45 must leave the pending map at its -1 sentinel"
    );
}

// ---------------------------------------------------------------------------
// Increment 41-A — sound (73), has-item (67), and quest-marker (75) opcodes.
// ---------------------------------------------------------------------------

const MARKER_AREA: i32 = 7; // Q  — the quest-objective destination area
const MARKER_ICON: i32 = 3; // ax — the marker icon/sprite id
const MARKER_SPAWN_X: i32 = 4; // Y  — the objective teleport spawn X
const MARKER_SPAWN_Y: i32 = 6; // aw — the objective teleport spawn Y

/// Build a script exercising the increment-41-A opcodes. `sound` plays a sound (73,
/// id 2); `has_item` appends the has-item query over inventory/instance category 0,
/// id 0 (67); `marker` appends the quest-objective marker set (75). With `marker=false`
/// the marker owners are never written — the R3 control that isolates opcode 75.
fn inc41_script(sound: bool, has_item: bool, marker: bool) -> Vec<i8> {
    let mut s: Vec<i8> = Vec::new();
    if sound {
        // 73: play sound id 2 (byte) — the id the spawn music tail also uses.
        s.push(73);
        s.push(2);
    }
    if has_item {
        // 67: has-item over inventory/instance category 0, instance id 0 (two bytes).
        s.push(67);
        s.push(0);
        s.push(0);
    }
    if marker {
        // 75: set the marker — area (byte), icon (short), spawn X/Y (bytes).
        s.push(75);
        s.push(MARKER_AREA as i8);
        s.extend_from_slice(&short_bytes(MARKER_ICON));
        s.push(MARKER_SPAWN_X as i8);
        s.push(MARKER_SPAWN_Y as i8);
    }
    s
}

/// Seed a single instance-table row so opcode 67's `resolve_instance(0, 0)` (category
/// 0 -> `placement_category_0`) resolves. The row's contents are irrelevant to the
/// has-room read for a non-stackable category; only the row's existence matters.
fn seed_category0_instance(g: &mut Game) {
    g.canvas.placement_category_0 = vec![vec![-1i32; 9]];
}

/// THE INCREMENT-41-A HEADLINE — one scripted trigger plays a sound, gates on a held
/// item, and drops a quest-objective marker, each observable over its ONE owner, run
/// through the TRUE `run_scripts`/`run_script_action` dispatch on a real New-Game
/// character.
#[test]
fn a_trigger_script_plays_a_sound_gates_an_item_and_sets_the_quest_marker() {
    require_unzip();
    let jar = en_jar();

    // Preconditions: a real New-Game character, marker owners cleared, inventory free.
    let mut g = real_character(&jar);
    seed_category0_instance(&mut g);
    assert_eq!(g.canvas.hud_action_id, -1, "Q starts at its -1 sentinel");
    assert_eq!(g.canvas.quest_marker_icon, -1, "ax starts at -1");
    assert_eq!(g.canvas.quest_marker_spawn_x, -1, "Y starts at -1");
    assert_eq!(g.canvas.quest_marker_spawn_y, -1, "aw starts at -1");
    assert_eq!(
        g.canvas.font_offset_table[30], 0,
        "text-region 10's scroll starts at 0 (c.f untouched)"
    );
    assert_eq!(
        g.canvas.inventory[0][0][4], -1,
        "the New-Game inventory category 0 is all free (col-4 == -1)"
    );

    // Run the real dispatch: play sound 2, query has-item cat0/id0, set the marker.
    run_campaign(&mut g, inc41_script(true, true, true));

    // (73) SOUND — the arm dispatched (no boundary) and the script ran off the end.
    assert_eq!(
        g.canvas.active_scripts[0][0], 0,
        "the script ran to completion (opcode 73/67/75 all dispatched, no boundary)"
    );

    // (67) HAS-ITEM — a free slot in the one inventory owner pushes 1 (room). The eval
    // stack base is slot index 16 (`active_scripts[0][9]`).
    assert_eq!(
        g.canvas.active_scripts[0][16], 1,
        "opcode 67 did not push 1 for a category with a free slot"
    );

    // (75) QUEST MARKER — each field landed over its ONE owner.
    assert_eq!(
        g.canvas.hud_action_id, MARKER_AREA,
        "opcode 75 did not set Q (dest area)"
    );
    assert_eq!(
        g.canvas.quest_marker_icon, MARKER_ICON,
        "opcode 75 did not set ax (icon)"
    );
    assert_eq!(
        g.canvas.quest_marker_spawn_x, MARKER_SPAWN_X,
        "opcode 75 did not set Y (spawn x)"
    );
    assert_eq!(
        g.canvas.quest_marker_spawn_y, MARKER_SPAWN_Y,
        "opcode 75 did not set aw (spawn y)"
    );
    // The destination area changed (-1 -> 7), so c.f(10,-2,0) reset region 10's scroll.
    assert_eq!(
        g.canvas.font_offset_table[30], -2,
        "opcode 75 did not reset region 10's scroll on a destination change"
    );
    assert_eq!(g.canvas.font_offset_table[31], 0, "region 10 scroll y");
    assert_eq!(
        g.canvas.font_offset_table[32], 0,
        "region 10 scroll counter"
    );

    eprintln!(
        "inc41 trigger: has_item push {}, marker Q/ax/Y/aw = {}/{}/{}/{}, region10 x {}",
        g.canvas.active_scripts[0][16],
        g.canvas.hud_action_id,
        g.canvas.quest_marker_icon,
        g.canvas.quest_marker_spawn_x,
        g.canvas.quest_marker_spawn_y,
        g.canvas.font_offset_table[30],
    );

    // (67) HAS-ITEM, the NO-ROOM branch — fill category 0 so every slot is occupied
    // (col-4 != -1); the same query now pushes 0 over the one owner.
    let mut full = real_character(&jar);
    seed_category0_instance(&mut full);
    for row in full.canvas.inventory[0].iter_mut() {
        row[4] = 99; // occupied
    }
    run_campaign(&mut full, inc41_script(false, true, false));
    assert_eq!(
        full.canvas.active_scripts[0][16], 0,
        "opcode 67 did not push 0 for a full category over the one inventory owner"
    );

    // R3 CONTROL — the same driver over a script WITHOUT opcode 75 (sound + has-item
    // only) leaves every marker owner at its -1 sentinel and never resets region 10's
    // scroll, proving the marker write is caused by opcode 75 and not the harness.
    let mut c = real_character(&jar);
    seed_category0_instance(&mut c);
    run_campaign(&mut c, inc41_script(true, true, false));
    assert_eq!(
        c.canvas.hud_action_id, -1,
        "R3: no opcode 75 must leave Q at -1"
    );
    assert_eq!(
        c.canvas.quest_marker_icon, -1,
        "R3: no opcode 75 must leave ax at -1"
    );
    assert_eq!(
        c.canvas.quest_marker_spawn_x, -1,
        "R3: no opcode 75 must leave Y at -1"
    );
    assert_eq!(
        c.canvas.quest_marker_spawn_y, -1,
        "R3: no opcode 75 must leave aw at -1"
    );
    assert_eq!(
        c.canvas.font_offset_table[30], 0,
        "R3: no opcode 75 must leave region 10's scroll unchanged"
    );
    // The has-item query still fires without the marker (67 is independent of 75).
    assert_eq!(
        c.canvas.active_scripts[0][16], 1,
        "R3: opcode 67 still pushes 1 for a free category without opcode 75"
    );
}
