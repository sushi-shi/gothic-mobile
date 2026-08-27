//! `.mdl` — model / animation data (2D vector geometry).
//!
//! The **header** was decoded in Phase 1; the record **body** is decoded here
//! from its consumer `c.load_model` (rulebook R10 — schema from the code, not the
//! filename). [`MdlHeader`] frames the header and hands back the raw body;
//! [`Mdl`] decodes the full seven-section body.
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
//! ## Body (decoded — derived from `c.load_model`)
//!
//! Phase 2 named the consumer: `c.load_model` (`c.c:(I)V`) opens `"/0NN.mdl"`,
//! reads the header with `readInt()` (the `lead`+`element_count` words) then the
//! three magic bytes and the part count (`sub_count`), and reads the body as
//! **seven** sections in a fixed order. [`Mdl`] reproduces that read sequence
//! exactly; it decodes EOF-exact against all 40 corpus blobs, including the
//! recompiled RU fork whose models carry more parts/frames.
//!
//! The part count is the `sub_count` byte (offset 7). `element_count` (offset 2)
//! is a separate, larger primitive count and is not the part count. The seven
//! sections are:
//!
//! ```text
//! 1 part_streams  : part_count × ( 17 × [u8 m][m*5 bytes] )
//! 2 part_attach   : part_count × ( [u8 k][k*68 bytes] )          (68 = 17*4)
//! 3 frame_meta    : [u8 frame_count][frame_count × 6 × i16]
//! 4 blob_table    : [i32 count][count × ([u8 len][len bytes])]
//! 5 int_matrices  : [u8 count][count × ([u8 rows][u8 cols][rows*cols × i32])]
//! 6 trailing      : [u8 len][len bytes]
//! 7 frame_content : [i32 reserved][frame_count × ([i32 reserved][i32 payload_len]
//!                     [i32 region_len][payload_len bytes][region_len bytes])]
//! ```
//!
//! Section 7 loops `frame_count` (section 3's count). Each entry always advances
//! the stream by `12 + payload_len + region_len` bytes regardless of which of
//! `c.load_model`'s image/skip branches runs, so it is framed uniformly here; the
//! branch choice affects how the bytes are *used* (PNG decode vs. shared-sprite
//! reference), not how many are consumed.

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

    /// The raw record body (see [`Mdl`] for the decoded form).
    pub fn body(&self) -> &'a [u8] {
        self.body
    }
}

/// One part's animation streams: 17 groups, each a run of 5-byte entries
/// (section 1 of the body).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartStreams<'a> {
    /// Exactly 17 slices; each slice's length is a multiple of 5.
    groups: Vec<&'a [u8]>,
}

impl<'a> PartStreams<'a> {
    /// The 17 group slices.
    pub fn groups(&self) -> &[&'a [u8]] {
        &self.groups
    }
}

/// One part's attach table: `count` rows of 68 bytes (section 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartAttach<'a> {
    /// Each slice is exactly 68 bytes (17 channels × 4).
    rows: Vec<&'a [u8]>,
}

impl<'a> PartAttach<'a> {
    pub fn rows(&self) -> &[&'a [u8]] {
        &self.rows
    }
}

/// One int matrix from section 5: `rows × cols` big-endian `i32` values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntMatrix {
    rows: u8,
    cols: u8,
    values: Vec<i32>,
}

impl IntMatrix {
    pub fn rows(&self) -> u8 {
        self.rows
    }
    pub fn cols(&self) -> u8 {
        self.cols
    }
    /// Row-major `rows*cols` values.
    pub fn values(&self) -> &[i32] {
        &self.values
    }
}

/// One frame-content entry (section 7): a reserved word, an image payload, and a
/// region table. The payload is a PNG when the frame owns its own image and is
/// skipped/shared otherwise; this parser frames the bytes without interpreting
/// that branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameContent<'a> {
    reserved: u32,
    payload: &'a [u8],
    region: &'a [u8],
}

impl<'a> FrameContent<'a> {
    /// The per-entry reserved word (first of the three `i32`s).
    pub fn reserved(&self) -> u32 {
        self.reserved
    }
    /// The image payload bytes (`payload_len`); a PNG for a self-owned frame.
    pub fn payload(&self) -> &'a [u8] {
        self.payload
    }
    /// The region-table bytes (`region_len`); read as `i16`-septuples elsewhere.
    pub fn region(&self) -> &'a [u8] {
        self.region
    }
}

/// The fully-decoded `.mdl` model: validated header plus the seven body sections
/// (see the module docs). Reproduces `c.load_model`'s read sequence exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mdl<'a> {
    lead: u16,
    element_count: u16,
    part_count: u8,
    part_streams: Vec<PartStreams<'a>>,
    part_attach: Vec<PartAttach<'a>>,
    frame_meta: Vec<[i16; 6]>,
    blob_table: Vec<&'a [u8]>,
    int_matrices: Vec<IntMatrix>,
    trailing: &'a [u8],
    frame_content_reserved: u32,
    frame_content: Vec<FrameContent<'a>>,
}

impl<'a> Mdl<'a> {
    /// Parse a complete `.mdl` blob (header + body). Rejects a bad magic, a
    /// negative count, or truncation with a typed error, and never panics.
    pub fn parse(data: &'a [u8]) -> Result<Mdl<'a>, FormatError> {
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
        let part_count = r.u8()?;

        // Section 1: part_count parts × 17 groups of [u8 m][m*5 bytes].
        let mut part_streams = Vec::with_capacity(part_count as usize);
        for _ in 0..part_count {
            let mut groups = Vec::with_capacity(17);
            for _ in 0..17 {
                let m = r.u8()? as usize;
                groups.push(r.bytes(m * 5)?);
            }
            part_streams.push(PartStreams { groups });
        }

        // Section 2: part_count parts × [u8 count][count*68 bytes].
        let mut part_attach = Vec::with_capacity(part_count as usize);
        for _ in 0..part_count {
            let count = r.u8()? as usize;
            let mut rows = Vec::with_capacity(count);
            for _ in 0..count {
                rows.push(r.bytes(68)?);
            }
            part_attach.push(PartAttach { rows });
        }

        // Section 3: [u8 frame_count][frame_count × 6 i16].
        let frame_count = r.u8()? as usize;
        let mut frame_meta = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            let mut m = [0i16; 6];
            for slot in &mut m {
                *slot = r.i16_be()?;
            }
            frame_meta.push(m);
        }

        // Section 4: [i32 count][count × ([u8 len][len bytes])].
        let count = read_count(&mut r)?;
        let mut blob_table = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            let len = r.u8()? as usize;
            blob_table.push(r.bytes(len)?);
        }

        // Section 5: [u8 count][count × ([u8 rows][u8 cols][rows*cols i32])].
        let matrix_count = r.u8()? as usize;
        let mut int_matrices = Vec::with_capacity(matrix_count);
        for _ in 0..matrix_count {
            let rows = r.u8()?;
            let cols = r.u8()?;
            let n = rows as usize * cols as usize;
            let mut values = Vec::with_capacity(n);
            for _ in 0..n {
                values.push(r.i32_be()?);
            }
            int_matrices.push(IntMatrix { rows, cols, values });
        }

        // Section 6: [u8 len][len bytes].
        let trailing_len = r.u8()? as usize;
        let trailing = r.bytes(trailing_len)?;

        // Section 7: [i32 reserved][frame_count × entry].
        let frame_content_reserved = r.u32_be()?;
        let mut frame_content = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            let reserved = r.u32_be()?;
            let payload_len = read_count(&mut r)?;
            let region_len = read_count(&mut r)?;
            let payload = r.bytes(payload_len)?;
            let region = r.bytes(region_len)?;
            frame_content.push(FrameContent {
                reserved,
                payload,
                region,
            });
        }

        if r.remaining() != 0 {
            return Err(FormatError::Invalid {
                at: r.position(),
                reason: "trailing bytes after the .mdl frame content",
            });
        }

        Ok(Mdl {
            lead,
            element_count,
            part_count,
            part_streams,
            part_attach,
            frame_meta,
            blob_table,
            int_matrices,
            trailing,
            frame_content_reserved,
            frame_content,
        })
    }

    pub fn lead(&self) -> u16 {
        self.lead
    }
    /// The `element_count` header word (a primitive count, larger than and
    /// distinct from [`part_count`](Self::part_count)).
    pub fn element_count(&self) -> u16 {
        self.element_count
    }
    /// The model's part count (the `sub_count` header byte).
    pub fn part_count(&self) -> u8 {
        self.part_count
    }
    /// The number of frames (section-3 count; also the section-7 entry count).
    pub fn frame_count(&self) -> usize {
        self.frame_meta.len()
    }
    pub fn part_streams(&self) -> &[PartStreams<'a>] {
        &self.part_streams
    }
    pub fn part_attach(&self) -> &[PartAttach<'a>] {
        &self.part_attach
    }
    pub fn frame_meta(&self) -> &[[i16; 6]] {
        &self.frame_meta
    }
    pub fn blob_table(&self) -> &[&'a [u8]] {
        &self.blob_table
    }
    pub fn int_matrices(&self) -> &[IntMatrix] {
        &self.int_matrices
    }
    /// Section-6 bytes.
    pub fn trailing(&self) -> &'a [u8] {
        self.trailing
    }
    /// The reserved word before the frame-content loop (section 7).
    pub fn frame_content_reserved(&self) -> u32 {
        self.frame_content_reserved
    }
    pub fn frame_content(&self) -> &[FrameContent<'a>] {
        &self.frame_content
    }
}

/// Read a big-endian `i32` count/length and reject a negative value (which would
/// be a `NegativeArraySizeException` in the original) as malformed.
fn read_count(r: &mut Reader<'_>) -> Result<usize, FormatError> {
    let at = r.position();
    let v = r.i32_be()?;
    if v < 0 {
        return Err(FormatError::Invalid {
            at,
            reason: "negative count/length in .mdl body",
        });
    }
    Ok(v as usize)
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

    // ----- full body decode (Mdl), derived from c.load_model -----

    fn push_i16(out: &mut Vec<u8>, v: i16) {
        out.extend_from_slice(&v.to_be_bytes());
    }
    fn push_i32(out: &mut Vec<u8>, v: i32) {
        out.extend_from_slice(&v.to_be_bytes());
    }

    /// A minimal one-part, one-frame body exercising every section.
    fn full_body() -> Vec<u8> {
        let mut b = Vec::new();
        // S1: one part, 17 groups; group 0 has one 5-byte entry, rest empty.
        b.push(1); // m for group 0
        b.extend_from_slice(&[10, 11, 12, 13, 14]);
        b.resize(b.len() + 16, 0); // groups 1..17: m = 0 (empty)
                                   // S2: one part, attach count 0.
        b.push(0);
        // S3: frame_count 1, six shorts.
        b.push(1);
        for v in [100i16, -1, 3, 4, 5, 6] {
            push_i16(&mut b, v);
        }
        // S4: blob table, one blob of 3 bytes.
        push_i32(&mut b, 1);
        b.push(3);
        b.extend_from_slice(&[0xA1, 0xA2, 0xA3]);
        // S5: one int matrix, 1×2.
        b.push(1);
        b.push(1); // rows
        b.push(2); // cols
        push_i32(&mut b, 0x0102_0304);
        push_i32(&mut b, -7);
        // S6: trailing, 2 bytes.
        b.push(2);
        b.extend_from_slice(&[0xF0, 0x0D]);
        // S7: reserved word, then one frame entry (payload 2, region 1).
        push_i32(&mut b, 0xDEAD_BEEFu32 as i32);
        push_i32(&mut b, 0x1111_1111);
        push_i32(&mut b, 2); // payload_len
        push_i32(&mut b, 1); // region_len
        b.extend_from_slice(&[0x50, 0x51]); // payload
        b.extend_from_slice(&[0x60]); // region
        b
    }

    #[test]
    fn decodes_full_body_eof_exact() {
        let blob = build(1, 1, &full_body());
        let m = Mdl::parse(&blob).unwrap();
        assert_eq!(m.part_count(), 1);
        assert_eq!(m.element_count(), 1);
        assert_eq!(m.frame_count(), 1);

        assert_eq!(m.part_streams().len(), 1);
        assert_eq!(m.part_streams()[0].groups().len(), 17);
        assert_eq!(m.part_streams()[0].groups()[0], &[10, 11, 12, 13, 14]);
        assert!(m.part_streams()[0].groups()[1].is_empty());

        assert_eq!(m.part_attach()[0].rows().len(), 0);
        assert_eq!(m.frame_meta()[0], [100, -1, 3, 4, 5, 6]);

        assert_eq!(m.blob_table(), &[&[0xA1u8, 0xA2, 0xA3][..]]);
        assert_eq!(m.int_matrices()[0].rows(), 1);
        assert_eq!(m.int_matrices()[0].cols(), 2);
        assert_eq!(m.int_matrices()[0].values(), &[0x0102_0304, -7]);
        assert_eq!(m.trailing(), &[0xF0, 0x0D]);

        assert_eq!(m.frame_content_reserved(), 0xDEAD_BEEF);
        assert_eq!(m.frame_content().len(), 1);
        assert_eq!(m.frame_content()[0].reserved(), 0x1111_1111);
        assert_eq!(m.frame_content()[0].payload(), &[0x50, 0x51]);
        assert_eq!(m.frame_content()[0].region(), &[0x60]);
    }

    #[test]
    fn mdl_rejects_wrong_magic() {
        let mut blob = build(1, 1, &full_body());
        blob[5] ^= 0xFF;
        assert_eq!(
            Mdl::parse(&blob),
            Err(FormatError::Invalid {
                at: 4,
                reason: "missing .mdl magic 04 11 07",
            })
        );
    }

    #[test]
    fn mdl_rejects_trailing_bytes() {
        let mut blob = build(1, 1, &full_body());
        blob.push(0x99); // one byte past the frame content
        assert!(matches!(
            Mdl::parse(&blob),
            Err(FormatError::Invalid {
                reason: "trailing bytes after the .mdl frame content",
                ..
            })
        ));
    }

    #[test]
    fn mdl_rejects_negative_blob_count() {
        // Perturb S4's i32 count to a negative value.
        let body = full_body();
        let blob = build(1, 1, &body);
        // Locate S4 count: header(8) + S1(1+5+16) + S2(1) + S3(1+12) = 8+22+1+13 = 44.
        let s4_off = 44;
        let mut bad = blob.clone();
        bad[s4_off] = 0xFF; // high byte -> negative i32
        assert_eq!(
            Mdl::parse(&bad),
            Err(FormatError::Invalid {
                at: s4_off,
                reason: "negative count/length in .mdl body",
            })
        );
    }

    #[test]
    fn mdl_rejects_truncated_body() {
        let blob = build(1, 1, &full_body());
        assert!(matches!(
            Mdl::parse(&blob[..blob.len() - 1]),
            Err(FormatError::Truncated { .. })
        ));
    }
}
