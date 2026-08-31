//! THE INCREMENT-25 HEADLINE (camera) — the viewport follows the player.
//!
//! Increment 24 left `update_camera` (`c.k`) a collapsed no-op (D40): the camera
//! stayed at its build origin and the painted world never scrolled. This gate drives
//! the faithful camera-follow through the LIVE loop (`main_loop_tick`) over a real,
//! large `_originals` map (map 8, 20×20 tiles = 320 px wide, wider than the 240 px
//! screen, so the horizontal camera is free to track rather than force-centred), and
//! asserts:
//!
//!   * as the player WALKS east under real key input, the camera offset TRACKS it —
//!     `camera_x` advances with the player; and
//!   * the painted world SCROLLS — the framebuffer of the tracking frame differs
//!     substantially from the still-camera frame (the tile background moved).
//!
//! R3 (proven-red on a perturbation): a second, identically-built world driven for
//! the SAME number of frames with NO movement key keeps its camera at the clamped
//! origin and paints the un-scrolled frame. The moving run's camera and frame both
//! differ from that control — under the inc-24 no-op both runs left `camera_x` at 0
//! and painted the identical frame, so every assertion below goes red.
//!
//! Map 8's placed creatures are armed (their AI reaches the unported weapon-range
//! boundary), so — exactly as the inc-20 creatures gate does — the entity set is
//! reduced to the player alone; the real large TILE world (what the camera scrolls)
//! is kept intact. Reads content from `_originals`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{load_master_data, main_loop_tick};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::game::{EntityRef, EntitySource};
use gothic_game_xlat::input::{key_pressed, key_released};
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame_default};
use gothic_game_xlat::world::{
    alloc_camera_tile_buffer, alloc_entity_spatial_grid, build_entity_table, read_map_section,
    read_pack_header,
};
use gothic_game_xlat::Game;
use gothic_jvm::VirtualClock;
use gothic_me::canvas::KEY_RIGHT;
use gothic_me::graphics::Graphics;
use gothic_me::Image;

const MAP: i32 = 8; // a real 20×20 map — wider than the screen, so x is free to track.
const W: i32 = 240;
const H: i32 = 320;
const WALK_FRAMES: usize = 20;

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        assert!(
            dir.pop(),
            "could not locate `_originals/` above {} — the camera-follow gate requires \
             the materialized originals (run `just bootstrap`)",
            env!("CARGO_MANIFEST_DIR")
        );
    }
}

fn require_unzip() {
    let ok = Command::new("unzip")
        .arg("-v")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    assert!(ok, "`unzip` is required by the camera-follow gate");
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

fn to_i8(bytes: &[u8]) -> Vec<i8> {
    bytes.iter().map(|&b| b as i8).collect()
}

fn en_jar() -> PathBuf {
    let jar = originals_dir().join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(jar.is_file(), "missing baseline EN jar {}", jar.display());
    jar
}

/// Build the real large map, keep only the player entity (drop the armed creatures),
/// and stand a movable player mid-map facing east. Returns the ready in-world game.
fn build_walkable_world(jar: &Path) -> Game {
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

    // Decode map 8's tile grid + geometry.
    g.canvas.player_state = vec![0i32; 55];
    g.canvas.player_state[11] = MAP;
    let mut dis = ByteSource::new(to_i8(&read_member(jar, "d")));
    read_pack_header(&mut g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(&mut g, MAP, &mut dis)
        .expect("read_map_section")
        .expect("map 8 present in the directory");
    g.world.tile_map = grid;
    alloc_entity_spatial_grid(&mut g);
    build_entity_table(&mut g);
    // Neutralize the unbuilt raised-terrain elevation chain (the collapsed terrain
    // builder is a boundary) so the elevated-tile pass is inert.
    for row in g.world.tile_map.iter_mut() {
        for cell in row.iter_mut() {
            *cell = (*cell & !(7 << 12) & !(7 << 28)) | (7 << 12) | (7 << 28);
        }
    }
    // Decode the tile-layer sprite pages so the background has real pixels to scroll.
    let tile0 = (g.world.level_origin & 0xFFFF) as i16 as i32;
    let tile1 = ((g.world.level_origin & (-65536)) >> 16) as i16 as i32;
    load_sprite_frame_default(&mut g, tile0);
    load_sprite_frame_default(&mut g, tile1);
    alloc_camera_tile_buffer(&mut g);

    // Drop the armed placed creatures; keep the player alone (its AI-less set runs the
    // loop without reaching the weapon-range boundary), over the real large tile world.
    let (dim0, dim1) = (g.world.dim0, g.world.dim1);
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![EntityRef {
        src: EntitySource::Player,
        row: 0,
    }];
    g.canvas.npc_entities = vec![];

    // A movable player, mid-map, level 1, full HP, no lock-on.
    g.canvas.player_state[2] = 0;
    // This camera fixture intentionally uses a model-less player.  Assign the
    // exact flags after build_entity_table instead of preserving its transient
    // composed-model bit without a populated model slot.
    g.canvas.player_state[3] = 16 | 8; // player marker | movable
    g.canvas.player_state[4] = 5 * 4096 + 2048; // tile x = 5
    g.canvas.player_state[5] = 10 * 4096 + 2048; // tile y = 10
    g.canvas.player_state[12] = (200 & 0xFFFF) | (200 << 16); // HP 200/200
    g.canvas.player_state[42] = -1; // unarmed (the live auto-target arm reads it, batch 7)
    g.canvas.player_state[45] = -1; // no equipped spell
    g.canvas.player_state[16] = 1024; // base speed
    g.canvas.player_state[18] = 1; // level 1 (XP threshold > 0 ⇒ no level-up boundary)
    g.canvas.player_state[17] = 0; // XP 0
    g.canvas.player_state[30] = 1; // facing east
    g.canvas.combat_target = -1; // no lock-on (teleport resets it)
    g.canvas.game_state = 6;
    g.shell.hud_overlay_active = false;
    g.canvas.frame_counter = 1;
    g
}

fn tick(g: &mut Game, fb: &mut Image, clock: &VirtualClock) {
    let mut gfx = Graphics::new(fb);
    main_loop_tick(g, &mut gfx, clock);
}

/// Count pixels that differ between two equally-sized frames.
fn pixel_diff(a: &Image, b: &Image) -> usize {
    a.pixels()
        .iter()
        .zip(b.pixels())
        .filter(|(x, y)| x != y)
        .count()
}

#[test]
fn camera_follows_the_player_and_scrolls_the_world() {
    require_unzip();
    let jar = en_jar();
    let clock = VirtualClock::new(0);

    // --- Moving run: hold RIGHT; the player walks east through the live loop ---
    let mut g = build_walkable_world(&jar);
    let mut fb_move = Image::create_mutable(W, H);
    tick(&mut g, &mut fb_move, &clock); // one settling frame

    let cam_x0 = g.canvas.camera_x;
    let player_x0 = g.canvas.player_state[4];
    let mut fb_start = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut fb_start);
        main_loop_tick(&mut g, &mut gfx, &clock); // capture the un-scrolled start frame
    }

    key_pressed(&mut g, KEY_RIGHT);
    for _ in 0..WALK_FRAMES {
        tick(&mut g, &mut fb_move, &clock);
    }
    key_released(&mut g, KEY_RIGHT);

    let cam_x_move = g.canvas.camera_x;
    let player_x_move = g.canvas.player_state[4];

    assert_eq!(
        g.canvas.game_state, 6,
        "the game stayed in-world across the walk (no boundary)"
    );
    assert!(
        player_x_move > player_x0,
        "the player did not walk east under KEY_RIGHT ({player_x0} -> {player_x_move})"
    );
    assert!(
        cam_x_move > cam_x0,
        "the camera did not track the walking player (camera_x {cam_x0} -> {cam_x_move})"
    );
    // A trackable map: the horizontal camera actually left its clamped origin.
    assert!(
        cam_x_move > 0,
        "camera_x stayed at the origin ({cam_x_move}) — the follow did not engage"
    );
    // The world scrolled: the tracking frame differs from the un-scrolled start frame
    // across a large share of the screen (a mere player-sprite move cannot).
    let scroll = pixel_diff(&fb_start, &fb_move);
    assert!(
        scroll > (W * H / 4) as usize,
        "the painted world did not scroll: only {scroll} of {} px changed",
        W * H
    );

    // --- R3 control: an identical world driven the SAME frames with NO key ---
    let mut g2 = build_walkable_world(&jar);
    let mut fb_still = Image::create_mutable(W, H);
    tick(&mut g2, &mut fb_still, &clock); // matching settling frame
    tick(&mut g2, &mut fb_still, &clock); // matching start-frame tick
    for _ in 0..WALK_FRAMES {
        tick(&mut g2, &mut fb_still, &clock);
    }
    let cam_x_still = g2.canvas.camera_x;

    assert_eq!(
        g2.canvas.player_state[4], player_x0,
        "the still control's player must not have moved"
    );
    assert!(
        cam_x_move > cam_x_still,
        "movement did not advance the camera past the still control \
         (moved {cam_x_move} vs still {cam_x_still})"
    );
    assert!(
        pixel_diff(&fb_still, &fb_move) > (W * H / 4) as usize,
        "the moving frame did not scroll relative to the still control"
    );
}
