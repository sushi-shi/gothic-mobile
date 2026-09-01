//! Level-build oracle — WHOLE-BODY byte-exact placement decode over the real `d`.
//!
//! Increment 9 retires D16: `read_placement_tables` (`a.b`) now wires all ten
//! per-map sub-parsers in the fixed stream order `f, g, a(DIS), a(DIS,0),
//! a(DIS,1), h, a(DIS,2), n, k, j` (creatures, objects, items, category 0/1,
//! exits, category 2, markers, triggers, blobs), and `read_map_section` calls it
//! immediately after the tile table — exactly as a real level load does.
//!
//! The independent reversed parser [`gothic_formats::dpack`] frames each map body
//! and decodes the tile table, and exposes the ten placement tables only as raw
//! [`MapSection::placement_bytes`]. That framing is the cross-check: the placement
//! slice's absolute offset in `d` (plus its length) is the byte-exact map-body EOF
//! the transliteration must land on. So this test asserts, for every sampled map:
//!
//! * **Tile grid** — the transliteration's decoded grid equals dpack's, cell for
//!   cell (shared with the `dpack_oracle`).
//! * **Whole-body byte-exact** — after `read_map_section` (its wired
//!   `read_placement_tables`), the stream cursor lands EXACTLY on the section
//!   boundary dpack reports (`dis.pos == placement_start + placement.len()`). A
//!   framing bug in ANY of the ten sub-parsers — one byte over or under for one
//!   record — would land the cursor off that boundary. This is the strongest
//!   cross-check yet: the entire placement body consumed to the last byte.
//! * **Structural validity** — every decoded creature's def index (col 11) is a
//!   valid `npc_defs` row.
//!
//! The exit parser reads `sprite_meta` (`c.f175b`), populated at boot from the
//! `/a` master-data pack, so this test loads `/a` first — the real boot order.
//!
//! If `_originals/` (or `unzip`) is missing the test FAILS loudly — it never skips
//! (R3/GATES).

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_formats::dpack::{DPack, MapId};
use gothic_game_xlat::canvas::{alloc_core_arrays, load_master_data, set_state};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::game::{EntityRef, EntitySource};
use gothic_game_xlat::input::{key_pressed, process_input_actions, process_key_edges};
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::level_load_task::{configure_map_load, run};
use gothic_game_xlat::model::{
    advance_model_anim, init_model_entity, render_model, set_anim_entity,
};
use gothic_game_xlat::npc::{init_entities_after_load, update_npcs};
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::shell_sound::init_audio;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame_default};
use gothic_game_xlat::world::{
    alloc_entity_spatial_grid, build_entity_table, player_move_tick, read_map_section,
    read_pack_header,
};
use gothic_game_xlat::world_paint::render_frame;
use gothic_game_xlat::Game;
use gothic_jvm::VirtualClock;
use gothic_me::graphics::Graphics;
use gothic_me::Image;

/// Maps sampled across the directory (first, second, middle, last).
const SAMPLE_MAPS: [u16; 4] = [0, 1, 71, 143];

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the level-build oracle \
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
    assert!(ok, "`unzip` is required by the level-build oracle");
}

fn read_member(jar: &Path, member: &str) -> Vec<u8> {
    let out = Command::new("unzip")
        .arg("-p")
        .arg(jar)
        .arg(member)
        .output()
        .expect("run unzip -p");
    assert!(
        out.status.success(),
        "unzip -p {member} failed for {}",
        jar.display()
    );
    out.stdout
}

fn en_jar() -> PathBuf {
    let jar = originals_dir().join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(jar.is_file(), "missing baseline EN jar {}", jar.display());
    jar
}

fn d_pack_bytes() -> Vec<u8> {
    let bytes = read_member(&en_jar(), "d");
    assert!(
        bytes.len() > 90_000,
        "the `d` member is suspiciously small ({} bytes)",
        bytes.len()
    );
    bytes
}

fn a_pack_bytes() -> Vec<u8> {
    let bytes = read_member(&en_jar(), "a");
    assert!(
        bytes.len() > 4_000,
        "the `a` master-data member is suspiciously small ({} bytes)",
        bytes.len()
    );
    bytes
}

fn to_i8(bytes: &[u8]) -> Vec<i8> {
    bytes.iter().map(|&b| b as i8).collect()
}

fn fresh_game() -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    g.canvas.player_state = vec![0i32; 55];
    // Boot-state sprite request table (init_sprite_atlas allocates it at boot,
    // long before any map load): the now-real load_flagged_sprites pass
    // (c.a(true,50,75)) walks it during the build.
    g.canvas.sprite_load_flags = vec![0i32; 273];
    // The quickslot layout (c.R at progress 79, batch 6) reads the 126/150 HUD
    // sprite regions and font_metrics[1] — resident on the real boot (the atlas
    // + font build); this harness skips /i, so seed empty stand-ins.
    g.canvas.sprite_regions = vec![None; 273];
    g.canvas.sprite_regions[126] = Some(vec![0i16; 7]);
    g.canvas.sprite_regions[150] = Some(vec![0i16; 7]);
    if g.canvas.font_metrics.len() < 3 {
        g.canvas.font_metrics = vec![0i32; 3];
    }
    // fonts[2] is the banner font build_particles (c.m) measures with; the real
    // boot font build (HG.m2a) populates the three slots before any map load.
    g.canvas.fonts = vec![Some(gothic_me::Font::get_default_font()); 3];
    g
}

/// Load the `/a` master-data pack so `sprite_meta` (`c.f175b`) is populated — the
/// exit parser (`a.h`) reads it. Mirrors the real boot: `load_master_data` runs
/// long before any map load.
fn load_a_pack(g: &mut Game, a_i8: &[i8]) {
    g.shell.resources.insert("/a".to_string(), a_i8.to_vec());
    let failed = load_master_data(g);
    assert!(
        !failed,
        "load_master_data over the real `/a` reported failure"
    );
    assert!(
        !g.canvas.sprite_meta.is_empty(),
        "sprite_meta empty after loading the real `/a`"
    );
}

/// The absolute byte offset of `sub` within `whole` (both slices of the same
/// backing buffer) — dpack's independent frame of where the placement body ends.
fn offset_in(whole: &[u8], sub: &[u8]) -> usize {
    sub.as_ptr() as usize - whole.as_ptr() as usize
}

#[test]
fn level_build_consumes_the_whole_placement_body_to_eof() {
    require_unzip();
    let d_bytes = d_pack_bytes();
    let a_i8 = to_i8(&a_pack_bytes());
    let d_i8 = to_i8(&d_bytes);
    let pack = DPack::parse(&d_bytes).expect("gothic_formats::dpack rejected the real `d`");

    let mut total_records = 0usize;
    for &k in &SAMPLE_MAPS {
        let section = pack
            .map(MapId(k))
            .unwrap_or_else(|| panic!("dpack: map {k} out of range"));
        let dpack_tiles = section
            .tile_table()
            .unwrap_or_else(|e| panic!("dpack: map {k} tile table: {e}"));
        let placement = section
            .placement_bytes()
            .unwrap_or_else(|e| panic!("dpack: map {k} placement bytes: {e}"));

        // dpack frames the section independently; the placement slice's absolute
        // offset in `d` is the byte-exact EOF the transliteration must land on.
        let placement_end = offset_in(&d_bytes, placement) + placement.len();

        let mut g = fresh_game();
        load_a_pack(&mut g, &a_i8);
        // load_map sets c.w[11] = map before read_map_section (its tile reader picks
        // the tile size from it; the placement parsers index the per-level bitmasks).
        g.canvas.player_state[11] = k as i32;

        let mut dis = ByteSource::new(d_i8.clone());
        read_pack_header(&mut g, &mut dis).expect("read_pack_header over the real `d`");
        let grid = read_map_section(&mut g, k as i32, &mut dis)
            .expect("read_map_section")
            .unwrap_or_else(|| panic!("map {k} present in the directory"));

        // (1) Tile grid agrees with dpack, cell for cell (map-body framing).
        assert_eq!(
            grid.as_slice(),
            dpack_tiles.cells(),
            "map {k}: transliteration tile grid differs from dpack"
        );

        // (2) WHOLE-BODY byte-exact: read_map_section's wired read_placement_tables
        // consumed the ENTIRE placement body — the cursor lands exactly on the
        // section boundary dpack reports.
        assert_eq!(
            dis.pos,
            placement_end,
            "map {k}: placement decode ended at {} but the map-body EOF is {} \
             (delta {}) — a sub-parser mis-framed the placement stream",
            dis.pos,
            placement_end,
            dis.pos as i64 - placement_end as i64
        );

        // (3) Structural validity on real data: every decoded creature's def index
        // is a valid npc_defs row.
        for (i, c) in g.canvas.npc_entities.iter().enumerate() {
            let def = c[11];
            assert!(
                def >= 0 && (def as usize) < g.canvas.npc_defs.len(),
                "map {k}: creature {i} def index {def} out of range 0..{} — mis-framed",
                g.canvas.npc_defs.len()
            );
        }

        // Count the exact-sized tables (no reserved tail) for the vacuity guard.
        total_records += g.canvas.npc_entities.len()
            + g.canvas.placement_exits.len()
            + g.canvas.placement_markers.len()
            + g.canvas.trigger_table.len();
    }

    // Vacuity guard (R3): the sampled maps carry real placement records, not zeros.
    assert!(
        total_records > 0,
        "no creature/exit/marker/trigger records across the sampled maps — suspicious"
    );
}

/// Can-fail proof (R3): the whole-body EOF landing is content-sensitive. Bumping
/// the leading creature-count byte in the map's placement region shifts how many
/// bytes the ten sub-parsers consume, so the cursor can no longer land exactly on
/// the map-body boundary — an agreement that survived the perturbation would be
/// vacuous. A shifted frame may also error or index out of range mid-decode; every
/// such outcome equally breaks the exact-EOF agreement (caught below).
#[test]
fn level_build_whole_body_negative_control_perturbed_count_breaks_eof() {
    require_unzip();
    let d_bytes = d_pack_bytes();
    let a_i8 = to_i8(&a_pack_bytes());
    let d_i8 = to_i8(&d_bytes);
    let pack = DPack::parse(&d_bytes).expect("dpack parse");

    // A non-last sampled map with a small non-negative creature count: +1 is a
    // clean change (never the -1 -> 0 max(0) edge) and trailing maps remain to
    // over-read into, so a shifted frame never EOF-traps on the final section.
    let last = *SAMPLE_MAPS.last().unwrap();
    let &k = SAMPLE_MAPS
        .iter()
        .find(|&&k| {
            k != last && {
                let p = pack.map(MapId(k)).unwrap().placement_bytes().unwrap();
                (0..120).contains(&(p[0] as i8 as i32))
            }
        })
        .expect("a workable non-last sampled map");

    let placement = pack.map(MapId(k)).unwrap().placement_bytes().unwrap();
    let placement_start = offset_in(&d_bytes, placement);
    let placement_end = placement_start + placement.len();

    // Perturb the leading creature-count byte at the placement start.
    let mut d_pert = d_i8.clone();
    d_pert[placement_start] = d_pert[placement_start].wrapping_add(1);

    // A shifted frame may panic (an out-of-range def index) as well as land off or
    // error; suppress the backtrace and treat every non-exact outcome as broken.
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let landed_exact = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut g = fresh_game();
        load_a_pack(&mut g, &a_i8);
        g.canvas.player_state[11] = k as i32;
        let mut dis = ByteSource::new(d_pert);
        read_pack_header(&mut g, &mut dis).unwrap();
        match read_map_section(&mut g, k as i32, &mut dis) {
            Ok(Some(_)) => dis.pos == placement_end,
            _ => false,
        }
    }))
    .unwrap_or(false);
    std::panic::set_hook(prev);

    assert!(
        !landed_exact,
        "map {k}: perturbing the creature-count byte still consumed to the exact \
         body EOF ({placement_end}) — the whole-body oracle is not content-sensitive"
    );
}

/// Resolve an [`EntityRef`] in the master table `a.d` to a copy of its owning row,
/// via the public owner tables — the same view `build_entity_table` stamps (R4).
fn row_of(g: &Game, r: EntityRef) -> Vec<i32> {
    match r.src {
        EntitySource::Player => g.canvas.player_state.clone(),
        EntitySource::Npc => g.canvas.npc_entities[r.row].clone(),
        EntitySource::Exit => g.canvas.placement_exits[r.row].clone(),
        EntitySource::Cat0 => g.canvas.placement_category_0[r.row].clone(),
        EntitySource::Cat1 => g.canvas.placement_category_1[r.row].clone(),
        EntitySource::Object => g.canvas.placement_objects[r.row].clone(),
        EntitySource::Item => g.canvas.placement_items[r.row].clone(),
        EntitySource::Cat2 => g.canvas.placement_category_2[r.row].clone(),
        EntitySource::Marker => g.canvas.placement_markers[r.row].clone(),
        EntitySource::TableJ => g.canvas.table_j[r.row].clone(),
        EntitySource::TableO => g.canvas.table_o[r.row].clone(),
        EntitySource::TableV => g.canvas.table_v[r.row].clone(),
    }
}

/// Decode a real map's placement body, then run the level-build driver's entity
/// stage (`alloc_entity_spatial_grid` = `a.f`, `build_entity_table` = `a.o`) and
/// return the constructed `Game`. This is exactly what `build_level` runs after
/// its (boundary) terrain builders.
fn build_world_for(g: &mut Game, d_i8: &[i8], k: u16) -> Vec<Vec<i32>> {
    g.canvas.player_state[11] = k as i32;
    let mut dis = ByteSource::new(d_i8.to_vec());
    read_pack_header(g, &mut dis).expect("read_pack_header");
    let grid = read_map_section(g, k as i32, &mut dis)
        .expect("read_map_section")
        .unwrap_or_else(|| panic!("map {k} present"));
    alloc_entity_spatial_grid(g); // a.f()
    build_entity_table(g); // a.o()
    grid
}

/// THE HEADLINE — constructed world. Over the real `d`, drive the full entity
/// build for every sampled map and assert the world it constructs: the master
/// entity table `a.d` composition, the creature count cross-checked against
/// `gothic_formats::dpack`, and the `f59a` spatial grid — every registered entity
/// reachable through the tile linked lists exactly once. Fails loudly without
/// `_originals`.
#[test]
fn level_build_constructs_the_world() {
    require_unzip();
    let d_bytes = d_pack_bytes();
    let a_i8 = to_i8(&a_pack_bytes());
    let d_i8 = to_i8(&d_bytes);
    let pack = DPack::parse(&d_bytes).expect("dpack parse");

    let mut total_registered = 0usize;
    for &k in &SAMPLE_MAPS {
        let placement = pack
            .map(MapId(k))
            .unwrap()
            .placement_bytes()
            .unwrap_or_else(|e| panic!("dpack map {k} placement: {e}"));

        let mut g = fresh_game();
        load_a_pack(&mut g, &a_i8);
        let grid = build_world_for(&mut g, &d_i8, k);

        // Tile grid still round-trips (the build did not disturb it).
        assert!(!grid.is_empty(), "map {k}: empty tile grid");

        // (1) a.d composition: player + the eight decoded placement tables + the
        // three (empty on this path) level-build tables, in build order.
        let expected = 1
            + g.canvas.npc_entities.len()
            + g.canvas.placement_exits.len()
            + g.canvas.placement_category_0.len()
            + g.canvas.placement_category_1.len()
            + g.canvas.placement_objects.len()
            + g.canvas.placement_items.len()
            + g.canvas.placement_category_2.len()
            + g.canvas.placement_markers.len()
            + g.canvas.table_j.len()
            + g.canvas.table_o.len()
            + g.canvas.table_v.len();
        assert_eq!(
            g.world.entities.len(),
            expected,
            "map {k}: master entity table length"
        );
        assert_eq!(g.world.entities[0].src, EntitySource::Player);

        // (2) Cross-check the creature count against dpack's first placement byte.
        let dpack_creatures = (placement[0] as i8).max(0) as usize;
        assert_eq!(
            g.canvas.npc_entities.len(),
            dpack_creatures,
            "map {k}: creature count vs dpack's leading placement byte"
        );

        // (3) f59a spatial grid: dims [dim1][dim0], allocated from the decoded map.
        assert_eq!(
            g.world.entity_spatial_grid.len(),
            g.world.dim1.max(0) as usize,
            "map {k}: f59a row count = dim1"
        );
        assert!(
            g.world.dim0 > 0 && g.world.dim1 > 0,
            "map {k}: degenerate dims"
        );
        assert_eq!(
            g.world.entity_spatial_grid[0].len(),
            g.world.dim0 as usize,
            "map {k}: f59a col count = dim0"
        );

        // (4) The registered set (col-3 bit 2, set only by link_entity) equals the
        // set of entities reachable by walking EVERY f59a tile linked list — each
        // entity in exactly one cell, no cycles, all heads valid run indices.
        let registered: usize = (0..g.world.entities.len())
            .filter(|&i| row_of(&g, g.world.entities[i])[3] & 2 != 0)
            .count();
        assert!(
            registered > 0,
            "map {k}: nothing registered into the spatial grid"
        );

        let mut visited = std::collections::BTreeSet::new();
        for row in &g.world.entity_spatial_grid {
            for &head in row {
                let mut cur = head;
                while cur != -1 {
                    assert!(
                        cur >= 0 && (cur as usize) < g.world.entities.len(),
                        "map {k}: f59a head/next {cur} out of a.d range"
                    );
                    assert!(
                        visited.insert(cur),
                        "map {k}: f59a lists revisit run index {cur} (cycle/dup)"
                    );
                    let nrow = row_of(&g, g.world.entities[cur as usize]);
                    cur = (nrow[1] & 0xFFFF) as i16 as i32; // next = (short)(col1 & 0xFFFF)
                }
            }
        }
        assert_eq!(
            visited.len(),
            registered,
            "map {k}: f59a lists reach {} entities but {registered} carry the link bit",
            visited.len()
        );

        total_registered += registered;
    }

    assert!(
        total_registered > 0,
        "no entities registered across the sampled maps — suspicious"
    );
}

/// Walk every `f59a` tile linked list and assert each registered entity is reached
/// exactly once (no cycles, valid run indices), returning the visited set size. The
/// registered set is every `a.d` row carrying the link bit (col-3 `0x2`).
fn walk_spatial_grid(g: &Game, k: u16) -> usize {
    let registered: usize = (0..g.world.entities.len())
        .filter(|&i| row_of(g, g.world.entities[i])[3] & 2 != 0)
        .count();
    let mut visited = std::collections::BTreeSet::new();
    for row in &g.world.entity_spatial_grid {
        for &head in row {
            let mut cur = head;
            while cur != -1 {
                assert!(
                    cur >= 0 && (cur as usize) < g.world.entities.len(),
                    "map {k}: f59a head/next {cur} out of a.d range"
                );
                assert!(
                    visited.insert(cur),
                    "map {k}: f59a lists revisit run index {cur} (cycle/dup)"
                );
                let next = row_of(g, g.world.entities[cur as usize]);
                cur = (next[1] & 0xFFFF) as i16 as i32;
            }
        }
    }
    assert_eq!(
        visited.len(),
        registered,
        "map {k}: f59a lists reach {} entities but {registered} carry the link bit",
        visited.len()
    );
    registered
}

/// THE INCREMENT-11/12 HEADLINE — a LIVE New-Game load task constructs the world
/// end-to-end over the real `d` AND now **completes the load**. Drives `b.run`
/// (`configure_map_load` + `run`): `set_state(3)` → `load_map` → the `a.a`/`a.q`
/// resets → the live pack read → `build_level` (tile grid, the `c.V` vertical-run
/// pass, the `c.n/T/j` tables, `build_entity_table` with the live `c.S` occupancy
/// stamp) → the `finish_build_level` tail (its deep builders collapsed to no-ops,
/// D29) → the music tail → `set_state(6)`. Since increment 12 completes the tail,
/// `b.run` RETURNS (no boundary) with `game_state == 6` and `progress == 100`.
/// Asserts the world constructed and the load completed. Fails loudly without
/// `_originals`.
#[test]
fn live_b_run_constructs_the_world_and_completes_the_load() {
    require_unzip();
    let d_bytes = d_pack_bytes();
    let a_i8 = to_i8(&a_pack_bytes());
    let d_i8 = to_i8(&d_bytes);
    let pack = DPack::parse(&d_bytes).expect("dpack parse");

    let k: u16 = 71; // a mid-directory map with real placement data
    let placement = pack
        .map(MapId(k))
        .unwrap()
        .placement_bytes()
        .unwrap_or_else(|e| panic!("dpack map {k} placement: {e}"));
    let dpack_creatures = (placement[0] as i8).max(0) as usize;

    let mut g = fresh_game();
    load_a_pack(&mut g, &a_i8); // sprite_meta for the exit parser (real boot does this)
    init_audio(&mut g); // real boot inits the sound engine (the music tail uses it)
                        // load_map opens "d" from the resources map (getResourceAsStream("d")).
    g.shell.resources.insert("d".to_string(), d_i8.clone());
    // Past load_map's guard (slot-12 low short > 0); pre-set the map slot to the
    // target so the orthogonal enter-loading-state (c.m133e) transition — a state
    // machine step, not world construction — is skipped (still a recorded boundary).
    g.canvas.player_state[12] = 1;
    g.canvas.player_state[42] = -1; // unarmed (the live auto-target arm, batch 7)
    g.canvas.player_state[45] = -1; // no equipped spell
    g.canvas.player_state[11] = k as i32;

    configure_map_load(&mut g, k as i32, 10, 20, false); // New-Game (not saved-spawn)
    let clock = VirtualClock::new(0);

    // The load task runs to completion (no boundary): the tail no longer panics.
    run(&mut g, &clock);

    // THE LOAD COMPLETED: set_state(6) ran and the loading bar hit 100.
    assert_eq!(g.canvas.game_state, 6, "b.run must reach set_state(6)");
    assert_eq!(
        g.level_load_task.progress_percent, 100,
        "the loading bar must reach 100"
    );

    // (a) Tiles: the decoded tile grid is present with valid dims.
    assert!(
        !g.world.tile_map.is_empty(),
        "tile_map empty after the live build"
    );
    assert!(g.world.dim0 > 0 && g.world.dim1 > 0, "degenerate dims");

    // (b) The build tables were allocated by c.n/c.T/c.j.
    assert_eq!(g.canvas.table_o.len(), 8);
    assert_eq!(g.canvas.table_v.len(), 10);
    assert_eq!(g.canvas.table_j.len(), 1 + g.canvas.npc_entities.len());

    // (c) The entity table was built from the decoded placement; creature count
    // cross-checks dpack's leading placement byte.
    assert_eq!(
        g.canvas.npc_entities.len(),
        dpack_creatures,
        "creature count vs dpack's leading placement byte"
    );
    assert!(!g.world.entities.is_empty());
    assert_eq!(g.world.entities[0].src, EntitySource::Player);

    // (d) The spatial grid f59a is populated and internally consistent, AND the
    // occupancy grid c.S was allocated + stamped by the live build (rebuild_tiles).
    let registered = walk_spatial_grid(&g, k);
    assert!(
        registered > 0,
        "nothing registered into f59a by the live build"
    );
    assert!(
        !g.canvas.tile_render.is_empty(),
        "c.S occupancy grid was not allocated by the live build"
    );
    // Only the per-cell +2 slot (index ≡ 2 mod 3) holds occupancy bits; the +0 slot
    // is set to 0xFFFF by the c.S allocation, so checking it would be vacuous. A
    // stamped movable/blocker cell carries 0x4000/0x8000 in the +2 slot.
    assert!(
        g.canvas
            .tile_render
            .iter()
            .skip(2)
            .step_by(3)
            .any(|&c| c & 0xC000 != 0),
        "the live build stamped no occupancy bits into c.S (register_in_occupancy_grid)"
    );

    // (e) THE TERRAIN IS REAL (inc 40-B): the finish_build_level terrain staging
    // (`rebuild_occupancy_region`, c.a:(IIIIZ)V at progress 95) stamped every
    // unwalkable base tile's four half-tile sub-cells with the wall value 0x8000 —
    // the collision data can_occupy_tile (the NPC move/A* gate) reads. Both
    // counted, so neither side of the pin is vacuous: the map must HAVE walls,
    // and it must have clear open ground (an always-stamp cheat dies here).
    let dim0 = g.world.dim0;
    let occ_at = |row: i32, col: i32| -> i32 {
        g.canvas.tile_render[(row * dim0 * 2 * 3 + col * 3 + 2) as usize]
    };
    let mut wall_cells = 0usize;
    let mut clear_open_cells = 0usize;
    for (ty, trow) in g.world.tile_map.iter().enumerate() {
        for (tx, &tile) in trow.iter().enumerate() {
            let walkable = tile & 0x8000 != 0 && tile & 255 != 255;
            for (row, col) in [
                (2 * ty, 2 * tx),
                (2 * ty, 2 * tx + 1),
                (2 * ty + 1, 2 * tx),
                (2 * ty + 1, 2 * tx + 1),
            ] {
                let occ = occ_at(row as i32, col as i32) & 0xC000;
                if !walkable {
                    assert_eq!(
                        occ, 0x8000,
                        "unwalkable tile ({tx},{ty}) sub-cell ({col},{row}) carries no \
                         terrain wall — the finish_build_level terrain staging did not run"
                    );
                    wall_cells += 1;
                } else if occ == 0 {
                    clear_open_cells += 1;
                }
            }
        }
    }
    assert!(
        wall_cells > 0,
        "map {k} has no unwalkable tile — the wall assertion proved nothing"
    );
    assert!(
        clear_open_cells > 0,
        "no clear open cell on map {k} — the terrain pass stamped everything"
    );
}

/// Is tile `(x, y)` walkable per the game's `c.f` rule (bit 0x8000 set, low byte not
/// 0xFF)? Used to pick a deterministic spot on the real map.
fn tile_ok(tile_map: &[Vec<i32>], x: i32, y: i32) -> bool {
    x >= 0
        && y >= 0
        && (y as usize) < tile_map.len()
        && (x as usize) < tile_map[y as usize].len()
        && (tile_map[y as usize][x as usize] & 0x8000) != 0
        && (tile_map[y as usize][x as usize] & 255) != 255
}

/// Reset the constructed world to a single movable player standing at the centre of
/// tile `(tx, ty)`, over the REAL tile map, ready for a movement tick. Speed 3000 ⇒
/// a 1500 step (reaches the neighbour tile for the occupancy check, stays in-tile so
/// no trigger). The entity grid is cleared so the walk is deterministic (no real
/// creatures nearby to collide with); the walkability still comes from the real map.
fn place_lone_player(g: &mut Game, tx: i32, ty: i32, dim0: i32, dim1: i32) {
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![EntityRef {
        src: EntitySource::Player,
        row: 0,
    }];
    if g.canvas.player_state.len() < 55 {
        g.canvas.player_state.resize(55, 0);
    }
    for v in g.canvas.player_state.iter_mut() {
        *v = 0;
    }
    let w = &mut g.canvas.player_state;
    w[3] = 16 | 4 | 8; // sprite | def-linked | movable
    w[11] = 71; // map
    w[12] = 1; // (short) > 0
    w[42] = -1; // unarmed (the live auto-target arm, batch 7)
    w[45] = -1; // no equipped spell
    w[18] = 1; // level 1 (no level-up)
    w[16] = 3000; // base speed
    w[52] = 1500; // step
    w[4] = tx * 4096 + 2048;
    w[5] = ty * 4096 + 2048;
    w[0] = (tx & 0xFFFF) | ((ty & 0xFFFF) << 16);
    w[1] = -1;
    g.canvas.frame_counter = 1;
    g.canvas.game_state = 6;
    g.shell.hud_overlay_active = false;
}

/// Run one movement tick. Since increment 23 the player-sim tail (walk anim, combat,
/// intent reset) is ported, so a plain directional walk runs to completion.
fn move_tick_catching(g: &mut Game) {
    player_move_tick(g, &VirtualClock::new(0));
}

/// THE INCREMENT-12 HEADLINE — the player WALKS on the REAL constructed world. Build
/// the real map 71 via `b.run` (the load now completes), then, over the real tile
/// map, feed a RIGHT key through the increment-7 input path (`key_pressed` → the edge
/// machine → `process_input_actions`, which sets the movement intent in `Y`'s case-6
/// arm) and run the movement tick (`player_move_tick` = `Z`). The player advances one
/// step onto the walkable neighbour; then, with that neighbour walled, the SAME key
/// leaves the player put — movement respects the real map's walkability. Fails loudly
/// without `_originals`.
#[test]
fn live_player_walks_on_the_real_world() {
    require_unzip();
    let jar = en_jar();
    let k: u16 = 71;

    // Use the complete render/gameplay bootstrap: player_move_tick now reaches
    // the live pose selector, so a model-flagged player must retain the slot-0
    // model loaded by the normal map-entry path.
    let mut g = build_real_world_with_models(&jar, k);
    assert_eq!(
        g.canvas.game_state, 6,
        "the world must build + the load complete"
    );

    let (dim0, dim1) = (g.world.dim0, g.world.dim1);
    // A walkable tile with a walkable right neighbour, away from the border.
    let mut spot = None;
    'scan: for ty in 2..(dim1 - 2) {
        for tx in 2..(dim0 - 2) {
            if tile_ok(&g.world.tile_map, tx, ty) && tile_ok(&g.world.tile_map, tx + 1, ty) {
                spot = Some((tx, ty));
                break 'scan;
            }
        }
    }
    let (tx, ty) = spot.expect("map 71 has a walkable tile with a walkable right neighbour");

    // (1) The player WALKS right over the real walkable neighbour.
    place_lone_player(&mut g, tx, ty, dim0, dim1);
    let x0 = g.canvas.player_state[4];
    let clock = gothic_jvm::VirtualClock::new(0);
    key_pressed(&mut g, -4); // RIGHT (device -4 -> button 2 -> action 30)
    process_key_edges(&mut g); // arm the edge
    process_input_actions(&mut g, &clock); // Y: world case-6 sets move_intent_right
    assert!(
        g.canvas.move_intent_right,
        "the RIGHT key set the movement intent"
    );
    move_tick_catching(&mut g); // Z: consume it, move
    assert_eq!(
        g.canvas.player_state[4],
        x0 + 1500,
        "the player walked right on the real map"
    );

    // (2) With the right column walled, the SAME key does NOT move the player.
    place_lone_player(&mut g, tx, ty, dim0, dim1);
    for row in g.world.tile_map.iter_mut() {
        row[(tx + 1) as usize] = 0; // clear 0x8000 -> wall the neighbour column
    }
    let x1 = g.canvas.player_state[4];
    key_pressed(&mut g, -4);
    process_key_edges(&mut g);
    process_input_actions(&mut g, &clock);
    move_tick_catching(&mut g);
    assert_eq!(
        g.canvas.player_state[4], x1,
        "a walled tile blocks the move on the real map"
    );
}

/// Can-fail proof (R3): the constructed world is content-sensitive. Perturbing the
/// leading creature-count byte changes how many creature rows land in `a.d`, so the
/// master table length must differ from the clean build (or the shifted frame
/// panics — equally a change). An unchanged length would mean the build ignores the
/// decoded data.
#[test]
fn level_build_constructs_the_world_negative_control() {
    require_unzip();
    let d_bytes = d_pack_bytes();
    let a_i8 = to_i8(&a_pack_bytes());
    let d_i8 = to_i8(&d_bytes);
    let pack = DPack::parse(&d_bytes).expect("dpack parse");

    // A non-last sampled map with a small non-negative creature count.
    let last = *SAMPLE_MAPS.last().unwrap();
    let &k = SAMPLE_MAPS
        .iter()
        .find(|&&k| {
            k != last && {
                let p = pack.map(MapId(k)).unwrap().placement_bytes().unwrap();
                (0..120).contains(&(p[0] as i8 as i32))
            }
        })
        .expect("a workable non-last sampled map");
    let placement = pack.map(MapId(k)).unwrap().placement_bytes().unwrap();
    let placement_start = offset_in(&d_bytes, placement);

    let clean_len = {
        let mut g = fresh_game();
        load_a_pack(&mut g, &a_i8);
        build_world_for(&mut g, &d_i8, k);
        g.world.entities.len()
    };

    let mut d_pert = d_i8.clone();
    d_pert[placement_start] = d_pert[placement_start].wrapping_add(1);

    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let pert_len = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut g = fresh_game();
        load_a_pack(&mut g, &a_i8);
        build_world_for(&mut g, &d_pert, k);
        g.world.entities.len()
    }))
    .ok();
    std::panic::set_hook(prev);

    assert!(
        pert_len != Some(clean_len),
        "map {k}: perturbing the creature count left the entity table length at \
         {clean_len} — the constructed world ignores the decoded placement data"
    );
}

/// The first map (by directory position) whose placement body leads with a positive
/// creature count — a real world for the AI sim to drive. `placement[0] as i8` is the
/// creature count `read_placement_creatures` reads first.
fn first_map_with_creatures(pack: &DPack) -> u16 {
    for k in 0..pack.maps().len() as u16 {
        if let Ok(p) = pack.map(MapId(k)).unwrap().placement_bytes() {
            if !p.is_empty() && (p[0] as i8) > 0 {
                return k;
            }
        }
    }
    panic!("no map in the real `d` carries creatures");
}

/// Build the real world for map `k` directly (`read_pack_header` → `read_map_section`
/// → `build_entity_table`, the inc-10 headline path) so `npc_entities` is populated
/// from the decoded placement, then return the game.
fn build_real_world(d_i8: &[i8], a_i8: &[i8], k: u16) -> Game {
    let mut g = fresh_game();
    load_a_pack(&mut g, a_i8); // sprite_meta for the exit parser (real boot order)
    build_world_for(&mut g, d_i8, k);
    g
}

/// THE INCREMENT-13 HEADLINE — one NPC's AI timer advances on the real world.
///
/// Builds a real creature-bearing map, then runs the ported [`update_npcs`] skeleton
/// over the real `npc_entities`. Asserts the ONE ported behavior slice ran: every
/// alive NPC's per-entity animation timer (col 26) advanced one step (fresh `0` →
/// `hi=20, lo=1` = `0x0014_0001`, then `0x0013_0001` on the next tick), and that
/// every alive NPC reached the deferred behavior-tree boundary (`stats.deferred ==
/// stats.active`, skip-with-count — none silently dropped). R3: an identical world
/// with NO tick leaves the timers at 0, proving the advance is caused by
/// `update_npcs`. Fails loudly without `_originals`.
#[test]
fn live_npc_timers_advance_on_the_real_world() {
    require_unzip();
    let d_bytes = d_pack_bytes();
    let d_i8 = to_i8(&d_bytes);
    let a_i8 = to_i8(&a_pack_bytes());
    let pack = DPack::parse(&d_bytes).expect("dpack parse");
    let k = first_map_with_creatures(&pack);

    let mut g = build_real_world(&d_i8, &a_i8, k);

    // The world carries live NPCs the AI sim iterates.
    assert!(
        !g.canvas.npc_entities.is_empty(),
        "map {k} constructed no NPCs — nothing for update_npcs to drive"
    );

    // Every active (non-hidden) spawn is alive on a fresh build (col 12 low short
    // > 0), so the tick runs the alive path for all — none reaches the death
    // boundary. This documents the fresh-spawn property the skeleton relies on.
    for (i, row) in g.canvas.npc_entities.iter().enumerate() {
        if row[3] & 0x1_0000 == 0 {
            assert!(
                (row[12] & 0xFFFF) as i16 as i32 > 0,
                "npc {i} on map {k} spawned already dead (HP {})",
                (row[12] & 0xFFFF) as i16 as i32
            );
        }
    }

    // Pick the first alive, non-hidden NPC and snapshot its untouched timer.
    let idx = g
        .canvas
        .npc_entities
        .iter()
        .position(|row| row[3] & 0x1_0000 == 0 && (row[12] & 0xFFFF) as i16 as i32 > 0)
        .expect("an alive, non-hidden NPC on the real map");
    assert_eq!(
        g.canvas.npc_entities[idx][26], 0,
        "a fresh NPC's col-26 timer starts at 0"
    );

    // R3 caused-by control: an identically-built world with NO tick leaves col 26 = 0.
    {
        let g_notick = build_real_world(&d_i8, &a_i8, k);
        assert_eq!(
            g_notick.canvas.npc_entities[idx][26], 0,
            "without update_npcs the col-26 timer must not advance"
        );
    }

    // Idle every NPC so this stays a focused probe of the ported per-entity TIMER
    // slice. Two things force it: (1) the `c.e` spawn-init (D29, a collapsed build
    // boundary) — which the real game runs to set col20/col22 = -1 — is not ported, so
    // `read_placement_creatures` leaves col 22 = 0, spuriously satisfying z9; and (2) the
    // increment-15 move gate `z9 && (col13 & 0x200) == 0` now routes a waypointed/patrol
    // NPC into `move_toward_target`, whose far-step / patrol / `m80g` cases are still
    // boundaries. Setting col 22 = -1 (the c.e init) and clearing the patrol flag
    // (col13 & 0x40) makes z9 false (no move); `col13 |= 0x20000` suppresses the acquire
    // scan. The wired acquire/pursue arms are exercised by the dedicated live aggro
    // headline (`live_npc_aggroes_and_pursues_the_player_on_the_real_world`) instead.
    for row in g.canvas.npc_entities.iter_mut() {
        row[22] = -1;
        row[13] &= !0x40;
        row[13] |= 0x20000;
        row[13] |= 8; // z7: return before the z8 combat tree (the timer prologue still runs)
    }

    // Run the AI tick — the ported skeleton + timer slice execute over the real NPCs.
    let s = update_npcs(&mut g, &VirtualClock::new(0));
    assert!(s.active > 0, "update_npcs advanced no NPCs");
    assert_eq!(
        s.deferred, s.active,
        "every alive NPC must reach the deferred behavior-tree boundary (counted)"
    );

    // The ported arm's effect: the chosen NPC's animation timer advanced one step.
    assert_eq!(
        g.canvas.npc_entities[idx][26], 0x0014_0001,
        "the ported col-26 timer slice did not advance the NPC (hi=20, lo=1 expected)"
    );

    // A second tick counts the high half down 20 → 19 (lo stays 1).
    update_npcs(&mut g, &VirtualClock::new(0));
    assert_eq!(
        g.canvas.npc_entities[idx][26], 0x0013_0001,
        "the second tick did not count the col-26 timer down"
    );
}

/// Reset the constructed world to a single movable NPC standing at the centre of tile
/// `(tx, ty)` with a committed move target (`col13 & 0x4000`) toward `(target_tx,
/// target_ty)` (`col 22`, double-resolution), over the REAL tile map. The entity grid
/// is cleared (no other creatures to collide with); walkability comes from the real
/// map. A single overriding creature def gives the NPC a small bbox and a speed large
/// enough that a one-tile target is a near (direct) move.
fn place_lone_npc(
    g: &mut Game,
    tx: i32,
    ty: i32,
    target_tx: i32,
    target_ty: i32,
    dim0: i32,
    dim1: i32,
) {
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![EntityRef {
        src: EntitySource::Npc,
        row: 0,
    }];
    let mut def = vec![0i32; 30];
    def[9] = 5000; // speed: a 1-tile (4096) target is within one step
    def[2] = (-512i16 as i32 & 0xFFFF) | ((-512i16 as i32) << 16); // bbox x0/y0 = -512
    def[3] = (512 & 0xFFFF) | (512 << 16); // bbox x1/y1 = +512
    g.canvas.npc_defs = vec![def];
    let mut row = vec![0i32; 32];
    row[3] = 8 | 32; // movable | npc-def-linked
    row[4] = tx * 4096 + 2048;
    row[5] = ty * 4096 + 2048;
    row[0] = (tx & 0xFFFF) | ((ty & 0xFFFF) << 16);
    row[1] = -1;
    row[12] = (100 & 0xFFFF) | (100 << 16); // alive (cur = max = 100)
    row[13] = 0x4000 | 0x20000; // committed-move flag; 0x20000 suppresses the acquire scan
    row[14] = -1; // no weapon slot
    row[20] = 0xFFFF; // col20 low = -1 ⇒ bl5 false ⇒ bypass the z8 combat tree
    row[21] = -1;
    row[22] = ((2 * target_tx) & 0xFFFF) | (((2 * target_ty) & 0xFFFF) << 16);
    g.canvas.npc_entities = vec![row];
    g.canvas.creature_aux = vec![Vec::new()]; // f123b sized with q (null rows = empty)
    g.canvas.frame_counter = 1;
    g.canvas.game_state = 6;
}

/// THE INCREMENT-14 HEADLINE — an NPC MOVES toward its target on the REAL constructed
/// world. Build the real map 71, then place a lone movable NPC with a committed move
/// target one tile east over the real tile map and run `update_npcs`: the dispatch
/// routes the ported move-toward-target arm (`z9 && col13 & 0x4000`), which steps the
/// NPC east onto the real walkable neighbour through the collision chain
/// (`los_clear` → `move_entity` → `tile_walkable`). With that neighbour walled, the
/// SAME setup leaves the NPC put — it diverts to the (boundary) pathfinding rather
/// than walking into the wall. R3: proven red by neutering the move (skip
/// `move_entity`); the caused-by control is the identical no-tick build. Fails loudly
/// without `_originals`.
#[test]
fn live_npc_moves_toward_its_target_on_the_real_world() {
    require_unzip();
    let d_i8 = to_i8(&d_pack_bytes());
    let a_i8 = to_i8(&a_pack_bytes());
    let k: u16 = 71;

    // Full b.run build (like the player-walk headline) so g.world.tile_map + dims are
    // populated over the real map.
    let build = |d_i8: &[i8], a_i8: &[i8]| -> Game {
        let mut g = fresh_game();
        load_a_pack(&mut g, a_i8);
        init_audio(&mut g);
        g.shell.resources.insert("d".to_string(), d_i8.to_vec());
        g.canvas.player_state[12] = 1;
        g.canvas.player_state[42] = -1; // unarmed (the live auto-target arm, batch 7)
        g.canvas.player_state[45] = -1; // no equipped spell
        g.canvas.player_state[11] = k as i32;
        configure_map_load(&mut g, k as i32, 10, 20, false);
        run(&mut g, &VirtualClock::new(0));
        assert_eq!(
            g.canvas.game_state, 6,
            "the world must build + the load complete"
        );
        g
    };

    let mut g = build(&d_i8, &a_i8);
    let (dim0, dim1) = (g.world.dim0, g.world.dim1);

    // A walkable tile with a walkable east neighbour, away from the border.
    let mut spot = None;
    'scan: for ty in 2..(dim1 - 2) {
        for tx in 2..(dim0 - 2) {
            if tile_ok(&g.world.tile_map, tx, ty) && tile_ok(&g.world.tile_map, tx + 1, ty) {
                spot = Some((tx, ty));
                break 'scan;
            }
        }
    }
    let (tx, ty) = spot.expect("map 71 has a walkable tile with a walkable east neighbour");

    // (1) The NPC STEPS east onto the real walkable neighbour.
    place_lone_npc(&mut g, tx, ty, tx + 1, ty, dim0, dim1);
    let x0 = g.canvas.npc_entities[0][4];
    let y0 = g.canvas.npc_entities[0][5];

    // R3 caused-by control: an identically-built world with NO tick does not move.
    {
        let mut g2 = build(&d_i8, &a_i8);
        place_lone_npc(&mut g2, tx, ty, tx + 1, ty, dim0, dim1);
        assert_eq!(
            g2.canvas.npc_entities[0][4], x0,
            "without update_npcs the NPC must not move"
        );
    }

    let s = update_npcs(&mut g, &VirtualClock::new(0));
    assert_eq!(s.active, 1, "the lone NPC was processed");
    assert_eq!(
        g.canvas.npc_entities[0][4],
        x0 + 4096,
        "the NPC stepped one tile east onto the real walkable neighbour"
    );
    assert_eq!(
        g.canvas.npc_entities[0][5], y0,
        "the y coordinate is unchanged"
    );
    assert_eq!(
        g.canvas.npc_entities[0][22], -1,
        "the reached waypoint (col 22) was cleared"
    );

    // (2) With the east neighbour walled, the SAME setup leaves the NPC put: the clipped
    // line diverts to the ported c.m80g pathfinding detour, which either gives up cleanly
    // or reaches the (still-boundary) m80g success path-materialization — in BOTH cases
    // without stepping the NPC into the wall this tick. Tolerate either outcome; assert
    // only that it did not move.
    place_lone_npc(&mut g, tx, ty, tx + 1, ty, dim0, dim1);
    for row in g.world.tile_map.iter_mut() {
        row[(tx + 1) as usize] = 0; // clear 0x8000 -> wall the east column
    }
    let x1 = g.canvas.npc_entities[0][4];

    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        update_npcs(&mut g, &VirtualClock::new(0))
    }));
    std::panic::set_hook(prev);
    assert_eq!(
        g.canvas.npc_entities[0][4], x1,
        "a walled tile blocks the NPC on the real map (m80g divert, no step into the wall)"
    );
}

/// Reset the constructed world to a single **idle, unlinked** creature at tile
/// `(nx, ny)` — no AI link (col 20 = -1 ⇒ z8 false, the acquire arm runs) and no
/// waypoint (col 22 = -1 ⇒ z9 false until it acquires) — with a non-hostile def type
/// (col 27 = 0 ⇒ `!j`, so it targets the player), a wide aggro range (def col 11), and
/// a speed large enough for a one-tile step. The player record is moved to tile
/// `(px, py)`, flagged (col3 & 16), given id 3 (col 2), and left alive (col 12).
fn place_idle_npc_and_player(
    g: &mut Game,
    nx: i32,
    ny: i32,
    px: i32,
    py: i32,
    dim0: i32,
    dim1: i32,
) {
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    // a.d = [player, npc]: the player is running index 0 so the acquired link (col20 low = 0)
    // resolves to a.d[0] = the player when the z8 combat tree runs.
    g.world.entities = vec![
        EntityRef {
            src: EntitySource::Player,
            row: 0,
        },
        EntityRef {
            src: EntitySource::Npc,
            row: 0,
        },
    ];
    let mut def = vec![0i32; 30];
    def[9] = 5000; // speed: a 1-tile (4096) target is within one step
    def[11] = 100; // aggro range in tiles ⇒ def[11] * 4096 reaches the adjacent player
    def[29] = 8192; // base melee range ⇒ the adjacent player is in attack range
    def[7] = 6; // c.f attacker stat ⇒ damage curve t = 20 ⇒ [8,10]
    def[8] = 200; // c.m attacker stat ⇒ hit chance (220+200)/4 = 105 ⇒ always hits
    def[2] = (-512i16 as i32 & 0xFFFF) | ((-512i16 as i32) << 16); // bbox x0/y0
    def[3] = (512 & 0xFFFF) | (512 << 16); // bbox x1/y1
    g.canvas.npc_defs = vec![def];

    g.canvas.player_state[2] = 0; // a.d[0] = the player ⇒ acquire links col20 low = 0
    g.canvas.player_state[3] |= 16 | 8; // player marker | movable (its bbox uses the col4/5 anchor)
    g.canvas.player_state[4] = px * 4096 + 2048;
    g.canvas.player_state[5] = py * 4096 + 2048;
    g.canvas.player_state[12] = (100 & 0xFFFF) | (100 << 16); // alive

    let mut row = vec![0i32; 32];
    row[3] = 8 | 32; // movable | npc-def-linked
    row[4] = nx * 4096 + 2048;
    row[5] = ny * 4096 + 2048;
    row[0] = (nx & 0xFFFF) | ((ny & 0xFFFF) << 16);
    row[1] = -1;
    row[12] = (100 & 0xFFFF) | (100 << 16); // alive
    row[13] = 0; // idle
    row[14] = -1; // no weapon slot (avoids the weapon-range boundary)
    row[15] = -1; // no weapon slot
    row[20] = -1; // no AI link ⇒ z8 false ⇒ the acquire arm runs
    row[21] = -1;
    row[22] = -1; // no waypoint ⇒ z9 false until it acquires
    g.canvas.npc_entities = vec![row];
    g.canvas.creature_aux = vec![Vec::new()]; // f123b sized with q (null rows = empty)
    g.canvas.frame_counter = 1;
    g.canvas.game_state = 6;
}

/// THE INCREMENT-17 REAL-MAP HEADLINE — an NPC AGGROES then ATTACKS the player on the
/// REAL constructed world (D33 acquire + the z8 melee attack). Build the real map 71,
/// stand an idle, unlinked creature one tile west of the player over the real tile map,
/// and run `update_npcs`: on the first tick the `!bl5` acquire arm (`acquire_target`,
/// `c.b(IZ)`) links the player (`col20 low = 0`, the player's `a.d` index) and sets the
/// col-22 waypoint (no move — z9 false at entry); now bl5 and within the base attack
/// range, the following ticks run the z8 combat tree, which arms and lands the melee
/// attack, lowering the player's `col12` current HP. R3: the acquire + the HP drop are
/// proven caused-by the identical no-tick build. Fails loudly without `_originals`.
#[test]
fn live_npc_aggroes_and_attacks_the_player_on_the_real_world() {
    require_unzip();
    let d_i8 = to_i8(&d_pack_bytes());
    let a_i8 = to_i8(&a_pack_bytes());
    let k: u16 = 71;

    let build = |d_i8: &[i8], a_i8: &[i8]| -> Game {
        let mut g = fresh_game();
        load_a_pack(&mut g, a_i8);
        init_audio(&mut g);
        g.shell.resources.insert("d".to_string(), d_i8.to_vec());
        g.canvas.player_state[12] = 1;
        g.canvas.player_state[42] = -1; // unarmed (the live auto-target arm, batch 7)
        g.canvas.player_state[45] = -1; // no equipped spell
        g.canvas.player_state[11] = k as i32;
        configure_map_load(&mut g, k as i32, 10, 20, false);
        run(&mut g, &VirtualClock::new(0));
        assert_eq!(
            g.canvas.game_state, 6,
            "the world must build + the load complete"
        );
        g
    };

    let mut g = build(&d_i8, &a_i8);
    let (dim0, dim1) = (g.world.dim0, g.world.dim1);

    // A walkable tile with a walkable east neighbour (the pursue direction), off-border.
    let mut spot = None;
    'scan: for ty in 2..(dim1 - 2) {
        for tx in 2..(dim0 - 2) {
            if tile_ok(&g.world.tile_map, tx, ty) && tile_ok(&g.world.tile_map, tx + 1, ty) {
                spot = Some((tx, ty));
                break 'scan;
            }
        }
    }
    let (tx, ty) = spot.expect("map 71 has a walkable tile with a walkable east neighbour");

    // The idle creature at (tx,ty); the player one tile east at (tx+1,ty).
    place_idle_npc_and_player(&mut g, tx, ty, tx + 1, ty, dim0, dim1);
    let x0 = g.canvas.npc_entities[0][4];
    let y0 = g.canvas.npc_entities[0][5];

    // R3 caused-by control: an identically-built world with NO tick neither moves nor
    // acquires — no link, no waypoint.
    {
        let mut g2 = build(&d_i8, &a_i8);
        place_idle_npc_and_player(&mut g2, tx, ty, tx + 1, ty, dim0, dim1);
        assert_eq!(g2.canvas.npc_entities[0][4], x0);
        assert_eq!(g2.canvas.npc_entities[0][20], -1);
        assert_eq!(g2.canvas.npc_entities[0][22], -1);
    }

    let _ = y0;

    // Tick 1 — ACQUIRE (no move: z9 is false at entry).
    let s = update_npcs(&mut g, &VirtualClock::new(0));
    assert_eq!(s.active, 1, "the lone creature was processed");
    assert_eq!(
        g.canvas.npc_entities[0][4], x0,
        "no move on the acquiring tick"
    );
    assert_eq!(
        (g.canvas.npc_entities[0][20] & 0xFFFF) as i16 as i32,
        0,
        "col 20 low half linked to the player's a.d index (0)"
    );
    assert_ne!(
        g.canvas.npc_entities[0][22], -1,
        "acquired a col-22 waypoint toward the player"
    );

    // Ticks 2+ — ENGAGE: now linked (bl5) and within the base attack range, the creature
    // runs the z8 combat tree, arms the melee attack, and lands it, lowering the player's
    // col12 current HP. (Tile pursuit of a distant target is the z8 approach arm — a
    // boundary this increment; the far normalize-step is covered by the bl5-false move
    // tests here and in npc.rs.)
    let php0 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;
    for _ in 0..4 {
        update_npcs(&mut g, &VirtualClock::new(0));
    }
    let php1 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;
    assert!(
        php1 < php0,
        "the acquired creature attacked the player on the real map: {php0} -> {php1}"
    );
}

/// THE INCREMENT-18 REAL-MAP HEADLINE — CLOSES D34 on the REAL constructed world. A linked
/// NPC standing on a real walkable tile, whose target is UNREACHABLE (a tiny leash radius
/// vs a far player) and which has strayed from its home tile (col23), takes the z8
/// reposition arm and SETS the committed-move flag `col13 & 0x4000` — the flag no ported
/// path set before this increment. `col13 & 0x200` keeps the trailing move off so the
/// assertion isolates the flag; `col26` low > 3 skips the give-up branch. R3: home at the
/// NPC's own tile leaves the flag clear. Fails loudly without `_originals`.
#[test]
fn live_npc_sets_the_committed_move_flag_on_the_real_world() {
    require_unzip();
    let d_i8 = to_i8(&d_pack_bytes());
    let a_i8 = to_i8(&a_pack_bytes());
    let k: u16 = 71;

    let build = |d_i8: &[i8], a_i8: &[i8]| -> Game {
        let mut g = fresh_game();
        load_a_pack(&mut g, a_i8);
        init_audio(&mut g);
        g.shell.resources.insert("d".to_string(), d_i8.to_vec());
        g.canvas.player_state[12] = 1;
        g.canvas.player_state[42] = -1; // unarmed (the live auto-target arm, batch 7)
        g.canvas.player_state[45] = -1; // no equipped spell
        g.canvas.player_state[11] = k as i32;
        configure_map_load(&mut g, k as i32, 10, 20, false);
        run(&mut g, &VirtualClock::new(0));
        assert_eq!(g.canvas.game_state, 6, "the world must build");
        g
    };

    let mut g = build(&d_i8, &a_i8);
    let (dim0, dim1) = (g.world.dim0, g.world.dim1);

    // Any walkable off-border tile for the NPC (the walkable region sits near the top-left,
    // as in the move headline). The player + strayed-home go far to the east.
    let mut spot = None;
    'scan: for ty in 2..(dim1 - 2) {
        for tx in 2..(dim0 - 2) {
            if tile_ok(&g.world.tile_map, tx, ty) {
                spot = Some((tx, ty));
                break 'scan;
            }
        }
    }
    let (tx, ty) = spot.expect("map 71 has a walkable off-border tile");
    let far = dim0 - 2; // a tile far east of the NPC's small tx

    // A linked NPC at (tx,ty); the player placed far east (well past the 1-tile leash).
    let setup = |g: &mut Game, home_at_self: bool| {
        place_idle_npc_and_player(g, tx, ty, far, ty, dim0, dim1);
        g.canvas.npc_entities[0][20] = 0; // bl5 true, linked to a.d[0] (the far player)
        g.canvas.npc_defs[0][11] = 1; // leash radius 1 tile ⇒ the far player is unreachable
        g.canvas.npc_defs[0][29] = 512; // tiny melee ⇒ out of range (bl13 false)
        g.canvas.npc_entities[0][22] = 999; // a stale waypoint ⇒ the reposition arm (not col22 == -1)
        g.canvas.npc_entities[0][26] = 5 | (20 << 16); // anim low 5 (> 3) ⇒ skip the give-up branch
        g.canvas.npc_entities[0][13] = 0x200; // suppress the trailing move; no patrol / commit yet
        g.canvas.npc_entities[0][23] = if home_at_self {
            // Home = the NPC's OWN tile in double-res; its tile centre equals col4/col5 so
            // the leash distance is ~0 (< the radius) and the flag stays clear.
            (2 * tx) | ((2 * ty) << 16)
        } else {
            // Home = double-res tile (far, ty): far east of tile `tx` ⇒ strayed past the leash.
            (2 * far) | ((2 * ty) << 16)
        };
    };

    setup(&mut g, false);
    assert_eq!(
        g.canvas.npc_entities[0][13] & 0x4000,
        0,
        "starts uncommitted"
    );

    update_npcs(&mut g, &VirtualClock::new(0));
    assert_ne!(
        g.canvas.npc_entities[0][13] & 0x4000,
        0,
        "the z8 reposition arm set the committed-move flag on the real map (D34)"
    );

    // R3 caused-by control: home at the NPC's own tile ⇒ not strayed ⇒ flag stays clear.
    let mut g2 = build(&d_i8, &a_i8);
    setup(&mut g2, true);
    update_npcs(&mut g2, &VirtualClock::new(0));
    assert_eq!(
        g2.canvas.npc_entities[0][13] & 0x4000,
        0,
        "not strayed ⇒ the committed-move flag stays clear"
    );
}

/// Like [`place_idle_npc_and_player`] but with a chosen `speed` (def col 9) and the player
/// placed `dist` tiles east — small speed + a distant player makes the pursuit engage the
/// `c.m77e` FAR normalize-step (one tile per tick). def col 29 (attack range) is 0.
fn place_far_idle_npc_and_player(
    g: &mut Game,
    nx: i32,
    ny: i32,
    dist: i32,
    speed: i32,
    dim0: i32,
    dim1: i32,
) {
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    // a.d = [player, npc]: the player is running index 0 (its acquired link is col20 low = 0).
    g.world.entities = vec![
        EntityRef {
            src: EntitySource::Player,
            row: 0,
        },
        EntityRef {
            src: EntitySource::Npc,
            row: 0,
        },
    ];
    let mut def = vec![0i32; 30];
    def[9] = speed;
    def[11] = 1000; // a wide aggro range so the distant player is in range
    def[2] = (-512i16 as i32 & 0xFFFF) | ((-512i16 as i32) << 16);
    def[3] = (512 & 0xFFFF) | (512 << 16);
    g.canvas.npc_defs = vec![def];

    g.canvas.player_state[2] = 0; // a.d[0] = the player ⇒ acquire links col20 low = 0
    g.canvas.player_state[3] |= 16 | 8;
    g.canvas.player_state[4] = (nx + dist) * 4096 + 2048;
    g.canvas.player_state[5] = ny * 4096 + 2048;
    g.canvas.player_state[12] = (100 & 0xFFFF) | (100 << 16);

    let mut row = vec![0i32; 32];
    row[3] = 8 | 32;
    row[4] = nx * 4096 + 2048;
    row[5] = ny * 4096 + 2048;
    row[0] = (nx & 0xFFFF) | ((ny & 0xFFFF) << 16);
    row[1] = -1;
    row[12] = (100 & 0xFFFF) | (100 << 16);
    row[13] = 0; // idle — c.e will (re)initialize the AI columns
    row[14] = -1; // no weapon slot
    g.canvas.npc_entities = vec![row];
    g.canvas.creature_aux = vec![Vec::new()]; // f123b sized with q (null rows = empty)
    g.canvas.frame_counter = 1;
    g.canvas.game_state = 6;
}

/// THE INCREMENT-16 HEADLINE (increment-17 routing) — on the REAL map: an NPC
/// INITIALIZES via `c.e` ([`init_entities_after_load`], D29 — `col22 = -1`, no test
/// workaround) and AGGROES the player; then the ported `c.m77e` far normalize-step
/// advances it one clamped tile toward the acquired waypoint (reached via the bl5-false
/// bottom move block — a linked pursuer now runs the z8 approach arm, a boundary this
/// increment); and a separately-staged blocked path diverts to the ported `c.m80g` and
/// gives up cleanly (no boundary panic). Fails loudly without `_originals`.
#[test]
fn live_npc_inits_via_ce_then_far_pursues_and_diverts_on_the_real_world() {
    require_unzip();
    let d_i8 = to_i8(&d_pack_bytes());
    let a_i8 = to_i8(&a_pack_bytes());
    let k: u16 = 71;

    let build = |d_i8: &[i8], a_i8: &[i8]| -> Game {
        let mut g = fresh_game();
        load_a_pack(&mut g, a_i8);
        init_audio(&mut g);
        g.shell.resources.insert("d".to_string(), d_i8.to_vec());
        g.canvas.player_state[12] = 1;
        g.canvas.player_state[42] = -1; // unarmed (the live auto-target arm, batch 7)
        g.canvas.player_state[45] = -1; // no equipped spell
        g.canvas.player_state[11] = k as i32;
        configure_map_load(&mut g, k as i32, 10, 20, false);
        run(&mut g, &VirtualClock::new(0));
        assert_eq!(
            g.canvas.game_state, 6,
            "the world must build + the load complete"
        );
        g
    };

    let mut g = build(&d_i8, &a_i8);
    let (dim0, dim1) = (g.world.dim0, g.world.dim1);

    // A walkable tile with a walkable east neighbour (map 71 has no straight run > 2
    // tiles, so the strict MULTI-tile far-step is covered hermetically in `npc.rs`; here
    // we prove the far normalize-step fires on REAL map/occupancy data).
    let mut spot = None;
    'scan: for ty in 2..(dim1 - 2) {
        for tx in 2..(dim0 - 2) {
            if tile_ok(&g.world.tile_map, tx, ty) && tile_ok(&g.world.tile_map, tx + 1, ty) {
                spot = Some((tx, ty));
                break 'scan;
            }
        }
    }
    let (tx, ty) = spot.expect("map 71 has a walkable tile with a walkable east neighbour");

    // Stand an idle creature at (tx, ty); the player one tile east. A HALF-tile speed
    // (2048) makes even the one-tile target a FAR step (dist 4096 > speed 2048), so the
    // clamped normalize-step is exercised.
    place_far_idle_npc_and_player(&mut g, tx, ty, 1, 2048, dim0, dim1);

    // (A) c.e INIT (D29) — no workaround: a dirtied waypoint is reset to -1.
    g.canvas.npc_entities[0][22] = 0x1234; // dirty
    g.canvas.npc_entities[0][20] = 0x1234;
    init_entities_after_load(&mut g);
    assert_eq!(
        g.canvas.npc_entities[0][22], -1,
        "c.e initialized col22 = -1 (D29 — z9 not spuriously satisfied)"
    );
    assert_eq!(
        g.canvas.npc_entities[0][20], -1,
        "c.e initialized col20 = -1"
    );

    // (B) Tick 1 — ACQUIRE the player (no move: z9 false at entry).
    let x0 = g.canvas.npc_entities[0][4];
    update_npcs(&mut g, &VirtualClock::new(0));
    assert_eq!(
        (g.canvas.npc_entities[0][20] & 0xFFFF) as i16 as i32,
        0,
        "linked to the player's a.d index (0)"
    );
    assert_ne!(g.canvas.npc_entities[0][22], -1, "acquired a waypoint");
    assert_eq!(
        g.canvas.npc_entities[0][4], x0,
        "no move on the acquiring tick"
    );

    // (C) FAR normalize-step on REAL data. A distant target-linked creature pursues through
    // the z8 approach arm (a boundary this increment); the ported far-step (`c.m77e`) is
    // reached via the bl5-false bottom move block, so route the acquired waypoint that way
    // (col20 low = -1, acquire suppressed). Tick 2 then takes a single clamped speed-length
    // (2048) step east — a NEAR move would jump the full tile (4096), so +2048 proves the
    // far branch fired over the real tile map + c.S occupancy grid.
    g.canvas.npc_entities[0][20] = 0xFFFF; // bl5 false ⇒ the bottom move block runs
    g.canvas.npc_entities[0][13] |= 0x20000; // suppress the acquire scan (z9 from col22)
    update_npcs(&mut g, &VirtualClock::new(0));
    assert_eq!(
        g.canvas.npc_entities[0][4],
        x0 + 2048,
        "the far normalize-step advanced the creature one clamped step toward the player"
    );
    assert_eq!(
        g.canvas.npc_entities[0][5],
        ty * 4096 + 2048,
        "the pursuit stayed on the corridor row"
    );
    assert_ne!(
        g.canvas.npc_entities[0][22], -1,
        "the far step keeps the waypoint (still pursuing)"
    );

    // (D) BLOCKED path → m80g divert, clean give-up (no boundary panic). A fresh build with
    // a waypointed but UNLINKED creature (col20 = -1, acquire suppressed) toward a tile
    // whose direct line is walled AND whose target cell is occupancy-blocked in c.S: m80g's
    // col20<0 give-up clears the waypoint and returns — the creature stays put, no panic.
    let mut g2 = build(&d_i8, &a_i8);
    place_far_idle_npc_and_player(&mut g2, tx, ty, 2, 4096, dim0, dim1);
    init_entities_after_load(&mut g2);
    g2.canvas.npc_entities[0][20] = -1; // no link
    g2.canvas.npc_entities[0][13] = 0x20000; // suppress the acquire scan; z9 from col22
                                             // A waypoint 1 tile east, in double-resolution tile units.
    g2.canvas.npc_entities[0][22] = ((2 * (tx + 1)) & 0xFFFF) | (((2 * ty) & 0xFFFF) << 16);
    g2.world.tile_map[ty as usize][(tx + 1) as usize] = 0; // wall the direct line ⇒ m80g
                                                           // Occupancy-block the double-resolution target cell (2*(tx+1), 2*ty) in c.S.
    let (s2, s3) = (2 * (tx + 1), 2 * ty);
    let idx = (s3 * dim0 * 2 * 3 + s2 * 3 + 2) as usize;
    g2.canvas.tile_render[idx] = 0x8000;

    let bx = g2.canvas.npc_entities[0][4];
    update_npcs(&mut g2, &VirtualClock::new(0)); // must not panic
    assert_eq!(
        g2.canvas.npc_entities[0][4], bx,
        "blocked: the creature did not step into the wall"
    );
    assert_eq!(
        g2.canvas.npc_entities[0][22], -1,
        "m80g gave up (col20 < 0) and cleared the waypoint — divert, not a panic"
    );
}

/// Boot the FULL renderable stack — the `/a` master data, the `/i` sprite atlas, the
/// `/c` palette, the eight `1NN.mdl` model files, and the `d` pack — then build a real
/// creature-bearing map via `b.run`. The build's `finish_build_level` →
/// `init_entities_after_load` sets every creature up as a MODEL entity by the REAL build
/// path (`init_model_entity` / `c.e`), with NO by-hand model setup. Fails loudly without
/// `_originals`.
fn build_real_world_with_models(jar: &Path, k: u16) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    g.canvas.player_state = vec![0i32; 55];
    g.shell
        .resources
        .insert("/a".into(), to_i8(&read_member(jar, "a")));
    g.shell
        .resources
        .insert("/i".into(), to_i8(&read_member(jar, "i")));
    g.shell
        .resources
        .insert("/c".into(), to_i8(&read_member(jar, "c")));
    g.shell
        .resources
        .insert("d".into(), to_i8(&read_member(jar, "d")));
    for fid in 100..=107 {
        g.shell.resources.insert(
            format!("/{fid}.mdl"),
            to_i8(&read_member(jar, &format!("{fid}.mdl"))),
        );
    }
    set_state(&mut g, 1, &VirtualClock::new(0)); // load_master_data (/a)
    init_audio(&mut g);
    init_sprite_atlas(&mut g); // /i
                               // The quickslot layout (c.R, batch 6) reads font_metrics[1] — the boot's
                               // build_font_metrics populates it on the real path; this harness has no
                               // device fonts, so seed a zeroed table.
    g.canvas.font_metrics = vec![0i32; 3];
    // fonts[2] is the banner font build_particles (c.m) measures with; the real
    // boot font build populates the slots before the map load.
    g.canvas.fonts = vec![Some(gothic_me::Font::get_default_font()); 3];
    // The New-Game character reset (`c.z`) the real path runs before the map load:
    // it allocates the core game-state arrays (`progress_mask_d`, inventory, quest
    // table) the map-entry trigger script now reads — the load task fires that script
    // inline via `c.a(2,..)` (G-36), and its opcode-36 progress-flag read would index
    // an unallocated table otherwise. It rezeroes `player_state`, so the stamps below
    // still stand.
    alloc_core_arrays(&mut g);
    g.canvas.player_state[12] = 1;
    g.canvas.player_state[42] = -1; // unarmed (the live auto-target arm, batch 7)
    g.canvas.player_state[45] = -1; // no equipped spell
    g.canvas.player_state[11] = k as i32;
    configure_map_load(&mut g, k as i32, 10, 20, false);
    run(&mut g, &VirtualClock::new(0));
    assert_eq!(
        g.canvas.game_state, 6,
        "the world must build + the load complete"
    );
    g
}

/// Corpus-wide NPC identity/model oracle. Every placed creature in all 144 retail
/// maps is resolved through the same entity-row -> descriptor-row chain used by
/// world rendering, then passed through the real `init_model_entity` binder.  The
/// independently computed bytecode formula `(1 + (short)def[1]) - 134` must equal
/// the slot written to that creature, and the corpus must exercise more than one
/// identity and model slot. A regression that reuses one descriptor (the model-side
/// analogue of the repeated dialogue avatar/name bug) therefore fails even before
/// a late-game map becomes reachable by the screenshot routes.
#[test]
fn every_retail_npc_descriptor_binds_its_own_in_world_model_slot() {
    require_unzip();
    let jar = en_jar();
    let d_i8 = to_i8(&read_member(&jar, "d"));

    let mut g = Game::default();
    class_init_all(&mut g);
    g.canvas.player_state = vec![0i32; 55];
    g.shell
        .resources
        .insert("/a".into(), to_i8(&read_member(&jar, "a")));
    for file_id in 100..=107 {
        g.shell.resources.insert(
            format!("/{file_id}.mdl"),
            to_i8(&read_member(&jar, &format!("{file_id}.mdl"))),
        );
    }
    assert!(!load_master_data(&mut g), "load retail /a master data");

    let mut identities = std::collections::BTreeSet::new();
    let mut slots = std::collections::BTreeSet::new();
    let mut bound = 0usize;

    for map in 0..144i32 {
        g.canvas.player_state[11] = map;
        let mut input = ByteSource::new(d_i8.clone());
        read_pack_header(&mut g, &mut input).expect("read retail d header");
        let Some(grid) = read_map_section(&mut g, map, &mut input)
            .unwrap_or_else(|error| panic!("map {map}: decode placement body: {error}"))
        else {
            panic!("retail map directory lost map {map}");
        };
        g.world.tile_map = grid;
        alloc_entity_spatial_grid(&mut g);
        build_entity_table(&mut g);

        for row in 0..g.canvas.npc_entities.len() {
            if g.canvas.npc_entities[row][3] & 4 == 0 {
                continue;
            }
            // `entity_descriptor` resolves an NPC row through col 11. Keep that
            // owner/index operation explicit here so the corpus oracle remains an
            // external integration test rather than widening the crate-private API.
            let descriptor_index = g.canvas.npc_entities[row][11];
            assert!(
                descriptor_index >= 0 && (descriptor_index as usize) < g.canvas.npc_defs.len(),
                "map {map} creature {row}: invalid descriptor index {descriptor_index}"
            );
            let descriptor = g.canvas.npc_defs[descriptor_index as usize].clone();
            let descriptor_model = (descriptor[1] & 0xFFFF) as i16 as i32;
            let expected_slot = (1 + descriptor_model) - 134;
            assert!(
                (0..8).contains(&expected_slot),
                "map {map} creature {row}: descriptor {} selects invalid model slot {expected_slot}",
                descriptor[0]
            );

            let entity = EntityRef {
                src: EntitySource::Npc,
                row,
            };
            init_model_entity(&mut g, entity, &descriptor);
            let actual_slot =
                ((g.canvas.npc_entities[row][7] & (0xFFFF_0000u32 as i32)) >> 16) as i16 as i32;
            assert_eq!(
                actual_slot, expected_slot,
                "map {map} creature {row}: descriptor {} was rebound to another NPC model",
                descriptor[0]
            );
            identities.insert(descriptor[0]);
            slots.insert(actual_slot);
            bound += 1;
        }
    }

    assert_eq!(bound, 193, "retail model-NPC placement denominator changed");
    assert_eq!(
        identities.len(),
        48,
        "retail descriptor-identity denominator changed or collapsed"
    );
    assert_eq!(
        slots.len(),
        6,
        "retail model-slot denominator changed or collapsed; a shared-avatar regression may be invisible"
    );
}

/// THE INCREMENT-22 HEADLINE — a composed character animates its WALK CYCLE straight off
/// a live New-Game build, via the REAL build path (D29 model-init retired).
///
/// Build a real creature-bearing map: `init_entities_after_load` (`c.e`) binds each
/// creature to its `.mdl` model and seeds its pose — no by-hand model setup. Then
/// (A) assert a creature is a loaded MODEL entity via the build path; (B) render its
/// composed figure (paints pixels); (C) put it in the walk pose and advance the animation
/// each tick with [`advance_model_anim`] — exactly what `update_npcs`' trailing per-frame
/// advance runs — so the stream-entry index `iU` (`col7` low) steps forward across the
/// cycle; (D) the rendered pose changes as the cycle advances. Fails loudly without
/// `_originals`.
#[test]
fn live_creature_is_a_model_entity_and_walks_on_the_real_world() {
    require_unzip();
    let jar = en_jar();
    let k: u16 = 1; // a real creature-bearing map (19 creatures, all model slot 2 / 102.mdl)
    let mut g = build_real_world_with_models(&jar, k);

    // (A) The build path set every creature up as a MODEL entity — no by-hand setup.
    assert!(
        !g.canvas.npc_entities.is_empty(),
        "map {k} built no creatures — nothing to render"
    );
    let idx = g
        .canvas
        .npc_entities
        .iter()
        .position(|row| {
            (row[3] & 4) != 0 && {
                let iq = ((row[7] & (0xFFFF_0000u32 as i32)) >> 16) as i16 as i32;
                iq >= 0
                    && (iq as usize) < g.canvas.models.len()
                    && g.canvas.models[iq as usize].is_some()
            }
        })
        .expect("a real creature bound a loaded .mdl via the build path (D29 model-init retired)");
    let iq = ((g.canvas.npc_entities[idx][7] & (0xFFFF_0000u32 as i32)) >> 16) as i16 as i32;
    assert!(
        g.canvas.models[iq as usize].is_some(),
        "creature {idx}'s model slot {iq} loaded a real .mdl from _originals"
    );

    // Center the camera on the creature so render_model paints it into the framebuffer.
    let er = EntityRef {
        src: EntitySource::Npc,
        row: idx,
    };
    g.canvas.screen_width = 240;
    g.canvas.screen_height = 320;
    let (wx, wy) = (g.canvas.npc_entities[idx][4], g.canvas.npc_entities[idx][5]);
    g.canvas.camera_x = (wx.wrapping_mul(g.world.tile_w) >> 12) - 120;
    g.canvas.camera_y = (wy.wrapping_mul(g.world.tile_w) >> 12) - 160;

    let render_px = |g: &mut Game| -> usize {
        let mut fb = Image::create_mutable(240, 320);
        {
            let mut gfx = Graphics::new(&mut fb);
            render_model(g, &mut gfx, er);
        }
        // Any painted (opaque, non-background) pixel.
        fb.pixels()
            .iter()
            .filter(|&&p| (p >> 24) != 0 && p != 0xFFFF_FFFF)
            .count()
    };

    // (B) The composed character paints straight off the real build.
    let before = render_px(&mut g);
    assert!(
        before > 0,
        "the real build's model creature painted no pixels"
    );

    // (C) Move it: put it in the WALK pose (part 4) and advance the walk cycle each tick.
    // advance_model_anim is exactly what update_npcs' trailing per-frame advance runs.
    set_anim_entity(&mut g, er, 4);
    let iu_start = g.canvas.npc_entities[idx][7] & 0xFFFF;
    let mut iu_max = iu_start;
    for _ in 0..8 {
        advance_model_anim(&g.canvas.models, &mut g.canvas.npc_entities[idx], true);
        iu_max = iu_max.max(g.canvas.npc_entities[idx][7] & 0xFFFF);
    }
    assert!(
        iu_max > iu_start,
        "the walk-cycle stepper did not advance iU (col7 low) on the real model \
         (start {iu_start}, max {iu_max})"
    );

    // (D) The rendered pose changed as the cycle advanced.
    let after = render_px(&mut g);
    assert_ne!(
        before, after,
        "the rendered walk frame did not change as the stepper advanced the cycle"
    );
}

/// Configure a PLAYER melee attack on the constructed world: a model-flagged, unarmed
/// player at tile `(px, py)` with a low-HP creature target ~700 units away (inside the
/// 1024 unarmed reach), the combat target pre-acquired (the auto-target arm is a
/// boundary). Mirrors the hermetic `game_player_attacks_target` but reuses the REAL
/// tile map / dims the build produced. `w[11] = 1` (a live map ⇒ the fire flag is not
/// cleared; the kill-bit lands in `enemies_killed_mask[1]`).
fn place_target_and_attacking_player(g: &mut Game, px: i32, py: i32, dim0: i32, dim1: i32) {
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![
        EntityRef {
            src: EntitySource::Player,
            row: 0,
        },
        EntityRef {
            src: EntitySource::Npc,
            row: 0,
        },
    ];

    let mut def = vec![0i32; 30];
    def[14] = 0; // target armour (type 5) — bare
    def[27] = 0; // non-hostile ⇒ counted toward active_enemy_count
    def[2] = (-512i16 as i32 & 0xFFFF) | ((-512i16 as i32) << 16); // bbox x0/y0
    def[3] = (512 & 0xFFFF) | (512 << 16); // bbox x1/y1
    g.canvas.npc_defs = vec![def];

    // The player — model entity, unarmed, no spell, alive, on a live map.
    g.canvas.player_state[2] = 0; // a.d[0]
    g.canvas.player_state[3] |= 0x10 | 4 | 8; // player | MODEL | movable
    g.canvas.player_state[4] = px * 4096 + 2048;
    g.canvas.player_state[5] = py * 4096 + 2048;
    g.canvas.player_state[0] = (px & 0xFFFF) | ((py & 0xFFFF) << 16);
    g.canvas.player_state[11] = 1; // live map ⇒ fire not cleared; kill-bit → mask[1]
    g.canvas.player_state[12] = (100 & 0xFFFF) | (100 << 16); // alive
    g.canvas.player_state[14] = 6; // stat_f ⇒ [8,10] damage curve
    g.canvas.player_state[15] = 4701; // stat_m ⇒ always-hit + min (10) player cooldown
    g.canvas.player_state[18] = 1; // level 1 ⇒ no level-up
    g.canvas.player_state[42] = -1; // unarmed
    g.canvas.player_state[45] = -1; // no equipped spell

    // The target creature at the same tile, ~700 units east (inside the 1024 reach).
    let mut row = vec![0i32; 32];
    row[2] = 1;
    row[3] = 0x20; // creature ⇒ damageable + counted
    row[4] = px * 4096 + 2048 + 700;
    row[5] = py * 4096 + 2048;
    row[0] = (px & 0xFFFF) | ((py & 0xFFFF) << 16);
    row[1] = -1;
    row[11] = 0; // def index
    row[12] = (20 & 0xFFFF) | (20 << 16); // 20 HP
    row[14] = -1;
    row[15] = -1;
    row[16] = -1;
    row[20] = -1;
    row[21] = -1;
    row[22] = -1;
    g.canvas.npc_entities = vec![row];
    g.canvas.creature_aux = vec![Vec::new()]; // f123b sized with q (null rows = empty)
    g.canvas.active_enemy_count = 1;
    g.canvas.enemies_killed_mask = vec![0i32; 2];
    // This helper replaces the built world's creatures with the one synthetic target, so
    // reset container_contents with a free slot for its death loot spawn (spawn_death_loot,
    // G-161) — the level build sized the original table for the creatures now removed.
    g.canvas.container_contents = vec![0i32; 4];
    g.world.tally_c = 0;

    // The device viewport + the camera over the fight — the LIVE auto-target arm
    // (batch 7) keeps a target only while it is on screen.
    g.canvas.screen_width = 240;
    g.canvas.screen_height = 320;
    g.canvas.camera_x = (((px * 4096 + 2048) * 16) >> 12) - 120;
    g.canvas.camera_y = (((py * 4096 + 2048) * 16) >> 12) - 160;

    g.canvas.combat_target = 0;
    g.canvas.has_combat_target = true;
    g.canvas.melee_lock_target = -1;
    g.canvas.melee_in_progress = false;
    g.canvas.attack_cooldown = -1;
    g.canvas.frame_counter = 1;
    g.canvas.game_state = 6;
}

/// THE INCREMENT-23 REAL-MAP HEADLINE — the PLAYER attacks an NPC and it can die on the
/// REAL constructed world. Build the real map 71, stand an unarmed model player next to
/// a low-HP creature over the real tile map, hold the fire key (input action 35 →
/// `move_intent_walk`) through `player_move_tick`, and watch the swing land: the target's
/// `col12` current HP falls, and once lethal the next `update_npcs` despawns it. R3: the
/// identical build with fire never pressed leaves the target at full HP and alive. Fails
/// loudly without `_originals`.
#[test]
fn live_player_attacks_and_kills_an_npc_on_the_real_world() {
    require_unzip();
    let jar = en_jar();
    let k: u16 = 71;

    let build = || build_real_world_with_models(&jar, k);

    let mut g = build();
    let (dim0, dim1) = (g.world.dim0, g.world.dim1);

    // A walkable off-border tile to stand the fight on.
    let mut spot = None;
    'scan: for ty in 2..(dim1 - 2) {
        for tx in 2..(dim0 - 2) {
            if tile_ok(&g.world.tile_map, tx, ty) {
                spot = Some((tx, ty));
                break 'scan;
            }
        }
    }
    let (px, py) = spot.expect("map 71 has a walkable tile");
    place_target_and_attacking_player(&mut g, px, py, dim0, dim1);

    let hp0 = (g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32;
    assert_eq!(hp0, 20, "the target starts at 20 HP");

    // Hold fire; within a bounded number of ticks a swing lands (HP strictly drops).
    let mut hp_mid = hp0;
    for _ in 0..30 {
        g.canvas.move_intent_walk = true;
        player_move_tick(&mut g, &VirtualClock::new(0));
        hp_mid = (g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32;
        if hp_mid < hp0 {
            break;
        }
    }
    assert!(
        hp_mid < hp0,
        "the player's melee hit lowered the target HP on the real world: {hp0} -> {hp_mid}"
    );

    // Keep firing until lethal.
    for _ in 0..120 {
        if ((g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32) <= 0 {
            break;
        }
        g.canvas.move_intent_walk = true;
        player_move_tick(&mut g, &VirtualClock::new(0));
    }
    assert!(
        ((g.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32) <= 0,
        "the player drove the target lethal on the real world"
    );

    // The next AI tick despawns the killed target (inc-17 D32 dead path).
    update_npcs(&mut g, &VirtualClock::new(0));
    assert_ne!(
        g.canvas.npc_entities[0][13] & 2,
        0,
        "the killed target is marked passive (col13 & 2)"
    );
    assert_ne!(
        g.canvas.npc_entities[0][3] & 0x8000,
        0,
        "the killed target is hidden from the AI (col3 & 0x8000)"
    );
    assert_eq!(
        g.canvas.active_enemy_count, 0,
        "active_enemy_count decremented on despawn"
    );

    // R3 caused-by control: an identical build with NO fire leaves the target untouched.
    let mut g2 = build();
    place_target_and_attacking_player(&mut g2, px, py, dim0, dim1);
    for _ in 0..150 {
        player_move_tick(&mut g2, &VirtualClock::new(0)); // move_intent_walk never set — no fire
    }
    assert_eq!(
        (g2.canvas.npc_entities[0][12] & 0xFFFF) as i16 as i32,
        20,
        "without firing the target keeps full HP on the real world (R3)"
    );
    assert_eq!(
        g2.canvas.npc_entities[0][13] & 2,
        0,
        "without firing the target never despawns (R3)"
    );
}

/// THE INCREMENT-40-B HEADLINE — the game ENTERS the live-built map. The real
/// `LevelLoadTask` (`b.run`) drives map 71 from 0→100% through the TRUE build path
/// — `finish_build_level`'s terrain staging (`rebuild_occupancy_region`,
/// `c.a:(IIIIZ)V` at progress 95) now runs for real, so the constructed world
/// carries real terrain data — and the state-6 in-world frame then paints REAL
/// tiles through the true `c.f` → `c.d` render with NO elevation neutralization:
/// the live `build_level` ran `build_vertical_runs` (`c.V`), so the elevated-tile
/// chain walks real, terminated runs (the first-ingame gates had to force the
/// terminator because they bypass `build_level`; this gate must not).
///
/// R3, two-sided in-test: the same booted game with the world-render guard closed
/// (a fullscreen menu id ≤ 17) paints a BLANK frame — the non-blank assertions
/// bite on exactly the world render.
#[test]
fn live_b_run_builds_real_terrain_and_the_game_enters() {
    require_unzip();
    let jar = en_jar();
    let d_bytes = d_pack_bytes();
    let d_i8 = to_i8(&d_bytes);
    let k: u16 = 71;

    // The real render boot: master data + sprite atlas + palette over /a, /i, /c.
    let mut g = fresh_game();
    for m in ["a", "i", "c"] {
        let bytes = to_i8(&read_member(&jar, m));
        g.shell.resources.insert(format!("/{m}"), bytes);
    }
    assert!(!load_master_data(&mut g), "load_master_data over real /a");
    init_sprite_atlas(&mut g);
    g.canvas.color_palette = load_palette(&mut g);
    g.canvas.screen_width = 240;
    g.canvas.screen_height = 320;
    init_audio(&mut g);

    // The live load task over the real "d" (the inc-11/12 live path).
    g.shell.resources.insert("d".to_string(), d_i8);
    g.canvas.player_state[12] = 1;
    g.canvas.player_state[42] = -1; // unarmed (the live auto-target arm, batch 7)
    g.canvas.player_state[45] = -1; // no equipped spell
    g.canvas.player_state[11] = k as i32;
    configure_map_load(&mut g, k as i32, 10, 20, false);
    run(&mut g, &VirtualClock::new(0));
    assert_eq!(g.canvas.game_state, 6, "b.run must reach set_state(6)");
    assert_eq!(g.level_load_task.progress_percent, 100);
    assert!(
        !g.canvas.tile_render.is_empty(),
        "no c.S grid after the live build"
    );

    // The two tile-layer pages (the batch preloader `c.a(true,50,75)` is a
    // documented collapse — sprites load lazily/explicitly).
    let tile0 = (g.world.level_origin & 0xFFFF) as i16 as i32;
    let tile1 = ((g.world.level_origin & (-65536)) >> 16) as i16 as i32;
    load_sprite_frame_default(&mut g, tile0);
    load_sprite_frame_default(&mut g, tile1);

    // In-world paint, HUD suppressed exactly as the first-ingame gates do (the
    // world-render guard still passes: overlay flag + menu id > 17).
    g.shell.hud_overlay_active = true;
    g.shell.current_menu_id = 18;
    g.canvas.lockpick_open = false;
    g.shell.menu_flags = 0;

    let mut frame = Image::create_mutable(240, 320);
    {
        let mut gfx = Graphics::new(&mut frame);
        render_frame(&mut g, &mut gfx);
    }
    let colors: std::collections::HashSet<u32> = frame.pixels().iter().copied().collect();
    let white = frame.pixels().iter().filter(|&&p| p == 0xFFFF_FFFF).count();
    let non_black = frame.pixels().iter().filter(|&&p| p != 0xFF00_0000).count();
    eprintln!(
        "map {k} entered: colours={}, white={white}, non-black={non_black}",
        colors.len()
    );
    assert_eq!(white, 0, "white pixels — the in-world paint was skipped");
    assert!(
        colors.len() >= 10,
        "only {} distinct colours — no real tile world painted",
        colors.len()
    );
    // Map 71 is a small 6x6-tile level (a 96x96-px region, ~53% covered — the
    // inc-19 measurement), so the painted-pixel floor is 3 000: far above a blank
    // frame's 0, comfortably below the observed ~4 860.
    assert!(
        non_black > 3_000,
        "only {non_black} painted pixels — the entered world is blank"
    );

    // R3 control: the guard closed (fullscreen menu id ≤ 17) paints NO world —
    // the same assertions must fail on this frame.
    g.shell.current_menu_id = 10;
    let mut blank = Image::create_mutable(240, 320);
    {
        let mut gfx = Graphics::new(&mut blank);
        render_frame(&mut g, &mut gfx);
    }
    let blank_colors: std::collections::HashSet<u32> = blank.pixels().iter().copied().collect();
    assert!(
        blank_colors.len() < 10,
        "the guard-closed control frame painted a world ({} colours) — the \
         non-blank assertions are vacuous",
        blank_colors.len()
    );
}

/// THE BATCH-9 GENERATOR HEADLINE — the procedural WILDERNESS map builds
/// end-to-end on the real "d" templates: the slot-3 autosave, the terrain
/// carve/bake, the template stitch, the spawn pick, the wilderness-party
/// creature scatter, and the shared build_level tail all run to a live 32×32
/// world. Fails loudly without `_originals`.
#[test]
fn generated_wilderness_map_builds_end_to_end() {
    require_unzip();
    let d_i8 = to_i8(&d_pack_bytes());
    let a_i8 = to_i8(&a_pack_bytes());
    let clock = VirtualClock::new(777);
    let mut g = fresh_game();
    load_a_pack(&mut g, &a_i8);
    init_audio(&mut g);
    g.shell.resources.insert("d".to_string(), d_i8.to_vec());
    // A campaign map first — the realistic sequence (the defs/tables load here).
    g.canvas.player_state[12] = 1;
    g.canvas.player_state[11] = 71;
    configure_map_load(&mut g, 71, 10, 20, false);
    run(&mut g, &clock);
    assert_eq!(g.canvas.game_state, 6, "the campaign map must build first");
    g.shell.rng = gothic_game_xlat::jrandom::JavaRandom::with_seed(0xC0FFEE);
    g.canvas.player_state[12] = (100 & 0xFFFF) | (100 << 16); // alive
    g.canvas.player_state[0] = 10 | (20 << 16); // the campaign return tile
    g.canvas.player_state[18] = 1; // level 1 (the party + shop budgets)
    g.canvas.player_state[17] = 100; // the shop gold budget stat
                                     // The encounter rolled the party before arming the load (the retail order).
    gothic_game_xlat::world::roll_wilderness_party(&mut g);

    let ok = gothic_game_xlat::worldgen::try_load_map(&mut g, 0, 0, 4, &clock);
    assert!(ok, "the generator must build from the real templates");
    assert_eq!(g.world.dim0, 32);
    assert_eq!(g.world.dim1, 32);
    assert_eq!(
        g.world.tile_map.len(),
        32,
        "the baked grid is the live tile map"
    );
    assert_eq!(g.canvas.player_state[11], -1, "the wilderness map id");
    assert!(
        !g.canvas.npc_entities.is_empty(),
        "the wilderness party spawned creatures"
    );
    assert!(
        !g.world.entities.is_empty(),
        "build_level composed the entity table"
    );
    let (sx, sy) = (g.world.gen_spawn_x as usize, g.world.gen_spawn_y as usize);
    assert_ne!(
        g.world.tile_map[sy][sx] & 32768,
        0,
        "the spawn tile is walkable"
    );
    assert_eq!(
        g.canvas.trigger_table.len(),
        4,
        "the four border travel triggers armed"
    );
    assert_eq!(
        g.canvas.placement_blobs[0][0], 41,
        "the kind-41 return blob carries the campaign tile"
    );
    // The autosave ran first: the slot-3 timestamp is stamped.
    assert_eq!(g.canvas.save_time_slot3, 777, "the slot-3 autosave ran");
}
