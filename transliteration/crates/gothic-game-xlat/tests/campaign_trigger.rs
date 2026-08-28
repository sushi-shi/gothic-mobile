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

/// A real character (`alloc_core_arrays` + `init_new_game_player`) standing on the
/// real map 71 — the character's owners (player_state, quest_table, inventory) are
/// preserved; only the tile/entity world is built for map 71 (NOT the player_state
/// reset `build_map71` does, so the character survives the build).
fn character_on_map71(jar: &Path) -> Game {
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
    // A real New-Game character: the player record, the six-category inventory, the
    // quest table (19x4), and the starting stats (HP 50/50, gold 50, w[11] = 13).
    alloc_core_arrays(&mut g); // c.z()
    init_new_game_player(&mut g); // c.l()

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
