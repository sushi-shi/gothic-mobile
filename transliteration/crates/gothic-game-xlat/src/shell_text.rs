//! `HG` (GameShell) — the TEXT-LAYOUT helpers the `c` text draw depends on:
//!
//! - [`word_wrap`] (`HG.a:(Ljava/lang/String;Ljavax/microedition/lcdui/Font;II)
//!   [Ljava/lang/String;`, jadx `HG.java:154`) — the greedy multi-line
//!   line-breaker: split a string into the lines that fit a pixel width, breaking
//!   at the separator set `{'\n',' ',',','?','-',':',';','/','.','!'}` (and
//!   hard-breaking a token wider than the whole line). This is the arm
//!   [`crate::text::draw_text_line`] takes for a word-wrapped region (flag `& 32`).
//! - [`build_font_metrics`] (`HG.d:()V`, jadx `HG.java:415`) — measures the packed
//!   per-font `font_metrics` (`c.f: [I`) by rendering the probe `"(Fg)"` with each
//!   of the three fonts and scanning the painted pixels for the glyph bounding box.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `HG` (jadx/cfr `HG.java`, lines 154 / 415).
//!
//! ## UTF-16 proxy
//! Java `String` is UTF-16 and `word_wrap` indexes/substrings/`trim`s by code unit.
//! The game's decoded `.lng` text is BMP (Latin/Cyrillic, no surrogates), so a
//! `Vec<char>` (one Unicode scalar per UTF-16 unit) is a faithful proxy: `length`,
//! `indexOf`, `substring`, and `charAt` all agree with Java's per-`char` semantics.

use gothic_jvm::{java_div, JavaError};

use gothic_me::font::{
    FACE_MONOSPACE, FACE_PROPORTIONAL, FACE_SYSTEM, SIZE_LARGE, SIZE_MEDIUM, SIZE_SMALL,
    STYLE_BOLD, STYLE_ITALIC, STYLE_PLAIN, STYLE_UNDERLINED,
};
use gothic_me::graphics::Graphics;
use gothic_me::Font;
use gothic_me::Image;

use crate::game::Game;
use crate::shell_resource::open_resource_stream;

/// `HG.a: [C` — the word-break separator characters (`HG.java:49`), in order.
/// `word_wrap` cuts the string at the earliest occurrence of any of these.
const SEPARATORS: [char; 10] = ['\n', ' ', ',', '?', '-', ':', ';', '/', '.', '!'];

/// `HG.a:()[Ljavax/microedition/lcdui/Font;` — `load_fonts`.
///
/// Start with three default device fonts, then decode the optional bare `"f"`
/// resource as a signed-short record count followed by one signed-short flag
/// word per slot. Retail catches every exception around the resource/decode
/// loop, so a missing, short, invalid, or overlong descriptor retains the
/// defaults and any earlier successfully decoded slots.
#[allow(clippy::identity_op)] // Keep retail's uniform `(flags >> bit) & 1` decoder shape.
pub fn load_fonts(g: &Game) -> Vec<Option<Font>> {
    let mut fonts = vec![Some(Font::get_default_font()); 3];
    let _ = (|| -> Result<(), JavaError> {
        let mut input = open_resource_stream(g, "f")?;
        let count = input.read_short()? as i32;
        let mut i = 0i32;
        while i < count {
            let flags = input.read_short()? as i32;
            let mut face = FACE_SYSTEM;
            let mut size = SIZE_MEDIUM;
            let mut style = STYLE_PLAIN;
            if ((flags >> 0) & 1) == 1 {
                face = FACE_MONOSPACE;
            } else if ((flags >> 2) & 1) == 1 {
                face = FACE_PROPORTIONAL;
            }
            if ((flags >> 4) & 1) == 1 {
                size = SIZE_SMALL;
            } else if ((flags >> 5) & 1) == 1 {
                size = SIZE_LARGE;
            }
            if ((flags >> 6) & 1) == 1 {
                style = STYLE_BOLD;
            }
            if ((flags >> 7) & 1) == 1 {
                style |= STYLE_ITALIC;
            }
            if ((flags >> 8) & 1) == 1 {
                style |= STYLE_UNDERLINED;
            }
            let font = Font::get_font(face, style, size)?;
            let Some(slot) = fonts.get_mut(i as usize) else {
                return Err(JavaError::ArrayIndexOutOfBounds {
                    index: i,
                    length: 3,
                });
            };
            *slot = Some(font);
            i = i.wrapping_add(1);
        }
        Ok(())
    })();
    fonts
}

// --- Java String helpers over a `Vec<char>` (UTF-16-unit proxy) ---------------

/// `String.length()` widened to `i32`.
#[inline]
fn jlen(s: &[char]) -> i32 {
    s.len() as i32
}

/// `String.indexOf(int ch)` — the index of the first `ch`, or `-1`.
#[inline]
fn index_of(s: &[char], ch: char) -> i32 {
    match s.iter().position(|&c| c == ch) {
        Some(i) => i as i32,
        None => -1,
    }
}

/// `String.substring(begin, end)` — `[begin, end)`.
#[inline]
fn substr(s: &[char], begin: i32, end: i32) -> Vec<char> {
    s[begin as usize..end as usize].to_vec()
}

/// `String.trim()` — strip leading/trailing chars with code `<= ' '` (0x20), the
/// exact Java rule (NOT Unicode `White_Space`).
fn jtrim(s: &[char]) -> Vec<char> {
    let mut start = 0usize;
    let mut end = s.len();
    while start < end && (s[start] as u32) <= 0x20 {
        start += 1;
    }
    while end > start && (s[end - 1] as u32) <= 0x20 {
        end -= 1;
    }
    s[start..end].to_vec()
}

/// `String.charAt(i)`.
#[inline]
fn char_at(s: &[char], i: i32) -> char {
    s[i as usize]
}

/// `HG.a:(Ljava/lang/String;Ljavax/microedition/lcdui/Font;II)[Ljava/lang/String;`
/// (jadx `HG.java:154`) — the greedy word-wrap. Break `string` into the lines that
/// fit width `n` pixels with `font`'s metrics, cutting at [`SEPARATORS`] and
/// hard-breaking an over-wide token. `n2 > 0` reserves an `n2`-space indent prefix
/// (never used by the region draw, which passes `0`). Returns the wrapped lines.
///
/// R8: the greedy break math is transliterated exactly (widen-before-arithmetic
/// via `wrapping_*`; `charsWidth`/`charWidth` measured on the substitute face).
pub fn word_wrap(string_in: &str, font: Font, n_in: i32, n2: i32) -> Vec<String> {
    // Java locals (CFR names): n3 (final-loop index), n4 (line width), n5 (found
    // separator idx), n6 (cut point), n7 (newline count), n8 (token width),
    // n9 (trailing-space adjust); string2 = current line, string3 = current token,
    // string4 = accumulated output. `string` = the shrinking remainder.
    let mut string: Vec<char> = string_in.chars().collect();
    let mut n = n_in;
    let mut n4 = 0i32;
    let mut n5;
    let mut n6;
    let mut n7 = 0i32;
    let mut n8;
    let mut string2: Vec<char> = Vec::new();
    let mut string3: Vec<char>;
    let mut string4: Vec<char> = Vec::new();
    let mut n9;
    if n2 > 0 {
        n = n.wrapping_sub(n2.wrapping_mul(font.char_width(' ')));
    }
    while jlen(&string) > 0 {
        let mut n10;
        n6 = jlen(&string);
        n10 = 0;
        while n10 < SEPARATORS.len() as i32 {
            n5 = index_of(&string, SEPARATORS[n10 as usize]);
            if !(n5 >= n6 || n5 == -1) {
                n6 = n5;
            }
            n10 += 1;
        }
        if n6 == jlen(&string) {
            string3 = substr(&string, 0, n6);
            string = Vec::new();
        } else {
            string3 = substr(&string, 0, n6.wrapping_add(1));
            string = substr(&string, n6.wrapping_add(1), jlen(&string));
        }
        n8 = if jlen(&string3) <= 1 {
            font.chars_width(&string3, 0, jlen(&string3)).unwrap()
        } else {
            let t = jtrim(&string3);
            font.chars_width(&t, 0, jlen(&t)).unwrap()
        };
        n9 = 0;
        if jlen(&jtrim(&string3)) != jlen(&string3) {
            n9 = font.char_width(' ');
        }
        if n4.wrapping_add(n8) < n && index_of(&string2, '\n') == -1 {
            string2.extend_from_slice(&string3);
            n4 = n4.wrapping_add(n8.wrapping_add(n9));
        } else {
            n10 = 0;
            if n8 > n {
                while n10 < jlen(&string3) {
                    if n4.wrapping_add(font.char_width(char_at(&string3, n10))) < n {
                        n4 = n4.wrapping_add(font.char_width(char_at(&string3, n10)));
                        n10 += 1;
                        continue;
                    }
                    if n10 > 1 {
                        let head = substr(&string3, 0, n10.wrapping_sub(1));
                        string2.extend_from_slice(&head);
                        string3 = substr(&string3, n10.wrapping_sub(1), jlen(&string3));
                        let t = jtrim(&string3);
                        n8 = font.chars_width(&t, 0, jlen(&t)).unwrap();
                    }
                    if n8 < n {
                        if index_of(&string2, '\n') == 0 {
                            n7 = n7.wrapping_add(1);
                        }
                        string4.extend_from_slice(&string2);
                        if index_of(&string2, '\n') == -1 || index_of(&string2, '\n') == 0 {
                            string4.push('\n');
                        }
                        string2 = string3.clone();
                        n4 = n8.wrapping_add(n9);
                        n7 = n7.wrapping_add(1);
                        break;
                    }
                    if index_of(&string2, '\n') == 0 {
                        n7 = n7.wrapping_add(1);
                    }
                    string4.extend_from_slice(&string2);
                    if index_of(&string2, '\n') == -1 || index_of(&string2, '\n') == 0 {
                        string4.push('\n');
                    }
                    string2 = Vec::new();
                    n7 = n7.wrapping_add(1);
                    n4 = 0;
                    n10 = 0;
                }
            } else {
                if jlen(&string2) > 0 {
                    if index_of(&string2, '\n') == -1 && index_of(&string3, '\n') != 0 {
                        string2.push('\n');
                    }
                    string4.extend_from_slice(&string2);
                    if index_of(&string3, '\n') != 0
                        || index_of(&string, '\n') == 0 && index_of(&string3, '\n') == 0
                        || index_of(&string2, '\n') != -1
                    {
                        if index_of(&string3, '\n') != -1 && index_of(&string2, '\n') == -1 {
                            n7 = n7.wrapping_sub(1);
                        }
                        n7 = n7.wrapping_add(1);
                    }
                }
                string2 = string3.clone();
                n4 = n8.wrapping_add(n9);
            }
        }
        if jlen(&string) != 0 || jlen(&string3) <= 0 {
            continue;
        }
        string4.extend_from_slice(&string2);
    }
    // Assemble the output array. Java `new String[n7 + 1]` (n7 >= 0). Unwritten
    // slots stay "" here (Java leaves them null; the region draw fills every real
    // slot, so this is unobservable and avoids a null deref).
    let mut string_array: Vec<String> = vec![String::new(); (n7.wrapping_add(1)) as usize];
    let mut prefix: Vec<char> = Vec::new();
    if n2 > 0 {
        let mut n3 = 0;
        while n3 < n2 {
            prefix.push(' ');
            n3 += 1;
        }
    }
    let mut n5b = 0i32;
    let mut n3 = 0i32;
    while n5b != -1 && n7.wrapping_add(1) != n3 {
        n5b = index_of(&string4, '\n');
        let string2v = if n5b == -1 {
            substr(&string4, 0, jlen(&string4))
        } else {
            substr(&string4, 0, n5b)
        };
        let mut entry = jtrim(&string2v);
        if n2 > 0 {
            let mut pref = prefix.clone();
            pref.extend_from_slice(&entry);
            entry = pref;
        }
        string_array[n3 as usize] = entry.iter().collect();
        if n5b >= jlen(&string4) || n5b == -1 {
            string4 = Vec::new();
            break;
        }
        string4 = substr(&string4, n5b.wrapping_add(1), jlen(&string4));
        n3 = n3.wrapping_add(1);
    }
    if n7 > 0 && jlen(&string4) > 0 {
        let tail: Vec<char> = if n2 > 0 {
            let mut pref = prefix.clone();
            pref.extend_from_slice(&string4);
            pref
        } else {
            string4.clone()
        };
        string_array[n3 as usize] = tail.iter().collect();
    }
    string_array
}

/// `HG.d:()V` (jadx `HG.java:415`) — the font-metrics builder. Allocate
/// `font_metrics` (`c.f = new int[3]`) and, for each of the three fonts
/// (`c.a[0..3]`), measure how the substitute face renders the probe `"(Fg)"`:
/// render it at pen `(7, 7)` (anchor `TOP|LEFT`) over the background colour
/// `F[0]` in text colour `F[3]`, scan every pixel for the ink bounding box, and
/// pack `[x_off, y_off, line_height]` into `font_metrics[i]`'s bytes 0/1/2.
///
/// R8: the pen offsets and the vertical-centre padding are transliterated exactly
/// (`(byte)` truncation preserved). Because [`Graphics::draw_string`] and this
/// builder share the substitute glyph face, the measured offsets make the region
/// text draw self-consistent (the glyphs land where the metrics say — the
/// TOP-anchored `draw_string` plus the measured y-offset vertically centre the
/// ink in the line).
pub fn build_font_metrics(g: &mut Game) {
    g.canvas.font_metrics = vec![0i32; 3];
    let font0 = g.canvas.fonts[0].expect("fonts[0] populated (HG.m2a / injected)");
    let n = font0.get_height().wrapping_add(14);
    let n2 = font0.string_width("(Fg)").wrapping_add(14);
    // int[] nArray = new int[n * n2]; Image image = createImage(n2, n);
    let mut image = Image::create_mutable(n2, n);
    let f0 = g.canvas.color_palette[0];
    let f3 = g.canvas.color_palette[3];
    let mut n3 = 0i32;
    while n3 < 3 {
        let font = g.canvas.fonts[n3 as usize].expect("fonts[i] populated (HG.m2a / injected)");
        {
            let mut gfx = Graphics::new(&mut image);
            gfx.set_color(f0);
            gfx.fill_rect(0, 0, n2, n);
            gfx.set_font(font);
            gfx.set_color(f3);
            gfx.draw_string("(Fg)", 7, 7, 20); // TOP|LEFT
        }
        // image.getRGB(nArray, 0, n2, 0, 0, n2, n) — the whole n2×n frame, row-major.
        let n_array: Vec<i32> = image.pixels().iter().map(|&p| p as i32).collect();
        let mut n7 = -1i32; // min ink column (x)
        let mut n8 = -1i32; // min ink row (y)
        let mut n9 = -1i32; // max ink row (y)
        let n10 = n_array[0] & 0xFFFFFF; // background reference (top-left)
        let mut n6 = 1i32;
        while n6 < n_array.len() as i32 {
            let n5 = java_div(n6, n2).unwrap(); // row
            let n4 = n6 - n2.wrapping_mul(n5); // col (n6 % n2)
            if (n_array[n6 as usize] & 0xFFFFFF) != n10 {
                if n4 < n7 || n7 == -1 {
                    n7 = n4;
                }
                if n5 < n8 || n8 == -1 {
                    n8 = n5;
                }
                if !(n5 <= n9 && n9 != -1) {
                    n9 = n5;
                }
            }
            n6 += 1;
        }
        let mut n6h = n9.wrapping_sub(n8); // ink height
        let mut n5pad = 0i32;
        if n6h < font.get_height() {
            n5pad = java_div(font.get_height().wrapping_sub(n6h), 2).unwrap();
            n6h = n6h.wrapping_add(n5pad.wrapping_mul(2));
        }
        let n4x = 7i32.wrapping_sub(n7); // x pen offset
        let n11 = 7i32.wrapping_sub(n8).wrapping_add(n5pad); // y pen offset
                                                             // Pack into font_metrics[n3] bytes 0/1/2 (CFR: masked writes into a 0 word).
        let idx = n3 as usize;
        let mut v = g.canvas.font_metrics[idx];
        v = (v & (0xFFFFFF00u32 as i32)) | ((n4x as i8 as i32) & 0xFF);
        v = (v & (0xFFFF00FFu32 as i32)) | (((n11 as i8 as i32) << 8) & 0xFF00);
        v = (v & (0xFF00FFFFu32 as i32)) | (((n6h as i8 as i32) << 16) & 0xFF0000);
        g.canvas.font_metrics[idx] = v;
        n3 += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gothic_jvm::ishr;
    use gothic_me::font::{FACE_MONOSPACE, SIZE_MEDIUM, SIZE_SMALL, STYLE_PLAIN};

    fn medium() -> Font {
        Font::get_font(FACE_MONOSPACE, STYLE_PLAIN, SIZE_MEDIUM).unwrap()
    }

    #[test]
    fn load_fonts_decodes_face_size_and_style_flags() {
        let mut g = Game::default();
        g.shell.resources.insert(
            "f".to_string(),
            vec![
                0,
                3, // record count
                0,
                0x51, // monospace + small + bold
                1,
                0xA4u8 as i8, // proportional + large + italic + underlined
                0,
                0, // system + medium + plain
            ],
        );

        let fonts = load_fonts(&g);
        let f0 = fonts[0].unwrap();
        assert_eq!(f0.get_face(), FACE_MONOSPACE);
        assert_eq!(f0.get_size(), SIZE_SMALL);
        assert_eq!(f0.get_style(), STYLE_BOLD);
        let f1 = fonts[1].unwrap();
        assert_eq!(f1.get_face(), FACE_PROPORTIONAL);
        assert_eq!(f1.get_size(), SIZE_LARGE);
        assert_eq!(f1.get_style(), STYLE_ITALIC | STYLE_UNDERLINED);
        let f2 = fonts[2].unwrap();
        assert_eq!(f2.get_face(), FACE_SYSTEM);
        assert_eq!(f2.get_size(), SIZE_MEDIUM);
        assert_eq!(f2.get_style(), STYLE_PLAIN);
    }

    #[test]
    fn load_fonts_keeps_defaults_and_partial_results_after_a_caught_failure() {
        let mut missing = Game::default();
        let defaults = load_fonts(&missing);
        assert_eq!(defaults, vec![Some(Font::get_default_font()); 3]);

        // Three records are promised, but only the first is present. Retail's
        // catch retains slot 0 and leaves the remaining defaults intact.
        missing
            .shell
            .resources
            .insert("f".to_string(), vec![0, 3, 0, 0x51]);
        let partial = load_fonts(&missing);
        assert_eq!(partial[0].unwrap().get_face(), FACE_MONOSPACE);
        assert_eq!(partial[0].unwrap().get_size(), SIZE_SMALL);
        assert_eq!(partial[1], Some(Font::get_default_font()));
        assert_eq!(partial[2], Some(Font::get_default_font()));
    }

    #[test]
    fn a_short_string_is_one_line() {
        // Fits comfortably (medium advance 6, "Hello" = 30px, width 200).
        let lines = word_wrap("Hello", medium(), 200, 0);
        assert_eq!(lines, vec!["Hello".to_string()]);
    }

    #[test]
    fn wraps_at_spaces_to_the_expected_lines() {
        // medium advance = 6. "New Game Continue" tokens: "New "(24)/"Game "(30)/
        // "Continue"(48). Width 60 fits "New Game " (54) but not +Continue → break.
        let f = medium();
        let lines = word_wrap("New Game Continue", f, 60, 0);
        assert_eq!(lines, vec!["New Game".to_string(), "Continue".to_string()]);
    }

    #[test]
    fn narrower_width_breaks_after_every_word() {
        // Width 48 fits one word per line ("Continue" = 48 is not > 48, so it is
        // its own line, not hard-broken; "New Game" = 48 is not < 48, so it breaks).
        let lines = word_wrap("New Game Continue", medium(), 48, 0);
        assert_eq!(
            lines,
            vec![
                "New".to_string(),
                "Game".to_string(),
                "Continue".to_string()
            ]
        );
    }

    #[test]
    fn a_token_wider_than_the_line_is_hard_broken() {
        // "Continue" = 48px; at width 40 it cannot fit on any line, so the greedy
        // loop hard-breaks it mid-word, preserving every character across the lines.
        let lines = word_wrap("Continue", medium(), 40, 0);
        assert!(lines.len() > 1, "an over-wide token must hard-break");
        assert_eq!(lines.concat(), "Continue", "hard-break drops no characters");
    }

    #[test]
    fn a_wrong_width_changes_the_break_r3() {
        // R3 perturbation: at a wide width the same text is ONE line; at a narrow
        // width it is not — the break math depends on the width argument.
        let f = medium();
        let wide = word_wrap("New Game Continue", f, 200, 0);
        let narrow = word_wrap("New Game Continue", f, 60, 0);
        assert_eq!(wide.len(), 1);
        assert!(narrow.len() > 1, "a narrow width must force a break");
    }

    #[test]
    fn an_explicit_newline_forces_a_break() {
        let lines = word_wrap("Yes\nNo", medium(), 200, 0);
        assert_eq!(lines, vec!["Yes".to_string(), "No".to_string()]);
    }

    #[test]
    fn build_font_metrics_measures_the_substitute_face() {
        use crate::game::Game;
        let mut g = Game::default();
        g.canvas.color_palette = vec![0x000000, 0, 0, 0xFFFFFF, 0, 0, 0, 0, 0];
        g.canvas.fonts = vec![Some(medium()); 3];
        build_font_metrics(&mut g);
        // The substitute "(Fg)" ink spans rows 0..=6 of a cell drawn TOP-anchored at
        // pen y=7, leftmost ink at pen x=7 → x_off 0, ink height 6 padded to the
        // line, y_off = the centre pad. Assert the packed shape is internally
        // consistent: x_off small, line-height positive, y_off within the height.
        let m = g.canvas.font_metrics[1];
        let x_off = (m & 0xFF) as i8 as i32;
        let y_off = ((ishr(m, 8) & 0xFF) as i8) as i32;
        let height = ((ishr(m, 16) & 0xFF) as i8) as i32;
        assert_eq!(x_off, 0, "leftmost ink sits at the pen x");
        assert!(height > 0, "line height measured");
        assert!(
            y_off >= 0 && y_off < height,
            "y offset centres within the line"
        );
    }

    #[test]
    fn build_font_metrics_pads_a_short_ink_to_the_line_height() {
        // A small font's ink is shorter than its line height, so the builder pads
        // (a perturbation of the pad would move y_off) — assert the height is at
        // least the ink extent and no more than the font height.
        use crate::game::Game;
        let mut g = Game::default();
        g.canvas.color_palette = vec![0x000000, 0, 0, 0xFFFFFF, 0, 0, 0, 0, 0];
        let small = Font::get_font(FACE_MONOSPACE, STYLE_PLAIN, SIZE_SMALL).unwrap();
        g.canvas.fonts = vec![Some(small); 3];
        build_font_metrics(&mut g);
        let m = g.canvas.font_metrics[0];
        let height = ((ishr(m, 16) & 0xFF) as i8) as i32;
        assert!(height >= 6 && height <= small.get_height());
    }
}
