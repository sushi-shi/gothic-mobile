//! The TEXT-RENDER gate (increment 26): the main-menu label GLYPHS paint.
//!
//! Boot the strict transliteration to the main menu with the REAL baseline
//! content (`/a`, `/i`, `/c`, and the `EN.MAIN.lng` string table from
//! `_originals`), then paint `paint_menu` (`HG.m26a`) into a `gothic-me`
//! framebuffer. The menu label rows now run the ported text-draw chain
//! (`c.a(String,…)` → `draw_string`), painting glyphs from the substitute face
//! (retiring the D25 / D22-text boundary).
//!
//! The headline (R3, real pixels): a KNOWN decoded label renders a non-empty
//! glyph run in the text colour, and a control that paints the SAME menu with the
//! labels blanked to spaces of equal length (identical layout, zero glyph ink)
//! produces strictly fewer text-colour pixels — so the delta IS the glyphs.
//! Neutering the glyph blit would collapse real→control and fail the assertion.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::shell_menu::set_menu_state;
use gothic_game_xlat::shell_paint::{load_palette, paint_menu};
use gothic_game_xlat::shell_text::word_wrap;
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
                "could not locate `_originals/` above {} — the text gate requires the \
                 materialized originals (run `just bootstrap`)",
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
    assert!(ok, "`unzip` is required by the text gate");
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

    for m in ["a", "i", "c"] {
        g.shell
            .resources
            .insert(format!("/{m}"), to_i8(&read_member(jar, m)));
    }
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

    // Device-runtime setup the boot's font/canvas init would supply (the metric
    // VALUES are a placeholder per DEVICE_RUNTIME.md; the substitute glyph face
    // renders at the same advance, so text stays consistent).
    g.canvas.screen_width = W;
    g.canvas.screen_height = H;
    g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    g.canvas.font_metrics = vec![0, 0, 12 << 16]; // (f[2] >> 16) & 255 = 12 px glyph height

    g.shell.language_mode = 1;
    g.shell.current_language_code = "EN".to_string();
    let rc = gothic_game_xlat::shell_localization::load_language_table(&mut g, 0);
    assert_eq!(rc, 0, "load_language_table(MAIN) rc {rc}");

    set_menu_state(&mut g, 0);
    assert_eq!(g.shell.current_menu_id, 0);
    assert!(g.shell.menu_row_count > 0, "main menu built no rows");

    for i in 0..SPRITE_SLOTS {
        if (g.canvas.sprite_meta[i * 11 + 9] & 4) != 0 {
            load_sprite_frame(&mut g, i as i32, 0);
        }
    }
    g
}

fn pal_argb(g: &Game, i: usize) -> u32 {
    0xFF00_0000 | (g.canvas.color_palette[i] as u32 & 0x00FF_FFFF)
}

fn count(img: &Image, c: u32) -> usize {
    img.pixels().iter().filter(|&&p| p == c).count()
}

/// Paint the current menu into a fresh framebuffer and return it.
fn paint(g: &mut Game) -> Image {
    let mut fb = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut fb);
        paint_menu(g, &mut gfx);
    }
    fb
}

/// Replace every label glyph with a space, preserving the char count (so the
/// layout — width, alignment, clip — is byte-for-byte identical and ONLY the
/// glyph ink differs). This models "neuter the glyph blit" through the data.
fn blank_the_labels(g: &mut Game) {
    if let Some(rows) = g.shell.menu_item_strings.as_mut() {
        for slot in rows.iter_mut() {
            if let Some(s) = slot {
                *slot = Some(" ".repeat(s.chars().count()));
            }
        }
    }
}

#[test]
fn main_menu_label_glyphs_render_in_the_text_colour() {
    require_unzip();
    let jar = baseline_jar();
    let mut g = boot_to_main_menu(&jar);

    // The KNOWN decoded label(s): the menu model built real strings from the
    // EN.MAIN.lng table. At least one label row carries printable-ASCII text
    // (which the substitute face maps), so its run WILL render glyphs.
    let labels: Vec<String> = g
        .shell
        .menu_item_strings
        .as_ref()
        .map(|rows| rows.iter().flatten().cloned().collect())
        .unwrap_or_default();
    assert!(
        !labels.is_empty(),
        "the main menu built no label strings — nothing to render"
    );
    let printable_glyphs: usize = labels
        .iter()
        .flat_map(|s| s.chars())
        .filter(|c| (0x20..=0x7E).contains(&(*c as u32)) && *c != ' ')
        .count();
    assert!(
        printable_glyphs >= 8,
        "the decoded labels have only {printable_glyphs} printable glyphs: {labels:?}"
    );

    // The glyphs paint in the text colour F[5] (set right before the label draw).
    let text_color = pal_argb(&g, 5);

    // Paint A: the real labels.
    let real = paint(&mut g);
    let ink_real = count(&real, text_color);

    // Control: the SAME menu with labels blanked to equal-length spaces — the
    // chrome (highlight bar, frame rects, sprites) is untouched, only the glyphs
    // vanish. This is the R3 red control: if drawString painted no glyphs, this
    // count would equal ink_real.
    blank_the_labels(&mut g);
    let blank = paint(&mut g);
    let ink_blank = count(&blank, text_color);

    // The real frame has strictly — and substantially — more text-colour pixels:
    // the glyph run. (Each 5×7 glyph lights ~8–16 pixels.)
    assert!(
        ink_real > ink_blank,
        "no glyph ink: real F[5] pixels {ink_real} <= blanked {ink_blank}"
    );
    let glyph_ink = ink_real - ink_blank;
    assert!(
        glyph_ink >= printable_glyphs * 4,
        "glyph ink {glyph_ink} too small for {printable_glyphs} printable glyphs \
         (expected >= {})",
        printable_glyphs * 4
    );

    // And that ink lands INSIDE the menu content rectangle (the label rows), not
    // at the chrome edges.
    let (lx, ly) = (g.shell.menu_layout_x, g.shell.menu_layout_y);
    let (lw, lh) = (g.shell.menu_layout_w, g.shell.menu_layout_h);
    let mut text_in_content = 0usize;
    for y in ly.max(0)..(ly + lh).min(H) {
        for x in lx.max(0)..(lx + lw).min(W) {
            if real.get(x, y) == Some(text_color) && blank.get(x, y) != Some(text_color) {
                text_in_content += 1;
            }
        }
    }
    assert!(
        text_in_content >= printable_glyphs * 3,
        "only {text_in_content} glyph pixels inside the menu content rect \
         [{lx},{ly} {lw}x{lh}] — text did not land where the labels are"
    );
}

/// THE WORD-WRAP HEADLINE (real `_originals`): the ported `HG.a(String,Font,int,
/// int)` breaks a KNOWN long string (built from the decoded `EN.MAIN.lng` menu
/// labels) into the lines that fit a chosen pixel width. Asserts the wrap invariant
/// (every produced line fits the target width) plus width-sensitivity, and is
/// proven RED by a wrong (too-large) width: at 3× the width the same call yields a
/// line that overruns the target, so the break math genuinely depends on the width.
#[test]
fn word_wrap_breaks_the_real_menu_text_at_the_width() {
    require_unzip();
    let jar = baseline_jar();
    let g = boot_to_main_menu(&jar);

    // A real long string from `_originals`: join the decoded menu labels.
    let labels: Vec<String> = g
        .shell
        .menu_item_strings
        .as_ref()
        .map(|rows| rows.iter().flatten().cloned().collect())
        .unwrap_or_default();
    let text = labels.join(" ");
    let font = g.canvas.fonts[2].expect("menu font injected");

    let full = font.string_width(&text);
    // The longest whitespace/separator token — the width must admit it unbroken.
    let longest_token = text
        .split([' ', '\n', ',', '?', '-', ':', ';', '/', '.', '!'])
        .map(|w| font.string_width(w))
        .max()
        .unwrap_or(0);
    assert!(
        full > longest_token && longest_token > 0,
        "the decoded menu text {text:?} is too short/degenerate to wrap"
    );
    // A width between the longest token and the whole string forces a break yet
    // never hard-breaks a token.
    let width = (full / 2).max(longest_token + font.char_width(' '));

    let lines = word_wrap(&text, font, width, 0);
    // It wrapped into multiple lines.
    assert!(
        lines.len() > 1,
        "word_wrap did not break {text:?} at width {width} (full {full}): {lines:?}"
    );
    // THE EXPECTED-BREAK INVARIANT: every line fits the target width.
    for line in &lines {
        assert!(
            font.string_width(line) <= width,
            "line {line:?} ({}) overruns the wrap width {width}",
            font.string_width(line)
        );
    }
    // R3 width-sensitivity: at a width wider than the whole string it is ONE line.
    let wide = word_wrap(&text, font, full + 100, 0);
    assert_eq!(wide.len(), 1, "a wide width should not wrap: {wide:?}");

    // R3 RED proof: run the SAME wrap with a WRONG (3×) width, then measure the
    // lines against the CORRECT target — at least one overruns it. So the assertion
    // above is load-bearing on the width argument (a wrong width fails it).
    let wrong = word_wrap(&text, font, width.wrapping_mul(3), 0);
    let overruns_at_wrong_width = wrong.iter().any(|l| font.string_width(l) > width);
    assert!(
        overruns_at_wrong_width,
        "a 3× width produced no line wider than the target — width is not load-bearing"
    );
}
