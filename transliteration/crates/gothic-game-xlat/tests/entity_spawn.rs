//! THE ENTITY SPAWN / DESPAWN / MOVE HEADLINE — a real trigger byte-script makes an
//! entity APPEAR, DISAPPEAR, and MOVE over a REAL world (increment 37-B). Scripts run
//! through the TRUE dispatch (`run_scripts` / `c.L` → `run_script_action` / `c.g`) on
//! the real map-71 build produce the entity-sim effects over the ONE owning instance
//! tables (R4):
//!
//!   1. SPAWN (opcode 39) — a resolved instance (`c.b:(II)[I`) is un-hidden and
//!      LINKED into the world (`a.a:([I)V` = `link_entity`): its `0x2` linked flag
//!      sets, its `0x10000` hidden flag clears, and it re-enters its tile's spatial
//!      grid list. GATED by the story-progress mask: a set kill-mask bit
//!      (`enemies_killed_mask[w11]`) SUPPRESSES the spawn (the entity stays out of the
//!      world) — the mask read is load-bearing (R3).
//!   2. DESPAWN (opcode 40) — the same instance is HIDDEN (`0x10000`) and UNLINKED
//!      (`a.b:([I)V` = `unlink_entity`): the `0x2` flag clears and it leaves the grid.
//!   3. MOVE (opcode 42, the live `c.S != null` on-map path) — a pending waypoint
//!      ORDER over `npc_entities[n]` (`q[n]`): the col-22 double-resolution target
//!      tile and the col-13 `0x10000` move-order bit.
//!
//! Every effect is proven caused by its opcode: the spawn's story-mask control leaves
//! the entity unlinked, and the move's operands are echoed exactly into the one owner.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{
    alloc_core_arrays, init_new_game_player, load_master_data, run_scripts,
};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::game::{EntityRef, EntitySource};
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
                "could not locate `_originals/` above {} — the entity-spawn gate \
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
    assert!(ok, "`unzip` is required by the entity-spawn gate");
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

/// A real New-Game character standing on the real map 71 — the real definition
/// tables (so `entity_descriptor` resolves) and the map-count-sized story masks are
/// built. (Same harness as `campaign_trigger.rs`.)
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
    g.canvas.player_state[11] = 71; // standing ON map 71 (the story-mask area index)
    g.canvas.game_state = 6;
    g
}

/// Install a single controlled creature as `npc_entities[0]` (category 6) over the
/// real world, HIDDEN and NOT yet linked, at a mid-map tile. It carries a real def
/// slot (`row[11] = 0`, `npc_defs[0]`) so `entity_descriptor` is non-null (the
/// story-mask gate is active) and def col 27 = 6 marks it a hostile counted enemy
/// (so `c.j` is true and the spawn/despawn SOUND tail is skipped — no channel state
/// dependence). `col2` low/high = 0, so its running index and story-mask bit index are
/// both 0. Returns the mid-map tile it occupies.
fn install_hidden_creature(g: &mut Game) -> (i32, i32) {
    let dim0 = g.world.dim0;
    let dim1 = g.world.dim1;
    assert!(dim0 >= 4 && dim1 >= 4, "map 71 is large enough for a tile");
    let tx = dim0 / 2;
    let ty = dim1 / 2;

    // A fresh empty spatial grid (dim1 rows, dim0 cols) so the lone creature's link /
    // unlink is unambiguous.
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![EntityRef {
        src: EntitySource::Npc,
        row: 0,
    }];
    g.canvas.tile_render = Vec::new(); // c.S == null: link/unlink skip occupancy stamping

    let mut def = vec![0i32; 30];
    def[27] = 6; // creature def type 6 ⇒ c.j true (hostile, counted) ⇒ sound tail skipped
    def[2] = (-256i16 as i32 & 0xFFFF) | ((-256i16 as i32) << 16); // bbox origin (occupancy no-op here)
    def[3] = (256 & 0xFFFF) | (256 << 16);
    g.canvas.npc_defs = vec![def];

    let mut row = vec![0i32; 32];
    row[3] = 8 | 0x20 | 0x10000; // movable | npc-def-linked | HIDDEN, and NOT linked (0x2 clear)
    row[2] = 0; // col2 low = running index 0; col2 high = story-mask bit index 0
    row[11] = 0; // npc_defs[0]
    row[0] = (tx & 0xFFFF) | ((ty & 0xFFFF) << 16); // packed tile the link reads
    row[4] = tx * 4096 + 2048;
    row[5] = ty * 4096 + 2048;
    row[1] = -1;
    row[12] = (100 & 0xFFFF) | (100 << 16); // alive
    g.canvas.npc_entities = vec![row];
    (tx, ty)
}

/// Arm a fresh active-script slot with `script` and run it through the TRUE dispatch.
/// A non-empty (dummy, type-0) trigger table passes the `c.L` guard.
fn run_one(g: &mut Game, script: Vec<i8>) {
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

/// THE HEADLINE — a scripted trigger spawns, then despawns, a real entity over the
/// real world, and proves the story-progress mask gates the spawn.
#[test]
fn a_trigger_script_spawns_despawns_and_gates_an_entity_over_the_real_world() {
    require_unzip();
    let jar = en_jar();

    // --- SPAWN then DESPAWN over the one instance table ---
    let mut g = character_on_map71(&jar);
    let (tx, ty) = install_hidden_creature(&mut g);

    // Precondition: hidden and NOT in the world.
    assert_eq!(
        g.canvas.npc_entities[0][3] & 2,
        0,
        "the creature starts UNLINKED (out of the world)"
    );
    assert_ne!(
        g.canvas.npc_entities[0][3] & 0x10000,
        0,
        "the creature starts HIDDEN"
    );
    assert_eq!(
        g.world.entity_spatial_grid[ty as usize][tx as usize], -1,
        "its tile's spatial-grid slot is empty before the spawn"
    );

    // SPAWN — opcode 39 (category 6, id 0).
    run_one(&mut g, vec![39, 6, 0]);
    assert_ne!(
        g.canvas.npc_entities[0][3] & 2,
        0,
        "opcode 39 did not LINK the entity into the world (it did not appear)"
    );
    assert_eq!(
        g.canvas.npc_entities[0][3] & 0x10000,
        0,
        "opcode 39 did not clear the HIDDEN flag"
    );
    assert_eq!(
        g.world.entity_spatial_grid[ty as usize][tx as usize], 0,
        "the spawned entity did not enter its tile's spatial-grid list"
    );

    // DESPAWN — opcode 40 (same instance).
    run_one(&mut g, vec![40, 6, 0]);
    assert_eq!(
        g.canvas.npc_entities[0][3] & 2,
        0,
        "opcode 40 did not UNLINK the entity (it did not disappear)"
    );
    assert_ne!(
        g.canvas.npc_entities[0][3] & 0x10000,
        0,
        "opcode 40 did not set the HIDDEN flag"
    );
    assert_eq!(
        g.world.entity_spatial_grid[ty as usize][tx as usize], -1,
        "the despawned entity did not leave its tile's spatial-grid list"
    );

    // --- R3 story-mask gate: a set kill-mask bit SUPPRESSES the spawn ---
    let mut c = character_on_map71(&jar);
    let (ctx, cty) = install_hidden_creature(&mut c);
    // The creature carries the 0x20 flag ⇒ its story gate is `enemies_killed_mask`
    // (`c.s`), area = w[11] = 71, bit index = col2-high = 0. Mark it already killed.
    c.canvas.enemies_killed_mask[71] |= 1; // bit 0
    run_one(&mut c, vec![39, 6, 0]);
    assert_eq!(
        c.canvas.npc_entities[0][3] & 2,
        0,
        "R3: a set enemies_killed_mask bit must SUPPRESS the spawn (stay unlinked)"
    );
    assert_eq!(
        c.world.entity_spatial_grid[cty as usize][ctx as usize], -1,
        "R3: the suppressed entity must not enter the world"
    );
    // Prove the suppression is the mask's doing: with the bit CLEAR the same script
    // spawns (already shown above), so the mask read is load-bearing.

    eprintln!(
        "entity spawn/despawn: linked-flag cycled 0→set→clear over the one owner; \
         story-mask suppression held the entity out of the world"
    );
}

/// MOVE — opcode 42's live on-map path (`c.S != null`) sets the pending-waypoint order
/// over the ONE `npc_entities` owner, and opcode 74 (the `case 74:` → `case 42:`
/// fall-through) additionally stamps its own col-13/col-20 order bits.
#[test]
fn a_trigger_script_moves_an_entity_over_the_one_owner() {
    require_unzip();
    let jar = en_jar();

    // Opcode 42 (n = npc 0, target tile (3, 4)) over an on-map world (S != null).
    let mut g = character_on_map71(&jar);
    g.canvas.npc_entities = vec![vec![0i32; 32]];
    g.canvas.tile_render = vec![0i32; 1]; // c.S != null ⇒ the live waypoint-order path
    run_one(&mut g, vec![42, 0, 3, 4]);
    let want22 = ((3 * 2) & 0xFFFF) | (((4 * 2) & 0xFFFF) << 16); // packed (n5*2, n6*2)
    assert_eq!(
        g.canvas.npc_entities[0][22], want22,
        "opcode 42 did not write the double-resolution target tile to col 22"
    );
    assert_ne!(
        g.canvas.npc_entities[0][13] & 0x10000,
        0,
        "opcode 42 did not set the col-13 move-order bit"
    );

    // Opcode 74 runs its own block THEN falls through into opcode 42's body.
    let mut g2 = character_on_map71(&jar);
    g2.canvas.npc_entities = vec![vec![0i32; 32]];
    g2.canvas.tile_render = vec![0i32; 1];
    run_one(&mut g2, vec![74, 0, 3, 4]);
    assert_ne!(
        g2.canvas.npc_entities[0][13] & 0x20000,
        0,
        "opcode 74 did not set its own col-13 0x20000 order bit"
    );
    assert_eq!(
        g2.canvas.npc_entities[0][20] & 0xFFFF,
        0xFFFF,
        "opcode 74 did not clear the col-20 low short to -1"
    );
    assert_ne!(
        g2.canvas.npc_entities[0][13] & 0x10000,
        0,
        "opcode 74 did not FALL THROUGH into opcode 42 (col-13 move-order bit unset)"
    );
    assert_eq!(
        g2.canvas.npc_entities[0][22], want22,
        "opcode 74's case-42 fall-through did not write the col-22 target tile"
    );
}

/// CULL — opcode 47 consumes a type-5 "door" entity over the REAL world: it flags the
/// instance consumed (`col3 |= 0x8000`), records the door + its neighbour bit in the
/// area door-consumed mask (`a.b`/`a.a` over `level_bitmask_n[w11]`), marks the entity
/// anim-dirty (`c.a([IZ)V`), raises the world redraw flag (`c.n`), and recomputes the
/// region under the player tile (`c.c(II)` → the ported `pick_object_at_tile` sweep,
/// which finds nothing in the empty neighbourhood and returns cleanly). Retires the
/// last entity-opcode boundary (increment 38-B).
#[test]
fn a_trigger_script_culls_a_consumable_door_over_the_real_world() {
    require_unzip();
    let jar = en_jar();

    let mut g = character_on_map71(&jar);
    let dim0 = g.world.dim0;
    let dim1 = g.world.dim1;
    assert!(dim0 >= 4 && dim1 >= 4, "map 71 is large enough for a tile");

    // An EMPTY spatial grid so `recompute_region`'s 3×3 sweep around the player finds
    // nothing (every `pick_object_at_tile` returns None ⇒ the region clears and c.c
    // returns without reaching any def-table branch).
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![EntityRef {
        src: EntitySource::Npc,
        row: 0,
    }];
    g.canvas.tile_render = Vec::new(); // c.S == null ⇒ register_in_occupancy_grid no-op

    // The player stands on a mid-map tile (its 3×3 neighbourhood is in bounds).
    let ptx = dim0 / 2;
    let pty = dim1 / 2;
    g.canvas.player_state[0] = (ptx & 0xFFFF) | ((pty & 0xFFFF) << 16); // w[0]
    g.canvas.player_state[30] = 0; // facing (any)

    // The culled instance (category 6, id 0): the door flag `0x1000` set, col-8 low
    // byte == 5 (the type-5 guard), and the door-mask index (col-8 byte 1) == 2.
    let mut row = vec![0i32; 32];
    row[3] = 0x1000; // door flag
    row[8] = 5 | (2 << 8); // low byte 5 (guard), mask index by = 2
    g.canvas.npc_entities = vec![row];

    // Precondition: not consumed; the area door-mask bits are clear.
    assert_eq!(
        g.canvas.npc_entities[0][3] & 0x8000,
        0,
        "the door starts un-consumed"
    );
    assert_eq!(
        g.canvas.level_bitmask_n[71] & 0xF,
        0,
        "the area door-mask bits start clear"
    );
    assert!(!g.canvas.world_flag_n, "the redraw flag starts clear");

    // CULL — opcode 47 (category 6, id 0), through the TRUE dispatch.
    run_one(&mut g, vec![47, 6, 0]);

    assert_ne!(
        g.canvas.npc_entities[0][3] & 0x8000,
        0,
        "opcode 47 did not FLAG the entity consumed (col3 0x8000)"
    );
    assert_ne!(
        g.canvas.npc_entities[0][10] & 0x10000,
        0,
        "opcode 47 did not mark the entity anim-dirty (col10 0x10000)"
    );
    assert_eq!(
        g.canvas.level_bitmask_n[71] & 0xF,
        0xC,
        "opcode 47 did not record door bits 2 AND 3 in the area door-consumed mask"
    );
    assert!(
        g.canvas.world_flag_n,
        "opcode 47 did not raise the world redraw flag (c.n)"
    );

    eprintln!(
        "entity cull: type-5 door consumed (col3 0x8000), door-mask bits 2/3 set over \
         the one owner, anim-dirty + redraw flagged; the region recompute swept clean"
    );
}

/// PATROL COMMIT — opcode 43 repositions a live `0x20` creature and, via the ported
/// `m81b` (`commit_patrol_path`), stamps its POPULATED `f123b` patrol path into the
/// `c.S` occupancy grid: every footprint cell the creature occupies gets the patrol
/// marker (high 16 bits → `0xFFFF`). Retires `reposition_npc`'s live-creature tail
/// (increment 38-B).
#[test]
fn a_trigger_script_repositions_a_creature_and_commits_its_patrol_path() {
    require_unzip();
    let jar = en_jar();
    let mut g = character_on_map71(&jar);
    let dim0 = g.world.dim0;
    let dim1 = g.world.dim1;

    // A c.S occupancy grid allocated to the real map dims, initially clear.
    g.canvas.tile_render = vec![0i32; (dim0 * 2) as usize * (dim1 * 2) as usize * 3];
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![EntityRef {
        src: EntitySource::Npc,
        row: 0,
    }];

    // A live `0x20` creature (UNLINKED, so the reposition relink does not disturb the
    // occupancy) with a def bbox spanning a 2x1 footprint and a POPULATED f123b patrol
    // path — one waypoint at the destination tile (3, 4).
    g.canvas.npc_defs = vec![vec![0, 0, 0, 0x800, 0]]; // col2 origin 0, col3 far 0x800
    let mut row = vec![0i32; 32];
    row[3] = 0x20; // movable creature, UNLINKED (no 0x2)
    row[11] = 0; // npc_defs[0]
    row[2] = 0; // col2 high (>>16) = 0 ⇒ m81b(i0 = 0)
    row[12] = (100 & 0xFFFF) | (100 << 16); // alive
    g.canvas.npc_entities = vec![row];
    g.canvas.creature_aux = vec![vec![3 | (4 << 16)]]; // f123b[0] = one waypoint (x=3, y=4)

    // The 2x1 footprint at waypoint (3, 4) covers (i7=4, i8=3) and (i7=4, i8=4).
    let occ_index = |i7: i32, i8: i32| (i7 * dim0 * 2 * 3 + i8 * 3 + 2) as usize;
    let own_a = occ_index(4, 3);
    let own_b = occ_index(4, 4);
    let control = occ_index(4, 5); // OUTSIDE the footprint
                                   // The cells start at 0 (occupant high byte 0 == i0 == 0), so m81b will stamp them.

    // REPOSITION — opcode 43 (npc 0 → tile (3, 4)), through the TRUE dispatch.
    run_one(&mut g, vec![43, 0, 3, 4]);

    // The observable reposition landed.
    assert_eq!(
        g.canvas.npc_entities[0][0],
        (3 & 0xFFFF) | (4 << 16),
        "opcode 43 did not pack the destination tile into col 0"
    );
    // m81b committed the patrol path: the footprint cells carry the patrol marker.
    assert_eq!(
        g.canvas.tile_render[own_a], 0xFFFF_0000u32 as i32,
        "m81b did not stamp the first footprint cell with the patrol marker"
    );
    assert_eq!(
        g.canvas.tile_render[own_b], 0xFFFF_0000u32 as i32,
        "m81b did not stamp the second footprint cell with the patrol marker"
    );
    assert_eq!(
        g.canvas.tile_render[control], 0,
        "m81b must not stamp cells outside the creature's footprint"
    );

    eprintln!(
        "patrol commit: a repositioned live creature's populated f123b path was stamped \
         into the occupancy grid (footprint cells marked 0xFFFF, control cell clear)"
    );
}

/// The opcode-47 GUARD is load-bearing: an instance that is NOT a type-5 door
/// (col-8 low byte != 5, or the `0x1000` flag clear) is left untouched — opcode 47
/// does nothing. Proves the consume is gated, not unconditional.
#[test]
fn opcode_47_leaves_a_non_type5_entity_untouched() {
    require_unzip();
    let jar = en_jar();
    let mut g = character_on_map71(&jar);
    let dim0 = g.world.dim0;
    let dim1 = g.world.dim1;
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![EntityRef {
        src: EntitySource::Npc,
        row: 0,
    }];
    g.canvas.tile_render = Vec::new();
    g.canvas.player_state[0] = ((dim0 / 2) & 0xFFFF) | (((dim1 / 2) & 0xFFFF) << 16);

    // Door flag set but col-8 low byte == 4 (NOT 5) ⇒ the guard fails.
    let mut row = vec![0i32; 32];
    row[3] = 0x1000;
    row[8] = 4 | (2 << 8);
    g.canvas.npc_entities = vec![row];

    run_one(&mut g, vec![47, 6, 0]);

    assert_eq!(
        g.canvas.npc_entities[0][3] & 0x8000,
        0,
        "opcode 47 must NOT consume an entity whose col-8 low byte != 5"
    );
    assert_eq!(
        g.canvas.level_bitmask_n[71] & 0xF,
        0,
        "opcode 47 must NOT touch the door mask when the guard fails"
    );
    assert!(
        !g.canvas.world_flag_n,
        "opcode 47 must NOT raise the redraw flag when the guard fails"
    );
}
