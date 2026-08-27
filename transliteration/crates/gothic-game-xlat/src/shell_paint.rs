//! `HG` (GameShell) — the MENU PAINT: `paint_menu` (`HG.a:(Graphics)V`, jadx
//! `m26a`) and its chrome callees (`paint_menu_background` `HG.b`,
//! `paint_menu_item` `HG.a:(Graphics,String,I,Z)I`, `paint_menu_footer`
//! `HG.a:(Graphics)I`, `scroll_to_selected` `HG.a:(III)V`) plus `load_palette`
//! (`HG.m1a`). This is the first code that PAINTS pixels.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//!
//! ## What paints and what is gated
//! The main menu (`current_menu_id == 0`, rows of type 100/101) draws: a full
//! background fill + frame (`paint_menu_background`), a highlight bar behind the
//! selected row (`paint_menu_item`), and the selection/scroll sprites
//! (`paint_menu_footer`), all through the identity-transform `draw_sprite_frame`
//! and `fillRect`/`drawRect`. Two things are deliberately NOT painted. First, the
//! **bitmap-atlas TEXT** (`c.a(String,…)` via the row label and `c.r`): the
//! word-wrap / glyph-atlas text subsystem is a D22 text-metrics boundary
//! (`draw_menu_text`), so the labels' positions are computed but the glyphs are
//! deferred (as `Graphics::draw_string` already defers system-font glyphs).
//! Second, the **mirrored/rotated sprite draws** (`draw_sprite_frame_t` with a
//! non-zero transform): reference-gated Nokia blits (R10/D23), omitted not
//! guessed.
//!
//! Every other menu screen's row types (list/measured/framed/submenu) reach those
//! subsystems and are recorded boundaries here, exactly as the menu-model
//! increment left them.

use gothic_jvm::ishr;

use gothic_me::graphics::Graphics;

use crate::game::Game;
use crate::jio::ByteSource;
use crate::sprite::{draw_sprite_frame, draw_sprite_frame_t};

/// A menu-paint arm that reaches a subsystem this increment does not model (the
/// atlas text renderer, a submenu overlay, or a list/measured row). Panics only
/// if a menu that needs it is painted; the main-menu path never reaches one.
macro_rules! paint_boundary {
    ($name:literal) => {
        unimplemented!(concat!(
            "paint boundary: ",
            $name,
            " — reaches the text-metrics / submenu / list subsystem (a later increment)"
        ))
    };
}

/// `sprite_meta[i*11 + k]` widened to `i32` (R8).
#[inline]
fn sm(g: &Game, i: i32, k: i32) -> i32 {
    g.canvas.sprite_meta[(i.wrapping_mul(11).wrapping_add(k)) as usize] as i32
}

/// `color_palette[i]` — a palette entry (`c.F[i]`).
#[inline]
fn pal(g: &Game, i: i32) -> i32 {
    g.canvas.color_palette[i as usize]
}

/// `HG.m1a:()[I` — `load_palette`. Read the `/c` colour pack: a big-endian `int`
/// count then that many `0xAARRGGBB` ints. The count also lands in `HG.g` in the
/// original (the palette length, unread elsewhere on the paint path — omitted).
/// A missing/short pack is swallowed (the `catch (Exception)`), leaving whatever
/// was read; the result is stored into `color_palette` by the caller.
pub fn load_palette(g: &mut Game) -> Vec<i32> {
    let mut colors: Vec<i32> = Vec::new();
    let _swallow: Result<(), gothic_jvm::JavaError> = (|| {
        let bytes = match g.shell.resources.get("/c") {
            Some(b) => b.clone(),
            None => return Err(gothic_jvm::JavaError::NullPointer),
        };
        let mut din = ByteSource::new(bytes);
        let count = din.read_int()?; // g = readInt()
        colors = vec![0i32; count.max(0) as usize];
        let mut i2 = 0i32;
        while i2 < count {
            colors[i2 as usize] = din.read_int()?;
            i2 = i2.wrapping_add(1);
        }
        Ok(())
    })();
    colors
}

/// `HG.a:(III)V` — `scroll_to_selected`. Nudge `menu_scroll_baseline` (`l`) so the
/// row that starts at `i2` with height `i3` is inside the `[A, A+f34f)` window,
/// snapping to the top when the row is the default selection. Shape `[iadd, isub,
/// isub, iadd, isub]`.
pub fn scroll_to_selected(g: &mut Game, i2: i32, i3: i32, i4: i32) {
    let i5 = i2.wrapping_add(i3);
    let i6 = g.shell.menu_layout_y.wrapping_add(g.shell.menu_layout_h); // A + f34f
    if i5 > i6 {
        g.shell.menu_scroll_baseline = g
            .shell
            .menu_scroll_baseline
            .wrapping_sub(i5.wrapping_sub(i6));
    } else if i2 < g.shell.menu_layout_y {
        g.shell.menu_scroll_baseline = g
            .shell
            .menu_scroll_baseline
            .wrapping_add(g.shell.menu_layout_y.wrapping_sub(i2));
    }
    // if (i4 == m22d(f40a)) l = A;
    if i4 == crate::shell_menu::default_menu_index(g, g.shell.current_menu_id as i32) {
        g.shell.menu_scroll_baseline = g.shell.menu_layout_y;
    }
}

/// The atlas / word-wrap TEXT draw (`c.a(String,I,I,Graphics)` and `c.r`). The
/// glyph-atlas renderer is a D22 text-metrics boundary: the label's box is placed
/// (the caller drew its highlight/scroll region), but the glyphs are deferred,
/// the same discipline as `Graphics::draw_string` (system-font glyphs unrecovered)
/// — never guessed. No-op here; recorded so the frame paints everything else.
#[inline]
fn draw_menu_text_deferred(_g: &Game, _gfx: &mut Graphics, _str: &str, _region: i32) {
    // Deferred: bitmap-atlas glyph rasterization (D22/D25). Positions computed by
    // the caller; glyphs painted by a later text increment.
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;IZ)I` (jadx at
/// `0x92d`) — `paint_menu_item`. Draw one 100/101 label row at running-y `i2`,
/// returning its height. A selected row gets a highlight bar (`fillRect`
/// `color_palette[10]`), its scroll region, and (deferred) label text; an
/// unselected VISIBLE row gets its region + (deferred) text. Measurement (a null
/// graphics) just returns the height. Shape `[ishr, iand, i2b, iadd, iadd]`.
pub fn paint_menu_item(
    g: &mut Game,
    gfx: Option<&mut Graphics>,
    s: Option<&str>,
    i2: i32,
    z2: bool,
) -> i32 {
    // byte b2 = (byte)((c.f[2] >> 16) & 255); int i3 = b2 + 5;
    let b2 = (ishr(g.canvas.font_metrics[2], 16) & 255) as i8 as i32;
    let i3 = b2.wrapping_add(5);
    if let (Some(gfx), Some(str)) = (gfx, s) {
        // graphics.setFont(c.f100a[2]);
        if let Some(Some(font)) = g.canvas.fonts.get(2) {
            gfx.set_font(*font);
        }
        let f = g.shell.menu_layout_x; // F
        let n = g.shell.menu_layout_w; // n
        if z2 {
            gfx.set_color(pal(g, 10)); // F[10]
            gfx.fill_rect(f, i2, n, b2.wrapping_add(2)); // highlight bar
            gfx.set_color(pal(g, 5)); // F[5]
            crate::canvas::set_scroll_region_bounds(g, 1, f, i2, n, b2, 284);
            draw_menu_text_deferred(g, gfx, str, 1); // c.a(str, 1, 2, graphics)
            scroll_to_selected(g, i2, i3, g.shell.menu_selected_index); // a(i2, i3, f41j)
        } else if i2 > -i3 && i2 <= g.canvas.screen_height {
            gfx.set_color(pal(g, 5)); // F[5]
            crate::canvas::set_scroll_region_bounds(g, 0, f, i2, n, b2, 284);
            draw_menu_text_deferred(g, gfx, str, 0); // c.a(str, 0, 2, graphics)
        }
    }
    i3
}

/// `HG.b:(Ljavax/microedition/lcdui/Graphics;)V` — `paint_menu_background`. Fill
/// the screen (`color_palette[8]`), draw the layered frame rectangles, and blit
/// the corner/title/divider sprites. The main-menu branch (`current_menu_id == 0`)
/// draws the title logo (sprite 159); the divider sprites (152) include one
/// mirrored draw (`draw_sprite_frame_t` transform 2), which is reference-gated and
/// omitted. Only the `current_menu_id != 0` branch reads `font_metrics`, so the
/// main menu needs none.
pub fn paint_menu_background(g: &mut Game, gfx: &mut Graphics) {
    let a_c = g.canvas.screen_width; // c.aC
    let l = g.canvas.screen_height; // c.l
    gfx.set_clip(0, 0, a_c, l);
    gfx.set_color(pal(g, 8)); // F[8]
    gfx.fill_rect(0, 0, a_c, l);
    let i3 = gothic_jvm::java_div(sm(g, 158, 0), sm(g, 158, 5)).unwrap(); // f175b[1738]/f175b[1743]
    let i4 = a_c.wrapping_sub(10);
    let mut i5 = l.wrapping_sub(10);
    let mut i6 = 5;
    if g.shell.current_menu_id != 0 {
        i6 = ishr(sm(g, 157, 1), 1); // f175b[1728] >> 1  (157*11 + 1 = 1728)
        i5 = l.wrapping_sub(i6).wrapping_sub(5);
    }
    gfx.set_color(pal(g, 3)); // F[3]
    gfx.draw_rect(
        7,
        i6.wrapping_add(2),
        i4.wrapping_sub(3),
        i5.wrapping_sub(3),
    );
    gfx.set_color(pal(g, 6)); // F[6]
    gfx.draw_rect(
        6,
        i6.wrapping_add(1),
        i4.wrapping_sub(3),
        i5.wrapping_sub(3),
    );
    gfx.set_color(pal(g, 5)); // F[5]
    gfx.draw_rect(5, i6, i4.wrapping_sub(3), i5.wrapping_sub(3));
    draw_sprite_frame(g, gfx, 5, i6, 158, 0); // c.a(5, i6, 158, 0, g)
    draw_sprite_frame(g, gfx, (5 + i4).wrapping_sub(i3), i6, 158, 1); // 158 frame 1
    let i7 = i6.wrapping_add(3);
    let i2: i32;
    if g.shell.current_menu_id == 0 {
        let i8 = i7.wrapping_add(5);
        draw_sprite_frame(g, gfx, ishr(a_c, 1), i8, 159, 0); // title logo
        i2 = i8.wrapping_add(sm(g, 159, 1)).wrapping_add(5); // i8 + f175b[1750] + 5
    } else {
        // The titled-submenu header (font_metrics, sprite 157) — a submenu chrome
        // path the main menu never takes.
        paint_boundary!("paint_menu_background: titled-submenu header (current_menu_id != 0)")
    }
    let i12 = a_c.wrapping_sub(26);
    let i13 = i5.wrapping_sub(i2.wrapping_add(sm(g, 135, 1)).wrapping_add(3)); // f175b[1486] = 135*11+1
    gfx.set_color(pal(g, 3)); // F[3]
    gfx.fill_rect(13, i2, i12, i13);
    gfx.set_color(pal(g, 6)); // F[6]
    gfx.draw_rect(13, i2, i12, i13);
    gfx.draw_rect(
        14,
        i2.wrapping_add(1),
        i12.wrapping_sub(1),
        i13.wrapping_sub(1),
    );
    gfx.set_color(pal(g, 5)); // F[5]
    gfx.draw_rect(13, i2, i12.wrapping_sub(1), i13.wrapping_sub(1));
    draw_sprite_frame(g, gfx, 13, i2, 152, 0); // c.a(13, i2, 152, 0, g)
    draw_sprite_frame_t(g, gfx, 13i32.wrapping_add(i12), i2, 152, 0, 0, 2); // MIRRORED (gated)
    let i14 = i2.wrapping_add(i13);
    let i15 = ishr(a_c, 1);
    draw_sprite_frame(g, gfx, i15, i14, 152, 0); // c.a(i15, i14, 152, 0, g)
    draw_sprite_frame_t(g, gfx, i15, i14, 152, 0, 0, 2); // MIRRORED (gated)
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;)I` — `paint_menu_footer`. Draw the
/// selection-indicator sprite (135) and the scroll-arrow sprite (149) when the
/// content extends past the window. Reads the decorative-row cursors (all -1 for
/// the main menu, so the indicator uses the default sprite 135) and the layout
/// rectangle. Every draw is identity-transform. Shape (main path) `[imul, iadd,
/// idiv, ishr, iadd, isub, iadd, idiv, isub]`.
pub fn paint_menu_footer(g: &mut Game, gfx: &mut Graphics) -> i32 {
    let a_c = g.canvas.screen_width;
    gfx.set_clip(0, 0, a_c, g.canvas.screen_height);
    let mut z2 = false;
    let mut z3 = false;
    let mut i4 = 0;
    let mut i5 = 2;
    let mut i6 = 135;
    let mut i7 = 135;
    if g.shell.hud_overlay_active {
        let i8 = g.shell.menu_selected_index;
        if i8 >= 0 {
            let row_type = g.shell.menus[g.shell.current_menu_id as usize]
                [(ishl2(i8).wrapping_add(2)) as usize] as i32;
            z2 = !(row_type == 103 || row_type == 104 || row_type == 108);
        }
        z3 = !g.shell.screen_stack.is_empty();
        if g.shell.menu_row3_f3 >= 0 {
            i4 = g.shell.menu_row3_f3; // z
            i6 = g.shell.menu_row3_f0; // y
            z2 = true;
        }
        if g.shell.menu_row2_f3 >= 0 {
            i5 = g.shell.menu_row2_f3; // r
            i7 = g.shell.menu_row2_f0; // t
            z3 = true;
        }
        if g.shell.menu_row2_f1 == 35 {
            z3 = false;
        }
        if g.shell.menu_row3_f1 == 35 {
            z2 = false;
        }
    }
    let i2: i32;
    let i3: i32;
    if g.shell.current_menu_id <= 17 {
        // i3 = 10 + ((f175b[i6*11+0] / f175b[i6*11+5]) >> 1); i2 = c.l - 10;
        i3 = 10i32.wrapping_add(ishr(
            gothic_jvm::java_div(sm(g, i6, 0), sm(g, i6, 5)).unwrap(),
            1,
        ));
        i2 = g.canvas.screen_height.wrapping_sub(10);
    } else {
        i2 = g.canvas.screen_height;
        i3 = ishr(sm(g, 146, 0), 1); // f175b[1606] >> 1
    }
    if z2 {
        draw_sprite_frame(g, gfx, i3, i2, i6, i4); // c.a(i3, i2, i6, i4, g)
    }
    if z3 {
        draw_sprite_frame(g, gfx, a_c.wrapping_sub(i3), i2, i7, i5);
    }
    let i9 = g
        .shell
        .menu_layout_y
        .wrapping_add(g.shell.menu_layout_h)
        .wrapping_add(2); // A + f34f + 2
    let i10 = gothic_jvm::java_div(sm(g, 149, 0), sm(g, 149, 5)).unwrap(); // f175b[1639]/f175b[1644]
    let i11 = g
        .shell
        .menu_scroll_baseline
        .wrapping_sub(g.shell.menu_layout_y); // l - A
    if i11 < 0 {
        draw_sprite_frame(g, gfx, ishr(a_c, 1).wrapping_sub(i10), i9, 149, 0); // up arrow
    }
    if i11
        <= g.shell
            .menu_layout_h
            .wrapping_sub(g.shell.menu_total_height)
    {
        return 0;
    }
    draw_sprite_frame(g, gfx, ishr(a_c, 1), i9, 149, 1); // down arrow
    0
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;)V` (jadx `m26a`) — `paint_menu`. The
/// menu render entry point: draw the background (menu ids ≤ 17), then each row by
/// its type, then the footer. This ports the MAIN-MENU-reachable arms — the
/// 100/101 label rows (`paint_menu_item`) and the decorative 2/3/4 no-ops — and
/// records the list/measured/submenu arms (1/5/6/50/102/103/104/105/108/109) as
/// boundaries, matching the menu-model increment. Shape `[ishl, iadd, ishl, iadd,
/// iadd, iadd, iinc]` (the running-y and per-row index math).
pub fn paint_menu(g: &mut Game, gfx: &mut Graphics) {
    if g.canvas.paused {
        paint_boundary!("paint_menu: pause overlay c.n(graphics)");
    }
    if g.shell.current_menu_id == -1 {
        return;
    }
    if g.shell.current_menu_id <= 17 {
        paint_menu_background(g, gfx);
    }
    let mut i_a = g.shell.menu_scroll_baseline; // int iA = l;
    g.shell.paint_can_scroll_down = false; // f48i = false
    g.shell.paint_can_scroll_up = false; // f49n = false
    g.shell.paint_row_emitted = false; // f50g = false
    g.shell.paint_first_hidden_row = -1; // f52o = -1
    g.shell.paint_scroll_marker_row = -1; // D = -1
    let f45p = g.shell.menu_row_count;
    let mut i5 = 0i32;
    while i5 < f45p {
        let s2 = g.shell.menus[g.shell.current_menu_id as usize]
            [(ishl2(i5).wrapping_add(2)) as usize] as i32;
        if s2 >= 0 {
            // str = (f43b == null || f43b[i5] == null) ? "null" : f43b[i5];
            let str_owned: String = g
                .shell
                .menu_item_strings
                .as_ref()
                .and_then(|v| v.get(i5 as usize))
                .and_then(|o| o.clone())
                .unwrap_or_else(|| "null".to_string());
            gfx.set_clip(
                g.shell.menu_layout_x,
                g.shell.menu_layout_y,
                g.shell.menu_layout_w,
                g.shell.menu_layout_h,
            );
            match s2 {
                1 => paint_boundary!("paint_menu case 1: titled label a(Graphics,String)"),
                2..=4 => {} // decorative rows: no paint
                5 => paint_boundary!("paint_menu case 5: submenu block c.b(Graphics, arg)"),
                6 => paint_boundary!("paint_menu case 6: framed overlay"),
                50 => paint_boundary!("paint_menu case 50: list content a(Graphics,String[],int)"),
                103..=104 => paint_boundary!("paint_menu case 103/104: scrolled list content"),
                105 => paint_boundary!("paint_menu case 105: toggle-with-value row"),
                106..=107 => {
                    // The icon-grid item overload (a different menu family); not the
                    // main menu (which is 100/101). Recorded as a boundary until an
                    // icon menu is painted (it advances an option column `i4`).
                    paint_boundary!("paint_menu case 106/107: icon-grid item")
                }
                108 => paint_boundary!("paint_menu case 108: spacer-measured row"),
                109 => paint_boundary!("paint_menu case 109: value-slider row"),
                102 => paint_boundary!("paint_menu case 102: context-toggle list row"),
                _ => {
                    // default (100/101): measure then draw the label row.
                    let z6 = i5 == g.shell.menu_selected_index;
                    let i_a2 = paint_menu_item(g, None, Some(&str_owned), i_a, z6); // measure
                    g.shell.paint_row_emitted = true; // f50g = true
                    let i9 = i_a.wrapping_add(i_a2);
                    let i10 = g.shell.menu_layout_y.wrapping_add(g.shell.menu_layout_h); // A + f34f
                    if (i9 > g.shell.menu_layout_y && i_a < i10) || z6 {
                        paint_menu_item(g, Some(gfx), Some(&str_owned), i_a, z6); // draw
                        g.shell.paint_row_emitted = true;
                        g.shell.paint_last_drawn_row = i5; // f51d = i5
                    }
                    i_a = i_a.wrapping_add(i_a2);
                }
            }
        }
        i5 = i5.wrapping_add(1);
    }
    // if (f40a == 19 || f40a == 21) drawLine(...) — submenu-only, skipped for id 0.
    if g.shell.current_menu_id == 19 || g.shell.current_menu_id == 21 {
        gfx.set_color(pal(g, 5));
        gfx.draw_line(
            g.shell.menu_layout_x,
            g.shell.menu_layout_y,
            g.shell
                .menu_layout_x
                .wrapping_add(g.shell.menu_layout_w)
                .wrapping_sub(1),
            g.shell.menu_layout_y,
        );
    }
    paint_menu_footer(g, gfx); // a(graphics)
}

/// `(i << 2)` — a menu row's short offset (row index to `menus[...]` base).
#[inline]
fn ishl2(i: i32) -> i32 {
    gothic_jvm::ishl(i, 2)
}
