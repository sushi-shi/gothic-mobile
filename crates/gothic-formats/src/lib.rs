//! Bounded parsers for Gothic 3: The Beginning (J2ME) original binary resources.
//!
//! Formats recovered from the corpus (see `docs/FORMATS.md`):
//! - `.mdl` — length-prefixed binary model/animation data
//! - `.lng` — localization tables of glyph indices (NOT a character encoding;
//!   rulebook R11)
//! - extension-less packs (`a`, `c`, `d`, `f`, `ldf`, `mi`, `Name`) — level /
//!   map / sprite-atlas data
//! - numbered `.png` sprites, `.mid` music (standard formats)
//!
//! Contract (project rule): every parser rejects malformed or truncated input
//! with a typed error and never panics, and is exercised against every unique
//! blob in the corpus.

use thiserror::Error;

/// A bounded reader over an in-memory resource blob.
///
/// All reads are checked; running off the end returns [`FormatError::Truncated`]
/// instead of panicking, so a malformed archive can never crash a parser.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

/// Errors a bounded parser may return. Never panic on bad input.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum FormatError {
    #[error("unexpected end of input: needed {needed} byte(s) at offset {at}, {have} available")]
    Truncated {
        at: usize,
        needed: usize,
        have: usize,
    },
    #[error("invalid value at offset {at}: {reason}")]
    Invalid { at: usize, reason: &'static str },
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], FormatError> {
        if self.remaining() < n {
            return Err(FormatError::Truncated {
                at: self.pos,
                needed: n,
                have: self.remaining(),
            });
        }
        let out = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }

    /// One unsigned byte.
    pub fn u8(&mut self) -> Result<u8, FormatError> {
        Ok(self.take(1)?[0])
    }

    /// Big-endian u16 (Java `DataInput` order).
    pub fn u16_be(&mut self) -> Result<u16, FormatError> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    /// Big-endian i32 (Java `DataInput` order).
    pub fn i32_be(&mut self) -> Result<i32, FormatError> {
        let b = self.take(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Borrow `n` raw bytes.
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], FormatError> {
        self.take(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_reads_never_panic_on_truncation() {
        let mut r = Reader::new(&[0x01]);
        assert_eq!(r.u8(), Ok(1));
        // Reading past the end returns an error, never panics.
        assert_eq!(
            r.u16_be(),
            Err(FormatError::Truncated {
                at: 1,
                needed: 2,
                have: 0
            })
        );
    }

    #[test]
    fn big_endian_matches_java_datainput() {
        let mut r = Reader::new(&[0x12, 0x34, 0x00, 0x00, 0x00, 0x2a]);
        assert_eq!(r.u16_be(), Ok(0x1234));
        assert_eq!(r.i32_be(), Ok(42));
    }
}
