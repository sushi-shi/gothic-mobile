//! `.lng` — localization string tables.
//!
//! Reversed in Phase 1 from the official corpus (`docs/FORMATS.md`). Despite the
//! project's early working hypothesis that `.lng` held *glyph indices*, the bytes
//! prove it is a plain **string table of encoded text**. The evidence is decisive:
//! flag-0 tables carry bytes such as `0xA9` standing alone (`"Gothic © 2007 by
//! Pluto 13 GmbH"`) and `0xEA` (`"raison d'être"`) which are not valid UTF-8 lead
//! bytes, while flag-2 tables are 100% valid UTF-8 Cyrillic/Chinese/Polish. The
//! codepoint→bitmap-glyph mapping the rulebook (R11) cares about lives in the font
//! atlas at render time, **not** in this container.
//!
//! ## Byte layout (little-endian throughout)
//!
//! ```text
//! offset  size          field
//! 0       u16 LE        file_size   (equals the blob length; a self-check)
//! 2       u8            encoding    (0 = Latin-1 / ISO-8859-1, 2 = UTF-8)
//! 3       u16 LE        count       (number of string slots)
//! 5       count×u16 LE  offsets     (per-slot, see below)
//! 5+2n    u16 LE        pool_marker (equals file_size - 2; redundant)
//! 7+2n    …             string pool (encoded text, concatenated, no delimiters)
//! ```
//!
//! Slot `i` spans `data[offsets[i] + 2 .. offsets[i+1] + 2]`, and the last slot
//! runs to `file_size`. The constant `+2` skips the `pool_marker`: `offsets[0]`
//! always equals the end of the offset table (the marker's position), so the
//! first character of slot 0 sits two bytes later. This `+2` was pinned by UTF-8
//! validity — the shift that keeps every Cyrillic table byte-valid is the only
//! correct one (a wrong shift splits a two-byte codepoint).
//!
//! ## Cross-language identity (external evidence for readings, R11)
//!
//! Every language ships the **same slot count** per file (MAIN=499, QUESTS=72,
//! DIALOGUE_INITRIA=260, DIALOGUE_KHORINIS=439, DIALOGUE_MISC=553), so slot `i`
//! names the same game concept in every build. Slot 0 of MAIN is EN
//! `"Admiral's lucky charm"` = RU `"Счастливый талисман адмирала"` = PL
//! `"Szczęśliwe zaklęcie admirała"`. Read against a known English build, that
//! parallelism pins the meaning of a slot without any decode↔re-encode self-test.

use crate::{FormatError, Reader};

/// Zero-based index of a string slot within one `.lng` table (rulebook R10:
/// newtype every id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StringId(pub u16);

/// The text encoding a `.lng` table declares in its flag byte. A closed set:
/// only `0` and `2` occur across the whole official corpus, and any other value
/// is rejected rather than guessed (rulebook R10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// Flag `0`: one byte per character, ISO-8859-1. The corpus only uses the
    /// `>= 0xA0` range (`© à é ê`), where Latin-1 and CP1252 agree, so the
    /// mapping is unambiguous.
    Latin1,
    /// Flag `2`: standard UTF-8.
    Utf8,
}

impl Encoding {
    /// Map the raw flag byte to an encoding, rejecting unknown flags.
    pub fn from_flag(flag: u8) -> Result<Encoding, FormatError> {
        match flag {
            0 => Ok(Encoding::Latin1),
            2 => Ok(Encoding::Utf8),
            _ => Err(FormatError::Invalid {
                at: 2,
                reason: "unknown .lng encoding flag (expected 0=Latin-1 or 2=UTF-8)",
            }),
        }
    }

    fn decode(self, at: usize, bytes: &[u8]) -> Result<String, FormatError> {
        match self {
            // Every byte 0x00..=0xFF maps 1:1 to U+0000..=U+00FF, so this never fails.
            Encoding::Latin1 => Ok(bytes.iter().map(|&b| b as char).collect()),
            Encoding::Utf8 => {
                std::str::from_utf8(bytes)
                    .map(str::to_owned)
                    .map_err(|_| FormatError::Invalid {
                        at,
                        reason: "invalid UTF-8 in .lng string slot",
                    })
            }
        }
    }
}

/// A parsed `.lng` localization table: its declared encoding plus the decoded
/// text of every slot, indexed by [`StringId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LngTable {
    encoding: Encoding,
    strings: Vec<String>,
}

impl LngTable {
    /// Parse a `.lng` blob. Returns a typed [`FormatError`] on any malformed or
    /// truncated input; never panics.
    pub fn parse(data: &[u8]) -> Result<LngTable, FormatError> {
        let mut r = Reader::new(data);

        let file_size = r.u16_le()? as usize;
        if file_size != data.len() {
            return Err(FormatError::Invalid {
                at: 0,
                reason: "declared file_size does not match blob length",
            });
        }

        let encoding = Encoding::from_flag(r.u8()?)?;
        let count = r.u16_le()? as usize;

        // The offset table, then the redundant pool marker that the slots skip.
        let mut offsets = Vec::with_capacity(count);
        for _ in 0..count {
            offsets.push(r.u16_le()? as usize);
        }
        let marker = r.u16_le()? as usize;
        // file_size >= 2 here because we already read >= 5 header bytes plus the
        // marker; the subtraction cannot underflow.
        if marker != file_size - 2 {
            return Err(FormatError::Invalid {
                at: r.position() - 2,
                reason: "pool_marker does not equal file_size - 2",
            });
        }

        let mut strings = Vec::with_capacity(count);
        for i in 0..count {
            let start = offsets[i] + 2;
            let end = if i + 1 < count {
                offsets[i + 1] + 2
            } else {
                file_size
            };
            if start > end || end > data.len() {
                return Err(FormatError::Invalid {
                    at: 5 + i * 2,
                    reason: "string slot offset out of range or not monotonic",
                });
            }
            strings.push(encoding.decode(start, &data[start..end])?);
        }

        Ok(LngTable { encoding, strings })
    }

    /// The encoding declared by the table's flag byte.
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Number of string slots.
    pub fn len(&self) -> usize {
        self.strings.len()
    }

    /// Whether the table has no slots.
    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }

    /// The decoded text of one slot, or `None` if the id is out of range.
    pub fn get(&self, id: StringId) -> Option<&str> {
        self.strings.get(id.0 as usize).map(String::as_str)
    }

    /// All slots in order.
    pub fn strings(&self) -> &[String] {
        &self.strings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a synthetic, hand-authored `.lng` blob (rulebook R1: no copied game
    /// bytes as fixtures). `flag` picks the encoding; `slots` are already-encoded
    /// byte runs.
    fn build(flag: u8, slots: &[&[u8]]) -> Vec<u8> {
        let count = slots.len();
        // `base` is the end of the offset table, which is also where the
        // pool_marker sits; the string pool starts two bytes later.
        let base = 5 + 2 * count;
        let mut offsets = Vec::new();
        let mut pool = Vec::new();
        let mut cursor = base;
        for s in slots {
            offsets.push(cursor as u16); // offset[i] == pool_start(i) - 2
            pool.extend_from_slice(s);
            cursor += s.len();
        }
        let total = base + 2 + pool.len();
        let mut out = Vec::new();
        out.extend_from_slice(&(total as u16).to_le_bytes()); // file_size
        out.push(flag);
        out.extend_from_slice(&(count as u16).to_le_bytes());
        for o in &offsets {
            out.extend_from_slice(&o.to_le_bytes());
        }
        out.extend_from_slice(&((total - 2) as u16).to_le_bytes()); // pool_marker
        out.extend_from_slice(&pool);
        debug_assert_eq!(out.len(), total);
        out
    }

    #[test]
    fn parses_latin1_slots() {
        // "café" needs a high byte (0xE9 = é) that is NOT valid UTF-8 alone,
        // proving Latin-1 handling is distinct from UTF-8.
        let blob = build(0, &[b"Hello", &[b'c', b'a', b'f', 0xE9], b"\xA9 2008"]);
        let t = LngTable::parse(&blob).unwrap();
        assert_eq!(t.encoding(), Encoding::Latin1);
        assert_eq!(t.len(), 3);
        assert_eq!(t.get(StringId(0)), Some("Hello"));
        assert_eq!(t.get(StringId(1)), Some("café"));
        assert_eq!(t.get(StringId(2)), Some("© 2008"));
        assert_eq!(t.get(StringId(3)), None);
    }

    #[test]
    fn parses_utf8_cyrillic_slots() {
        let blob = build(2, &["Дух".as_bytes(), "Копье".as_bytes()]);
        let t = LngTable::parse(&blob).unwrap();
        assert_eq!(t.encoding(), Encoding::Utf8);
        assert_eq!(t.get(StringId(0)), Some("Дух"));
        assert_eq!(t.get(StringId(1)), Some("Копье"));
    }

    #[test]
    fn empty_table_is_valid() {
        let blob = build(0, &[]);
        let t = LngTable::parse(&blob).unwrap();
        assert!(t.is_empty());
    }

    // ----- malformed / truncated rejection (rulebook R3: prove it can fail) -----

    #[test]
    fn rejects_unknown_encoding_flag() {
        let mut blob = build(0, &[b"x"]);
        blob[2] = 1; // 1 is not a known flag
        assert_eq!(
            LngTable::parse(&blob),
            Err(FormatError::Invalid {
                at: 2,
                reason: "unknown .lng encoding flag (expected 0=Latin-1 or 2=UTF-8)",
            })
        );
    }

    #[test]
    fn rejects_wrong_file_size_field() {
        let mut blob = build(0, &[b"abc"]);
        blob[0] = blob[0].wrapping_add(1); // corrupt the size field by one unit
        assert!(matches!(
            LngTable::parse(&blob),
            Err(FormatError::Invalid { at: 0, .. })
        ));
    }

    #[test]
    fn rejects_truncated_offset_table() {
        // Keep the file_size field honest (== length) but corrupt `count` to a
        // huge value, so the offset-table read runs off the real end of input.
        let mut blob = build(2, &["Дух".as_bytes(), "Копье".as_bytes()]);
        blob[3] = 0xFF;
        blob[4] = 0xFF;
        assert!(matches!(
            LngTable::parse(&blob),
            Err(FormatError::Truncated { .. })
        ));
    }

    #[test]
    fn rejects_invalid_utf8_when_flag_says_utf8() {
        // A lone 0xFF is never valid UTF-8. Flag 2 must reject it.
        let blob = build(2, &[&[0xFF, 0xFE]]);
        assert!(matches!(
            LngTable::parse(&blob),
            Err(FormatError::Invalid {
                reason: "invalid UTF-8 in .lng string slot",
                ..
            })
        ));
    }

    #[test]
    fn rejects_corrupt_pool_marker() {
        let mut blob = build(0, &[b"abc"]);
        // The marker is the two bytes just before the pool. Flip one bit of it.
        let count = 1usize;
        let marker_at = 5 + 2 * count;
        blob[marker_at] ^= 0x40;
        assert!(matches!(
            LngTable::parse(&blob),
            Err(FormatError::Invalid { .. })
        ));
    }
}
