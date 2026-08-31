//! `c` (GameCanvas) — the TEXT DRAW into a scroll region. Three `c.a` overloads
//! render a localized string (already decoded from the `.lng` tables) as glyphs:
//!
//! - `draw_text_line` (`c.a:(Ljava/lang/String;IILGraphics;)V`, jadx `a(String,int,
//!   int,Graphics)`) — the entry the menu label paint calls: given a region index
//!   and a font index, word-wrap the string through the ported helper or wrap it
//!   as a single line, then hand it to `draw_text_lines`.
//! - `draw_text_lines` (`c.a:([Ljava/lang/String;IILGraphics;)V`) — lay the lines
//!   out inside the region: alignment (left/right/centre), the marquee-scroll
//!   setup (including the vertical direction cursor), and the per-line draw.
//! - `draw_string_clipped` (`c.a:(Ljava/lang/String;IIIILGraphics;)V`) — clip to the
//!   region and `drawString` one line (with the optional shadow/outline passes).
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `c` (jadx/cfr `c.java`, lines 915 / 1010 / 1024).
//!
//! ## What renders vs what is a boundary
//! The actual glyphs are painted by `gothic_me::Graphics::draw_string` (the
//! substitute bitmap face — the device system font is unrecoverable, R11). This
//! is what retires the D22/D25 text-metrics boundary for the MAIN-MENU label
//! rows: they take the single-line, no-shadow path (region flags `284`: word-wrap
//! bit `32` clear, shadow bits `128`/`512` clear, `z6` vertical-marquee bit `64`
//! clear). Word wrapping and both horizontal/vertical marquee paths are ported;
//! the substitute device-font pixels remain the separate R11 presentation
//! boundary.

use gothic_jvm::{ishr, java_div};

use gothic_me::graphics::Graphics;

use crate::game::Game;

// The text_boundary! macro retired batch 9 — every paint/text boundary is ported.

/// `scroll_region_table[region*11 + k]` widened to `i32` (the Java `short` read).
#[inline]
fn sr(g: &Game, region: i32, k: i32) -> i32 {
    g.canvas.scroll_region_table[(region.wrapping_mul(11).wrapping_add(k)) as usize] as i32
}

/// `font_offset_table[slot*3 + k]` widened to `i32`.
#[inline]
fn fo(g: &Game, slot: i32, k: i32) -> i32 {
    g.canvas.font_offset_table[(slot.wrapping_mul(3).wrapping_add(k)) as usize] as i32
}

/// Store `v as i16` into `font_offset_table[slot*3 + k]`.
#[inline]
fn set_fo(g: &mut Game, slot: i32, k: i32, v: i32) {
    g.canvas.font_offset_table[(slot.wrapping_mul(3).wrapping_add(k)) as usize] = v as i16;
}

/// `font_metrics[i]` (`c.f[i]`, an `int`).
#[inline]
fn fm(g: &Game, i: i32) -> i32 {
    g.canvas.font_metrics[i as usize]
}

/// `c.a:(Ljava/lang/String;IILjavax/microedition/lcdui/Graphics;)V` (c.java:1010)
/// — `draw_text_line`. Draw string `str` in region `i2` with font `i3`, if the region
/// is active. A region flagged `& 32` (word-wrap) splits the text with
/// `HG.a(String,Font,int)`; otherwise the string is a single line.
pub fn draw_text_line(g: &mut Game, gfx: &mut Graphics, str: &str, i2: i32, i3: i32) {
    if sr(g, i2, 5) == 1 {
        if (sr(g, i2, 4) & 32) == 32 {
            // strArrA = HG.a(str, f100a[i3], f107f[i2*11+2], 0) — the multi-line
            // word-wrap (`HG.a(String,Font,int,int)`), then draw the wrapped lines.
            let font = g.canvas.fonts[i3 as usize].expect("fonts[i3] populated by HG.m2a");
            let width = sr(g, i2, 2); // f107f[i2*11 + 2] — the region width
            let lines = crate::shell_text::word_wrap(str, font, width, 0);
            draw_text_lines(g, gfx, &lines, i2, i3);
        } else {
            // f110a[0] = str — a one-line scratch array consumed immediately.
            let lines = [str.to_string()];
            draw_text_lines(g, gfx, &lines, i2, i3);
        }
    }
}

/// `c.a:([Ljava/lang/String;IILjavax/microedition/lcdui/Graphics;)V` (c.java:1024)
/// — `draw_text_lines`. Lay `lines` out in region `i2` with font `i3`: pick the
/// alignment, run the marquee-scroll setup (writes the region's
/// `font_offset_table` scroll offset), then draw each line via [`draw_string_clipped`].
pub fn draw_text_lines(g: &mut Game, gfx: &mut Graphics, lines: &[String], i2: i32, i3: i32) {
    if sr(g, i2, 5) != 1 {
        return;
    }
    let s2 = sr(g, i2, 4); // flags
    let s3 = sr(g, i2, 0); // x
    let mut i4 = sr(g, i2, 1); // y
    let s4 = sr(g, i2, 2); // width
    let s5 = sr(g, i2, 3); // height
    let font = g.canvas.fonts[i3 as usize].expect("fonts[i3] populated by HG.m2a");
    // byte b2 = (byte)((f[i3] >> 16) & 255) — the per-font line height.
    let b2 = ((ishr(fm(g, i3), 16) & 255) as i8) as i32;
    if (s2 & 8) == 8 {
        i4 = i4.wrapping_add(java_div(s5.wrapping_sub(b2), 2).unwrap());
    }
    // int length = (strArr.length * b2) + f107f[i2*11+10];
    let length = (lines.len() as i32)
        .wrapping_mul(b2)
        .wrapping_add(sr(g, i2, 10));
    let i_string_width = font.string_width(&lines[0]); // font.stringWidth(strArr[0])
    let z2 = (s2 & 1) == 1; // left
    let z3 = (s2 & 2) == 2; // right
    let z4 = (s2 & 4) == 4; // centre
    let z5 = (s2 & 16) == 16; // scroll enabled
    let z6 = (s2 & 64) == 64; // vertical marquee
    let mut i5 = 0i32;
    let z7 = fo(g, i2, 0) != 0;
    let mut s6 = (fo(g, i2, 0) as i16) as i32; // short
    let mut s7 = (fo(g, i2, 1) as i16) as i32; // short
    let mut z8 = false;
    let mut i6 = -1i32;
    if z6 {
        if z5 {
            if i_string_width > s4 {
                z8 = true;
            } else if s7 == 0 {
                set_fo(g, i2, 2, 0);
            }
            if length > s5 {
                z8 = true;
            } else if s6 == 0 {
                set_fo(g, i2, 2, 0);
            }
        }
    } else if z5 {
        let w_i7 = i_string_width.wrapping_sub(s4).wrapping_add(20); // (iStringWidth - s4) + 20
        let s8 = (fo(g, i2, 2) as i16) as i32; // short scroll offset
        let mut abs_off = s8;
        if s8 < 0 {
            abs_off = abs_off.wrapping_neg();
        }
        if i_string_width > s4 {
            z8 = true;
            if abs_off >= w_i7 {
                i6 = i_string_width.wrapping_add(20);
            }
        } else if s7 == 0 {
            set_fo(g, i2, 2, 0);
        }
        if length > s5 {
            z8 = true;
            if length <= abs_off {
                set_fo(g, i2, 2, s5);
            }
        } else if s6 == 0 {
            set_fo(g, i2, 2, 0);
        }
    }
    if z6 && z8 {
        // The vertical-marquee clamp (batch 9): bounce the region's scroll offset
        // between 0 and s5 - length, stamping the write-only direction cursor
        // f109c (retail reads it nowhere; the owner is modeled verbatim, R7).
        let s9 = (fo(g, i2, 2) as i16) as i32;
        let i9 = s5.wrapping_sub(length);
        g.canvas.marquee_direction[i2 as usize] = 0;
        if s9 < i9 {
            set_fo(g, i2, 2, i9);
            g.canvas.marquee_direction[i2 as usize] = 1;
        }
        if s9 > 0 {
            set_fo(g, i2, 2, 0);
            g.canvas.marquee_direction[i2 as usize] = 2;
        }
    }
    gfx.set_font(font);
    let mut i10 = 0i32;
    while i10 < lines.len() as i32 {
        let i_string_width2 = font.string_width(&lines[i10 as usize]);
        if z2 {
            i5 = s3;
        } else if z3 {
            i5 = s3.wrapping_add(s4.wrapping_sub(i_string_width2));
        } else if z4 {
            let i11 = s3.wrapping_add(ishr(s4.wrapping_sub(i_string_width2), 1));
            i5 = i11;
            if i11 < sr(g, i2, 0) {
                i5 = sr(g, i2, 0);
            }
        }
        let mut i12 = i4;
        if z7 {
            let s10 = (fo(g, i2, 0) as i16) as i32;
            s6 = s10;
            if s10 != 0 {
                i5 = i5.wrapping_add(fo(g, i2, 2));
                if i_string_width2 > s4 && i5.wrapping_add(i6) <= sr(g, i2, 0) && i6 != -1 {
                    set_fo(g, i2, 2, 0);
                }
            }
        } else {
            let s11 = (fo(g, i2, 1) as i16) as i32;
            s7 = s11;
            if s11 != 0 {
                i12 = i12.wrapping_add(fo(g, i2, 2));
            }
        }
        let y = i12.wrapping_add(i10.wrapping_mul(b2));
        draw_string_clipped(g, gfx, &lines[i10 as usize], i5, y, i2, i3);
        if i6 > 0 {
            draw_string_clipped(g, gfx, &lines[i10 as usize], i5.wrapping_add(i6), y, i2, i3);
        }
        i10 = i10.wrapping_add(1);
    }
    if z8 {
        // font.stringWidth(strArr[0]) — the discarded remeasure (side-effect free).
        let _ = font.string_width(&lines[0]);
        if z6 {
            return;
        }
        if s6 != 0 {
            let cur = fo(g, i2, 2);
            set_fo(g, i2, 2, cur.wrapping_add(s6));
        } else {
            let cur = fo(g, i2, 2);
            set_fo(g, i2, 2, cur.wrapping_add(s7));
        }
    }
}

/// `c.a:(Ljava/lang/String;IIIILjavax/microedition/lcdui/Graphics;)V`
/// (c.java:915) — `draw_string_clipped`. Draw one line `str` at `(i2, i3)` in region
/// `i4` with font `i5`: apply the per-font pen offset (`font_metrics[i5]` bytes
/// 0/1), clip to the region rectangle (contracting it against the region content
/// bounds when the wrap flag `256` is set), then `drawString`. The shadow (bit
/// `128`) and drop-shadow (bit `512`) passes are ported but never taken by the
/// main menu (flags `284`). Shape `[ishr, iand, i2b, iadd, iadd]`.
pub fn draw_string_clipped(
    g: &mut Game,
    gfx: &mut Graphics,
    str: &str,
    i2: i32,
    i3: i32,
    i4: i32,
    i5: i32,
) {
    // int i6 = i2 + ((byte)(f[i5] & 255)); int i7 = i3 + ((byte)((f[i5] >> 8) & 255));
    let i6 = i2.wrapping_add(((fm(g, i5) & 255) as i8) as i32);
    let i7 = i3.wrapping_add(((ishr(fm(g, i5), 8) & 255) as i8) as i32);
    let s2 = sr(g, i4, 4); // flags
    let mut s3 = sr(g, i4, 0); // clip x
    let mut s4 = sr(g, i4, 1); // clip y
    let mut i8 = sr(g, i4, 2); // clip w
    let mut i9 = sr(g, i4, 3); // clip h
    let z2 = (s2 & 256) == 256;
    let z3 = (s2 & 128) == 128;
    let z4 = (s2 & 512) == 512;
    if z2 {
        let s5 = sr(g, i4, 6);
        let s6 = sr(g, i4, 7);
        let i10 = s5.wrapping_add(sr(g, i4, 8));
        let i11 = s6.wrapping_add(sr(g, i4, 9));
        let i12 = s3.wrapping_add(i8);
        let i13 = s4.wrapping_add(i9);
        if s3 < s5 {
            s3 = s5;
        }
        if s4 < s6 {
            s4 = s6;
        }
        if i12 > i10 {
            i8 = i10.wrapping_sub(s3);
        }
        if i13 > i11 {
            i9 = i11.wrapping_sub(s4);
        }
    }
    if i8 <= 0 || i9 <= 0 {
        return;
    }
    gfx.set_clip(s3, s4, i8, i9);
    if !z3 {
        if !z4 {
            gfx.draw_string(str, i6.wrapping_add(1), i7, 20);
            return;
        }
        let color = gfx.get_color();
        gfx.set_color(3);
        gfx.draw_string(str, i6.wrapping_add(2), i7.wrapping_add(1), 20);
        gfx.set_color(color);
        gfx.draw_string(str, i6.wrapping_add(1), i7, 20);
        return;
    }
    let color2 = gfx.get_color();
    gfx.set_color(3);
    gfx.draw_string(str, i6.wrapping_add(2), i7.wrapping_add(1), 20);
    gfx.draw_string(str, i6.wrapping_add(2), i7, 20);
    gfx.draw_string(str, i6.wrapping_add(2), i7.wrapping_sub(1), 20);
    gfx.draw_string(str, i6.wrapping_add(1), i7.wrapping_add(1), 20);
    gfx.draw_string(str, i6.wrapping_add(1), i7.wrapping_sub(1), 20);
    gfx.draw_string(str, i6, i7.wrapping_add(1), 20);
    gfx.draw_string(str, i6, i7, 20);
    gfx.draw_string(str, i6, i7.wrapping_sub(1), 20);
    gfx.set_color(color2);
    gfx.draw_string(str, i6.wrapping_add(1), i7, 20);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;
    use gothic_me::{Font, Image};

    fn text_game(flags: i16, width: i16, height: i16) -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
        g.canvas.font_metrics = vec![10 << 16; 3];
        g.canvas.scroll_region_table[0] = 0;
        g.canvas.scroll_region_table[1] = 0;
        g.canvas.scroll_region_table[2] = width;
        g.canvas.scroll_region_table[3] = height;
        g.canvas.scroll_region_table[4] = flags;
        g.canvas.scroll_region_table[5] = 1;
        g
    }

    #[test]
    fn vertical_marquee_clamps_both_ends_and_stamps_direction() {
        let mut g = text_game(1 | 16 | 64, 64, 10);
        let lines = ["A".to_string(), "B".to_string()];
        let mut image = Image::create_mutable(64, 32);

        // A non-zero vertical step keeps retail's single-line-width reset from
        // clearing the shared offset before the vertical extent is evaluated.
        g.canvas.font_offset_table[1] = -1;
        g.canvas.font_offset_table[2] = -20;
        {
            let mut gfx = Graphics::new(&mut image);
            draw_text_lines(&mut g, &mut gfx, &lines, 0, 0);
        }
        assert_eq!(g.canvas.font_offset_table[2], -10);
        assert_eq!(g.canvas.marquee_direction[0], 1);

        g.canvas.font_offset_table[2] = 3;
        {
            let mut gfx = Graphics::new(&mut image);
            draw_text_lines(&mut g, &mut gfx, &lines, 0, 0);
        }
        assert_eq!(g.canvas.font_offset_table[2], 0);
        assert_eq!(g.canvas.marquee_direction[0], 2);
    }

    #[test]
    fn horizontal_marquee_advances_the_short_offset_after_drawing() {
        let mut g = text_game(1 | 16, 4, 16);
        g.canvas.font_offset_table[0] = -1;
        g.canvas.font_offset_table[2] = 0;
        let lines = ["LONG".to_string()];
        let mut image = Image::create_mutable(64, 32);
        {
            let mut gfx = Graphics::new(&mut image);
            draw_text_lines(&mut g, &mut gfx, &lines, 0, 0);
        }
        assert_eq!(g.canvas.font_offset_table[2], -1);
    }
}
