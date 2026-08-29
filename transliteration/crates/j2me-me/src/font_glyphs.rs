//! A built-in 5×7 bitmap glyph face for `Graphics::drawString`.
//!
//! ## Why this exists (R11, the char→glyph map)
//! The game draws its text with `javax.microedition.lcdui.Graphics.drawString`
//! over the MIDP *system* font (`Font.getFont`). Those glyph bitmaps live in the
//! device ROM and are **unrecoverable** from the game's resources — so a faithful
//! `Font` models only the *metrics* (see [`crate::font`]), and `drawString` had
//! no pixels to paint. This module supplies a **substitute** monospace face so
//! text is legible: it is NOT a claim about the device's exact glyph pixels (the
//! same documented-placeholder discipline the metric VALUES already follow), it
//! is a deterministic, self-contained bitmap so a localized string renders as a
//! readable glyph run.
//!
//! ## The map (R10/R11 — refuse, don't guess)
//! [`glyph`] is the char→glyph lookup. Printable ASCII (`0x20..=0x7E`) maps to a
//! defined 5×7 cell; **every other code point returns `None`** — the caller
//! *skips* the blit (no pixel is drawn for an unmapped glyph) rather than
//! guessing a shape. Latin-1 / Cyrillic / accented code points the `.lng` text
//! can carry are therefore not painted this increment (a recorded text boundary),
//! never mis-rendered. The advance is still applied per char by the caller
//! (`Font::char_width`), so an unmapped glyph leaves its blank cell and the pen /
//! `stringWidth` stay consistent.
//!
//! ## Cell geometry
//! Each glyph is [`GLYPH_H`] rows of [`GLYPH_W`] columns; row 0 is the top, and
//! within a row bit 4 (`0b10000`) is the leftmost column. The 5-wide cell fits
//! the smallest font advance (SMALL = 5); larger sizes leave the extra columns as
//! inter-glyph gap. The face is drawn TOP-anchored (the top of the cell at the
//! `drawString` pen `y`), matching MIDP's `TOP` vertical anchor.

/// Glyph cell width in pixels (columns).
pub const GLYPH_W: i32 = 5;
/// Glyph cell height in pixels (rows).
pub const GLYPH_H: i32 = 7;

/// The 5×7 bitmap for printable ASCII, indexed by `code - 0x20` (`' '`..`'~'`).
/// Each entry is 7 rows; a set bit paints a foreground pixel (bit 4 = leftmost
/// column). Authored as a legible substitute face (see the module docs).
#[rustfmt::skip]
static ASCII_5X7: [[u8; 7]; 95] = [
    [0b00000,0b00000,0b00000,0b00000,0b00000,0b00000,0b00000], // 0x20 space
    [0b00100,0b00100,0b00100,0b00100,0b00100,0b00000,0b00100], // 0x21 !
    [0b01010,0b01010,0b01010,0b00000,0b00000,0b00000,0b00000], // 0x22 "
    [0b01010,0b01010,0b11111,0b01010,0b11111,0b01010,0b01010], // 0x23 #
    [0b00100,0b01111,0b10100,0b01110,0b00101,0b11110,0b00100], // 0x24 $
    [0b11001,0b11010,0b00010,0b00100,0b01000,0b01011,0b10011], // 0x25 %
    [0b01100,0b10010,0b10100,0b01000,0b10101,0b10010,0b01101], // 0x26 &
    [0b00100,0b00100,0b01000,0b00000,0b00000,0b00000,0b00000], // 0x27 '
    [0b00110,0b01000,0b10000,0b10000,0b10000,0b01000,0b00110], // 0x28 (
    [0b01100,0b00010,0b00001,0b00001,0b00001,0b00010,0b01100], // 0x29 )
    [0b00000,0b00100,0b10101,0b01110,0b10101,0b00100,0b00000], // 0x2A *
    [0b00000,0b00100,0b00100,0b11111,0b00100,0b00100,0b00000], // 0x2B +
    [0b00000,0b00000,0b00000,0b00000,0b01100,0b01100,0b01000], // 0x2C ,
    [0b00000,0b00000,0b00000,0b11111,0b00000,0b00000,0b00000], // 0x2D -
    [0b00000,0b00000,0b00000,0b00000,0b00000,0b01100,0b01100], // 0x2E .
    [0b00001,0b00001,0b00010,0b00100,0b01000,0b10000,0b10000], // 0x2F /
    [0b01110,0b10001,0b10011,0b10101,0b11001,0b10001,0b01110], // 0x30 0
    [0b00100,0b01100,0b00100,0b00100,0b00100,0b00100,0b01110], // 0x31 1
    [0b01110,0b10001,0b00001,0b00110,0b01000,0b10000,0b11111], // 0x32 2
    [0b11111,0b00010,0b00100,0b00010,0b00001,0b10001,0b01110], // 0x33 3
    [0b00010,0b00110,0b01010,0b10010,0b11111,0b00010,0b00010], // 0x34 4
    [0b11111,0b10000,0b11110,0b00001,0b00001,0b10001,0b01110], // 0x35 5
    [0b00110,0b01000,0b10000,0b11110,0b10001,0b10001,0b01110], // 0x36 6
    [0b11111,0b00001,0b00010,0b00100,0b01000,0b01000,0b01000], // 0x37 7
    [0b01110,0b10001,0b10001,0b01110,0b10001,0b10001,0b01110], // 0x38 8
    [0b01110,0b10001,0b10001,0b01111,0b00001,0b00010,0b01100], // 0x39 9
    [0b00000,0b01100,0b01100,0b00000,0b01100,0b01100,0b00000], // 0x3A :
    [0b00000,0b01100,0b01100,0b00000,0b01100,0b00100,0b01000], // 0x3B ;
    [0b00001,0b00010,0b00100,0b01000,0b00100,0b00010,0b00001], // 0x3C <
    [0b00000,0b00000,0b11111,0b00000,0b11111,0b00000,0b00000], // 0x3D =
    [0b10000,0b01000,0b00100,0b00010,0b00100,0b01000,0b10000], // 0x3E >
    [0b01110,0b10001,0b00001,0b00110,0b00100,0b00000,0b00100], // 0x3F ?
    [0b01110,0b10001,0b10111,0b10101,0b10111,0b10000,0b01110], // 0x40 @
    [0b01110,0b10001,0b10001,0b11111,0b10001,0b10001,0b10001], // 0x41 A
    [0b11110,0b10001,0b10001,0b11110,0b10001,0b10001,0b11110], // 0x42 B
    [0b01110,0b10001,0b10000,0b10000,0b10000,0b10001,0b01110], // 0x43 C
    [0b11110,0b10001,0b10001,0b10001,0b10001,0b10001,0b11110], // 0x44 D
    [0b11111,0b10000,0b10000,0b11110,0b10000,0b10000,0b11111], // 0x45 E
    [0b11111,0b10000,0b10000,0b11110,0b10000,0b10000,0b10000], // 0x46 F
    [0b01110,0b10001,0b10000,0b10111,0b10001,0b10001,0b01110], // 0x47 G
    [0b10001,0b10001,0b10001,0b11111,0b10001,0b10001,0b10001], // 0x48 H
    [0b01110,0b00100,0b00100,0b00100,0b00100,0b00100,0b01110], // 0x49 I
    [0b00111,0b00010,0b00010,0b00010,0b10010,0b10010,0b01100], // 0x4A J
    [0b10001,0b10010,0b10100,0b11000,0b10100,0b10010,0b10001], // 0x4B K
    [0b10000,0b10000,0b10000,0b10000,0b10000,0b10000,0b11111], // 0x4C L
    [0b10001,0b11011,0b10101,0b10101,0b10001,0b10001,0b10001], // 0x4D M
    [0b10001,0b10001,0b11001,0b10101,0b10011,0b10001,0b10001], // 0x4E N
    [0b01110,0b10001,0b10001,0b10001,0b10001,0b10001,0b01110], // 0x4F O
    [0b11110,0b10001,0b10001,0b11110,0b10000,0b10000,0b10000], // 0x50 P
    [0b01110,0b10001,0b10001,0b10001,0b10101,0b10010,0b01101], // 0x51 Q
    [0b11110,0b10001,0b10001,0b11110,0b10100,0b10010,0b10001], // 0x52 R
    [0b01111,0b10000,0b10000,0b01110,0b00001,0b00001,0b11110], // 0x53 S
    [0b11111,0b00100,0b00100,0b00100,0b00100,0b00100,0b00100], // 0x54 T
    [0b10001,0b10001,0b10001,0b10001,0b10001,0b10001,0b01110], // 0x55 U
    [0b10001,0b10001,0b10001,0b10001,0b10001,0b01010,0b00100], // 0x56 V
    [0b10001,0b10001,0b10001,0b10101,0b10101,0b10101,0b01010], // 0x57 W
    [0b10001,0b10001,0b01010,0b00100,0b01010,0b10001,0b10001], // 0x58 X
    [0b10001,0b10001,0b01010,0b00100,0b00100,0b00100,0b00100], // 0x59 Y
    [0b11111,0b00001,0b00010,0b00100,0b01000,0b10000,0b11111], // 0x5A Z
    [0b01110,0b01000,0b01000,0b01000,0b01000,0b01000,0b01110], // 0x5B [
    [0b10000,0b10000,0b01000,0b00100,0b00010,0b00001,0b00001], // 0x5C \
    [0b01110,0b00010,0b00010,0b00010,0b00010,0b00010,0b01110], // 0x5D ]
    [0b00100,0b01010,0b10001,0b00000,0b00000,0b00000,0b00000], // 0x5E ^
    [0b00000,0b00000,0b00000,0b00000,0b00000,0b00000,0b11111], // 0x5F _
    [0b01000,0b00100,0b00000,0b00000,0b00000,0b00000,0b00000], // 0x60 `
    [0b00000,0b00000,0b01110,0b00001,0b01111,0b10001,0b01111], // 0x61 a
    [0b10000,0b10000,0b11110,0b10001,0b10001,0b10001,0b11110], // 0x62 b
    [0b00000,0b00000,0b01110,0b10001,0b10000,0b10001,0b01110], // 0x63 c
    [0b00001,0b00001,0b01111,0b10001,0b10001,0b10001,0b01111], // 0x64 d
    [0b00000,0b00000,0b01110,0b10001,0b11111,0b10000,0b01110], // 0x65 e
    [0b00110,0b01001,0b01000,0b11100,0b01000,0b01000,0b01000], // 0x66 f
    [0b00000,0b01111,0b10001,0b10001,0b01111,0b00001,0b01110], // 0x67 g
    [0b10000,0b10000,0b11110,0b10001,0b10001,0b10001,0b10001], // 0x68 h
    [0b00100,0b00000,0b01100,0b00100,0b00100,0b00100,0b01110], // 0x69 i
    [0b00010,0b00000,0b00110,0b00010,0b00010,0b10010,0b01100], // 0x6A j
    [0b10000,0b10000,0b10010,0b10100,0b11000,0b10100,0b10010], // 0x6B k
    [0b01100,0b00100,0b00100,0b00100,0b00100,0b00100,0b01110], // 0x6C l
    [0b00000,0b00000,0b11010,0b10101,0b10101,0b10001,0b10001], // 0x6D m
    [0b00000,0b00000,0b11110,0b10001,0b10001,0b10001,0b10001], // 0x6E n
    [0b00000,0b00000,0b01110,0b10001,0b10001,0b10001,0b01110], // 0x6F o
    [0b00000,0b11110,0b10001,0b10001,0b11110,0b10000,0b10000], // 0x70 p
    [0b00000,0b01111,0b10001,0b10001,0b01111,0b00001,0b00001], // 0x71 q
    [0b00000,0b00000,0b10110,0b11001,0b10000,0b10000,0b10000], // 0x72 r
    [0b00000,0b00000,0b01111,0b10000,0b01110,0b00001,0b11110], // 0x73 s
    [0b01000,0b01000,0b11100,0b01000,0b01000,0b01001,0b00110], // 0x74 t
    [0b00000,0b00000,0b10001,0b10001,0b10001,0b10011,0b01101], // 0x75 u
    [0b00000,0b00000,0b10001,0b10001,0b10001,0b01010,0b00100], // 0x76 v
    [0b00000,0b00000,0b10001,0b10001,0b10101,0b10101,0b01010], // 0x77 w
    [0b00000,0b00000,0b10001,0b01010,0b00100,0b01010,0b10001], // 0x78 x
    [0b00000,0b10001,0b10001,0b10001,0b01111,0b00001,0b01110], // 0x79 y
    [0b00000,0b00000,0b11111,0b00010,0b00100,0b01000,0b11111], // 0x7A z
    [0b00110,0b00100,0b00100,0b01000,0b00100,0b00100,0b00110], // 0x7B {
    [0b00100,0b00100,0b00100,0b00100,0b00100,0b00100,0b00100], // 0x7C |
    [0b01100,0b00100,0b00100,0b00010,0b00100,0b00100,0b01100], // 0x7D }
    [0b00000,0b00000,0b01101,0b10110,0b00000,0b00000,0b00000], // 0x7E ~
];

/// The char→glyph map (R11). Returns the 5×7 cell for a printable-ASCII char, or
/// `None` for any other code point (the caller skips the blit — no guessed
/// pixels). `ch` is a Unicode scalar; only `0x20..=0x7E` are mapped.
#[inline]
pub fn glyph(ch: char) -> Option<&'static [u8; 7]> {
    let code = ch as u32;
    if (0x20..=0x7E).contains(&code) {
        Some(&ASCII_5X7[(code - 0x20) as usize])
    } else {
        None
    }
}

/// True if a foreground pixel is set at (`col`, `row`) of a glyph cell (bit 4 =
/// leftmost column). Out-of-range coordinates are background.
#[inline]
pub fn glyph_pixel(cell: &[u8; 7], col: i32, row: i32) -> bool {
    if !(0..GLYPH_H).contains(&row) || !(0..GLYPH_W).contains(&col) {
        return false;
    }
    let bit = (GLYPH_W - 1 - col) as u32; // col 0 -> bit 4
    (cell[row as usize] >> bit) & 1 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printable_ascii_is_mapped_and_others_are_refused() {
        // Every printable ASCII code maps to a cell.
        for code in 0x20u32..=0x7E {
            let ch = char::from_u32(code).unwrap();
            assert!(glyph(ch).is_some(), "0x{code:02X} should be mapped");
        }
        // Control chars, DEL, and non-ASCII code points are refused (R11 — skip,
        // never a guessed glyph).
        assert!(glyph('\n').is_none());
        assert!(glyph('\t').is_none());
        assert!(glyph('\u{7F}').is_none()); // DEL
        assert!(glyph('é').is_none()); // Latin-1 accent (a recorded text boundary)
        assert!(glyph('Ы').is_none()); // Cyrillic
    }

    #[test]
    fn space_is_mapped_but_blank_and_letters_have_ink() {
        // Space is a defined-but-empty cell.
        let sp = glyph(' ').unwrap();
        assert!((0..GLYPH_H).all(|r| (0..GLYPH_W).all(|c| !glyph_pixel(sp, c, r))));
        // A letter has foreground pixels.
        let a = glyph('A').unwrap();
        assert!((0..GLYPH_H).any(|r| (0..GLYPH_W).any(|c| glyph_pixel(a, c, r))));
    }
}
