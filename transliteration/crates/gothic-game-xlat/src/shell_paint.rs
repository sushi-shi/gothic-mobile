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
//! selected row (`paint_menu_item`), the label **text** (`crate::text::draw_text_line`
//! — the ported `c.a(String,…)` chain, glyphs painted by the substitute face,
//! increment 26, retiring D25), and the selection/scroll sprites
//! (`paint_menu_footer`), all through the identity-transform `draw_sprite_frame`
//! and `fillRect`/`drawRect`. The **mirrored/rotated sprite draws**
//! (`draw_sprite_frame_t` with a non-zero transform) are still deliberately NOT
//! painted: reference-gated Nokia blits (R10/D23), omitted not guessed.
//!
//! Every other menu screen's row types (list/measured/framed/submenu) reach those
//! subsystems and are recorded boundaries here, exactly as the menu-model
//! increment left them.

use gothic_jvm::{ishr, java_div};

use gothic_me::graphics::Graphics;

use crate::game::Game;
use crate::jio::ByteSource;
use crate::sprite::{draw_sprite_frame, draw_sprite_frame_t};

// The paint_boundary! macro retired batch 9 — every paint/text boundary is ported.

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
            crate::text::draw_text_line(g, gfx, str, 1, 2); // c.a(str, 1, 2, graphics)
            scroll_to_selected(g, i2, i3, g.shell.menu_selected_index); // a(i2, i3, f41j)
        } else if i2 > -i3 && i2 <= g.canvas.screen_height {
            gfx.set_color(pal(g, 5)); // F[5]
            crate::canvas::set_scroll_region_bounds(g, 0, f, i2, n, b2, 284);
            crate::text::draw_text_line(g, gfx, str, 0, 2); // c.a(str, 0, 2, graphics)
        }
    }
    i3
}

/// `HG.a:(Graphics,String,Z,II)I` (jadx at `0x233c`) — `paint_item_row`. Draw (or
/// measure) one inventory/character item row (row type 105) at running-y `i3`, for
/// the item whose packed reference is `i4` (the `0x8000` bit marks a not-yet-usable
/// item, cleared before use, R8), returning the row height `i6`. The name is
/// (re)computed from the ONE inventory owner via [`crate::shell_menu::entity_display_name`]
/// (menu 19: `inventory[category][ref]`); the icon is sprite `150` frame
/// `entity_descriptor(slot)[2]`; a stackable count (category 2, `col 6 > 1`) is
/// shown as a leading `"<count>x"`. The equip-highlight colors
/// (`color_palette[11]/[12]`) light the currently-equipped weapon/off-hand/ammo/
/// spell slots (`player_state[42]/[41]/[45]/[44]/[43]`). A null graphics or label is
/// the MEASURE path (`measure_menu_height`) — returns the height only. The menu-21
/// master-list arm (`a.d`, the unmodeled runtime instance list) is a recorded
/// boundary. Shape `[ishr, iand, i2b, iand, ishr, idiv, idiv, iand, ishr, i2s]`.
// The equip-highlight arms all set `color_palette[11]/[12]` but on DISTINCT
// conditions (weapon / off-hand / ammo / spell slots); they are separate Java
// `else if` arms, kept 1:1 (a strict transliteration, not folded).
#[allow(clippy::too_many_arguments, clippy::if_same_then_else)]
pub fn paint_item_row(
    g: &mut Game,
    gfx: Option<&mut Graphics>,
    str1: Option<String>,
    z2: bool,
    i3: i32,
    i4_in: i32,
) -> i32 {
    // int i5 = (byte)((c.f[1] >> 16) & 255); int i6 = i5 + 5;
    let i5 = (ishr(g.canvas.font_metrics[1], 16) & 255) as i8 as i32;
    let i6 = i5.wrapping_add(5);
    let (gfx, mut str1) = match (gfx, str1) {
        (Some(gfx), Some(s)) => (gfx, s),
        _ => return i6, // null graphics or null label — the measure path
    };
    // boolean z7 = (i4 & 32768) != 0; i4 &= 32767;
    let z7 = (i4_in & 32768) != 0;
    let i4 = i4_in & 32767;
    let mut i8 = pal(g, 9); // c.F[9] — the base text color
    let mut i9 = pal(g, 10); // c.F[10] — the row background color
    let mut i10 = 0i32; // the icon frame
                        // int i11 = c.b[1650] / c.b[1655]; int i12 = c.b[1651] / c.b[1656];  (icon cell w/h)
    let i11 = java_div(
        g.canvas.sprite_meta[1650] as i32,
        g.canvas.sprite_meta[1655] as i32,
    )
    .unwrap();
    let i12 = java_div(
        g.canvas.sprite_meta[1651] as i32,
        g.canvas.sprite_meta[1656] as i32,
    )
    .unwrap();
    if g.shell.current_menu_id == 19 {
        let category = g.shell.inventory_category;
        // int[] slot = c.a[category][i4];
        let slot = g.canvas.inventory[category as usize][i4 as usize].clone();
        // str1 = a.a(slot);
        str1 = crate::shell_menu::entity_display_name(g, &slot).unwrap_or_default();
        // int[] def = c.a(slot); i10 = def[2];   (entity_descriptor, astore 13)
        // Java reads def[2] here but def[10] ONLY inside the category-3 arm — and
        // only the category-3 def table (def_h) is wide enough to hold col 10, so
        // the col-10 read stays gated on category == 3 (a faithful lazy read).
        let (def2, def10) = {
            let d = crate::world::entity_descriptor(g, &slot)
                .expect("paint_item_row: menu-19 slot has no def row (Java NPE)");
            (d[2], if category == 3 { d[10] } else { 0 })
        };
        i10 = def2;
        // the equip-highlight color arms (checked in Java's exact order):
        let w42 = g.canvas.player_state[42];
        let w41 = g.canvas.player_state[41];
        let w45 = g.canvas.player_state[45];
        let w44 = g.canvas.player_state[44];
        let w43 = g.canvas.player_state[43];
        if category == 0 && i4 == w42 {
            i8 = pal(g, 11);
            i9 = pal(g, 12);
        } else if category == 2 && slot[6] > 1 {
            // str1 = "" + slot[6] + "x " + str1; — the separator is constant #461 "x "
            // WITH the trailing space (finding G-18: the port had dropped it,
            // rendering "5xArrows" where retail shows "5x Arrows").
            str1 = format!("{}{}{}", slot[6], "x ", str1);
        } else if category == 1 && i4 == w41 {
            i8 = pal(g, 11);
            i9 = pal(g, 12);
        } else if category == 4 && i4 == w45 {
            i8 = pal(g, 11);
            i9 = pal(g, 12);
        } else if category == 3 && def10 == 1 && w44 == i4 {
            i8 = pal(g, 11);
            i9 = pal(g, 12);
        } else if category == 3 && def10 == 0 {
            // short lo = (short)(w[43] & 65535); short hi = (short)((w[43] & -65536) >> 16);
            let lo = (w43 & 0xFFFF) as i16 as i32;
            let hi = ishr(w43 & (0xFFFF0000u32 as i32), 16) as i16 as i32;
            if lo == i4 || hi == i4 {
                i8 = pal(g, 11);
                i9 = pal(g, 12);
            }
        }
    } else if g.shell.current_menu_id == 21 {
        // The container/loot master-list arm (batch 9): the row is the LIVE
        // entity a.d[i5] — the display name, the descriptor's col-2 icon, and
        // the def_r (0x100) stack-count "Nx " prefix.
        let row = crate::world::entity_row(g, g.world.entities[i4 as usize]).clone();
        str1 = crate::shell_menu::entity_display_name(g, &row).unwrap_or_default();
        i10 = crate::world::entity_descriptor(g, &row)
            .expect("paint_item_row: menu-21 entity has no def row (Java NPE)")[2];
        if (row[3] & 256) != 0 && row[6] > 1 {
            str1 = format!("{}{}{}", row[6], "x ", str1); // the G-18 "x " separator
        }
    }
    // graphics.setFont(c.a[1]);  (font 1)
    if let Some(Some(font)) = g.canvas.fonts.get(1) {
        gfx.set_font(*font);
    }
    let f = g.shell.menu_layout_x; // F
    let n = g.shell.menu_layout_w; // n
    if z2 {
        // --- the SELECTED row ---
        gfx.set_color(i9);
        gfx.fill_rect(f, i3, n, i5.wrapping_add(5)); // the highlight bar
        gfx.set_color(pal(g, 5));
        gfx.draw_rect(f, i3, n.wrapping_sub(1), i5.wrapping_add(5)); // the border
                                                                     // int i13 = ((i5+5 - i12) >> 1) + 1;  (icon vertical centering)
        let i13 = ishr(i5.wrapping_add(5).wrapping_sub(i12), 1).wrapping_add(1);
        draw_sprite_frame(g, gfx, f.wrapping_add(3), i3.wrapping_add(i13), 150, i10); // the icon
        crate::canvas::set_scroll_region_bounds(
            g,
            1,
            f.wrapping_add(2).wrapping_add(i11).wrapping_add(5),
            i3.wrapping_add(1),
            n.wrapping_sub(i11).wrapping_sub(5).wrapping_sub(4),
            i5.wrapping_add(5),
            409,
        );
        if z7 {
            gfx.set_color(pal(g, 16)); // dim a not-yet-usable item
        }
        crate::text::draw_text_line(g, gfx, &str1, 1, 1); // the name (region 1, font 1)
        scroll_to_selected(g, i3, i6, g.shell.menu_selected_index);
    } else {
        // --- an unselected row (culled when off-window) ---
        if i3 <= i6.wrapping_neg() {
            return i6; // if (i3 <= -i6) return i6;
        }
        if i3 > g.canvas.screen_height {
            return i6; // if (i3 > c.l) return i6;
        }
        gfx.set_color(i8);
        gfx.fill_rect(f, i3, n, i5.wrapping_add(5));
        gfx.set_color(pal(g, 5));
        gfx.draw_rect(f, i3, n.wrapping_sub(1), i5.wrapping_add(5));
        let i13 = ishr(i5.wrapping_add(5).wrapping_sub(i12), 1).wrapping_add(1);
        draw_sprite_frame(g, gfx, f.wrapping_add(3), i3.wrapping_add(i13), 150, i10);
        crate::canvas::set_scroll_region_bounds(
            g,
            0,
            f.wrapping_add(2).wrapping_add(i11).wrapping_add(5),
            i3.wrapping_add(1),
            n.wrapping_sub(i11).wrapping_sub(5).wrapping_sub(4),
            i5.wrapping_add(5),
            281,
        );
        if z7 {
            gfx.set_color(pal(g, 16));
        }
        crate::text::draw_text_line(g, gfx, &str1, 0, 1);
    }
    i6
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;I)I` (jadx `HG.a(Graphics,int)`) —
/// `paint_detail_lines`. Draw (or, with `gfx == None`, MEASURE) the item-DETAIL
/// screen's label/value rows — [`crate::game::GameShell::info_lines`] (`f29a`, the left
/// label column) and [`info_values`](crate::game::GameShell::info_values) (`f30b`, the
/// right value column) — starting at running-y `i2`, and return the block height
/// (`lineHeight * count + 15`). Each visible row (culled to the content rect `A+5 ..
/// A+f34f`) draws the label at the panel's left inset (LEFT anchor 20) and the value at
/// its right edge (RIGHT anchor 24) in font 2 (`c.f100a[2]`); the value paints in the
/// accent colour `color_palette[16]` when its index is the highlighted cursor
/// ([`info_value_cursor`](crate::game::GameShell::info_value_cursor), `f31b`), else in
/// `color_palette[5]`. The label uses whatever colour was left set (a faithful ambient
/// carry-over from the previous value, preserved). Wired into `paint_menu` case 108 and
/// `measure_menu_height` case 108. Shape (R8) `[ishr, iand, i2b, iadd, iand, i2b, ishr,
/// iand, i2b, imul, iadd]` (the packed-`c.f[2]` line height + pen offsets).
pub fn paint_detail_lines(g: &mut Game, gfx: Option<&mut Graphics>, i2: i32) -> i32 {
    let size = g.shell.info_lines.len() as i32; // f29a.size()
    let fm2 = g.canvas.font_metrics[2]; // c.f[2]
    let b2 = (ishr(fm2, 16) & 255) as i8 as i32; // (byte)((c.f[2] >> 16) & 255)
    if let Some(gfx) = gfx {
        let f = g.shell.menu_layout_x; // F
        let a = g.shell.menu_layout_y; // A
        let n = g.shell.menu_layout_w; // n
        let h = g.shell.menu_layout_h; // f34f
        let dx = (fm2 & 255) as i8 as i32; // (byte)(c.f[2] & 255)
        let dy = (ishr(fm2, 8) & 255) as i8 as i32; // (byte)((c.f[2] >> 8) & 255)
        let mut i3 = i2.wrapping_add(5); // int i3 = i2 + 5;
        gfx.set_clip(f, a, n, h.wrapping_sub(2)); // setClip(F, A, n, f34f - 2)
        if let Some(Some(font)) = g.canvas.fonts.get(2) {
            gfx.set_font(*font); // setFont(c.f100a[2])
        }
        let mut i4 = 0i32;
        while i4 < size {
            // if (i3 >= A + 5 && i3 + b2 <= A + f34f)
            if i3 >= a.wrapping_add(5) && i3.wrapping_add(b2) <= a.wrapping_add(h) {
                let label = g.shell.info_lines[i4 as usize].clone();
                // drawString(f29a[i4], F+8+dx, i3+dy, 20)  (TOP|LEFT)
                gfx.draw_string(
                    &label,
                    f.wrapping_add(8).wrapping_add(dx),
                    i3.wrapping_add(dy),
                    20,
                );
                if g.shell.info_value_cursor == i4 {
                    gfx.set_color(pal(g, 16)); // c.F[16]
                } else {
                    gfx.set_color(pal(g, 5)); // c.F[5]
                }
                let value = g.shell.info_values[i4 as usize].clone();
                // drawString(f30b[i4], (F+n)-8+dx, i3+dy, 24)  (TOP|RIGHT)
                gfx.draw_string(
                    &value,
                    f.wrapping_add(n).wrapping_sub(8).wrapping_add(dx),
                    i3.wrapping_add(dy),
                    24,
                );
            }
            i3 = i3.wrapping_add(b2); // i3 += b2
            i4 = i4.wrapping_add(1);
        }
    }
    // return (b2 * size) + 5 + 10;
    b2.wrapping_mul(size).wrapping_add(5).wrapping_add(10)
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;[Ljava/lang/String;I)I` —
/// `paint_list_block` (row type 50): draw (or measure) a wrapped-line block at
/// running-y `i2`. Height = the font-2 line height x the line count; the draw
/// half centers each visible line (`aC >> 1`, anchor 17) in palette color 26 with
/// the font-2 pen offsets, band-clipped to the menu rectangle.
pub fn paint_list_block(
    g: &mut Game,
    gfx: Option<&mut Graphics>,
    lines: &[Option<String>],
    i2: i32,
) -> i32 {
    let b2 = (ishr(g.canvas.font_metrics[2], 16) & 255) as i8 as i32;
    let len = lines.len() as i32;
    if let Some(gfx) = gfx {
        let mut i3 = i2;
        let i4 = ishr(g.canvas.screen_width, 1); // aC >> 1
        gfx.set_color(pal(g, 26));
        if let Some(Some(font)) = g.canvas.fonts.get(2) {
            gfx.set_font(*font);
        }
        let a_ = g.shell.menu_layout_y;
        let f34f = g.shell.menu_layout_h;
        let dx = (g.canvas.font_metrics[2] & 255) as i8 as i32;
        let dy = (ishr(g.canvas.font_metrics[2], 8) & 255) as i8 as i32;
        for line in lines {
            if i3 >= a_ && i3.wrapping_add(b2) <= a_.wrapping_add(f34f) {
                if let Some(line) = line {
                    gfx.draw_string(line, i4.wrapping_add(dx), i3.wrapping_add(dy), 17);
                }
            }
            i3 = i3.wrapping_add(b2);
        }
    }
    b2.wrapping_mul(len)
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;[Ljava/lang/String;III)I` —
/// `paint_scroll_list_block` (row types 103/104): the left-aligned wrapped block.
/// Height = the font-2 line height x the line count, plus the row's `i4` pad
/// (+5 more on a menu id above 17, which also indents the draw). `i3` picks the
/// palette color (<= 0 falls to 5).
pub fn paint_scroll_list_block(
    g: &mut Game,
    gfx: Option<&mut Graphics>,
    lines: &[Option<String>],
    i2: i32,
    i3: i32,
    i4: i32,
) -> i32 {
    let b2 = (ishr(g.canvas.font_metrics[2], 16) & 255) as i8 as i32;
    let length = b2.wrapping_mul(lines.len() as i32);
    if let Some(gfx) = gfx {
        let mut i6 = i2;
        let i7 = g.shell.menu_layout_x; // F
        let i5;
        if g.shell.current_menu_id > 17 {
            i6 = i6.wrapping_add(5);
            i5 = i7.wrapping_add(8);
        } else {
            i5 = i7.wrapping_add(3);
        }
        if i3 <= 0 {
            gfx.set_color(pal(g, 5));
        } else {
            gfx.set_color(pal(g, i3));
        }
        if let Some(Some(font)) = g.canvas.fonts.get(2) {
            gfx.set_font(*font);
        }
        let a_ = g.shell.menu_layout_y;
        let f34f = g.shell.menu_layout_h;
        let dx = (g.canvas.font_metrics[2] & 255) as i8 as i32;
        let dy = (ishr(g.canvas.font_metrics[2], 8) & 255) as i8 as i32;
        for line in lines {
            if i6 >= a_ && i6.wrapping_add(b2) <= a_.wrapping_add(f34f) {
                if let Some(line) = line {
                    gfx.draw_string(line, i5.wrapping_add(dx), i6.wrapping_add(dy), 20);
                }
            }
            i6 = i6.wrapping_add(b2);
        }
    }
    if g.shell.current_menu_id > 17 {
        length.wrapping_add(i4).wrapping_add(5)
    } else {
        length.wrapping_add(i4)
    }
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;IZI)I` —
/// `paint_radio_row` (row type 102): the settings/context row — the
/// label in a scroll region indented past the toggle sprite, the highlight bar
/// and auto-scroll when selected, and the sprite-156 toggle drawn from
/// `menu_context_flags[i3]`.
///
/// Height = the font-2 line height + 5.
pub fn paint_radio_row(
    g: &mut Game,
    gfx: Option<&mut Graphics>,
    s: Option<&str>,
    i2: i32,
    z2: bool,
    i3: i32,
) -> i32 {
    let b2 = (ishr(g.canvas.font_metrics[2], 16) & 255) as i8 as i32;
    let i4 = b2.wrapping_add(5);
    if let (Some(gfx), Some(str)) = (gfx, s) {
        // i5 = c.b[1717] / c.b[1721] (idiv) — sprite-156 total width / frame width.
        // 1717 = 156*11+1, 1721 = 156*11+5 are RAW c.b indices, not (sprite,field).
        let i5 = java_div(sm(g, 156, 1), sm(g, 156, 5)).unwrap();
        let f = g.shell.menu_layout_x;
        let n = g.shell.menu_layout_w;
        let i6 = 5i32.wrapping_add(f);
        let i7 = ishr(i4, 1).wrapping_sub(1);
        let i8 = i5.wrapping_add(10);
        if z2 {
            gfx.set_color(pal(g, 10));
            gfx.fill_rect(f, i2, n, b2.wrapping_add(2));
            gfx.set_color(pal(g, 5));
            crate::canvas::set_scroll_region_bounds(
                g,
                1,
                f.wrapping_add(i8),
                i2,
                n.wrapping_sub(i8),
                b2,
                281,
            );
            crate::text::draw_text_line(g, gfx, str, 1, 2);
            scroll_to_selected(g, i2, i4, g.shell.menu_selected_index);
        } else if i2 > -i4 && i2 <= g.canvas.screen_height {
            gfx.set_color(pal(g, 5));
            crate::canvas::set_scroll_region_bounds(
                g,
                0,
                f.wrapping_add(i8),
                i2,
                n.wrapping_sub(i8),
                b2,
                281,
            );
            crate::text::draw_text_line(g, gfx, str, 0, 2);
        }
        if i2 > -i4 && i2 <= g.canvas.screen_height {
            let a_ = g.shell.menu_layout_y;
            let f34f = g.shell.menu_layout_h;
            gfx.set_clip(f, a_, n, f34f);
            let frame = g
                .shell
                .menu_context_flags
                .as_ref()
                .and_then(|v| v.get(i3 as usize).copied())
                .unwrap_or(0) as i32; // f47a[i3]
            draw_sprite_frame(g, gfx, i6, i2.wrapping_add(i7), 156, frame);
        }
    }
    i4
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;IIZ)I` —
/// `paint_shortcut_row` (row type 109, the quest rows): the boxed icon+label
/// row — sprite-150 frame `i2` on the left, the label in a scroll region, the
/// selected row filled with palette 10 and marker-scrolled, the idle row with 9.
/// Height = the font-1 line height + 5.
pub fn paint_shortcut_row(
    g: &mut Game,
    gfx: Option<&mut Graphics>,
    s: Option<&str>,
    i2: i32,
    i3: i32,
    z2: bool,
) -> i32 {
    let b2 = (ishr(g.canvas.font_metrics[1], 16) & 255) as i8 as i32;
    let i4 = b2.wrapping_add(5);
    if let (Some(gfx), Some(str)) = (gfx, s) {
        let f = g.shell.menu_layout_x;
        let n = g.shell.menu_layout_w;
        let a_ = g.shell.menu_layout_y;
        let f34f = g.shell.menu_layout_h;
        gfx.set_clip(f, a_.wrapping_add(1), n, f34f.wrapping_sub(2));
        // i5 = c.b[1650] / c.b[1655]; i6 uses c.b[1651] / c.b[1656] (both idiv).
        // 1650/1655/1651/1656 = 150*11 + {0,5,1,6} are RAW c.b indices (sprite 150).
        let i5 = java_div(sm(g, 150, 0), sm(g, 150, 5)).unwrap();
        let i6 = ishr(
            b2.wrapping_add(5)
                .wrapping_sub(java_div(sm(g, 150, 1), sm(g, 150, 6)).unwrap()),
            1,
        )
        .wrapping_add(1);
        if let Some(Some(font)) = g.canvas.fonts.get(1) {
            gfx.set_font(*font);
        }
        if z2 {
            gfx.set_color(pal(g, 10));
            gfx.fill_rect(f, i3, n, b2.wrapping_add(5));
            gfx.set_color(pal(g, 5));
            gfx.draw_rect(f, i3, n.wrapping_sub(1), b2.wrapping_add(5));
            draw_sprite_frame(g, gfx, f.wrapping_add(3), i3.wrapping_add(i6), 150, i2);
            crate::canvas::set_scroll_region_bounds(
                g,
                1,
                f.wrapping_add(2).wrapping_add(i5).wrapping_add(5),
                i3.wrapping_add(1),
                n.wrapping_sub(i5).wrapping_sub(5).wrapping_sub(6),
                b2.wrapping_add(5),
                409,
            );
            crate::text::draw_text_line(g, gfx, str, 1, 1);
            scroll_to_selected(g, i3, i4, g.shell.menu_selected_index);
        } else if i3 > -i4 && i3 <= g.canvas.screen_height {
            gfx.set_color(pal(g, 9));
            gfx.fill_rect(f, i3, n, b2.wrapping_add(5));
            gfx.set_color(pal(g, 5));
            gfx.draw_rect(f, i3, n.wrapping_sub(1), b2.wrapping_add(5));
            draw_sprite_frame(g, gfx, f.wrapping_add(3), i3.wrapping_add(i6), 150, i2);
            crate::canvas::set_scroll_region_bounds(
                g,
                0,
                f.wrapping_add(2).wrapping_add(i5).wrapping_add(5),
                i3.wrapping_add(1),
                n.wrapping_sub(i5).wrapping_sub(5).wrapping_sub(6),
                b2.wrapping_add(5),
                281,
            );
            crate::text::draw_text_line(g, gfx, str, 0, 1);
        }
    }
    i4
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
        // The titled-submenu header (batch 9): the sprite-157 crest at the top,
        // the F[4] title band with the 6/6/5 bevel rects; `i5` re-bases to
        // `l - 10` for the body box below (the retail reassignment).
        let i9 = 6i32.wrapping_add(sm(g, 157, 1)); // 6 + f175b[1728]
        i5 = l.wrapping_sub(10);
        let i10 = a_c.wrapping_sub(26);
        draw_sprite_frame(g, gfx, ishr(a_c, 1), 3, 157, 0); // the crest
        gfx.set_color(pal(g, 4)); // F[4]
        let i11 = (((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32).wrapping_add(5);
        gfx.fill_rect(13, i9, i10, i11);
        gfx.set_color(pal(g, 6)); // F[6]
        gfx.draw_rect(13, i9, i10, i11);
        gfx.draw_rect(
            14,
            i9.wrapping_add(1),
            i10.wrapping_sub(1),
            i11.wrapping_sub(1),
        );
        gfx.set_color(pal(g, 5)); // F[5]
        gfx.draw_rect(13, i9, i10.wrapping_sub(1), i11.wrapping_sub(1));
        i2 = i9.wrapping_add(i11.wrapping_sub(1));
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

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;)V` —
/// `paint_title_label`, the type-1 titled label row: `F[5]` ink, the label in
/// scroll region 2, font 2. Does not advance the running y (retail `break`s
/// without an `iA +=`).
fn paint_title_label(g: &mut Game, gfx: &mut Graphics, s: &str) {
    gfx.set_color(pal(g, 5)); // graphics.setColor(c.F[5])
    crate::text::draw_text_line(g, gfx, s, 2, 2); // c.a(str, 2, 2, graphics)
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;IIIZ)I` —
/// `paint_icon_grid_item`, the type-106/107 icon-grid slot: the grid geometry
/// from the sprite metrics and `menu_option_count` (`f46e`), the full-screen
/// clip, sprite 150 frame `i3` at column `i4`; a SELECTED slot draws the 150/59
/// highlight, stamps the caption (`c.f145a = str` — `quickslot_info_text`, the
/// one owner) and paints it (`c.r`). Always returns 0 (the retail y advance is
/// zero — the grid does not consume list height). Shape (R8): the two
/// `b/b` idiv cell sizes, the `>> 1` centering shift.
fn paint_icon_grid_item(
    g: &mut Game,
    gfx: Option<&mut Graphics>,
    s: &str,
    _i2: i32,
    i3: i32,
    i4: i32,
    z2: bool,
) -> i32 {
    // if (graphics == null) return 0;
    let gfx = match gfx {
        Some(gfx) => gfx,
        None => return 0,
    };
    let ac = g.canvas.screen_width; // c.aC
    let l = g.canvas.screen_height; // c.l
    let b = |g: &Game, k: usize| g.canvas.sprite_meta[k] as i32; // c.b[k]
                                                                 // i5 = aC - ((b[1386] + b[1529]) + (2 * b[1518]));
    let i5 = ac.wrapping_sub(
        b(g, 1386)
            .wrapping_add(b(g, 1529))
            .wrapping_add(2i32.wrapping_mul(b(g, 1518))),
    );
    let i6 = java_div(b(g, 1650), b(g, 1655)).unwrap(); // the icon cell width (idiv)
    let i7 = java_div(b(g, 1651), b(g, 1656)).unwrap(); // the icon cell height (idiv)
    let e = g.shell.menu_option_count; // f46e
                                       // i8 = (i5 - (i6 * e)) / (e + 1);
    let i8 = java_div(i5.wrapping_sub(i6.wrapping_mul(e)), e.wrapping_add(1)).unwrap();
    let i9 = i6.wrapping_add(i8);
    // i10 = ((aC - ((i9 * e) + i8)) >> 1) + (i4 * i9) + i8;
    let i10 = ishr(ac.wrapping_sub(i9.wrapping_mul(e).wrapping_add(i8)), 1)
        .wrapping_add(i4.wrapping_mul(i9))
        .wrapping_add(i8);
    // i11 = l - ((b[1387] + b[1607]) - 7);  i12 = l - (i7 + 5);  min
    let mut i11 = l.wrapping_sub(b(g, 1387).wrapping_add(b(g, 1607)).wrapping_sub(7));
    let i12 = l.wrapping_sub(i7.wrapping_add(5));
    if i11 > i12 {
        i11 = i12;
    }
    gfx.set_clip(0, 0, ac, l);
    draw_sprite_frame(g, gfx, i10, i11, 150, i3); // the slot icon
    if !z2 {
        return 0;
    }
    draw_sprite_frame(g, gfx, i10, i11, 150, 59); // the selection highlight
    g.canvas.quickslot_info_text = Some(s.to_string()); // c.f145a = str
    crate::world_paint::paint_quickslot_caption(g, gfx); // c.r(graphics)
    0
}

/// `HG.a:(Ljavax/microedition/lcdui/Graphics;)V` (jadx `m26a`) — `paint_menu`. The
/// menu render entry point: draw the background (menu ids ≤ 17), then each row by
/// its type, then the footer. Every row arm is ported (the label/radio default,
/// the decorative 2/3/4 no-ops, the titled label 1, the status bars 5, the
/// framed chrome 6, the list arms 50/103/104, the item row 105, the icon grid
/// 106/107 with its column counter, the detail block 108, the icon-label row
/// 109); only the pause overlay (`c.n`) stays a recorded boundary. Shape `[ishl,
/// iadd, ishl, iadd, iadd, iadd, iinc]` (the running-y and per-row index math).
pub fn paint_menu(g: &mut Game, gfx: &mut Graphics) {
    if g.canvas.paused {
        // c.n(graphics); return; — the pause overlay (batch 9: the shared painter).
        crate::world_paint::paint_pause_overlay(g, gfx);
        return;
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
    // The three per-row cursors (Java i2/i3/z2): the list-content index, the
    // 102-row context counter, and the seen-a-list-row flag the label arm reads.
    let mut list_i = 0usize;
    let mut ctx_i = 0i32;
    let mut icon_i = 0i32;
    let mut z2_seen_list = false;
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
                1 => paint_title_label(g, gfx, &str_owned), // a(graphics, str)
                2..=4 => {}                                 // decorative rows: no paint
                5 => {
                    // c.b(graphics, sArr[(i5 << 2) + 3]) — the HP/mana status bars.
                    let field3 = g.shell.menus[g.shell.current_menu_id as usize]
                        [(ishl2(i5).wrapping_add(3)) as usize]
                        as i32;
                    crate::world_paint::paint_status_bars(g, gfx, field3);
                }
                6 => {
                    // A framed-overlay row: the inventory/character screen chrome
                    // (paint_screen_chrome) + the footer hint line. Flags in field 3
                    // pick which frame parts draw. Does not advance the running y.
                    let i11 = g.shell.menus[g.shell.current_menu_id as usize]
                        [(ishl2(i5).wrapping_add(3)) as usize] as i32; // menus[cmid][i7*4 + 3]
                    let z12 = (i11 & 2) == 2 || (i11 & 1) == 1;
                    let z13 = (i11 & 4) == 4 || (i11 & 1) == 1;
                    let z14 = (i11 & 8) == 8 || (i11 & 1) == 1;
                    if z12 {
                        // c.a(graphics, z13, z14, true, c.am) — paint_screen_chrome
                        crate::world_paint::paint_screen_chrome(
                            g,
                            gfx,
                            z13,
                            z14,
                            true,
                            g.canvas.screen_header_sprite,
                        );
                        if (g.shell.menu_flags & 1) != 0 {
                            gfx.set_clip(0, 0, g.canvas.screen_width, g.canvas.screen_height);
                            gfx.set_color(pal(g, 5)); // c.F[5]
                            let b = |k: usize| g.canvas.sprite_meta[k] as i32; // c.b[k]
                                                                               // i15 = ((c.b[1518] + c.b[1386]) - 1) + 7;
                            let i15 = b(1518)
                                .wrapping_add(b(1386))
                                .wrapping_sub(1)
                                .wrapping_add(7);
                            // i16 = ((c.aC - i15) - 1) - 7;
                            let i16 = g
                                .canvas
                                .screen_width
                                .wrapping_sub(i15)
                                .wrapping_sub(1)
                                .wrapping_sub(7);
                            // i17 = ((byte)((c.f[2] >> 16) & 255)) + 5 + 5;
                            let i17 = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8 as i32)
                                .wrapping_add(5)
                                .wrapping_add(5);
                            // i18 = ((c.l - i17) - ((c.b[1387] - i17) >> 1)) - c.b[1607];
                            let i18 = g
                                .canvas
                                .screen_height
                                .wrapping_sub(i17)
                                .wrapping_sub(ishr(b(1387).wrapping_sub(i17), 1))
                                .wrapping_sub(b(1607));
                            crate::canvas::set_scroll_region_bounds(
                                g,
                                10,
                                i15.wrapping_add(4),
                                i18.wrapping_add(4),
                                i16.wrapping_sub(8),
                                i17.wrapping_sub(8),
                                156,
                            );
                            // footer = localized_text(406) + localized_text(309);
                            let mut footer = crate::shell_localization::localized_text(g, 406);
                            footer.push_str(&crate::shell_localization::localized_text(g, 309));
                            crate::text::draw_text_line(g, gfx, &footer, 10, 2);
                        }
                    }
                }
                50 => {
                    // String[] strArr = f44c[i2++]; iA += a(graphics, strArr, iA);
                    let lines: Vec<Option<String>> = g
                        .shell
                        .menu_list_content
                        .as_ref()
                        .and_then(|v| v.get(list_i))
                        .cloned()
                        .unwrap_or_default();
                    list_i += 1;
                    let h = paint_list_block(g, Some(gfx), &lines, i_a);
                    i_a = i_a.wrapping_add(h);
                }
                103..=104 => {
                    // strArr2 = f44c[i2++]; b2 = field3 & 255; measure, cull, draw
                    // with the color from field3's high byte; the scroll marker
                    // bookkeeping (f49n/D) fires above the selection.
                    let lines: Vec<Option<String>> = g
                        .shell
                        .menu_list_content
                        .as_ref()
                        .and_then(|v| v.get(list_i))
                        .cloned()
                        .unwrap_or_default();
                    list_i += 1;
                    let field3 = g.shell.menus[g.shell.current_menu_id as usize]
                        [(ishl2(i5).wrapping_add(3)) as usize]
                        as i32;
                    let b2 = (field3 & 255) as i8 as i32;
                    let i_a3 = paint_scroll_list_block(g, None, &lines, i_a, -1, b2);
                    let i11 = i_a.wrapping_add(i_a3);
                    let i12 = g.shell.menu_layout_y.wrapping_add(g.shell.menu_layout_h);
                    if i11 > g.shell.menu_layout_y && i_a < i12 {
                        let color = (ishr(field3, 8) & 255) as i8 as i32;
                        paint_scroll_list_block(g, Some(gfx), &lines, i_a, color, b2);
                        z2_seen_list = true;
                        if g.shell.paint_row_emitted
                            && g.shell.paint_last_drawn_row < g.shell.menu_selected_index
                        {
                            g.shell.paint_can_scroll_up = true; // f49n = true
                            g.shell.paint_scroll_marker_row = i5; // D = i5
                        }
                    }
                    i_a = i_a.wrapping_add(i_a3);
                }
                105 => {
                    // The inventory/character item row: paint_item_row draws the
                    // icon + name + count directly (it culls off-window rows itself).
                    let z11 = i5 == g.shell.menu_selected_index; // i7 == HG.j
                    let i12 = g.shell.menus[g.shell.current_menu_id as usize]
                        [(ishl2(i5).wrapping_add(3)) as usize] as i32; // menus[cmid][i7*4 + 3] — the item ref
                    let i13 = paint_item_row(g, Some(gfx), Some(str_owned), z11, i_a, i12);
                    i_a = i_a.wrapping_add(i13); // i2 += i13
                }
                106..=107 => {
                    // iA += a(graphics, str, iA, field3, i4, i5 == f41j); i4++;
                    let z6 = i5 == g.shell.menu_selected_index;
                    let field3 = g.shell.menus[g.shell.current_menu_id as usize]
                        [(ishl2(i5).wrapping_add(3)) as usize]
                        as i32;
                    let h = paint_icon_grid_item(g, Some(gfx), &str_owned, i_a, field3, icon_i, z6);
                    i_a = i_a.wrapping_add(h);
                    icon_i += 1;
                }
                108 => {
                    // The item-DETAIL content block: paint the label/value lines
                    // (info_lines/info_values) and advance the running y by the block
                    // height. iA += a(graphics, iA).
                    i_a = i_a.wrapping_add(paint_detail_lines(g, Some(gfx), i_a));
                }
                109 => {
                    // iA += a(graphics, str, field3, iA, i5 == f41j) — the boxed
                    // icon+label row (the quest list); the painter culls itself.
                    let z6 = i5 == g.shell.menu_selected_index;
                    let field3 = g.shell.menus[g.shell.current_menu_id as usize]
                        [(ishl2(i5).wrapping_add(3)) as usize]
                        as i32;
                    let h = paint_shortcut_row(g, Some(gfx), Some(&str_owned), field3, i_a, z6);
                    i_a = i_a.wrapping_add(h);
                }
                _ => {
                    // 102 and the default (100/101): measure then draw the label
                    // row (the 102 variant threads the context counter), with the
                    // shared scroll bookkeeping.
                    let z6 = i5 == g.shell.menu_selected_index;
                    let i_a2 = if s2 == 102 {
                        paint_radio_row(g, None, Some(&str_owned), i_a, z6, ctx_i)
                    } else {
                        paint_menu_item(g, None, Some(&str_owned), i_a, z6)
                    }; // measure
                    g.shell.paint_row_emitted = true; // f50g = true
                    let i9 = i_a.wrapping_add(i_a2);
                    let i10 = g.shell.menu_layout_y.wrapping_add(g.shell.menu_layout_h); // A + f34f
                    if (i9 > g.shell.menu_layout_y && i_a < i10) || z6 {
                        if s2 == 102 {
                            paint_radio_row(g, Some(gfx), Some(&str_owned), i_a, z6, ctx_i);
                            ctx_i += 1;
                        } else {
                            paint_menu_item(g, Some(gfx), Some(&str_owned), i_a, z6);
                            // draw
                        }
                        if z2_seen_list && i5 > g.shell.menu_selected_index {
                            g.shell.paint_can_scroll_down = true; // f48i = true
                            if g.shell.paint_first_hidden_row < 0 {
                                g.shell.paint_first_hidden_row = i5; // f52o = i5
                            }
                        }
                        g.shell.paint_row_emitted = true;
                        g.shell.paint_last_drawn_row = i5; // f51d = i5
                    } else if s2 == 102 {
                        ctx_i += 1;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;
    use gothic_me::Image;

    #[test]
    fn icon_grid_rows_thread_the_column_and_stamp_the_selected_caption() {
        // Two type-106 rows; row 1 selected. The arm must run BOTH slots (the
        // column counter advances) and the SELECTED slot must stamp the caption
        // owner (c.f145a = str) before painting it — the retail 106/107 path.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.screen_width = 176;
        g.canvas.screen_height = 208;
        g.canvas.sprite_meta = vec![0i16; 1836];
        g.canvas.sprite_meta[1655] = 1; // nonzero cell divisors (retail metrics)
        g.canvas.sprite_meta[1656] = 1;
        g.canvas.sprite_meta[1644] = 1; // the footer arrow divisor (f175b[1639]/f175b[1644])
        g.canvas.color_palette = vec![0i32; 26];
        g.shell.current_menu_id = 18; // > 17: no background chrome needed
        g.shell.menus = vec![Vec::new(); 19];
        g.shell.menus[18] = vec![
            10, 0, 106, 7, // row 0: icon-grid, frame 7
            11, 0, 106, 9, // row 1: icon-grid, frame 9 (selected)
        ];
        g.shell.menu_row_count = 2;
        g.shell.menu_option_count = 2; // f46e — the grid width in slots
        g.shell.menu_selected_index = 1;
        g.shell.menu_item_strings =
            Some(vec![Some("Slot A".to_string()), Some("Slot B".to_string())]);
        let mut img = Image::create_mutable(176, 208);
        {
            let mut gfx = Graphics::new(&mut img);
            paint_menu(&mut g, &mut gfx);
        }
        assert_eq!(
            g.canvas.quickslot_info_text.as_deref(),
            Some("Slot B"),
            "the SELECTED grid slot stamps the caption owner with ITS label"
        );
    }
}
