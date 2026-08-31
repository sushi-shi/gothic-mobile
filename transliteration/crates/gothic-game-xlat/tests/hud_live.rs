//! THE INCREMENT-25 HEADLINE (HUD) — the in-world HUD paints over the world frame.
//!
//! The gameplay HUD (`c.c` → `c.b(graphics,0)`) had been a collapsed no-op since
//! inc-20. This gate renders a real gameplay map (map 8) through the true state-6
//! entry (`render_frame` → `render_world`) and proves the HUD paints over the world.
//!
//! Two facts, both R3-controlled against the SAME world drawn with the HUD suppressed
//! (the game's own `hud_overlay_active` flag set with a menu id > 17: the world-render
//! guard still passes so the world paints, but the `!hud_overlay_active` HUD tail is
//! skipped) — under the inc-20 no-op both frames were identical, so every assertion
//! goes red:
//!
//!   1. `the_hud_frame_sprites_paint_over_the_world` — the HUD status-frame sprites
//!      (146/138/126, loaded from the real atlas) paint: the HUD frame carries more
//!      distinct colours and more painted pixels than the no-HUD frame. No injection.
//!
//!   2. `the_health_bar_scales_with_player_hp` — the ported HEALTH bar (`c.m`, a red
//!      `0xFF0000` `fillRect` whose height is the player's HP fraction of a 32-px
//!      track) paints, and its red pixel count grows with HP. The bar is gated on the
//!      HUD frame sprite 139, which the real game's boot renderer build (`engine_build`,
//!      a recorded boundary) provides but this port's `&4`-gated atlas loader leaves
//!      unloaded (139 is a flag-2 sprite); the test injects that one frame — standing
//!      in for the boundary — so the ported bar LOGIC is exercised. R3: the no-HUD
//!      control has zero red, and a fuller HP paints strictly more red.
//!
//! Map 8's armed placed creatures are dropped (their AI reaches the weapon boundary);
//! the real large tile world is kept. Reads `_originals`; FAILS loudly if absent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::game::{EntityRef, EntitySource};
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame_default};
use gothic_game_xlat::world::{
    alloc_camera_tile_buffer, alloc_entity_spatial_grid, build_entity_table, read_map_section,
    read_pack_header,
};
use gothic_game_xlat::world_paint::render_frame;
use gothic_game_xlat::Game;
use gothic_me::graphics::Graphics;
use gothic_me::Image;

const MAP: i32 = 8;
const W: i32 = 240;
const H: i32 = 320;
const RED: u32 = 0xFFFF_0000; // c.m health bar (0xFF0000 opaque)

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        assert!(
            dir.pop(),
            "could not locate `_originals/` above {} — the HUD gate requires the \
             materialized originals (run `just bootstrap`)",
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
    assert!(ok, "`unzip` is required by the HUD gate");
}

fn read_member(jar: &Path, member: &str) -> Vec<u8> {
    let out = Command::new("unzip")
        .arg("-p")
        .arg(jar)
        .arg(member)
        .output()
        .unwrap_or_else(|e| panic!("unzip -p {} {member}: {e}", jar.display()));
    assert!(out.status.success(), "unzip -p {} {member}", jar.display());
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

/// Build the real large map 8 with a movable player (HP `hp_cur`/`hp_max`) and only
/// the player entity. If `inject_frame_139`, provide the boot-time HUD frame sprite
/// 139 that `engine_build` (a boundary) would supply, so the ported bar logic runs.
fn build(jar: &Path, hp_cur: i32, hp_max: i32, inject_frame_139: bool) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    for m in ["a", "i", "c"] {
        g.shell
            .resources
            .insert(format!("/{m}"), to_i8(&read_member(jar, m)));
    }
    assert!(!load_master_data(&mut g), "load_master_data failed");
    init_sprite_atlas(&mut g);
    g.canvas.color_palette = load_palette(&mut g);
    g.canvas.screen_width = W;
    g.canvas.screen_height = H;

    g.canvas.player_state = vec![0i32; 55];
    // This direct map fixture bypasses retail's new-game reset.
    g.canvas.player_state[42] = -1;
    g.canvas.player_state[45] = -1;
    g.canvas.player_state[11] = MAP;
    let mut dis = ByteSource::new(to_i8(&read_member(jar, "d")));
    read_pack_header(&mut g, &mut dis).expect("read_pack_header");
    let grid = read_map_section(&mut g, MAP, &mut dis)
        .expect("read_map_section")
        .expect("map 8 present");
    g.world.tile_map = grid;
    alloc_entity_spatial_grid(&mut g);
    build_entity_table(&mut g);
    for row in g.world.tile_map.iter_mut() {
        for cell in row.iter_mut() {
            *cell = (*cell & !(7 << 12) & !(7 << 28)) | (7 << 12) | (7 << 28);
        }
    }
    let tile0 = (g.world.level_origin & 0xFFFF) as i16 as i32;
    let tile1 = ((g.world.level_origin & (-65536)) >> 16) as i16 as i32;
    load_sprite_frame_default(&mut g, tile0);
    load_sprite_frame_default(&mut g, tile1);
    alloc_camera_tile_buffer(&mut g);

    let (dim0, dim1) = (g.world.dim0, g.world.dim1);
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![EntityRef {
        src: EntitySource::Player,
        row: 0,
    }];
    g.canvas.npc_entities = vec![];

    g.canvas.player_state[3] |= 16 | 8;
    g.canvas.player_state[4] = 10 * 4096 + 2048;
    g.canvas.player_state[5] = 10 * 4096 + 2048;
    g.canvas.player_state[12] = (hp_cur & 0xFFFF) | (hp_max << 16);
    g.canvas.combat_target = -1;
    g.canvas.game_state = 6;

    if inject_frame_139 {
        // The engine_build-provided HUD frame sprite (a boundary): a decoded page + a
        // frame-0 region. Only its height (region index 4) is read by the bars (never
        // blitted); a realistic tall frame (40 px) anchors the 32-px bar track on-screen
        // as the device's bottom HUD does (a tiny stand-in would sit below the viewport).
        g.canvas.sprite_frames[139] = Some(vec![Some(Image::create_mutable(40, 40))]);
        g.canvas.sprite_regions[139] = Some(vec![0i16, 0, 0, 40, 40, 0, 0]);
    }
    g
}

fn distinct(img: &Image) -> usize {
    img.pixels().iter().copied().collect::<HashSet<u32>>().len()
}
fn painted(img: &Image) -> usize {
    // Non-black, opaque pixels (the world/HUD paint over the black clear).
    img.pixels().iter().filter(|&&p| p != 0xFF00_0000).count()
}
fn count(img: &Image, c: u32) -> usize {
    img.pixels().iter().filter(|&&p| p == c).count()
}
fn pixel_diff(a: &Image, b: &Image) -> usize {
    a.pixels()
        .iter()
        .zip(b.pixels())
        .filter(|(x, y)| x != y)
        .count()
}

/// Render one state-6 frame; `hud` selects whether the HUD tail runs.
fn frame(g: &mut Game, hud: bool) -> Image {
    if hud {
        g.shell.hud_overlay_active = false;
    } else {
        g.shell.hud_overlay_active = true;
        g.shell.current_menu_id = 18; // > 17: world still renders, HUD tail skipped
    }
    let mut fb = Image::create_mutable(W, H);
    let mut gfx = Graphics::new(&mut fb);
    render_frame(g, &mut gfx);
    fb
}

#[test]
fn the_hud_frame_sprites_paint_over_the_world() {
    require_unzip();
    let jar = en_jar();

    let fb_hud = frame(&mut build(&jar, 120, 200, false), true);
    let fb_nohud = frame(&mut build(&jar, 120, 200, false), false);

    let (c_hud, c_nohud) = (distinct(&fb_hud), distinct(&fb_nohud));
    // The world painted the same either way; the HUD adds its own colours over it.
    assert!(painted(&fb_nohud) > 0, "the world did not paint");
    assert!(
        c_hud > c_nohud,
        "the HUD added no colour: {c_hud} (HUD) vs {c_nohud} (no HUD)"
    );
    // The HUD frame sprites changed real pixels over the world (a bottom status band).
    let changed = pixel_diff(&fb_hud, &fb_nohud);
    assert!(
        changed > 200,
        "the HUD changed too few pixels over the world: {changed}"
    );
}

#[test]
fn the_health_bar_scales_with_player_hp() {
    require_unzip();
    let jar = en_jar();

    let red_full = count(&frame(&mut build(&jar, 200, 200, true), true), RED);
    let red_part = count(&frame(&mut build(&jar, 60, 200, true), true), RED);
    let red_nohud = count(&frame(&mut build(&jar, 200, 200, true), false), RED);

    assert!(
        red_full > 0,
        "the health bar did not paint (no red pixels at full HP)"
    );
    assert_eq!(red_nohud, 0, "the no-HUD control must have no health red");
    assert!(
        red_full > red_part,
        "the bar does not scale with HP: full={red_full} px vs partial={red_part} px"
    );
    assert!(red_part > 0, "the partial-HP bar vanished entirely");
}
