//! `"d"`-pack loader oracle — the highest-value cross-check for this increment.
//!
//! The strict transliteration's `read_pack_header` / `read_map_section` /
//! `read_int_table` / `read_packed_int_table` (class `a`, the World loader) and
//! the INDEPENDENT reversed parser [`gothic_formats::dpack`] are two separate
//! implementations of the same container. Run over the SAME real `"d"` blob from
//! `_originals`, they must agree on the map count (144), the nine header section
//! counts, and every decoded map tile grid — a genuine oracle, not a mirror
//! (rulebook R1/R3; the corpus-acceptance pattern).
//!
//! The `"d"` pack is byte-identical across every official build (FORMATS.md), so
//! the baseline EN jar's copy is representative. The blob is read from the
//! immutable `_originals/` archives at runtime via `unzip -p` (never into a
//! tracked path, never mutating `_originals/`). If `_originals/` is missing the
//! test FAILS loudly — it never skips (a skip that reads as a pass is a banned
//! vacuous gate, R3/GATES).

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_formats::dpack::{DPack, MapId};
use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::world::{read_map_section, read_pack_header};
use gothic_game_xlat::Game;

/// The nine header definition-section counts of the baseline `"d"` (the real,
/// non-trivial values — a vacuity guard for the count comparison).
const EXPECTED_SECTION_COUNTS: [usize; 9] = [97, 17, 18, 35, 14, 81, 13, 7, 14];
const EXPECTED_MAP_COUNT: usize = 144;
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
                "could not locate `_originals/` above {} — the d-pack oracle \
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
    assert!(ok, "`unzip` is required by the d-pack oracle");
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

/// The `"d"` pack bytes from the baseline EN jar (build-constant across builds).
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

/// The `"a"` master-data pack bytes from the baseline EN jar.
fn a_pack_bytes() -> Vec<u8> {
    let jar = originals_dir().join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(jar.is_file(), "missing baseline EN jar {}", jar.display());
    read_member(&jar, "a")
}

fn to_i8(bytes: &[u8]) -> Vec<i8> {
    bytes.iter().map(|&b| b as i8).collect()
}

/// A fresh game with the player record sized (`c.w[11]`/`[12]` are read by the
/// loader), every class initializer run, and the `/a` master-data pack loaded so
/// `sprite_meta` is populated — `read_map_section` now decodes the placement body
/// (`read_placement_tables`), whose exit parser reads `sprite_meta`.
fn fresh_game() -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    g.canvas.player_state = vec![0i32; 55];
    g.shell
        .resources
        .insert("/a".to_string(), to_i8(&a_pack_bytes()));
    assert!(
        !load_master_data(&mut g),
        "load_master_data over the real `/a` reported failure"
    );
    g
}

/// The transliteration's section counts after `read_pack_header` — the row count
/// of each `c.*` definition table, in the fixed section order.
fn translit_section_counts(g: &Game) -> [usize; 9] {
    [
        g.canvas.npc_defs.len(), // a.i -> c.a
        g.canvas.def_r.len(),    // a.q -> c.r
        g.canvas.def_c.len(),    // a.d -> c.c
        g.canvas.def_e.len(),    // a.c -> c.e
        g.canvas.def_p.len(),    // a.l -> c.p
        g.canvas.def_w.len(),    // a.p -> c.w
        g.canvas.def_h.len(),    // a.r -> c.h
        g.canvas.def_u.len(),    // a.e -> c.u
        g.canvas.def_g.len(),    // a.m -> c.g
    ]
}

/// Load one map's tile grid through the STRICT TRANSLITERATION, exactly as
/// `load_map` would: `read_pack_header` over the whole `"d"`, then walk the map
/// directory to `map_id` and decode its tile table.
fn translit_tile_grid(d_i8: &[i8], map_id: u16) -> Vec<Vec<i32>> {
    let mut g = fresh_game();
    // load_map sets c.w[11] = map before read_map_section (its tile reader + the
    // placement parsers read it); the grid is unaffected by the placement decode.
    g.canvas.player_state[11] = map_id as i32;
    let mut dis = ByteSource::new(d_i8.to_vec());
    read_pack_header(&mut g, &mut dis).expect("read_pack_header");
    read_map_section(&mut g, map_id as i32, &mut dis)
        .expect("read_map_section")
        .unwrap_or_else(|| panic!("map {map_id} present in the directory"))
}

#[test]
fn d_loader_agrees_with_the_format_parser_on_the_real_pack() {
    require_unzip();
    let bytes = d_pack_bytes();
    let d_i8 = to_i8(&bytes);

    // The independent reversed parser.
    let pack = DPack::parse(&bytes).expect("gothic_formats::dpack rejected the real `d`");
    assert_eq!(
        pack.maps().len(),
        EXPECTED_MAP_COUNT,
        "dpack: map count differs from the pinned baseline"
    );

    // --- header section counts: translit vs dpack, both vs the pinned baseline.
    let mut g = fresh_game();
    let mut dis = ByteSource::new(d_i8.clone());
    read_pack_header(&mut g, &mut dis).expect("read_pack_header over the real `d`");
    let translit = translit_section_counts(&g);
    for (i, &tc) in translit.iter().enumerate() {
        let dpack_count = pack.header_sections()[i].count() as usize;
        assert_eq!(
            tc, dpack_count,
            "section {i}: transliteration count {tc} != dpack count {dpack_count}"
        );
    }
    assert_eq!(
        translit, EXPECTED_SECTION_COUNTS,
        "section counts drifted from the pinned baseline"
    );

    // --- tile grids: translit vs dpack, cell for cell, on a spread of maps.
    let mut nonzero_cells = 0usize;
    for &k in &SAMPLE_MAPS {
        let grid = translit_tile_grid(&d_i8, k);
        let tt = pack
            .map(MapId(k))
            .unwrap_or_else(|| panic!("dpack: map {k} out of range"))
            .tile_table()
            .unwrap_or_else(|e| panic!("dpack: map {k} tile table: {e}"));

        assert_eq!(grid.len(), tt.height(), "map {k}: grid height differs");
        assert_eq!(
            grid.first().map_or(0, Vec::len),
            tt.width(),
            "map {k}: grid width differs"
        );
        assert_eq!(
            grid.as_slice(),
            tt.cells(),
            "map {k}: transliteration tile grid differs from the format parser"
        );
        nonzero_cells += grid.iter().flatten().filter(|&&c| c != 0).count();
    }
    // Vacuity guard (R3): the grids we compared carry real, mostly-nonzero ids.
    assert!(
        nonzero_cells > 1000,
        "only {nonzero_cells} nonzero tile cells across the sample — suspicious"
    );

    // --- map_count pinned from the transliteration side too: map 143 is present,
    // map 144 walks the whole directory and finds nothing.
    let mut g = fresh_game();
    g.canvas.player_state[11] = (EXPECTED_MAP_COUNT - 1) as i32;
    let mut dis = ByteSource::new(d_i8.clone());
    read_pack_header(&mut g, &mut dis).unwrap();
    assert!(
        read_map_section(&mut g, (EXPECTED_MAP_COUNT - 1) as i32, &mut dis)
            .unwrap()
            .is_some(),
        "the last map (143) must be reachable"
    );
    let mut g = fresh_game();
    let mut dis = ByteSource::new(d_i8.clone());
    read_pack_header(&mut g, &mut dis).unwrap();
    assert!(
        read_map_section(&mut g, EXPECTED_MAP_COUNT as i32, &mut dis)
            .unwrap()
            .is_none(),
        "map index 144 must be past the directory (pins map_count = 144)"
    );
}

/// Can-fail proof (R3): the tile-grid equality is content-sensitive. Map 0's
/// transliterated grid must NOT equal map 1's parsed cells — distinct maps carry
/// distinct tiles, so an agreement that survived the mismatch would be vacuous.
#[test]
fn d_oracle_negative_control_distinct_maps_disagree() {
    require_unzip();
    let bytes = d_pack_bytes();
    let d_i8 = to_i8(&bytes);
    let pack = DPack::parse(&bytes).expect("dpack parse");

    let grid0 = translit_tile_grid(&d_i8, 0);
    let cells0 = pack.map(MapId(0)).unwrap().tile_table().unwrap();
    let cells1 = pack.map(MapId(1)).unwrap().tile_table().unwrap();

    // The aligned comparison agrees...
    assert_eq!(
        grid0.as_slice(),
        cells0.cells(),
        "sanity: map 0 must agree with itself"
    );
    // ...but comparing map 0 against map 1 must NOT agree (the check has teeth).
    assert_ne!(
        grid0.as_slice(),
        cells1.cells(),
        "negative control failed: map 0 'agreed' with map 1 — the tile-grid \
         comparison is not content-sensitive"
    );
}

/// Can-fail proof (R3): the header parse is byte-exact. A one-byte perturbation of
/// the first section's record COUNT reframes it (the parser reads `count` rows of
/// fixed fields, self-framing past the redundant length word), so at least the
/// first section count must diverge from the pinned baseline — and reading the
/// extra row over-runs into the next section, cascading the rest (or the parse
/// runs off the end and errors). Never a silent match.
#[test]
fn d_oracle_negative_control_corrupt_header_desyncs() {
    require_unzip();
    let bytes = d_pack_bytes();
    let mut d_i8 = to_i8(&bytes);
    // The first section's count word is at offset 2..4 (big-endian); its low byte
    // is at offset 3. Bump it so the parser reads one extra entity-def row.
    d_i8[3] = d_i8[3].wrapping_add(1);

    let mut g = fresh_game();
    let mut dis = ByteSource::new(d_i8);
    // The parse either runs off the end (a genuine rejection) or, if it survives,
    // the section counts must have diverged — never a silent match.
    if read_pack_header(&mut g, &mut dis).is_ok() {
        assert_ne!(
            translit_section_counts(&g),
            EXPECTED_SECTION_COUNTS,
            "corrupting the header count left every section count intact — the \
             parser is not byte-sensitive"
        );
    }
}
