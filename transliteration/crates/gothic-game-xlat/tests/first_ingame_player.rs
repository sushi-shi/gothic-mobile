//! THE INCREMENT-21 HEADLINE — the composed-character PLAYER paints in the world
//! (retires D39, the model path of the in-world frame).
//!
//! Increment 20 painted the foreground SPRITE entities but left the composed
//! paper-doll character — the player (`0x10`) and creatures/NPCs (`0x20`) that
//! render through `c.d:([I,Graphics)V` (`render_model`) — as the D39 no-op. This
//! gate builds a real gameplay map (map 8) over the real `d`/`a`/`i`/`c` packs,
//! sets the player up as a MODEL character (its model flag + a real loaded `.mdl`
//! via `set_model`/`m97c`, its idle pose via `set_anim`/`m95f`), centres the
//! camera on it, and paints the state-6 frame through the true `c.f` entry
//! (→ `c.d` render_world → `render_entity` → `render_model`).
//!
//! The assertion (R3): the composed character paints foreground pixels the frame
//! WITHOUT the model draw does not. Proven RED two ways: (1) clearing the player's
//! model flag (`col3 & 4`) so `render_model` returns immediately reproduces the
//! no-character frame, and (2) dropping the loaded model (`models[slot] = None`)
//! does the same — either way the delta is exactly the model render, nothing else.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::game::{EntityRef, EntitySource};
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::model::{set_anim_entity, set_model};
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame_default};
use gothic_game_xlat::world::{
    alloc_camera_tile_buffer, alloc_entity_spatial_grid, build_entity_table, entity_point,
    read_map_section, read_pack_header,
};
use gothic_game_xlat::world_paint::render_frame;
use gothic_game_xlat::Game;

use gothic_me::graphics::Graphics;
use gothic_me::Image;

const W: i32 = 240;
const H: i32 = 320;
const MAP: i32 = 8;
const PLAYER_MODEL_SLOT: i32 = 0; // f185d[0] → 100.mdl.

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the player-character gate requires \
                 the materialized originals (run `just bootstrap`)",
                env!("CARGO_MANIFEST_DIR")
            );
        }
    }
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

/// Boot the engine over the real `/a`, `/i`, `/c` and stage every `.mdl` at its
/// `/NNN.mdl` resource key so `set_model` can lazy-load one.
fn boot_ingame(jar: &Path) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    for m in ["a", "i", "c"] {
        g.shell
            .resources
            .insert(format!("/{m}"), to_i8(&read_member(jar, m)));
    }
    for file_id in 100..=107 {
        g.shell.resources.insert(
            format!("/{file_id}.mdl"),
            to_i8(&read_member(jar, &format!("{file_id}.mdl"))),
        );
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

fn build_map(g: &mut Game, d_i8: &[i8]) {
    g.canvas.player_state = vec![0i32; 55];
    g.canvas.player_state[42] = -1;
    g.canvas.player_state[45] = -1;
    g.canvas.player_state[11] = MAP;
    let mut dis = ByteSource::new(d_i8.to_vec());
    read_pack_header(g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(g, MAP, &mut dis)
        .expect("read_map_section")
        .expect("map present in the directory");
    g.world.tile_map = grid;
    alloc_entity_spatial_grid(g);
    build_entity_table(g);
    // Neutralize the raised-terrain elevation (a collapsed-builder boundary; see
    // the inc-20 headline) so the elevated-tile chain is inert.
    for row in g.world.tile_map.iter_mut() {
        for cell in row.iter_mut() {
            *cell = (*cell & !(7 << 12) & !(7 << 28)) | (7 << 12) | (7 << 28);
        }
    }
}

fn preload_tiles(g: &mut Game) {
    let tile0 = (g.world.level_origin & 0xFFFF) as i16 as i32;
    let tile1 = ((g.world.level_origin & (-65536)) >> 16) as i16 as i32;
    load_sprite_frame_default(g, tile0);
    load_sprite_frame_default(g, tile1);
}

fn in_world_state(g: &mut Game) {
    g.canvas.game_state = 6;
    // Suppress the in-world HUD tail (inc-25) while keeping the world render identical
    // (overlay flag set + menu id > 17 ⇒ the guard still selects the world render, the
    // `!hud_overlay_active` HUD tail is skipped). This gate isolates the composed
    // character render; the HUD has its own headline (hud_live.rs).
    g.shell.hud_overlay_active = true;
    g.shell.current_menu_id = 18;
    g.canvas.lockpick_open = false;
    g.shell.menu_flags = 0;
}

fn frame(g: &mut Game) -> Image {
    let mut fb = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut fb);
        render_frame(g, &mut gfx);
    }
    fb
}

fn count(img: &Image, c: u32) -> usize {
    img.pixels().iter().filter(|&&p| p == c).count()
}
fn diff(a: &Image, b: &Image) -> usize {
    a.pixels()
        .iter()
        .zip(b.pixels().iter())
        .filter(|(x, y)| x != y)
        .count()
}

const WHITE: u32 = 0xFFFF_FFFF;

/// THE HEADLINE — the player renders as a composed character over the world.
#[test]
fn player_paints_as_a_composed_character() {
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    build_map(&mut g, &to_i8(&read_member(&jar, "d")));
    preload_tiles(&mut g);
    alloc_camera_tile_buffer(&mut g);
    in_world_state(&mut g);

    let player = EntityRef {
        src: EntitySource::Player,
        row: 0,
    };

    // Set the player up as a MODEL character: add the model flag (bit 4), bind &
    // lazy-load its .mdl (set_model → m97c), select its idle pose (set_anim). The
    // player already carries 0x10 from the build, so render_entity's tail reaches
    // render_model. Keep its built world point; centre the camera on it so its
    // (registered) grid cell is inside the cull window and it draws mid-screen.
    g.canvas.player_state[3] |= 0x10 | 4;
    set_model(&mut g, player, PLAYER_MODEL_SLOT);
    assert!(
        g.canvas.models[PLAYER_MODEL_SLOT as usize].is_some(),
        "set_model did not load the player's .mdl (100.mdl)"
    );
    set_anim_entity(&mut g, player, 0); // the idle/first animation part

    let pt = entity_point(&g.canvas.player_state);
    let a_i = g.world.tile_w;
    let screen_x = (pt[0].wrapping_mul(a_i)) >> 12;
    let screen_y = (pt[1].wrapping_mul(a_i)) >> 12;
    g.canvas.camera_x = screen_x - W / 2;
    g.canvas.camera_y = screen_y - H / 2;

    // (A) The full frame WITH the composed character.
    let with_model = frame(&mut g);

    // (B) PROVEN-RED #1: clear the player's model flag so render_model returns
    // immediately — everything else (tiles + sprite entities) renders identically.
    g.canvas.player_state[3] &= !4;
    let without_flag = frame(&mut g);
    g.canvas.player_state[3] |= 4; // restore

    // (C) PROVEN-RED #2: drop the loaded model so render_model finds no slot.
    let saved = g.canvas.models[PLAYER_MODEL_SLOT as usize].take();
    let without_model = frame(&mut g);
    g.canvas.models[PLAYER_MODEL_SLOT as usize] = saved;

    let character_px = diff(&with_model, &without_flag);
    eprintln!(
        "player character: Δ(with vs no-flag)={character_px}px, Δ(with vs no-model)={}px, white={}",
        diff(&with_model, &without_model),
        count(&with_model, WHITE),
    );

    // (1) The screen clear ran.
    assert_eq!(
        count(&with_model, WHITE),
        0,
        "white pixels remain — the in-world paint was skipped"
    );
    // (2) THE HEADLINE: the composed character painted a real region of foreground
    // pixels the no-character frame lacks.
    assert!(
        character_px > 100,
        "only {character_px} pixels differ from the no-model-flag frame — the composed \
         player character did not paint"
    );
    // (3) It is a localized figure, not a full-screen repaint.
    assert!(
        character_px < (W * H) as usize / 2,
        "the model render changed {character_px} px — not a localized character figure"
    );
    // (4) PROVEN-RED: both controls (no flag / no model) must reproduce the SAME
    // no-character frame — the delta is exactly the model render.
    assert_eq!(
        diff(&without_flag, &without_model),
        0,
        "the two model-off controls differ — the delta is not solely the model render"
    );
}
