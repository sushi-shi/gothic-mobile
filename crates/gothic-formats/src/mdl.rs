//! `.mdl` — model / animation data (2D vector geometry).
//!
//! Partially reversed in Phase 1. The **header** is decoded confidently; the
//! record **body** is characterized but not yet given semantics, so this parser
//! validates and frames the container and hands back the raw body rather than
//! inventing a schema from the filename (rulebook R10).
//!
//! ## Header (confident)
//!
//! ```text
//! offset  size     field
//! 0       u16 BE   lead        (0x0000 in every corpus blob)
//! 2       u16 BE   element_ct  (scales with size; a count, not a byte length)
//! 4       3 bytes  magic       (0x04 0x11 0x07 — constant across all 40 blobs)
//! 7       u8       sub_count   (0x01/0x02/0x04/0x06 observed)
//! 8       …        body        (record stream, see below)
//! ```
//!
//! The magic `04 11 07` is present in all eight `.mdl` files across all five
//! official builds, making it a reliable signature. `element_ct` is big-endian
//! (Java `DataInput` order) and grows with file size but never equals it, so it
//! counts primitives rather than bytes. `sub_count` co-varies with the model and
//! the language build: the four geometry files (`101/103/104/105.mdl`) are
//! byte-identical across every build and carry `sub_count = 1`, while
//! `100/102/106/107.mdl` differ per build and carry `2`/`4`/`6` — consistent with
//! a frame- or part-count.
//!
//! ## Body (hypotheses — NOT decoded)
//!
//! The body is a stream of small records: short control bytes interleaved with
//! runs of signed-byte values that ascend then descend around zero (e.g.
//! `…01 07, 01 08, 01 09…` then `…01 f3, 01 f2, 01 f1…`, i.e. +7,+8,+9 then
//! −13,−14,−15). This reads as grouped vertex/index runs of a 2D outline or a
//! skeletal animation — signed byte coordinates relative to an origin. The record
//! grammar (group headers, entry widths) is not yet pinned, so no semantic
//! decoder ships; `body()` exposes the bytes for a later pass.

use crate::{FormatError, Reader};

/// The confidently-decoded `.mdl` container: validated header fields plus the
/// still-opaque record body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdlHeader<'a> {
    lead: u16,
    element_count: u16,
    sub_count: u8,
    body: &'a [u8],
}

/// The 3-byte signature every `.mdl` blob carries at offset 4.
pub const MAGIC: [u8; 3] = [0x04, 0x11, 0x07];

impl<'a> MdlHeader<'a> {
    /// Parse and validate an `.mdl` header, returning the framed body. Rejects a
    /// missing magic or a short blob with a typed error; never panics.
    pub fn parse(data: &'a [u8]) -> Result<MdlHeader<'a>, FormatError> {
        let mut r = Reader::new(data);
        let lead = r.u16_be()?;
        let element_count = r.u16_be()?;
        let magic = r.bytes(3)?;
        if magic != MAGIC {
            return Err(FormatError::Invalid {
                at: 4,
                reason: "missing .mdl magic 04 11 07",
            });
        }
        let sub_count = r.u8()?;
        let body = r.bytes(r.remaining())?;
        Ok(MdlHeader {
            lead,
            element_count,
            sub_count,
            body,
        })
    }

    /// The big-endian lead word (`0x0000` in every corpus blob).
    pub fn lead(&self) -> u16 {
        self.lead
    }

    /// The big-endian element count (a primitive count, not a byte length).
    pub fn element_count(&self) -> u16 {
        self.element_count
    }

    /// The sub-count byte (frame/part count; see the module docs).
    pub fn sub_count(&self) -> u8 {
        self.sub_count
    }

    /// The raw record body (not yet decoded).
    pub fn body(&self) -> &'a [u8] {
        self.body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hand-authored minimal `.mdl` (rulebook R1: authored bytes, not game data).
    fn build(element_count: u16, sub_count: u8, body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&element_count.to_be_bytes());
        out.extend_from_slice(&MAGIC);
        out.push(sub_count);
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn parses_header_and_frames_body() {
        let blob = build(0x018e, 1, &[0x01, 0x06, 0x01, 0x07]);
        let m = MdlHeader::parse(&blob).unwrap();
        assert_eq!(m.lead(), 0);
        assert_eq!(m.element_count(), 0x018e);
        assert_eq!(m.sub_count(), 1);
        assert_eq!(m.body(), &[0x01, 0x06, 0x01, 0x07]);
    }

    #[test]
    fn empty_body_is_valid() {
        let blob = build(0, 6, &[]);
        let m = MdlHeader::parse(&blob).unwrap();
        assert_eq!(m.body(), &[] as &[u8]);
    }

    // ----- malformed / truncated rejection (rulebook R3) -----

    #[test]
    fn rejects_wrong_magic() {
        let mut blob = build(4, 2, &[0xAA]);
        blob[5] ^= 0xFF; // corrupt one magic byte (offset 5 == 0x11)
        assert_eq!(
            MdlHeader::parse(&blob),
            Err(FormatError::Invalid {
                at: 4,
                reason: "missing .mdl magic 04 11 07",
            })
        );
    }

    #[test]
    fn rejects_truncated_before_magic() {
        // Only the two header words present; the magic read runs off the end.
        let short = [0x00, 0x00, 0x01, 0x8e];
        assert!(matches!(
            MdlHeader::parse(&short),
            Err(FormatError::Truncated { .. })
        ));
    }

    #[test]
    fn rejects_truncated_before_sub_count() {
        // Header words + full magic, but no sub_count byte.
        let short = [0x00, 0x00, 0x01, 0x8e, 0x04, 0x11, 0x07];
        assert!(matches!(
            MdlHeader::parse(&short),
            Err(FormatError::Truncated { .. })
        ));
    }
}
