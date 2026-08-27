//! Level-build oracle — the constructed world from a REAL map's placement stream.
//!
//! Increment 8 ports the front of the per-map placement decode (D16): the
//! creature (`a.f`), object (`a.g`), and item (`a.a:(DIS)V`) sub-parsers that
//! `read_placement_tables` (`a.b`) runs first, in that order, over the map body
//! immediately after the tile table. This test drives them over the REAL `"d"`
//! pack from `_originals`, exactly as a level load would reach them, and asserts
//! the CONSTRUCTED WORLD.
//!
//! The independent reversed parser [`gothic_formats::dpack`] frames each map body
//! and decodes the tile table, but exposes the ten placement tables only as raw
//! [`MapSection::placement_bytes`] (it does not decode them). So the cross-checks
//! this test can make against dpack are:
//!
//! * **Tile grid** — the transliteration's decoded grid equals dpack's, cell for
//!   cell (the map-body framing, shared with the `dpack_oracle`).
//! * **Map-body boundary** — the creature count the parser reads equals dpack's
//!   raw first placement byte, i.e. both implementations agree on where the tile
//!   table ends and the placement stream begins.
//!
//! dpack cannot validate the per-section framing (it decodes no section), so the
//! *internal* correctness of the ported prefix is asserted structurally against
//! the real data instead: every decoded creature's definition index (col 11, the
//! first byte of each variable-width record) must be a valid `npc_defs` index. A
//! framing bug that consumed the wrong number of bytes for any record would shift
//! every following record and land these indices on garbage bytes — so this
//! holding across four maps is real evidence the conditional-width creature record
//! is framed correctly. A full byte-exact placement oracle (the whole map body
//! consumed to the last byte) awaits the remaining sub-parsers — the category
//! reader `a.a:(DIS,I)V` and the exit reader `a.h` — in a later increment.
//!
//! `read_placement_tables` itself stays the D16 no-op boundary, so
//! `read_map_section` leaves the stream cursor at the placement start and this
//! test resumes reading the ported prefix from there — the real build path.
//!
//! If `_originals/` is missing the test FAILS loudly — it never skips (R3/GATES).

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_formats::dpack::{DPack, MapId};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::world::{
    read_map_section, read_pack_header, read_placement_creatures, read_placement_items,
    read_placement_objects,
};
use gothic_game_xlat::Game;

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

fn d_pack_bytes() -> Vec<u8> {
    let jar = originals_dir().join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(jar.is_file(), "missing baseline EN jar {}", jar.display());
    let bytes = read_member(&jar, "d");
    assert!(
        bytes.len() > 90_000,
        "the `d` member is suspiciously small ({} bytes)",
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
    g
}

/// The constructed world after the ported placement prefix, for one map.
struct BuiltPrefix {
    grid: Vec<Vec<i32>>,
    /// The definition index (col 11) of every decoded creature.
    creature_defs: Vec<i32>,
    object_count: i32,
    item_count: i32,
    /// How many bytes the ported prefix consumed from the placement region.
    prefix_len: usize,
    /// Count of `npc_defs` rows (for validating the creature def indices).
    def_count: usize,
}

/// Run `read_pack_header`, walk to `map_id` (`read_map_section` returns the grid
/// AND — because `read_placement_tables` is the D16 no-op — leaves the cursor at
/// the placement start), then drive the ported prefix (creatures -> objects ->
/// items) from the same cursor.
fn build_prefix(d_i8: &[i8], map_id: u16) -> BuiltPrefix {
    let mut g = fresh_game();
    let mut dis = ByteSource::new(d_i8.to_vec());
    read_pack_header(&mut g, &mut dis).expect("read_pack_header over the real `d`");
    let grid = read_map_section(&mut g, map_id as i32, &mut dis)
        .expect("read_map_section")
        .unwrap_or_else(|| panic!("map {map_id} present in the directory"));

    // load_map sets c.w[11] = map before reading placement (the parsers read it to
    // index the per-level bitmasks).
    let placement_start = dis.pos;
    g.canvas.player_state[11] = map_id as i32;

    read_placement_creatures(&mut g, &mut dis).expect("read_placement_creatures");
    let creature_defs: Vec<i32> = g.canvas.npc_entities.iter().map(|c| c[11]).collect();
    // Neither objects nor items mutate these tallies, so their post-creature values
    // are what the object/item sizing uses.
    let tally_j = g.world.tally_j;
    let tally_n = g.world.tally_n;

    read_placement_objects(&mut g, &mut dis).expect("read_placement_objects");
    let object_count = g.canvas.placement_objects.len() as i32 - tally_j - 15;

    read_placement_items(&mut g, &mut dis).expect("read_placement_items");
    let item_count = g.canvas.placement_items.len() as i32 - tally_n;

    BuiltPrefix {
        grid,
        creature_defs,
        object_count,
        item_count,
        prefix_len: dis.pos - placement_start,
        def_count: g.canvas.npc_defs.len(),
    }
}

#[test]
fn level_build_prefix_constructs_the_world_from_the_real_pack() {
    require_unzip();
    let bytes = d_pack_bytes();
    let d_i8 = to_i8(&bytes);
    let pack = DPack::parse(&bytes).expect("gothic_formats::dpack rejected the real `d`");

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

        let built = build_prefix(&d_i8, k);

        // (1) Tile grid agrees with dpack, cell for cell (map-body framing).
        assert_eq!(
            built.grid.as_slice(),
            dpack_tiles.cells(),
            "map {k}: transliteration tile grid differs from dpack"
        );

        // (2) Map-body boundary: the creature count equals dpack's raw first
        // placement byte — both implementations end the tile table at the same
        // offset, so the placement stream begins at the same place.
        let dpack_creatures = (placement[0] as i8 as i32).max(0) as usize;
        assert_eq!(
            built.creature_defs.len(),
            dpack_creatures,
            "map {k}: creature count {} != dpack raw byte {}",
            built.creature_defs.len(),
            dpack_creatures
        );

        // (3) Structural validity on real data: every decoded creature's def index
        // is a valid npc_defs row. A record mis-framed by even one byte would shift
        // the following records and land these on garbage.
        for (i, &def) in built.creature_defs.iter().enumerate() {
            assert!(
                def >= 0 && (def as usize) < built.def_count,
                "map {k}: creature {i} def index {def} out of range 0..{} — the \
                 creature record mis-framed",
                built.def_count
            );
        }

        // (4) Object / item counts are non-negative and the prefix is a strict,
        // in-bounds prefix of the map body (the unported category/exit/... tail
        // still follows).
        assert!(built.object_count >= 0, "map {k}: negative object count");
        assert!(built.item_count >= 0, "map {k}: negative item count");
        assert!(
            built.prefix_len < placement.len(),
            "map {k}: ported prefix consumed the whole body ({} of {}) — the \
             unported tail is missing",
            built.prefix_len,
            placement.len()
        );

        total_records +=
            built.creature_defs.len() + built.object_count as usize + built.item_count as usize;
    }

    // Vacuity guard (R3): the sampled maps carry real placement records, not zeros.
    assert!(
        total_records > 0,
        "no creature/object/item records across the sampled maps — suspicious"
    );
}

/// Can-fail proof (R3): the constructed world is content-sensitive. Bumping the
/// creature count byte in the map's placement region (located via an honest first
/// pass) must change the number of creatures the parser builds — an agreement that
/// survived the perturbation would be vacuous.
#[test]
fn level_build_negative_control_perturbed_creature_count_changes_the_world() {
    require_unzip();
    let bytes = d_pack_bytes();
    let d_i8 = to_i8(&bytes);

    // A sampled map with a small non-negative creature count (so +1 is a clean
    // change, never the -1 -> 0 max(0) edge).
    let pack = DPack::parse(&bytes).expect("dpack parse");
    let &k = SAMPLE_MAPS
        .iter()
        .find(|&&k| {
            let p = pack.map(MapId(k)).unwrap().placement_bytes().unwrap();
            (0..120).contains(&(p[0] as i8 as i32))
        })
        .expect("a sampled map with a workable creature count");

    // Honest pass: find the placement start (absolute offset in the `d` stream).
    let mut g = fresh_game();
    let mut dis = ByteSource::new(d_i8.clone());
    read_pack_header(&mut g, &mut dis).unwrap();
    read_map_section(&mut g, k as i32, &mut dis)
        .unwrap()
        .unwrap();
    let placement_start = dis.pos;
    g.canvas.player_state[11] = k as i32;
    read_placement_creatures(&mut g, &mut dis).unwrap();
    let baseline = g.canvas.npc_entities.len();

    // Perturbed pass: bump the creature count byte at the placement start.
    let mut d_pert = d_i8.clone();
    d_pert[placement_start] = d_pert[placement_start].wrapping_add(1);
    let mut g2 = fresh_game();
    let mut dis2 = ByteSource::new(d_pert);
    read_pack_header(&mut g2, &mut dis2).unwrap();
    read_map_section(&mut g2, k as i32, &mut dis2)
        .unwrap()
        .unwrap();
    g2.canvas.player_state[11] = k as i32;
    read_placement_creatures(&mut g2, &mut dis2).unwrap();

    assert_ne!(
        g2.canvas.npc_entities.len(),
        baseline,
        "perturbing the creature count byte left the built creature count unchanged \
         — the constructed world is not content-sensitive"
    );
}
