//! The project's FIRST RENDERED FRAME gate.
//!
//! Boot the strict transliteration to the main menu with the REAL baseline
//! content (`/a` master data, `/i` sprite atlas, `/c` palette from `_originals`),
//! build the menu model, preload its sprite frames, and run the real paint entry
//! point `paint_menu` (`HG.m26a`) into a `gothic-me` framebuffer `Image`. Then
//! assert the FRAME — a genuine pixel check, never a blank-tolerant proxy (R3):
//! the framebuffer must carry several distinct colours, be fully repainted off
//! its initial white, and show the selected item's highlight bar as a foreground
//! region distinct from the background fill.
//!
//! Text glyphs are deferred (bitmap-atlas text is a later increment), so the
//! assertion targets the painted chrome — the background, frame rectangles,
//! selection bar, and sprite blits — not label pixels.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::shell_menu::set_menu_state;
use gothic_game_xlat::shell_paint::{load_palette, paint_menu};
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame};
use gothic_game_xlat::Game;

use gothic_me::graphics::Graphics;
use gothic_me::{Font, Image};

const SPRITE_SLOTS: usize = 273;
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
                "could not locate `_originals/` above {} — the first-frame gate requires \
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
    assert!(ok, "`unzip` is required by the first-frame gate");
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

fn to_i8(bytes: &[u8]) -> Vec<i8> {
    bytes.iter().map(|&b| b as i8).collect()
}

fn baseline_jar() -> PathBuf {
    let jar = originals_dir().join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(jar.is_file(), "missing baseline EN jar {}", jar.display());
    jar
}

/// Boot to a painted-ready main menu with the real content.
fn boot_to_main_menu(jar: &Path) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);

    // Real content packs.
    for m in ["a", "i", "c"] {
        g.shell
            .resources
            .insert(format!("/{m}"), to_i8(&read_member(jar, m)));
    }
    // The MAIN string table, so the menu labels resolve (their pixels are deferred).
    g.shell.resources.insert(
        "/EN.MAIN.lng".to_string(),
        to_i8(&read_member(jar, "EN.MAIN.lng")),
    );

    assert!(
        !load_master_data(&mut g),
        "load_master_data failed on real /a"
    );
    init_sprite_atlas(&mut g);
    g.canvas.color_palette = load_palette(&mut g);
    assert!(
        g.canvas.color_palette.len() >= 26,
        "palette too small: {}",
        g.canvas.color_palette.len()
    );

    // Device-runtime setup the boot's font/canvas init would supply (metrics are
    // placeholders per DEVICE_RUNTIME.md; the menu paint reads font_metrics[2]).
    g.canvas.screen_width = W;
    g.canvas.screen_height = H;
    g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    g.canvas.font_metrics = vec![0, 0, 12 << 16]; // (f[2] >> 16) & 255 = 12 px glyph height

    // The language table for the labels.
    g.shell.language_mode = 1;
    g.shell.current_language_code = "EN".to_string();
    let rc = gothic_game_xlat::shell_localization::load_language_table(&mut g, 0);
    assert_eq!(rc, 0, "load_language_table(MAIN) rc {rc}");

    // Build the main menu model.
    set_menu_state(&mut g, 0);
    assert_eq!(g.shell.current_menu_id, 0);
    assert!(g.shell.menu_row_count > 0, "main menu built no rows");

    // Preload the sprite frames (the loading screen does this before the menu
    // shows); a frame that fails to load is simply not drawn.
    for i in 0..SPRITE_SLOTS {
        if (g.canvas.sprite_meta[i * 11 + 9] & 4) != 0 {
            load_sprite_frame(&mut g, i as i32, 0);
        }
    }
    g
}

/// The opaque ARGB a `setColor(palette[i])` paints (low 24 bits, forced opaque).
fn pal_argb(g: &Game, i: usize) -> u32 {
    0xFF00_0000 | (g.canvas.color_palette[i] as u32 & 0x00FF_FFFF)
}

fn distinct_colors(img: &Image) -> HashSet<u32> {
    img.pixels().iter().copied().collect()
}

fn count(img: &Image, c: u32) -> usize {
    img.pixels().iter().filter(|&&p| p == c).count()
}

#[test]
fn main_menu_paints_a_nonblank_frame() {
    require_unzip();
    let jar = baseline_jar();
    let mut g = boot_to_main_menu(&jar);

    // Paint into a fresh (opaque-white) framebuffer via the real entry point.
    let mut fb = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut fb);
        paint_menu(&mut g, &mut gfx);
    }

    // (1) The screen was fully repainted off its initial white by the background
    // fill (F[8]) — no white remains unless F[8] itself is white.
    let white = 0xFFFF_FFFFu32;
    let bg = pal_argb(&g, 8);
    if bg != white {
        assert_eq!(
            count(&fb, white),
            0,
            "{} white pixels remain — the background fill did not cover the screen",
            count(&fb, white)
        );
    }

    // (2) The background dominates but is not the whole frame (chrome painted over it).
    let bg_pixels = count(&fb, bg);
    let total = (W * H) as usize;
    assert!(
        bg_pixels > total / 4,
        "background fill only {bg_pixels}/{total} — the fill did not run"
    );
    assert!(
        bg_pixels < total,
        "the frame is a single flat colour — no chrome painted"
    );

    // (3) Several distinct colours (background + frame rects + selection bar +
    // sprite pixels). A blank or single-fill frame would fail this.
    let colors = distinct_colors(&fb);
    assert!(
        colors.len() >= 5,
        "only {} distinct colours — the menu chrome did not paint",
        colors.len()
    );

    // (4) The selected item's highlight bar (F[10]) is a real foreground region,
    // distinct from the background, at the menu layout origin. menu_selected_index
    // is the first selectable row, so a bar is drawn.
    let highlight = pal_argb(&g, 10);
    assert_ne!(
        highlight, bg,
        "highlight colour equals background — no contrast"
    );
    let hl_pixels = count(&fb, highlight);
    assert!(
        hl_pixels > 0,
        "no selection-highlight pixels — the selected row did not paint its bar"
    );

    // (5) There are foreground pixels that differ from the background inside the
    // menu content rectangle (not just at the edges).
    let (lx, ly) = (g.shell.menu_layout_x, g.shell.menu_layout_y);
    let mut foreground_in_content = 0usize;
    for y in ly..(ly + g.shell.menu_layout_h).min(H) {
        for x in lx..(lx + g.shell.menu_layout_w).min(W) {
            if let Some(p) = fb.get(x, y) {
                if p != bg {
                    foreground_in_content += 1;
                }
            }
        }
    }
    assert!(
        foreground_in_content > 0,
        "no foreground pixels in the menu content rect — nothing drew there"
    );
}

/// R3 can-fail: the SAME assertions must FAIL on an unpainted framebuffer —
/// proving the gate rejects a blank frame (a blank-tolerant proxy would pass).
#[test]
fn blank_framebuffer_fails_the_frame_assertions() {
    require_unzip();
    let jar = baseline_jar();
    let g = boot_to_main_menu(&jar);

    // A fresh framebuffer with NO paint call.
    let fb = Image::create_mutable(W, H);

    let bg = pal_argb(&g, 8);
    let white = 0xFFFF_FFFFu32;
    // The blank frame is entirely white — so (unless F[8] is white) the "no white
    // remains" and "several distinct colours" checks that the painted frame passes
    // must both FAIL here.
    assert!(bg != white, "sanity: F[8] is not white in this corpus");
    assert_eq!(
        count(&fb, white),
        total_px(),
        "blank frame should be all white"
    );
    assert!(
        distinct_colors(&fb).len() < 5,
        "a blank frame must not have the painted frame's colour variety"
    );
    assert_eq!(
        count(&fb, pal_argb(&g, 10)),
        0,
        "a blank frame has no highlight bar"
    );
}

fn total_px() -> usize {
    (W * H) as usize
}
