//! The FIRST IN-GAME rendered frame — the in-world paint over a real constructed
//! map (increment 19). Mirrors `first_frame.rs` (the MENU frame) but for GAMEPLAY:
//! New Game constructs map 71 (`read_map_section` + `build_entity_table` over the
//! real `d`/`a`/`i`/`c` packs from `_originals`), then the state-6 paint entry
//! (`c.f`, [`render_frame`]) renders the in-world frame into a `gothic-me`
//! framebuffer.
//!
//! Two render paths exist for state 6 (dispatched on the player column `w[11]`,
//! which `load_map` sets to the map id): a real gameplay map (`w[11] != 0`) paints
//! through `c.d`, a `w[11] == 0` map through `c.q`. Both share the tile-map
//! background `c.p`. This gate asserts:
//!   1. `first_ingame_frame_paints_the_tile_world` — map 71 through the true `c.f`
//!      entry (→ `c.d`) paints its tile background: the black clear is covered by
//!      real, multi-coloured tile pixels (a genuine pixel check, R3; a proven-red
//!      control shows a blank/unpainted framebuffer fails it).
//!   2. `simple_render_path_paints_the_player` — the `c.q` path (`w[11] == 0`)
//!      paints the player as sprite 134, a foreground region over the tiles.
//!
//! The `c.d` depth-sorted per-entity render (its sprite-animation tables) is an
//! increment-20 boundary, so the map-71 headline proves the tile world; the player
//! sprite is proven on the `c.q` path.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{load_master_data, set_font_slot, set_scroll_region_bounds};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::shell_text::build_font_metrics;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame_default};
use gothic_game_xlat::world::{
    alloc_camera_tile_buffer, alloc_entity_spatial_grid, build_entity_table, read_map_section,
    read_pack_header,
};
use gothic_game_xlat::world_paint::{render_frame, render_overworld};
use gothic_game_xlat::Game;

use gothic_jvm::ishr;
use gothic_me::graphics::Graphics;
use gothic_me::{Font, Image};

const W: i32 = 240;
const H: i32 = 320;

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the in-game-frame gate requires \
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
    assert!(ok, "`unzip` is required by the in-game-frame gate");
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

/// Boot the engine far enough to have the master data, sprite atlas, and palette —
/// the real boot order (`load_master_data` over `/a`, then `init_sprite_atlas` over
/// `/i`, then `load_palette` over `/c`).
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

/// New Game for map 71: the entity-table build stage `build_level` runs after its
/// (boundary) terrain builders — `read_map_section` decodes the tile grid + geometry
/// (`dim0/1`, `tile_w/h`, the tile sprite base `a.N` = `level_origin`), then
/// `alloc_entity_spatial_grid`/`build_entity_table` compose the world. The player
/// spawn (`c.m71f`) is collapsed (D29), so a representative zero player record is
/// supplied (its `w[11]` carries the map id `load_map` sets).
fn build_map71(g: &mut Game, d_i8: &[i8]) {
    g.canvas.player_state = vec![0i32; 55];
    // This direct map fixture bypasses retail's new-game reset.
    g.canvas.player_state[42] = -1;
    g.canvas.player_state[45] = -1;
    g.canvas.player_state[11] = 71; // load_map: c.w[11] = map
    let mut dis = ByteSource::new(d_i8.to_vec());
    read_pack_header(g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(g, 71, &mut dis)
        .expect("read_map_section")
        .expect("map 71 present in the directory");
    g.world.tile_map = grid; // load_map: b = a(i2, dis)
    alloc_entity_spatial_grid(g); // a.f()
    build_entity_table(g); // a.o()
}

/// Load the tile-layer sprite pages and the player sprite the collapsed terrain /
/// spawn builders would have loaded, so the render has decoded atlas pixels.
fn preload_world_sprites(g: &mut Game) {
    let tile0 = (g.world.level_origin & 0xFFFF) as i16 as i32; // (short)(a.N & 0xFFFF)
    let tile1 = ((g.world.level_origin & (-65536)) >> 16) as i16 as i32; // high word
    let a = load_sprite_frame_default(g, tile0);
    let b = load_sprite_frame_default(g, tile1);
    let p = load_sprite_frame_default(g, 134);
    eprintln!(
        "level_origin={:#x} tile0={tile0} (loaded={a}) tile1={tile1} (loaded={b}) sprite134 loaded={p} \
         tile_w={} tile_h={} dim0={} dim1={}",
        g.world.level_origin, g.world.tile_w, g.world.tile_h, g.world.dim0, g.world.dim1
    );
}

fn distinct_colors(img: &Image) -> HashSet<u32> {
    img.pixels().iter().copied().collect()
}

fn count(img: &Image, c: u32) -> usize {
    img.pixels().iter().filter(|&&p| p == c).count()
}

const BLACK: u32 = 0xFF00_0000; // setColor(0) opaque black — the c.f screen clear.
const WHITE: u32 = 0xFFFF_FFFF; // Image::create_mutable's initial fill (unpainted).

/// THE HEADLINE — the first in-GAME frame. Map 71 constructed from the real packs,
/// painted through the true state-6 entry (`c.f` → `c.d` → the tile background
/// `c.p`). Assert the tile world is visible: the black clear is covered by real,
/// multi-coloured tile pixels. Proven RED by the unpainted-framebuffer control.
#[test]
fn first_ingame_frame_paints_the_tile_world() {
    require_unzip();
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    build_map71(&mut g, &to_i8(&read_member(&jar, "d")));
    preload_world_sprites(&mut g);
    alloc_camera_tile_buffer(&mut g); // c.K()

    // State 6, world-render branch of c.d's guard. Suppress the in-world HUD tail
    // (inc-25): with the overlay flag set and a menu id > 17 the guard still selects the
    // world render (byte-identical tiles + entities), while `!hud_overlay_active` skips
    // the HUD. This gate isolates the tile-world render; the HUD has its own headline.
    g.canvas.game_state = 6;
    g.shell.hud_overlay_active = true;
    g.shell.current_menu_id = 18;
    g.canvas.lockpick_open = false;
    g.shell.menu_flags = 0;

    // Paint the in-world frame through the real entry point (c.f).
    let mut fb = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut fb);
        render_frame(&mut g, &mut gfx);
    }

    let colors = distinct_colors(&fb);
    let total = (W * H) as usize;
    let black = count(&fb, BLACK);
    let nonblack = total - black;

    // The tile world lands in the map's pixel bounds at camera (0,0): dim0*tile_w ×
    // dim1*tile_h (map 71 is a small 6×6-tile room). Count the painted coverage
    // INSIDE that region — the discriminating pixel check (R3).
    let region_w = (g.world.dim0 * g.world.tile_w).min(W);
    let region_h = (g.world.dim1 * g.world.tile_h).min(H);
    let region_area = (region_w * region_h) as usize;
    let mut region_nonblack = 0usize;
    for y in 0..region_h {
        for x in 0..region_w {
            if let Some(px) = fb.get(x, y) {
                if px != BLACK {
                    region_nonblack += 1;
                }
            }
        }
    }
    let white = count(&fb, WHITE);
    eprintln!(
        "in-game frame: {} distinct colours; {nonblack}/{total} non-black; {white} white; \
         map region {region_w}x{region_h}: {region_nonblack}/{region_area} painted",
        colors.len()
    );

    // (1) The screen clear (c.f `setColor(0); fillRect`) ran: no initial white
    // remains — a SKIPPED paint would leave the framebuffer's initial white.
    assert_eq!(
        white, 0,
        "{white} white pixels remain — the in-world paint was skipped (no screen clear)"
    );
    // (2) The tile background painted a substantial part of the map region — the
    // black clear was covered by real tiles (not a clear-only, tile-less frame).
    assert!(region_area > 0, "map 71 has no tile region");
    assert!(
        region_nonblack > region_area / 4,
        "only {region_nonblack}/{region_area} of the map region painted — the tile \
         background did not render"
    );
    // (3) Real, multi-coloured atlas pixels (tile/palette), not one flat fill.
    assert!(
        colors.len() >= 8,
        "only {} distinct colours — the tile world did not render real atlas pixels",
        colors.len()
    );

    // (4) Proven-RED controls (R3). A SKIPPED paint = the initial all-white frame:
    // it keeps its white (fails #1) and is one flat colour (fails #3). A
    // CLEAR-ONLY paint (screen cleared, no tiles) = all black: 0 region pixels
    // painted (fails #2) and one colour (fails #3).
    let skipped = Image::create_mutable(W, H);
    assert!(
        count(&skipped, WHITE) > 0 && distinct_colors(&skipped).len() < 8,
        "control: a skipped (all-white) frame must fail the paint assertions"
    );
    let mut clear_only = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut clear_only);
        gfx.set_color(0);
        gfx.fill_rect(0, 0, W, H); // the c.f clear, WITHOUT the tile background
    }
    let clear_region_painted = (0..region_h)
        .flat_map(|y| (0..region_w).map(move |x| (x, y)))
        .filter(|&(x, y)| clear_only.get(x, y).map(|px| px != BLACK).unwrap_or(false))
        .count();
    assert!(
        clear_region_painted <= region_area / 4 && distinct_colors(&clear_only).len() < 8,
        "control: a clear-only (all-black) frame must fail the tile-region assertion"
    );
}

/// The `c.q` render path (taken when `w[11] == 0`): the tile background plus the
/// PLAYER, drawn as sprite 134 at its projected reference point. Proves the
/// entity/player blit (`c.b` → `draw_sprite`) and the `a.c(w,m)` projection over
/// the same constructed world. The player sprite is a foreground region distinct
/// from the tile background.
#[test]
fn simple_render_path_paints_the_player() {
    require_unzip();
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    build_map71(&mut g, &to_i8(&read_member(&jar, "d")));
    preload_world_sprites(&mut g);
    alloc_camera_tile_buffer(&mut g);

    // Place the player at a mid-screen tile so its sprite lands inside the viewport.
    // The collapsed spawn leaves the record synthetic; `a.c(w,m)` projects col 0
    // when the flags select neither the bbox (0x800) nor the anchor (0x8) path, so
    // clear row[3] and pack tile (x=5, y=7) into col 0.
    g.canvas.player_state[3] = 0;
    g.canvas.player_state[0] = 5 | (7 << 16); // packed tile (x=5, y=7)
                                              // The c.q path (w[11] == 0): both tile layers draw and the player marker draws.
    g.canvas.player_state[11] = 0;
    g.canvas.game_state = 6;
    g.shell.hud_overlay_active = false;
    g.canvas.lockpick_open = false;
    g.shell.menu_flags = 0;

    // Paint two frames over identical state: one WITHOUT the player (tiles only)
    // and one WITH, so the player's pixels are exactly the difference (R3: the
    // foreground region is proven against the same background, not a blank proxy).
    let mut tiles_only = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut tiles_only);
        // Tile background alone (the shared c.p), no player.
        gothic_game_xlat::world_paint::blit_tile_buffer(&mut g, &mut gfx);
    }
    let mut with_player = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut with_player);
        render_overworld(&mut g, &mut gfx); // c.q: tiles + player sprite 134
    }

    // The player added foreground pixels that the tile-only frame does not have.
    let a = tiles_only.pixels();
    let b = with_player.pixels();
    let changed = a.iter().zip(b.iter()).filter(|(x, y)| x != y).count();
    eprintln!("c.q player render: {changed} pixels changed by the player sprite");
    assert!(
        changed > 0,
        "the player sprite (134) painted no pixels — the entity blit did not run"
    );
    // The player is a compact region, not a full-screen repaint.
    assert!(
        changed < (W * H) as usize,
        "the player 'sprite' repainted the whole frame — not a sprite region"
    );
}

/// The remainder of retail `c.q(Graphics)`: with the shell/menu overlay down,
/// either quickslot modal paints the status frame and eight-slot bar after the
/// overworld player. This is deliberately gated through `render_overworld`, not
/// the already-tested leaf painter, so dropping the caller tail makes it fail.
#[test]
fn overworld_no_menu_tail_paints_the_quickslot_overlay() {
    require_unzip();
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    build_map71(&mut g, &to_i8(&read_member(&jar, "d")));
    preload_world_sprites(&mut g);
    alloc_camera_tile_buffer(&mut g);

    g.canvas.player_state[3] = 0;
    g.canvas.player_state[0] = 5 | (7 << 16);
    g.canvas.player_state[11] = 0;
    g.canvas.player_state[39] = 0; // no bound quickslot cells
    g.canvas.player_state[40] = 0; // active cell 0
    for slot in 31..39 {
        g.canvas.player_state[slot] = -1;
    }
    g.shell.hud_overlay_active = false;
    g.canvas.quickslot_use_open = false;
    g.canvas.quickslot_assign_open = false;
    g.canvas.in_message_box = false;

    // The level-layout tail is a separate recovery boundary in some synthetic
    // boots; pin a visible 2x4 grid here while keeping the retail 16-short shape.
    g.canvas.quickslot_slot_pos = vec![
        24, 210, 52, 210, 80, 210, 108, 210, 24, 238, 52, 238, 80, 238, 108, 238,
    ];
    assert!(
        load_sprite_frame_default(&mut g, 150),
        "the real quickslot-cell sprite must load"
    );

    let mut plain = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut plain);
        render_overworld(&mut g, &mut gfx);
    }

    g.canvas.quickslot_use_open = true;
    let mut modal = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut modal);
        render_overworld(&mut g, &mut gfx);
    }

    let changed = plain
        .pixels()
        .iter()
        .zip(modal.pixels())
        .filter(|(before, after)| before != after)
        .count();
    assert!(
        changed > 0,
        "the c.q no-menu quickslot tail painted no pixels; its two caller calls were skipped"
    );
}

/// THE HUD-TEXT/NUMBER HEADLINE (real `_originals`): a HUD number renders its
/// DIGITS as glyphs over the in-world frame. The overworld info-plate
/// (`c.a(Graphics)`, now ported) draws its banner through the region-text chain
/// (`draw_text_line` → `draw_string_clipped` → `draw_string`) with the measured
/// `build_font_metrics` (`HG.d`). Feed the banner a decimal number — exactly the
/// int→string the HUD number consumers form (`drawString("" + n, …)`) — and assert
/// its digit glyphs land in the top banner strip over the constructed map-71 world.
///
/// R3: a control paints the SAME plate with the number blanked to equal-length
/// spaces (identical layout, zero glyph ink) and gets strictly fewer info-plate
/// text-colour pixels — the delta IS the digits. The info-plate builder `c.m` (a
/// `finish_build_level` boundary) is simulated here via its ported primitives
/// (`set_scroll_region_bounds` / `set_font_slot`), the state it would leave behind.
#[test]
fn a_hud_number_renders_its_digits_over_the_world_frame() {
    require_unzip();
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    build_map71(&mut g, &to_i8(&read_member(&jar, "d")));
    preload_world_sprites(&mut g);
    alloc_camera_tile_buffer(&mut g);

    // The device-runtime font setup the boot would supply, then the MEASURED
    // metrics from the ported HG.d builder (over the substitute face).
    g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    build_font_metrics(&mut g);

    // Overworld frame state (the c.q path, w[11] == 0), player mid-screen.
    g.canvas.player_state[3] = 0;
    g.canvas.player_state[0] = 5 | (7 << 16);
    g.canvas.player_state[11] = 0;
    g.canvas.game_state = 6;
    g.shell.hud_overlay_active = false;
    g.canvas.lockpick_open = false;
    g.shell.menu_flags = 0;

    // Simulate the info-plate builder `c.m()`: activate region 11 with the plate
    // geometry + flags (156 = centre|vcentre|scroll|shadow) and set the banner
    // height `c.u`, exactly the state it leaves for the paint.
    let font_h = (ishr(g.canvas.font_metrics[2], 16) & 0xFF) as i8 as i32; // (byte)(f[2]>>16)
    let region_h = font_h.max(8);
    set_scroll_region_bounds(&mut g, 11, 4, 4, W - 8, region_h, 156);
    set_font_slot(&mut g, 11, -2, 0);
    g.canvas.hud_top_margin = region_h + 8; // c.u

    // A HUD number: the int → decimal string (Java `"" + n`) the readouts draw.
    let number: i32 = 1234567;
    let digits = format!("{number}");
    let ndigits = digits.chars().count();

    let text_color = 0xFF00_0000 | (g.canvas.color_palette[18] as u32 & 0x00FF_FFFF); // F[18]

    // Paint A: the number banner over the world.
    g.canvas.location_banner = Some(digits.clone());
    let mut with = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut with);
        render_overworld(&mut g, &mut gfx);
    }
    let ink_with = count(&with, text_color);

    // Control: the SAME plate with the number blanked to equal-length spaces —
    // identical layout, zero glyph ink (R3 red control).
    g.canvas.location_banner = Some(" ".repeat(ndigits));
    let mut blank = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut blank);
        render_overworld(&mut g, &mut gfx);
    }
    let ink_blank = count(&blank, text_color);

    assert!(
        ink_with > ink_blank,
        "no digit ink over the world: F[18] pixels with={ink_with} <= blanked={ink_blank}"
    );
    let digit_ink = ink_with - ink_blank;
    assert!(
        digit_ink >= ndigits * 4,
        "digit ink {digit_ink} too small for {ndigits} digits (expected >= {})",
        ndigits * 4
    );

    // The digits land in the TOP BANNER STRIP (over the world, not the whole frame):
    // every added F[18] pixel is inside the plate height.
    let strip = g.canvas.hud_top_margin + font_h + 4;
    let mut in_strip = 0usize;
    let mut outside = 0usize;
    for y in 0..H {
        for x in 0..W {
            if with.get(x, y) == Some(text_color) && blank.get(x, y) != Some(text_color) {
                if y < strip {
                    in_strip += 1;
                } else {
                    outside += 1;
                }
            }
        }
    }
    assert!(
        in_strip >= ndigits * 3,
        "only {in_strip} digit pixels in the top banner strip (y < {strip})"
    );
    assert_eq!(
        outside, 0,
        "digit ink escaped the banner strip: {outside} px below"
    );

    // And the frame under the banner is the real WORLD (tiles/player painted), not
    // a blank proxy — the number renders OVER a live in-world frame.
    let world_pixels = (strip..H)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = with.get(x, y);
            p != Some(0xFFFF_FFFF) && p != Some(BLACK)
        })
        .count();
    assert!(
        world_pixels > 0,
        "no world content under the banner — the number did not render over the world frame"
    );
}
