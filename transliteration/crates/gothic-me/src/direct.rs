//! `com.nokia.mid.ui.DirectGraphics` — typed surface.
//!
//! The official game reaches DirectGraphics 36 times (via
//! `DirectUtils.getDirectGraphics`) for pixel-format blits and manipulated
//! (flipped/rotated) image draws. The pixel formats and manipulation constants
//! below are the Nokia API's fixed vocabulary and are modeled as explicit,
//! exhaustive enums that REJECT unknown values (rulebook R10) rather than
//! silently doing the wrong thing.
//!
//! The blit/manipulation *semantics* (exact row order, rounding, and
//! transform composition) are deliberately NOT implemented yet: they decide
//! sprite flips and must match the recovered runtime exactly. They are pinned
//! against the transliteration/oracle reference before implementation.

use gothic_jvm::JavaError;

/// Nokia pixel format constants passed to `drawPixels`/`getPixels`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// `TYPE_USHORT_4444_ARGB` (0x1000 | 4444 in the API; value 4444 here).
    Ushort4444Argb,
    /// `TYPE_USHORT_565_RGB`.
    Ushort565Rgb,
    /// `TYPE_INT_888_RGB`.
    Int888Rgb,
    /// `TYPE_INT_8888_ARGB`.
    Int8888Argb,
    /// `TYPE_BYTE_1_GRAY`.
    Byte1Gray,
}

impl PixelFormat {
    /// Resolve a raw Nokia format constant, rejecting unknown values so a
    /// misread format can never be silently misinterpreted.
    pub fn from_raw(value: i32) -> Result<Self, JavaError> {
        match value {
            4444 => Ok(Self::Ushort4444Argb),
            565 => Ok(Self::Ushort565Rgb),
            888 => Ok(Self::Int888Rgb),
            8888 => Ok(Self::Int8888Argb),
            1 => Ok(Self::Byte1Gray),
            _ => Err(JavaError::IllegalArgument(
                "unknown DirectGraphics pixel format",
            )),
        }
    }
}

/// Nokia image-manipulation constants for manipulated `drawImage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manipulation {
    None,
    FlipHorizontal,
    FlipVertical,
    Rotate90,
    Rotate180,
    Rotate270,
}

impl Manipulation {
    /// Resolve the raw manipulation bitfield the game passes. The Nokia
    /// constants are `FLIP_HORIZONTAL=0x2000`, `FLIP_VERTICAL=0x4000`,
    /// `ROTATE_90/180/270`. Combinations exist; until the transliteration pins
    /// exactly which combinations the game uses, only the pure values resolve
    /// and everything else is rejected (never silently treated as `None`).
    pub fn from_raw(value: i32) -> Result<Self, JavaError> {
        match value {
            0 => Ok(Self::None),
            0x2000 => Ok(Self::FlipHorizontal),
            0x4000 => Ok(Self::FlipVertical),
            90 => Ok(Self::Rotate90),
            180 => Ok(Self::Rotate180),
            270 => Ok(Self::Rotate270),
            _ => Err(JavaError::IllegalArgument(
                "unresolved DirectGraphics manipulation",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_formats_reject_unknown() {
        assert_eq!(PixelFormat::from_raw(4444), Ok(PixelFormat::Ushort4444Argb));
        assert_eq!(PixelFormat::from_raw(8888), Ok(PixelFormat::Int8888Argb));
        assert!(PixelFormat::from_raw(999).is_err());
    }

    #[test]
    fn manipulations_reject_unresolved() {
        assert_eq!(Manipulation::from_raw(0), Ok(Manipulation::None));
        assert_eq!(
            Manipulation::from_raw(0x2000),
            Ok(Manipulation::FlipHorizontal)
        );
        assert!(Manipulation::from_raw(0x2000 | 90).is_err()); // combos pinned later
    }
}
