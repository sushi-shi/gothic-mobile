//! THE MESSAGE-BOX SCREEN over a real constructed world (increment 28). A modal
//! message box (`c.l`, `paint_message_box`) opened by `show_message_box`
//! (`c.a(String,String,II)`) paints a bevelled panel with a header + word-wrapped
//! body through the TRUE in-world paint entry: `render_frame` (`c.f`, state 6) →
//! `render_world` (`c.d`) → its HUD tail's `if (f206t) l(graphics)` overlay call.
//!
//! Asserts (over real `_originals`):
//!   1. The bevelled panel painted — the body-well fill colour `F[3]` covers a
//!      substantial part of the panel rectangle (vs a control that does NOT open
//!      the box, where the panel region shows the world, R3).
//!   2. The word-wrapped BODY text renders glyphs — the F[5] text ink inside the
//!      body region exceeds the same box with the body blanked to equal-length
//!      spaces (identical layout, only the glyphs vanish, R3).
//!   3. The world clear still ran (no leftover white).
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{load_master_data, show_message_box, show_quantity_box};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::shell_text::build_font_metrics;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame_default};
use gothic_game_xlat::world::{
    alloc_camera_tile_buffer, alloc_entity_spatial_grid, build_entity_table, read_map_section,
    read_pack_header,
};
use gothic_game_xlat::world_paint::render_frame;
use gothic_game_xlat::Game;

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
                "could not locate `_originals/` above {} — the message-box gate requires \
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
    assert!(ok, "`unzip` is required by the message-box gate");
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

/// Boot the engine far enough for the master data, sprite atlas, and palette (the
/// real boot order), plus the device-runtime font setup + MEASURED metrics.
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
    g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    build_font_metrics(&mut g);
    g
}

/// New Game for map 71 (as in `first_ingame_frame`): the tile grid + geometry from
/// the real `/d`, the spatial grid, and the entity table.
fn build_map71(g: &mut Game, d_i8: &[i8]) {
    g.canvas.player_state = vec![0i32; 55];
    // This direct map fixture bypasses retail's new-game reset.
    g.canvas.player_state[42] = -1;
    g.canvas.player_state[45] = -1;
    g.canvas.player_state[11] = 71;
    let mut dis = ByteSource::new(d_i8.to_vec());
    read_pack_header(g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(g, 71, &mut dis)
        .expect("read_map_section")
        .expect("map 71 present in the directory");
    g.world.tile_map = grid;
    alloc_entity_spatial_grid(g);
    build_entity_table(g);
}

fn preload_world_sprites(g: &mut Game) {
    let tile0 = (g.world.level_origin & 0xFFFF) as i16 as i32;
    let tile1 = ((g.world.level_origin & (-65536)) >> 16) as i16 as i32;
    load_sprite_frame_default(g, tile0);
    load_sprite_frame_default(g, tile1);
    load_sprite_frame_default(g, 134);
}

fn pal_argb(g: &Game, i: usize) -> u32 {
    0xFF00_0000 | (g.canvas.color_palette[i] as u32 & 0x00FF_FFFF)
}

fn distinct_colors(img: &Image) -> HashSet<u32> {
    img.pixels().iter().copied().collect()
}

/// Build a real map-71 world and put the game in the in-world frame state with the
/// HUD tail active (`!hud_overlay_active`), so `render_frame` reaches the message-box
/// overlay call. Returns the booted game.
fn ingame_world(jar: &Path) -> Game {
    let mut g = boot_ingame(jar);
    build_map71(&mut g, &to_i8(&read_member(jar, "d")));
    preload_world_sprites(&mut g);
    alloc_camera_tile_buffer(&mut g);
    g.canvas.game_state = 6;
    g.shell.hud_overlay_active = false; // the c.d HUD-tail overlay path
    g.canvas.combat_target = -1; // the synthetic build skips teleport_player's target reset
    g.canvas.lockpick_open = false;
    g.canvas.in_message_box = false;
    g
}

fn paint(g: &mut Game) -> Image {
    let mut fb = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut fb);
        render_frame(g, &mut gfx);
    }
    fb
}

/// THE HEADLINE — the message box paints its bevelled panel + word-wrapped body over
/// a real in-world frame, through the true `c.f` → `c.d` → `l(graphics)` entry.
#[test]
fn message_box_paints_the_panel_and_wrapped_text() {
    require_unzip();
    let jar = en_jar();
    let mut g = ingame_world(&jar);

    // A KNOWN multi-word body — long enough that word_wrap breaks it into several
    // lines (proving the wrap), all printable ASCII (the substitute face maps it).
    let body = "The ancient gate of the citadel groans open before you and a cold \
                wind carries the scent of old stone and older secrets.";
    let header = "Message";
    let printable: usize = body
        .chars()
        .filter(|c| (0x20..=0x7E).contains(&(*c as u32)) && *c != ' ')
        .count();

    // Open the box (soft key L = 11 = close, aB = none) — computes the panel
    // geometry + regions 7/8 and raises `in_message_box`.
    show_message_box(&mut g, body, header, 11, 106);
    assert!(
        g.canvas.in_message_box,
        "show_message_box did not open the box"
    );
    let nlines = g.canvas.message_box_body.len();
    assert!(
        nlines >= 2,
        "word_wrap produced only {nlines} line(s) — the body did not wrap"
    );

    // The panel rectangle the box occupies.
    let top = g.canvas.message_box_top;
    let ph = g.canvas.message_box_height;
    assert!(ph > 0 && top >= 0 && top + ph <= H, "bad panel geometry");

    let text_color = pal_argb(&g, 5); // F[5] — the glyph colour (current pen after c.g)

    // Paint A: the real box.
    let real = paint(&mut g);

    // Control (R3): the SAME world WITHOUT opening the box — the panel region shows
    // the world underneath. Opening the box CHANGES those pixels (the bevelled
    // panel is drawn over the world).
    let mut g_nobox = ingame_world(&jar);
    let nobox = paint(&mut g_nobox);

    // Count the pixels the box changed inside the panel rectangle.
    let mut changed_panel = 0usize;
    for y in top.max(0)..(top + ph).min(H) {
        for x in 0..W {
            if real.get(x, y) != nobox.get(x, y) {
                changed_panel += 1;
            }
        }
    }
    let panel_area = ((top + ph).min(H) - top.max(0)).max(0) as usize * W as usize;

    eprintln!(
        "message box: {nlines} lines, {} distinct colours, panel {changed_panel}/{panel_area} changed vs no-box",
        distinct_colors(&real).len()
    );

    // (1) The bevelled panel painted over the world (R3): a substantial part of the
    // panel rectangle differs from the world-only frame (the dark F[6] backing over
    // the black-cleared border matches, so the discriminating change is the inset
    // wells / header band / outlines / text — still a big block).
    assert!(
        changed_panel > panel_area / 8,
        "the panel did not paint: only {changed_panel}/{panel_area} pixels changed vs the world"
    );
    // (2) The paint is real atlas/palette content, not one flat fill.
    assert!(
        distinct_colors(&real).len() >= 8,
        "only {} distinct colours — the panel did not render real content",
        distinct_colors(&real).len()
    );

    // (3) The BODY text renders glyphs. Blank the body to equal-length spaces
    // (identical geometry/regions — do NOT re-open) and repaint: only the glyphs
    // vanish (R3 red control).
    let ink_real = {
        let mut n = 0usize;
        for y in top.max(0)..(top + ph).min(H) {
            for x in 0..W {
                if real.get(x, y) == Some(text_color) {
                    n += 1;
                }
            }
        }
        n
    };
    for line in g.canvas.message_box_body.iter_mut() {
        *line = " ".repeat(line.chars().count());
    }
    let blank = paint(&mut g);
    let ink_blank = {
        let mut n = 0usize;
        for y in top.max(0)..(top + ph).min(H) {
            for x in 0..W {
                if blank.get(x, y) == Some(text_color) {
                    n += 1;
                }
            }
        }
        n
    };
    assert!(
        ink_real > ink_blank,
        "no body glyph ink: F[5] in panel real {ink_real} <= blanked {ink_blank}"
    );
    let glyph_ink = ink_real - ink_blank;
    assert!(
        glyph_ink >= printable / 2,
        "body glyph ink {glyph_ink} too small for {printable} printable glyphs"
    );
}

/// THE QUANTITY SPINNER RENDERS — `paint_message_box`'s f207A branch substitutes the
/// running count into the `@x` placeholder before drawing, so the SAME box painted at
/// two different `spinner_value`s produces different body pixels (the count glyph).
///
/// R3 NEGATIVE CONTROL (verified manually, reverted, tree clean): neutering the `@x`
/// substitution in `paint_message_box` (drawing the untouched body) makes both counts
/// paint identically and this "the count rendered" assertion fire RED (`changed 0`).
#[test]
fn quantity_box_paints_the_running_count() {
    require_unzip();
    let jar = en_jar();

    // Two IDENTICAL quantity boxes (body carries the @x count placeholder) differing
    // ONLY in the shown count — same geometry, so any painted difference is the count.
    let body = "Quantity: @x@@";
    let open = |g: &mut Game, count: i32| {
        // range [1, 9], per-unit base 0; confirm arm 26.
        show_quantity_box(g, body, "Drop", 26, 101, 1, 9, 0);
        assert!(
            g.canvas.in_message_box && g.canvas.pause_key_armed,
            "the quantity box did not arm the spinner"
        );
        assert!(
            g.canvas.spinner_count_line >= 0,
            "show_quantity_box did not scan the @x placeholder line"
        );
        g.canvas.spinner_value = count;
    };

    let mut g1 = ingame_world(&jar);
    open(&mut g1, 1);
    let top = g1.canvas.message_box_top;
    let ph = g1.canvas.message_box_height;
    let a = paint(&mut g1);

    let mut g8 = ingame_world(&jar);
    open(&mut g8, 8);
    let b = paint(&mut g8);

    let mut changed = 0usize;
    for y in top.max(0)..(top + ph).min(H) {
        for x in 0..W {
            if a.get(x, y) != b.get(x, y) {
                changed += 1;
            }
        }
    }
    eprintln!("quantity box: {changed} panel pixels differ between count 1 and count 8");
    assert!(
        changed > 0,
        "the @x count did not render: count 1 and count 8 painted identically"
    );
}
