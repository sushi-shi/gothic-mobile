//! THE SAVE/LOAD HEADLINE — a real campaign round-trips through one MIDP RMS slot
//! (Phase 3 increment 34-B). A REAL New-Game character standing on the real map 71
//! is mutated through THREE true gameplay paths — a walk (`player_move_tick`), a
//! reward (trigger opcode 64), and a quest start (trigger opcode 80) — then:
//!
//!   New Game -> mutate owners -> `save_game` (RMS) -> build a FRESH game ->
//!   copy the device RMS across -> `load_game` (same slot) -> EVERY owner the
//!   wire carries matches the saved game byte-for-byte.
//!
//! The owners on the wire (R5, `c.e`/`c.d` field order): `player_state`, the seven
//! per-level bitmasks + the two progress/kill masks, the 6x15 `inventory`, and the
//! 19-row `quest_table`. The 8-byte save timestamp is write-only (the restore
//! discards it), so it is deliberately NOT compared.
//!
//! Beyond round-trip fidelity this gate proves, on the SAME saved record:
//!   * MALFORMED REJECTION (R10) — a truncated record and a corrupt length short
//!     both make `load_game` return `false` WITHOUT panicking (never a clamp).
//!   * A REFERENCE-LAYOUT check (two-implementation flavor) — the saved record
//!     bytes equal an INDEPENDENT big-endian re-serialization of the owners.
//!   * An R3 NEGATIVE CONTROL — the round-trip comparator goes RED when any single
//!     owner is perturbed, so a serializer that dropped a field could not pass.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::campaign_save::{load_game, save_game, save_slot_exists};
use gothic_game_xlat::canvas::{
    alloc_core_arrays, init_new_game_player, load_master_data, run_scripts,
};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::world::{
    alloc_entity_spatial_grid, build_entity_table, player_move_tick, read_map_section,
    read_pack_header,
};
use gothic_game_xlat::Game;

use gothic_jvm::VirtualClock;

// --- real-content plumbing (shared shape with tests/campaign_trigger.rs) --------

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the save/load gate requires \
                 the materialized originals (run `just bootstrap`)",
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
    assert!(ok, "`unzip` is required by the save/load gate");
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

/// A real New-Game character (`alloc_core_arrays` + `init_new_game_player`) standing
/// on the real map 71 — the same construction `tests/campaign_trigger.rs` uses. The
/// character's owners survive the build; only the tile/entity world is built.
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
    alloc_core_arrays(&mut g); // c.z()
    init_new_game_player(&mut g); // c.l()

    let d_i8 = to_i8(&read_member(jar, "d"));
    let mut dis = ByteSource::new(d_i8);
    read_pack_header(&mut g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(&mut g, 71, &mut dis)
        .expect("read_map_section")
        .expect("map 71 present in the directory");
    g.world.tile_map = grid;
    alloc_entity_spatial_grid(&mut g);
    build_entity_table(&mut g);
    // The retail build_level then stocks the containers (a.b/a.p, batch 5) —
    // the pick probe indexes the built c.Q.
    gothic_game_xlat::world::build_door_stock(&mut g);
    gothic_game_xlat::world::build_container_stock(&mut g);
    g.canvas.player_state[11] = 71; // standing ON map 71
    g.canvas.game_state = 6;
    g
}

// --- the campaign owners on the save wire (c.e/c.d field order) ------------------

/// Snapshot of every owner the save record carries, in wire order. Equality of two
/// snapshots is the round-trip fidelity check the headline asserts. The timestamp
/// is excluded on purpose (the restore discards it).
#[derive(PartialEq, Clone, Debug)]
struct Owners {
    player_state: Vec<i32>,        // w:[I
    progress_mask_d: Vec<i32>,     // D:[I
    level_bitmask_n: Vec<i32>,     // n:[I
    level_bitmask_o: Vec<i32>,     // O:[I
    level_bitmask_k: Vec<i32>,     // K:[I
    enemies_killed_mask: Vec<i32>, // s:[I
    level_bitmask_t: Vec<i32>,     // t:[I
    level_bitmask_m: Vec<i32>,     // M:[I
    level_bitmask_j: Vec<i32>,     // J:[I
    level_bitmask_p: Vec<i32>,     // p:[I
    inventory: Vec<Vec<Vec<i32>>>, // a:[[[I
    quest_table: Vec<Vec<i32>>,    // s:[[I
}

fn snapshot(g: &Game) -> Owners {
    let c = &g.canvas;
    Owners {
        player_state: c.player_state.clone(),
        progress_mask_d: c.progress_mask_d.clone(),
        level_bitmask_n: c.level_bitmask_n.clone(),
        level_bitmask_o: c.level_bitmask_o.clone(),
        level_bitmask_k: c.level_bitmask_k.clone(),
        enemies_killed_mask: c.enemies_killed_mask.clone(),
        level_bitmask_t: c.level_bitmask_t.clone(),
        level_bitmask_m: c.level_bitmask_m.clone(),
        level_bitmask_j: c.level_bitmask_j.clone(),
        level_bitmask_p: c.level_bitmask_p.clone(),
        inventory: c.inventory.clone(),
        quest_table: c.quest_table.clone(),
    }
}

// --- an INDEPENDENT big-endian re-serialization (two-implementation check) -------

fn push_i32_array(out: &mut Vec<u8>, arr: &[i32]) {
    // DataOutputStream.writeShort(len): 2 bytes big-endian.
    out.push((arr.len() >> 8) as u8);
    out.push(arr.len() as u8);
    // DataOutputStream.writeInt(v): 4 bytes big-endian.
    for &v in arr {
        out.push((v >> 24) as u8);
        out.push((v >> 16) as u8);
        out.push((v >> 8) as u8);
        out.push(v as u8);
    }
}

/// Rebuild the exact save record from the owners, by hand, independent of the port —
/// the reference RMS layout: a big-endian `long` timestamp, then each `int[]` as a
/// big-endian short length + big-endian ints, in `c.e`'s field order.
fn expected_record(g: &Game, timestamp: i64) -> Vec<u8> {
    let c = &g.canvas;
    let mut out = Vec::new();
    for shift in (0..8).rev() {
        out.push((timestamp >> (shift * 8)) as u8); // writeLong
    }
    push_i32_array(&mut out, &c.player_state);
    push_i32_array(&mut out, &c.progress_mask_d);
    push_i32_array(&mut out, &c.level_bitmask_n);
    push_i32_array(&mut out, &c.level_bitmask_o);
    push_i32_array(&mut out, &c.level_bitmask_k);
    push_i32_array(&mut out, &c.enemies_killed_mask);
    push_i32_array(&mut out, &c.level_bitmask_t);
    push_i32_array(&mut out, &c.level_bitmask_m);
    push_i32_array(&mut out, &c.level_bitmask_j);
    push_i32_array(&mut out, &c.level_bitmask_p);
    for cat in &c.inventory {
        for row in cat {
            push_i32_array(&mut out, row);
        }
    }
    for row in &c.quest_table {
        push_i32_array(&mut out, row);
    }
    out
}

// --- device-RMS helpers (the record store is device storage, shared across games) --

fn slot_name(slot: i32) -> String {
    format!("RECSTR{slot}")
}

fn read_slot_record(g: &Game, slot: i32) -> Vec<i8> {
    g.shell
        .rms
        .get(&slot_name(slot))
        .expect("slot store present")
        .get_record(1)
        .expect("record 1 present")
}

/// Inject a raw record 1 into slot `slot` — models a save already sitting in device
/// storage (used to hand a fresh game a good OR a corrupted record).
fn inject_slot_record(g: &mut Game, slot: i32, bytes: &[i8]) {
    let name = slot_name(slot);
    g.shell.rms.open(&name, true).unwrap();
    let store = g.shell.rms.get_mut(&name).unwrap();
    if store.num_records() < 1 {
        store.add_record(bytes, 0, bytes.len());
    } else {
        store.set_record(1, bytes, 0, bytes.len());
    }
}

/// Drive one campaign byte-script through the TRUE dispatch (`run_scripts` / `c.L`),
/// exactly as `tests/campaign_trigger.rs` does.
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

fn short_bytes(v: i32) -> [i8; 2] {
    [((v >> 8) & 0xFF) as u8 as i8, (v & 0xFF) as u8 as i8]
}

fn i24(v: i32) -> [i8; 3] {
    [
        ((v >> 16) & 0xFF) as u8 as i8,
        ((v >> 8) & 0xFF) as u8 as i8,
        (v & 0xFF) as u8 as i8,
    ]
}

/// reward (opcode 64, +`reward` gold) then quest-start (opcode 80, quest idx 3).
fn reward_and_quest_script(reward: i32) -> Vec<i8> {
    let mut s: Vec<i8> = Vec::new();
    s.push(64);
    s.push(21); // selector 21 = gold (w[46])
    s.extend_from_slice(&short_bytes(reward));
    s.push(80);
    s.push(3); // quest idx 3
    s.extend_from_slice(&i24(2)); // current value
    s.extend_from_slice(&i24(8)); // max
    s.push(9); // objective id
    s
}

/// The interior tile the walk starts from — map 71 is 6x6 and its (0,0) corner
/// spawn is walled, so the character is placed on a walkable interior tile first.
const WALK_START: i32 = 3 << 12;

/// Mutate a New-Game character through three true paths: WALK, REWARD, QUEST.
fn mutate_a_campaign(g: &mut Game) {
    // WALK — step the player east through the TRUE movement tick. The corner spawn
    // is walled, so start from a walkable interior tile; several ticks accumulate a
    // real position change over the one `player_state` owner (also facing + speed).
    g.canvas.player_state[4] = WALK_START;
    g.canvas.player_state[5] = WALK_START;
    for _ in 0..12 {
        g.canvas.move_intent_right = true;
        player_move_tick(g, &VirtualClock::new(0));
        g.canvas.move_intent_right = false;
    }
    // REWARD (opcode 64) + QUEST (opcode 80) through the real trigger dispatch.
    run_campaign(g, reward_and_quest_script(25));
}

// --- THE HEADLINE ----------------------------------------------------------------

#[test]
fn a_real_campaign_round_trips_through_an_rms_slot() {
    require_unzip();
    let jar = en_jar();
    let slot = 2; // a manual slot (slot 3 is the autosave)

    // New Game -> mutate several owners through the true paths.
    let mut g = character_on_map71(&jar);
    let gold0 = g.canvas.player_state[46];
    let pos0 = g.canvas.player_state[4];
    assert_eq!(gold0, 50, "the real New-Game character starts with 50 gold");
    assert_eq!(g.canvas.player_state[11], 71, "standing on map 71");

    mutate_a_campaign(&mut g);

    // The mutations really landed (so the round-trip is meaningful).
    assert!(
        g.canvas.player_state[46] > gold0,
        "reward opcode 64 must raise gold: {gold0} -> {}",
        g.canvas.player_state[46]
    );
    assert!(
        g.canvas.player_state[4] > WALK_START,
        "the walk must move the player EAST over the one player_state owner: {} !> {WALK_START}",
        g.canvas.player_state[4]
    );
    assert_eq!(
        g.canvas.player_state[30], 1,
        "the walk faces the player east (w[30] = 1)"
    );
    assert_eq!(
        g.canvas.quest_table[3][0] & 0xFFFF,
        1,
        "quest opcode 80 must flag quest 3 active over the one quest_table owner"
    );

    let saved = snapshot(&g);

    // SAVE to the RMS slot.
    assert!(
        save_game(&mut g, slot, &VirtualClock::new(0x0011_2233_4455_6677)),
        "save_game must commit"
    );
    assert!(save_slot_exists(&mut g, slot), "the slot store now exists");

    // REFERENCE-LAYOUT (two-implementation): the saved record equals an independent
    // big-endian re-serialization of the owners (timestamp = the long just written).
    let record = read_slot_record(&g, slot);
    let record_u8: Vec<u8> = record.iter().map(|&b| b as u8).collect();
    let expected = expected_record(&g, g.canvas.save_time_slot2);
    assert_eq!(
        record_u8, expected,
        "the saved RMS bytes must match the reference big-endian layout"
    );

    // Build a FRESH game from the SAME real build, hand it the device RMS, LOAD.
    let mut h = character_on_map71(&jar);
    assert_ne!(
        snapshot(&h),
        saved,
        "sanity: a fresh New-Game character must differ from the mutated save"
    );
    h.shell.rms = g.shell.rms.clone(); // the device's record store persists across games
    assert!(load_game(&mut h, slot), "load_game must restore the slot");

    // EVERY owner matches the saved game byte-for-byte.
    let loaded = snapshot(&h);
    assert_eq!(
        loaded, saved,
        "every save-wire owner must round-trip through RMS byte-for-byte"
    );
    // Spot the individually-mutated owners for a legible failure.
    assert_eq!(h.canvas.player_state[46], g.canvas.player_state[46], "gold");
    assert_eq!(
        h.canvas.player_state[4], g.canvas.player_state[4],
        "position"
    );
    assert_eq!(h.canvas.player_state[11], 71, "current map");
    assert_eq!(
        h.canvas.quest_table[3], g.canvas.quest_table[3],
        "quest row"
    );

    // R3 NEGATIVE CONTROL — the round-trip comparator is not vacuous: perturbing any
    // single owner (as a dropped-field serializer would leave it) turns the match
    // RED. Each perturbation is on a throwaway clone; the real `h`/tree are untouched.
    let perturb = |label: &str, corrupt: &dyn Fn(&mut Owners)| {
        let mut p = loaded.clone();
        corrupt(&mut p);
        assert_ne!(
            p, saved,
            "R3: the round-trip gate must go RED when {label} is dropped/perturbed"
        );
    };
    perturb("player_state", &|o| o.player_state[4] ^= 1);
    perturb("a per-level bitmask", &|o| o.level_bitmask_n = vec![]);
    perturb("inventory", &|o| o.inventory[0][0].push(123));
    perturb("quest_table", &|o| o.quest_table[3][0] ^= 0x40);

    eprintln!(
        "save/load: gold {gold0}->{}, pos {pos0}->{}, quest3 {}, record {} bytes round-tripped",
        g.canvas.player_state[46],
        g.canvas.player_state[4],
        g.canvas.quest_table[3][0] & 0xFFFF,
        record.len(),
    );
}

// --- MALFORMED REJECTION (R10) ---------------------------------------------------

#[test]
fn a_truncated_record_is_rejected_without_panicking() {
    require_unzip();
    let jar = en_jar();
    let slot = 2;

    // Produce one good record.
    let mut g = character_on_map71(&jar);
    mutate_a_campaign(&mut g);
    assert!(save_game(&mut g, slot, &VirtualClock::new(1)));
    let good = read_slot_record(&g, slot);
    assert!(good.len() > 40, "a real record is substantial");

    // (a) TRUNCATION: drop the tail so a later `read_int_array` hits EOF mid-stream.
    let mut truncated = good.clone();
    truncated.truncate(good.len() - 20);
    let mut h = character_on_map71(&jar);
    inject_slot_record(&mut h, slot, &truncated);
    assert!(
        !load_game(&mut h, slot),
        "a truncated record must be REJECTED (return false), never coerced (R10)"
    );

    // (b) CORRUPT LENGTH: flip the first int[]'s length short to a huge value so the
    // reader runs off the end. Bytes [8],[9] are that short (after the 8-byte long).
    let mut corrupt = good.clone();
    corrupt[8] = 0x7F;
    corrupt[9] = -1; // 0x7FFF = 32767 elements — far past the buffer
    let mut h2 = character_on_map71(&jar);
    inject_slot_record(&mut h2, slot, &corrupt);
    assert!(
        !load_game(&mut h2, slot),
        "a corrupt length must be REJECTED cleanly, never panic (R10)"
    );

    // (c) MISSING SLOT: loading a slot that was never written returns false (the
    // `c.o(slot)` guard), no panic.
    let mut h3 = character_on_map71(&jar);
    assert!(
        !save_slot_exists(&mut h3, 5),
        "slot 5 was never written in this fresh game"
    );
    assert!(
        !load_game(&mut h3, 5),
        "loading an absent slot must return false"
    );
}

// --- CROSSWALK REGRESSIONS (AST-crosswalk findings G-1/G-2) ----------------------

/// `c.e:(I)Z` is one whole-body `try { … } catch (Exception) { return false; }`:
/// EVERY array access inside it — the `w[11]` spawn-marker iaload, the
/// `a[i3][i4]` inventory aaloads, the `s[i5]` quest aaloads — throws into that
/// catch on a short table, and the method returns `false`. A short table is
/// reachable through `load_game`, which restores whatever lengths the record
/// carries (no clamp, R10). The transliteration must refuse exactly the same
/// way — returning `false` — never panic (findings G-1/G-2 in
/// docs/CROSSWALK_FINDINGS.md).
#[test]
fn save_on_short_tables_is_rejected_without_panicking() {
    require_unzip();
    let jar = en_jar();
    let slot = 1;

    // (a) short player_state — the `w[11]` iaload (G-1).
    let mut g = character_on_map71(&jar);
    g.canvas.player_state.truncate(11);
    assert!(
        !save_game(&mut g, slot, &VirtualClock::new(1)),
        "a short player_state must make save_game return false, as Java's catch does"
    );
    assert!(
        !save_slot_exists(&mut g, slot),
        "the refused save must never have reached flush_save_buffer"
    );

    // (b) short inventory — the `a[i3][i4]` aaload (G-2).
    let mut g = character_on_map71(&jar);
    g.canvas.inventory.truncate(3);
    assert!(
        !save_game(&mut g, slot, &VirtualClock::new(1)),
        "a short inventory must make save_game return false, as Java's catch does"
    );

    // (c) short quest table — the `s[i5]` aaload (G-2).
    let mut g = character_on_map71(&jar);
    g.canvas.quest_table.truncate(10);
    assert!(
        !save_game(&mut g, slot, &VirtualClock::new(1)),
        "a short quest_table must make save_game return false, as Java's catch does"
    );
}
