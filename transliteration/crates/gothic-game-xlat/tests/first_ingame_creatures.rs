//! THE INCREMENT-20 HEADLINE — a real gameplay map paints its foreground SPRITE
//! entities over the tile world (retires the sprite path of D37).
//!
//! Increment 19 rendered the tile background; the depth-sorted per-entity render was
//! the D37 boundary. This gate builds a real creature/entity-bearing gameplay map
//! (map 8, dim 20×20 — chosen from `_originals` because it places many sprite-path
//! entities: 27 exit-class + 16 object rows) over the real `d`/`a`/`i`/`c` packs,
//! then paints the state-6 frame through the true `c.f` entry (→ `c.d`, since
//! `w[11] = 8 ≠ 0`). The `c.d` visible-entity block now walks the `a.f59a` spatial
//! grid, z-sorts the visible entities, and draws each one's sprite frame via
//! `render_entity` (`c.a([IZ)`) over the tile background.
//!
//! The assertion (R3): the FULL frame paints foreground sprite pixels the tiles-only
//! frame does not — the entity render is exactly the difference over an identical
//! tile background. Proven RED two ways: (1) the tiles-only background (the entity
//! block skipped) has no such pixels, and (2) clearing the spatial grid so the block
//! walks NO entities reproduces the tiles-only frame exactly.
//!
//! ## Boundaries this headline respects
//! - **Raised-terrain elevation (bits 12–14 / 28–30 of each tile cell)** is built by
//!   the collapsed terrain builder (`rebuild_tiles`/`c.S`, a recorded boundary), so
//!   the New-Game build leaves it unbuilt. The elevated-tile chain (`c.a(III)`) would
//!   walk that unbuilt data indefinitely, so this gate forces the elevation nibbles
//!   to the terminator (7): the elevated pass is inert (no raised terrain), and the
//!   base tiles + foreground entities render. `render_tile`'s own identity/flip
//!   behavior is proven hermetically in `world_paint`'s unit tests.
//! - **Creatures/NPCs (`0x20`) and the player (`0x10`)** render through the composed
//!   `c.d([I,Graphics)` character (D39, unmodeled) — a documented no-op. The
//!   foreground SPRITES here are the exit-class/object/category entities (D37 sprite
//!   path), not the model-path characters.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame_default};
use gothic_game_xlat::world::{
    alloc_camera_tile_buffer, alloc_entity_spatial_grid, build_entity_table, read_map_section,
    read_pack_header,
};
use gothic_game_xlat::world_paint::{blit_tile_buffer, render_frame};
use gothic_game_xlat::Game;

use gothic_me::graphics::Graphics;
use gothic_me::Image;

const W: i32 = 240;
const H: i32 = 320;
const MAP: i32 = 8; // a real gameplay map with 27 exit-class + 16 object sprite entities.

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the in-game-creatures gate requires \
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
    assert!(ok, "`unzip` is required by the in-game-creatures gate");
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

/// Boot the engine far enough to have the master data (the `def_*` caches), the
/// sprite atlas, and the palette — the real boot order over `/a`, `/i`, `/c`.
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
    g
}

/// New Game for `MAP`: decode the tile grid + geometry (`read_map_section`, which
/// also decodes the placement tables), allocate the spatial grid, and build the
/// entity table (`build_entity_table` links every placed entity into `a.f59a`).
fn build_map(g: &mut Game, d_i8: &[i8]) {
    g.canvas.player_state = vec![0i32; 55];
    g.canvas.player_state[42] = -1;
    g.canvas.player_state[45] = -1;
    g.canvas.player_state[11] = MAP; // load_map: c.w[11] = map
    let mut dis = ByteSource::new(d_i8.to_vec());
    read_pack_header(g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(g, MAP, &mut dis)
        .expect("read_map_section")
        .expect("map present in the directory");
    g.world.tile_map = grid;
    alloc_entity_spatial_grid(g); // a.f()
    build_entity_table(g); // a.o()
    neutralize_elevation(g);
}

/// Force every tile cell's elevation nibbles (bits 12–14 and 28–30) to the
/// terminator (7). The raised-terrain elevation chain is written by the collapsed
/// terrain builder (a boundary), so on the New-Game build it is unbuilt; the
/// terminator makes the elevated-tile pass inert (no raised terrain painted) while
/// the base tiles and the foreground entities render.
fn neutralize_elevation(g: &mut Game) {
    for row in g.world.tile_map.iter_mut() {
        for cell in row.iter_mut() {
            *cell = (*cell & !(7 << 12) & !(7 << 28)) | (7 << 12) | (7 << 28);
        }
    }
}

/// Load the tile-layer sprite pages so the tile background has decoded pixels. The
/// entity sprites are pulled lazily by `render_entity` (`c.l`), so they need no
/// explicit preload.
fn preload_tiles(g: &mut Game) {
    let tile0 = (g.world.level_origin & 0xFFFF) as i16 as i32;
    let tile1 = ((g.world.level_origin & (-65536)) >> 16) as i16 as i32;
    load_sprite_frame_default(g, tile0);
    load_sprite_frame_default(g, tile1);
}

fn in_world_state(g: &mut Game) {
    g.canvas.game_state = 6;
    // Render the WORLD while suppressing the in-world HUD tail (inc-25): with the
    // overlay flag set and a menu id > 17 the world-render guard still passes, so the
    // tile + entity render is byte-identical, while `!hud_overlay_active` skips the HUD.
    // This gate isolates the entity render; the HUD has its own headline (hud_live.rs).
    g.shell.hud_overlay_active = true;
    g.shell.current_menu_id = 18;
    g.canvas.lockpick_open = false;
    g.shell.menu_flags = 0;
}

fn distinct_colors(img: &Image) -> HashSet<u32> {
    img.pixels().iter().copied().collect()
}
fn count(img: &Image, c: u32) -> usize {
    img.pixels().iter().filter(|&&p| p == c).count()
}

const BLACK: u32 = 0xFF00_0000;
const WHITE: u32 = 0xFFFF_FFFF;

/// THE HEADLINE — a real gameplay map's foreground SPRITE entities paint over the
/// tile world through the true `c.f` → `c.d` render.
#[test]
fn gameplay_map_paints_its_foreground_sprite_entities() {
    require_unzip();
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    build_map(&mut g, &to_i8(&read_member(&jar, "d")));
    preload_tiles(&mut g);
    alloc_camera_tile_buffer(&mut g);
    in_world_state(&mut g);

    // (A) The tile background alone — the shared `c.p` (the entity block skipped).
    let mut tiles_only = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut tiles_only);
        blit_tile_buffer(&mut g, &mut gfx);
    }

    // (B) The full state-6 frame through the true entry — tiles + the depth-sorted
    // foreground entity render.
    let mut full = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut full);
        render_frame(&mut g, &mut gfx);
    }

    // (C) PROVEN-RED: the same full render with the spatial grid cleared, so the
    // visible-entity block walks NO entities — it must reproduce the tiles-only frame.
    let mut skipped = Image::create_mutable(W, H);
    {
        for r in g.world.entity_spatial_grid.iter_mut() {
            for c in r.iter_mut() {
                *c = -1;
            }
        }
        let mut gfx = Graphics::new(&mut skipped);
        render_frame(&mut g, &mut gfx);
    }

    let full_vs_tiles = full
        .pixels()
        .iter()
        .zip(tiles_only.pixels().iter())
        .filter(|(a, b)| a != b)
        .count();
    let skipped_vs_tiles = skipped
        .pixels()
        .iter()
        .zip(tiles_only.pixels().iter())
        .filter(|(a, b)| a != b)
        .count();
    let colors_full = distinct_colors(&full).len();
    let colors_tiles = distinct_colors(&tiles_only).len();
    eprintln!(
        "map {MAP}: full-vs-tiles Δ={full_vs_tiles}px, skipped-vs-tiles Δ={skipped_vs_tiles}px, \
         colours full={colors_full} tiles={colors_tiles}, white={} black={}",
        count(&full, WHITE),
        count(&full, BLACK),
    );

    // (1) The screen clear ran (no unpainted white remains).
    assert_eq!(
        count(&full, WHITE),
        0,
        "white pixels remain — the in-world paint was skipped (no screen clear)"
    );
    // (2) The tile background painted real multi-coloured atlas pixels.
    assert!(
        colors_tiles >= 8,
        "only {colors_tiles} tile colours — the tile background did not render"
    );
    // (3) THE HEADLINE: the foreground entity render painted a substantial region of
    // pixels the tiles-only background does not have.
    assert!(
        full_vs_tiles > 500,
        "only {full_vs_tiles} pixels differ from the tiles-only frame — the foreground \
         sprite entities did not render"
    );
    // (4) The entities are a foreground region, not a full-screen repaint.
    assert!(
        full_vs_tiles < (W * H) as usize,
        "the entity render repainted the whole frame — not a foreground region"
    );
    // (5) The entity render only ADDS colour over the tile world (its palette is a
    // superset — it never loses tile colours).
    assert!(
        colors_full >= colors_tiles,
        "the full frame has fewer colours ({colors_full}) than the tiles-only frame \
         ({colors_tiles}) — the entity render clobbered the tile world"
    );
    // (6) PROVEN-RED: with the spatial grid cleared, the visible-entity block walks
    // nothing and the frame is exactly the tile background again.
    assert_eq!(
        skipped_vs_tiles, 0,
        "clearing the spatial grid still changed {skipped_vs_tiles} pixels vs the \
         tiles-only frame — the delta is NOT the entity block (the gate is not red)"
    );
}
