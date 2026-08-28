//! `javax.microedition.lcdui.Font` — the MIDP system-font **metrics** API.
//!
//! The official game builds three fonts in `HG.a()` and uses them for layout
//! and chrome: it queries `getHeight`, `stringWidth`, `charWidth`, and
//! `charsWidth`, and passes them to `Graphics.setFont`. The game's text is
//! drawn with `Graphics.drawString` over these system fonts; their device-ROM
//! glyph bitmaps are unrecoverable, so `Font` is a **metrics** surface here and
//! [`crate::font_glyphs`] supplies a substitute glyph face for `drawString`. Its
//! per-glyph advance is exactly this model's `charWidth`, so rendered glyphs and
//! layout metrics stay consistent (see `docs/DEVICE_RUNTIME.md`).
//!
//! ## What the game actually calls (baseline `handygames_en_v10`)
//! - `Font.getDefaultFont()` and `Font.getFont(face, style, size)` — `HG.a()`
//!   fills a `Font[3]` from a `"f"` resource, selecting `face ∈ {0, 32, 64}`,
//!   `style` as a `BOLD|ITALIC|UNDERLINED` bitmask, and `size ∈ {0, 8, 16}`.
//! - `font.stringWidth(String)`, `font.charWidth(char)`,
//!   `font.charsWidth(char[], offset, length)`, `font.getHeight()`.
//!
//! ## Typed constants (R10)
//! Face and size are closed sets; style is a closed bitmask. Every constructor
//! rejects a value outside the Nokia/MIDP vocabulary rather than silently
//! substituting a default — a misread font descriptor can never be quietly
//! misinterpreted.
//!
//! ## Metric model (documented placeholder)
//! The MIDP contract fixes the *relationships* between metrics — `stringWidth`
//! equals the sum of the component `charWidth`s, `getBaselinePosition()` is
//! within `getHeight()` — but the exact pixel advances are **device-specific**
//! and are not recoverable from the bytecode. The substitute glyph face renders
//! at exactly this model's advance, so the pixel values stay internally
//! consistent with rendered text even though they are not the device's exact
//! advances. This module therefore models a fixed per-`size` advance (a
//! monospace metric): it satisfies the additivity contract exactly and is fully
//! deterministic. If pixel-exact `Font`-drawn chrome ever needs validating, pin
//! the advance/height/baseline table against the FreeJ2ME-Plus reference (the
//! same way DirectGraphics blit semantics are pinned) — see DEVICE_RUNTIME.md.

use gothic_jvm::JavaError;

// --- MIDP/Nokia Font constants -------------------------------------------------

/// `Font.FACE_SYSTEM`.
pub const FACE_SYSTEM: i32 = 0;
/// `Font.FACE_MONOSPACE`.
pub const FACE_MONOSPACE: i32 = 32;
/// `Font.FACE_PROPORTIONAL`.
pub const FACE_PROPORTIONAL: i32 = 64;

/// `Font.STYLE_PLAIN`.
pub const STYLE_PLAIN: i32 = 0;
/// `Font.STYLE_BOLD`.
pub const STYLE_BOLD: i32 = 1;
/// `Font.STYLE_ITALIC`.
pub const STYLE_ITALIC: i32 = 2;
/// `Font.STYLE_UNDERLINED`.
pub const STYLE_UNDERLINED: i32 = 4;
/// The union of the legal style bits.
const STYLE_MASK: i32 = STYLE_BOLD | STYLE_ITALIC | STYLE_UNDERLINED;

/// `Font.SIZE_SMALL`.
pub const SIZE_SMALL: i32 = 8;
/// `Font.SIZE_MEDIUM`.
pub const SIZE_MEDIUM: i32 = 0;
/// `Font.SIZE_LARGE`.
pub const SIZE_LARGE: i32 = 16;

/// A font face — a closed set (R10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    System,
    Monospace,
    Proportional,
}

impl Face {
    /// Resolve the raw `FACE_*` constant, rejecting unknown values.
    pub fn from_raw(value: i32) -> Result<Self, JavaError> {
        match value {
            FACE_SYSTEM => Ok(Self::System),
            FACE_MONOSPACE => Ok(Self::Monospace),
            FACE_PROPORTIONAL => Ok(Self::Proportional),
            _ => Err(JavaError::IllegalArgument("unknown Font face")),
        }
    }

    /// The raw `FACE_*` constant `getFace()` returns.
    pub fn to_raw(self) -> i32 {
        match self {
            Self::System => FACE_SYSTEM,
            Self::Monospace => FACE_MONOSPACE,
            Self::Proportional => FACE_PROPORTIONAL,
        }
    }
}

/// A font size — a closed set (R10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    /// Resolve the raw `SIZE_*` constant, rejecting unknown values.
    pub fn from_raw(value: i32) -> Result<Self, JavaError> {
        match value {
            SIZE_SMALL => Ok(Self::Small),
            SIZE_MEDIUM => Ok(Self::Medium),
            SIZE_LARGE => Ok(Self::Large),
            _ => Err(JavaError::IllegalArgument("unknown Font size")),
        }
    }

    /// The raw `SIZE_*` constant `getSize()` returns.
    pub fn to_raw(self) -> i32 {
        match self {
            Self::Small => SIZE_SMALL,
            Self::Medium => SIZE_MEDIUM,
            Self::Large => SIZE_LARGE,
        }
    }
}

/// A font style — a closed bitmask of `BOLD|ITALIC|UNDERLINED` (R10). The game
/// builds it by OR-ing the bits (`HG.a()`: `n4 = 1; n4 |= 2; n4 |= 4`), so this
/// is a validated bitfield rather than an enum of pure values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style(i32);

impl Style {
    /// `STYLE_PLAIN`.
    pub const PLAIN: Style = Style(STYLE_PLAIN);

    /// Resolve a raw style bitmask, rejecting any bit outside
    /// `BOLD|ITALIC|UNDERLINED`.
    pub fn from_raw(value: i32) -> Result<Self, JavaError> {
        if value & !STYLE_MASK != 0 {
            return Err(JavaError::IllegalArgument("unknown Font style bit"));
        }
        Ok(Style(value))
    }

    /// The raw style bitmask `getStyle()` returns.
    pub fn to_raw(self) -> i32 {
        self.0
    }

    pub fn is_bold(self) -> bool {
        self.0 & STYLE_BOLD != 0
    }
    pub fn is_italic(self) -> bool {
        self.0 & STYLE_ITALIC != 0
    }
    pub fn is_underlined(self) -> bool {
        self.0 & STYLE_UNDERLINED != 0
    }
}

/// A `javax.microedition.lcdui.Font`. Immutable and cheap (`Copy`), matching
/// MIDP where `getFont` hands back shared, immutable font instances. The game
/// stores three of these in `HG`'s `Font[]` (R10: a value, no arena needed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Font {
    face: Face,
    style: Style,
    size: Size,
}

impl Font {
    /// `Font.getDefaultFont()` — `FACE_SYSTEM`, `STYLE_PLAIN`, `SIZE_MEDIUM`.
    pub fn get_default_font() -> Font {
        Font {
            face: Face::System,
            style: Style::PLAIN,
            size: Size::Medium,
        }
    }

    /// `Font.getFont(int face, int style, int size)` — validates each argument
    /// against the closed vocabulary (R10) and returns the matching font.
    pub fn get_font(face: i32, style: i32, size: i32) -> Result<Font, JavaError> {
        Ok(Font {
            face: Face::from_raw(face)?,
            style: Style::from_raw(style)?,
            size: Size::from_raw(size)?,
        })
    }

    /// Construct directly from typed parts (host/test convenience).
    pub fn new(face: Face, style: Style, size: Size) -> Font {
        Font { face, style, size }
    }

    pub fn face(self) -> Face {
        self.face
    }
    pub fn style(self) -> Style {
        self.style
    }
    pub fn size(self) -> Size {
        self.size
    }

    /// `getFace()` — the raw constant the game compares against.
    pub fn get_face(self) -> i32 {
        self.face.to_raw()
    }
    /// `getStyle()`.
    pub fn get_style(self) -> i32 {
        self.style.to_raw()
    }
    /// `getSize()`.
    pub fn get_size(self) -> i32 {
        self.size.to_raw()
    }

    // --- metrics ---------------------------------------------------------------

    /// The fixed per-character advance for this font's size (the documented
    /// monospace metric — see the module docs).
    fn advance(self) -> i32 {
        match self.size {
            Size::Small => 5,
            Size::Medium => 6,
            Size::Large => 8,
        }
    }

    /// `getHeight()` — the total line height (ascent + descent + leading).
    pub fn get_height(self) -> i32 {
        match self.size {
            Size::Small => 12,
            Size::Medium => 15,
            Size::Large => 18,
        }
    }

    /// `getBaselinePosition()` — the distance from the top of the text to the
    /// baseline (the ascent). Always within `getHeight()`.
    pub fn get_baseline_position(self) -> i32 {
        match self.size {
            Size::Small => 10,
            Size::Medium => 12,
            Size::Large => 15,
        }
    }

    /// `charWidth(char)` — the advance of a single character. (The monospace
    /// model makes this independent of the character; see the module docs.)
    pub fn char_width(self, _ch: char) -> i32 {
        self.advance()
    }

    /// `stringWidth(String)` — the sum of the component `charWidth`s, as the
    /// MIDP contract requires. Widths are counted per Java `char` (UTF-16 code
    /// unit); the game's text is Latin/BMP, so `chars().count()` matches.
    pub fn string_width(self, s: &str) -> i32 {
        self.advance().wrapping_mul(s.chars().count() as i32)
    }

    /// `charsWidth(char[] data, int offset, int length)` — the width of the
    /// `length` characters starting at `offset`. Reproduces Java's
    /// `ArrayIndexOutOfBoundsException` for an out-of-range window (the game
    /// passes `(0, s.length())`, always in range).
    pub fn chars_width(self, data: &[char], offset: i32, length: i32) -> Result<i32, JavaError> {
        let len = data.len() as i32;
        if offset < 0 || length < 0 || offset.wrapping_add(length) > len {
            // Java throws ArrayIndexOutOfBoundsException; the reported index is
            // the first out-of-bounds access.
            let bad = if offset < 0 {
                offset
            } else {
                offset.wrapping_add(length)
            };
            return Err(JavaError::ArrayIndexOutOfBounds {
                index: bad,
                length: len,
            });
        }
        Ok(self.advance().wrapping_mul(length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_font_is_system_plain_medium() {
        let f = Font::get_default_font();
        assert_eq!(f.get_face(), FACE_SYSTEM);
        assert_eq!(f.get_style(), STYLE_PLAIN);
        assert_eq!(f.get_size(), SIZE_MEDIUM);
    }

    #[test]
    fn get_font_resolves_the_games_descriptors() {
        // HG.a() reaches these: proportional/large bold+italic+underlined.
        let f = Font::get_font(
            FACE_PROPORTIONAL,
            STYLE_BOLD | STYLE_ITALIC | STYLE_UNDERLINED,
            SIZE_LARGE,
        )
        .unwrap();
        assert_eq!(f.get_face(), FACE_PROPORTIONAL);
        assert!(f.style().is_bold() && f.style().is_italic() && f.style().is_underlined());
        assert_eq!(f.get_size(), SIZE_LARGE);
        // And a plain monospace small font.
        let g = Font::get_font(FACE_MONOSPACE, STYLE_PLAIN, SIZE_SMALL).unwrap();
        assert_eq!(g.get_face(), FACE_MONOSPACE);
        assert_eq!(g.get_size(), SIZE_SMALL);
    }

    #[test]
    fn get_font_rejects_unknown_constants() {
        // Perturbation controls (R3): each bad component is rejected, not
        // silently defaulted.
        assert!(Font::get_font(1, STYLE_PLAIN, SIZE_MEDIUM).is_err()); // bad face
        assert!(Font::get_font(FACE_SYSTEM, 8, SIZE_MEDIUM).is_err()); // bad style bit
        assert!(Font::get_font(FACE_SYSTEM, STYLE_PLAIN, 7).is_err()); // bad size
                                                                       // A face value that resolves must not leak into style/size slots.
        assert!(Font::get_font(FACE_SYSTEM, STYLE_PLAIN, FACE_MONOSPACE).is_err());
    }

    #[test]
    fn string_width_is_the_sum_of_char_widths() {
        let f = Font::get_font(FACE_PROPORTIONAL, STYLE_PLAIN, SIZE_MEDIUM).unwrap();
        let s = "Gothic";
        let summed: i32 = s.chars().map(|c| f.char_width(c)).sum();
        assert_eq!(f.string_width(s), summed);
        assert_eq!(f.string_width(s), 6 * 6); // medium advance 6, 6 chars
        assert_eq!(f.string_width(""), 0);
    }

    #[test]
    fn metrics_scale_with_size_and_baseline_is_within_height() {
        for size in [SIZE_SMALL, SIZE_MEDIUM, SIZE_LARGE] {
            let f = Font::get_font(FACE_SYSTEM, STYLE_PLAIN, size).unwrap();
            assert!(f.get_height() > 0);
            assert!(f.get_baseline_position() > 0);
            assert!(f.get_baseline_position() < f.get_height());
        }
        // Larger size => taller and wider (a perturbation of the table breaks
        // this ordering).
        let small = Font::get_font(FACE_SYSTEM, STYLE_PLAIN, SIZE_SMALL).unwrap();
        let large = Font::get_font(FACE_SYSTEM, STYLE_PLAIN, SIZE_LARGE).unwrap();
        assert!(large.get_height() > small.get_height());
        assert!(large.char_width('x') > small.char_width('x'));
    }

    #[test]
    fn chars_width_matches_string_width_and_checks_bounds() {
        let f = Font::get_font(FACE_MONOSPACE, STYLE_PLAIN, SIZE_SMALL).unwrap();
        let data: Vec<char> = "abcdef".chars().collect();
        assert_eq!(
            f.chars_width(&data, 0, 6).unwrap(),
            f.string_width("abcdef")
        );
        assert_eq!(f.chars_width(&data, 2, 3).unwrap(), f.string_width("cde"));
        // Out-of-range windows raise, matching Java's AIOOBE (R3 can-fail).
        assert!(f.chars_width(&data, 0, 7).is_err());
        assert!(f.chars_width(&data, -1, 2).is_err());
        assert!(f.chars_width(&data, 5, 3).is_err());
    }
}
