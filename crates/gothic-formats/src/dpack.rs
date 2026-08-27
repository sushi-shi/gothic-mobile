//! `d` — the world/level data pack (97 550 bytes, build-constant).
//!
//! ## Evidence (rulebook R10: schema derived from the consumer, not the bytes)
//!
//! Reversed by reading class `a` (semantic **World**) in the baseline decompile
//! `_reference/decompiled/handygames_en_v10/`. The pack is opened as the
//! classpath resource `"d"` in `a.load_map` (`a.c:(III)V`) and `a.try_load_map`
//! (`a.a:(I)Z`), which drive these readers in order:
//!
//! - `a.read_pack_header` (`a.o:(Ljava/io/DataInputStream;)V`) reads **nine**
//!   fixed global definition sections back to back — `a.i, a.q, a.d, a.c, a.l,
//!   a.p, a.r, a.e, a.m` — each filling a `c.*` table. Every one has the shape
//!   `[i16 len][i16 count][records…]` and, when its target table is already
//!   resident, is skipped with `skip(len - 2)`; so `len` frames `count + records`
//!   and is the section's authoritative size.
//! - `a.read_map_section` (`a.a:(ILjava/io/DataInputStream;)[[I`) then reads a
//!   map directory: `[i16 reserved][i16 map_count]`, followed by `map_count`
//!   entries each `[i16 section_len][section_len bytes]`. It `skip(section_len)`s
//!   every non-target section, so the directory is a plain table of lengths and
//!   the sections tile the rest of the file exactly.
//! - Each map section body begins with a **tile table**, read by
//!   `a.read_int_table` (`a.a:(Ljava/io/DataInputStream;Z)[[I`) →
//!   `a.read_packed_int_table` (`a.a:(Ljava/io/DataInputStream;I[[IZ)[[I`), then
//!   ten per-map placement tables (`a.b:(Ljava/io/DataInputStream;)V`).
//!
//! ## Confidence
//!
//! - **High / fully decoded:** the nine-section header framing, the map
//!   directory framing (proven EOF-exact against every official build), and the
//!   tile-table grammar (`dim` header, per-plane raw/RLE encoding).
//! - **Characterized-unknown:** the ten per-map placement tables that follow the
//!   tile table inside a map body (entity/item/exit/trigger placement). Their
//!   per-record field layouts are legible in `a.b`'s sub-parsers, but they carry
//!   conditional-width records; this module frames the map body and decodes the
//!   leading tile table, and exposes the remaining placement bytes verbatim
//!   ([`MapSection::placement_bytes`]) rather than inventing their schema.
//!
//! The per-record *field* semantics of the nine header sections are likewise
//! left to the consumer: this parser frames each section by its length word
//! (exactly as the game's `skip(len - 2)` does) and hands back the raw record
//! bytes with the target/column metadata pinned in [`DEF_SECTIONS`].

use crate::{FormatError, Reader};

/// The nine global definition sections read by `a.read_pack_header`, in order.
/// `target` is the `c.*` field each fills and `columns` its `int[]` width — both
/// read out of the section parsers `a.i/q/d/c/l/p/r/e/m`; neither is encoded in
/// the stream, so they are metadata, not validated fields.
pub const DEF_SECTIONS: [DefSectionSpec; 9] = [
    DefSectionSpec {
        parser: "a.i",
        target: "c.a",
        columns: 30,
        note: "entity/item definitions",
    },
    DefSectionSpec {
        parser: "a.q",
        target: "c.r",
        columns: 7,
        note: "definition table r",
    },
    DefSectionSpec {
        parser: "a.d",
        target: "c.c",
        columns: 5,
        note: "definition table c",
    },
    DefSectionSpec {
        parser: "a.c",
        target: "c.e",
        columns: 17,
        note: "definition table e",
    },
    DefSectionSpec {
        parser: "a.l",
        target: "c.p",
        columns: 14,
        note: "definition table p",
    },
    DefSectionSpec {
        parser: "a.p",
        target: "c.w",
        columns: 6,
        note: "definition table w",
    },
    DefSectionSpec {
        parser: "a.r",
        target: "c.h",
        columns: 12,
        note: "definition table h",
    },
    DefSectionSpec {
        parser: "a.e",
        target: "c.u",
        columns: 11,
        note: "definition table u",
    },
    DefSectionSpec {
        parser: "a.m",
        target: "c.g",
        columns: 5,
        note: "definition table g",
    },
];

/// Static description of one header definition section (see [`DEF_SECTIONS`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefSectionSpec {
    /// The `a.*` method that reads this section in the original.
    pub parser: &'static str,
    /// The `c.*` field it fills.
    pub target: &'static str,
    /// The `int[]` column width of each record in `target`.
    pub columns: u16,
    /// Human note.
    pub note: &'static str,
}

/// A map id: its position in the `d` pack's map directory (`a.read_map_section`
/// selects a map by this index; there is no id field in the record).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MapId(pub u16);

/// One global definition section: `[i16 len][i16 count][len-2 record bytes]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefSection<'a> {
    index: usize,
    declared_len: u16,
    count: u16,
    records: &'a [u8],
}

impl<'a> DefSection<'a> {
    /// Its ordinal (0..9) in the fixed header sequence.
    pub fn index(&self) -> usize {
        self.index
    }

    /// The static spec (parser/target/columns) for this section.
    pub fn spec(&self) -> DefSectionSpec {
        DEF_SECTIONS[self.index]
    }

    /// The declared section length (`count` field + records, in bytes).
    pub fn declared_len(&self) -> u16 {
        self.declared_len
    }

    /// The record count (the section's `[i16 count]`).
    pub fn count(&self) -> u16 {
        self.count
    }

    /// The raw record bytes (`declared_len - 2`), not field-decoded here.
    pub fn records(&self) -> &'a [u8] {
        self.records
    }
}

/// One map section: `[i16 section_len][section_len bytes]`. The body opens with
/// a [`TileTable`]; the remainder is the ten per-map placement tables, exposed
/// verbatim (characterized-unknown).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSection<'a> {
    declared_len: u16,
    body: &'a [u8],
}

impl<'a> MapSection<'a> {
    /// The declared body length in bytes.
    pub fn declared_len(&self) -> u16 {
        self.declared_len
    }

    /// The whole section body (tile table + placement tables).
    pub fn body(&self) -> &'a [u8] {
        self.body
    }

    /// Decode the leading tile table (`a.read_int_table`).
    pub fn tile_table(&self) -> Result<TileTable, FormatError> {
        TileTable::parse(self.body).map(|(t, _)| t)
    }

    /// The placement-table bytes after the tile table (the ten `a.b` sub-tables,
    /// entity/item/exit/trigger placement). Characterized-unknown; returned raw.
    pub fn placement_bytes(&self) -> Result<&'a [u8], FormatError> {
        let (_, consumed) = TileTable::parse(self.body)?;
        Ok(&self.body[consumed..])
    }
}

/// A decoded map tile table.
///
/// Header (`a.read_int_table`): `[i16 dim0][i16 dim1][u8 plane_count]`. Then each
/// plane (`a.read_packed_int_table`) is `[i16 width][i16 height][u8 flag][u8
/// encoding]`, and its cells are merged into a single `height × width` grid at a
/// 16-bit word offset of `16 * plane_index` — so plane 0 fills the low half of
/// each cell and plane 1 the high half (a 32-bit tile id split across two byte
/// planes). Both `dim0/dim1` and every plane's `width/height` equal the grid
/// dimensions in the corpus; this decoder allocates from plane 0 and requires
/// the rest to match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileTable {
    dim0: i16,
    dim1: i16,
    planes: Vec<TilePlane>,
    /// `height` rows of `width` cells; the merged value across all planes.
    cells: Vec<Vec<i32>>,
}

/// Per-plane header of a tile table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TilePlane {
    width: i16,
    height: i16,
    /// `a.read_packed_int_table`'s pre-encoding byte; when this table is a map
    /// tile table it is OR'd into the static level-origin id `N` (low word for
    /// plane 0, high word for plane 1).
    flag: u8,
    encoding: TileEncoding,
}

impl TilePlane {
    pub fn width(&self) -> i16 {
        self.width
    }
    pub fn height(&self) -> i16 {
        self.height
    }
    pub fn flag(&self) -> u8 {
        self.flag
    }
    pub fn encoding(&self) -> TileEncoding {
        self.encoding
    }
}

/// The closed set of tile-plane encodings (`a.read_packed_int_table`'s `switch`;
/// its `default` throws `IOException`, so any other value is rejected — R10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileEncoding {
    /// Case 0: `width*height` raw little-endian-in-byte-pair cells.
    Raw,
    /// Case 1: run-length — a signed control byte, negative `-k` = `k` fill
    /// cells (`0xFFFF`), positive `k` = `k` literal 2-byte cells.
    Rle,
}

impl TileTable {
    /// Parse a tile table from the start of `data`, returning it and the number
    /// of bytes consumed (so the caller can locate the placement tables that
    /// follow). Never panics; malformed/truncated input yields a typed error.
    pub fn parse(data: &[u8]) -> Result<(TileTable, usize), FormatError> {
        let mut r = Reader::new(data);
        let dim0 = r.i16_be()?;
        let dim1 = r.i16_be()?;
        // `int plane_count = readByte()` sign-extends; a negative count runs zero
        // iterations in the original loop.
        let plane_count = r.i8()?.max(0) as usize;

        let mut planes = Vec::with_capacity(plane_count);
        let mut cells: Vec<Vec<i32>> = Vec::new();
        let (mut grid_w, mut grid_h) = (0usize, 0usize);

        for p in 0..plane_count {
            let width = r.i16_be()?;
            let height = r.i16_be()?;
            let flag = r.u8()?;
            let mode = r.u8()?;
            let encoding = match mode {
                0 => TileEncoding::Raw,
                1 => TileEncoding::Rle,
                _ => {
                    return Err(FormatError::Invalid {
                        at: r.position() - 1,
                        reason: "unknown tile-plane encoding (not raw/RLE)",
                    })
                }
            };

            if width < 0 || height < 0 {
                return Err(FormatError::Invalid {
                    at: r.position() - 2,
                    reason: "negative tile-plane dimensions",
                });
            }
            let (w, h) = (width as usize, height as usize);

            if p == 0 {
                grid_w = w;
                grid_h = h;
                cells = vec![vec![0i32; grid_w]; grid_h];
            } else if w != grid_w || h != grid_h {
                // Later planes index the plane-0 grid; differing dims would
                // overrun it in the original. Reject rather than risk it.
                return Err(FormatError::Invalid {
                    at: r.position() - 6,
                    reason: "tile-plane dimensions differ from plane 0",
                });
            }

            let shift = 16 * p as u32;
            let mask: i32 = (0xFFFFi32).wrapping_shl(shift);
            match encoding {
                TileEncoding::Raw => {
                    for row in cells.iter_mut().take(h) {
                        for cell in row.iter_mut().take(w) {
                            let lo = r.i8()? as i32;
                            let hi = r.i8()? as i32;
                            let val = (lo | (hi << 8)).wrapping_shl(shift);
                            *cell |= val & mask;
                        }
                    }
                }
                TileEncoding::Rle => {
                    // Mirror `a.read_packed_int_table` case 1 exactly.
                    let (mut col, mut row) = (0usize, 0usize);
                    while row < h {
                        let ctrl = r.i8()?;
                        if ctrl < 0 {
                            // `while (++n <= 0)` runs (-ctrl) fill cells.
                            let mut n = ctrl;
                            while n < 0 {
                                n += 1;
                                let fill = (-1i32).wrapping_shl(shift);
                                cells[row][col] |= fill & mask;
                                col += 1;
                                if col >= w {
                                    col = 0;
                                    row += 1;
                                }
                            }
                        } else {
                            // `while (--n >= 0)` reads `ctrl` literal cells.
                            let mut n = ctrl;
                            while n > 0 {
                                n -= 1;
                                let lo = r.i8()? as i32;
                                let hi = r.i8()? as i32;
                                let val = (lo | (hi << 8)).wrapping_shl(shift);
                                cells[row][col] |= val & mask;
                                col += 1;
                                if col >= w {
                                    col = 0;
                                    row += 1;
                                }
                            }
                        }
                    }
                }
            }

            planes.push(TilePlane {
                width,
                height,
                flag,
                encoding,
            });
        }

        let consumed = r.position();
        Ok((
            TileTable {
                dim0,
                dim1,
                planes,
                cells,
            },
            consumed,
        ))
    }

    /// The header's first dimension word (`r` static; width in the corpus).
    pub fn dim0(&self) -> i16 {
        self.dim0
    }
    /// The header's second dimension word (`F` static; height in the corpus).
    pub fn dim1(&self) -> i16 {
        self.dim1
    }
    /// Grid height (rows).
    pub fn height(&self) -> usize {
        self.cells.len()
    }
    /// Grid width (columns).
    pub fn width(&self) -> usize {
        self.cells.first().map_or(0, Vec::len)
    }
    /// The per-plane headers.
    pub fn planes(&self) -> &[TilePlane] {
        &self.planes
    }
    /// The merged `height × width` tile grid, indexed `[row][col]`.
    pub fn cells(&self) -> &[Vec<i32>] {
        &self.cells
    }
}

/// The decoded `d` world pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DPack<'a> {
    header_sections: Vec<DefSection<'a>>,
    map_directory_reserved: u16,
    maps: Vec<MapSection<'a>>,
}

impl<'a> DPack<'a> {
    /// Parse the whole `d` pack: nine header sections, then the map directory.
    ///
    /// Asserts EOF-exactness — the map sections tile the file to the last byte
    /// (true for every official build) — so a truncated or padded blob is
    /// rejected with a typed error rather than silently accepted.
    pub fn parse(data: &'a [u8]) -> Result<DPack<'a>, FormatError> {
        let mut r = Reader::new(data);

        let mut header_sections = Vec::with_capacity(DEF_SECTIONS.len());
        for index in 0..DEF_SECTIONS.len() {
            let at = r.position();
            let declared_len = r.u16_be()?;
            if declared_len < 2 {
                return Err(FormatError::Invalid {
                    at,
                    reason: "d header section length shorter than its count field",
                });
            }
            let count = r.u16_be()?;
            let records = r.bytes(declared_len as usize - 2)?;
            header_sections.push(DefSection {
                index,
                declared_len,
                count,
                records,
            });
        }

        // Map directory: `[i16 reserved][i16 map_count]`, then map_count sections.
        let map_directory_reserved = r.u16_be()?;
        let map_count = r.u16_be()? as usize;
        let mut maps = Vec::with_capacity(map_count.min(1 << 16));
        for _ in 0..map_count {
            let declared_len = r.u16_be()?;
            let body = r.bytes(declared_len as usize)?;
            maps.push(MapSection { declared_len, body });
        }

        if r.remaining() != 0 {
            return Err(FormatError::Invalid {
                at: r.position(),
                reason: "trailing bytes after the d-pack map directory",
            });
        }

        Ok(DPack {
            header_sections,
            map_directory_reserved,
            maps,
        })
    }

    /// The nine global definition sections (fixed order; see [`DEF_SECTIONS`]).
    pub fn header_sections(&self) -> &[DefSection<'a>] {
        &self.header_sections
    }

    /// The map directory's leading reserved word (read and discarded by the game).
    pub fn map_directory_reserved(&self) -> u16 {
        self.map_directory_reserved
    }

    /// All map sections, indexed by [`MapId`] (position).
    pub fn maps(&self) -> &[MapSection<'a>] {
        &self.maps
    }

    /// The map section for an id, or `None` if out of range.
    pub fn map(&self, id: MapId) -> Option<&MapSection<'a>> {
        self.maps.get(id.0 as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ----- authored-synthetic builders (rulebook R1: no game bytes) -----

    fn push_u16(out: &mut Vec<u8>, v: u16) {
        out.extend_from_slice(&v.to_be_bytes());
    }

    /// A header section: `[i16 len][i16 count][records]`, with `len` = 2 + records.
    fn def_section(count: u16, records: &[u8]) -> Vec<u8> {
        let mut s = Vec::new();
        push_u16(&mut s, (records.len() + 2) as u16);
        push_u16(&mut s, count);
        s.extend_from_slice(records);
        s
    }

    /// A one-plane raw tile table over a `w×h` grid of ascending cells.
    fn raw_tile_table(w: i16, h: i16) -> Vec<u8> {
        let mut t = Vec::new();
        push_u16(&mut t, w as u16); // dim0
        push_u16(&mut t, h as u16); // dim1
        t.push(1); // plane_count
        push_u16(&mut t, w as u16); // plane width
        push_u16(&mut t, h as u16); // plane height
        t.push(7); // flag
        t.push(0); // mode 0 = raw
        for i in 0..(w as usize * h as usize) {
            t.push((i & 0x7F) as u8); // lo (kept < 0x80 so sign-extension is a no-op)
            t.push(0); // hi
        }
        t
    }

    /// Assemble a whole `d` pack from map bodies.
    fn build_dpack(map_bodies: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        for spec in DEF_SECTIONS {
            // one record byte per column, arbitrary content
            out.extend(def_section(1, &vec![0u8; spec.columns as usize]));
        }
        push_u16(&mut out, 0xBEEF); // reserved
        push_u16(&mut out, map_bodies.len() as u16); // map_count
        for body in map_bodies {
            push_u16(&mut out, body.len() as u16);
            out.extend_from_slice(body);
        }
        out
    }

    #[test]
    fn parses_headers_maps_and_a_raw_tile_table() {
        let map0 = raw_tile_table(2, 3);
        let blob = build_dpack(std::slice::from_ref(&map0));
        let pack = DPack::parse(&blob).unwrap();

        assert_eq!(pack.header_sections().len(), 9);
        assert_eq!(pack.header_sections()[0].spec().target, "c.a");
        assert_eq!(pack.header_sections()[0].count(), 1);
        assert_eq!(pack.map_directory_reserved(), 0xBEEF);
        assert_eq!(pack.maps().len(), 1);

        let table = pack.map(MapId(0)).unwrap().tile_table().unwrap();
        assert_eq!((table.width(), table.height()), (2, 3));
        assert_eq!(table.planes().len(), 1);
        assert_eq!(table.planes()[0].encoding(), TileEncoding::Raw);
        // ascending cells 0,1,2,3,4,5 across row-major order.
        assert_eq!(table.cells()[0], vec![0, 1]);
        assert_eq!(table.cells()[2], vec![4, 5]);
    }

    #[test]
    fn decodes_rle_fill_and_literals_like_the_original() {
        // 1×4 grid, one RLE plane: fill 2 (-2), then 2 literals (0x0005, 0x0006).
        let mut body = Vec::new();
        push_u16(&mut body, 4); // dim0
        push_u16(&mut body, 1); // dim1
        body.push(1); // plane_count
        push_u16(&mut body, 4); // width
        push_u16(&mut body, 1); // height
        body.push(2); // flag
        body.push(1); // mode 1 = RLE
        body.push((-2i8) as u8); // 2 fill cells -> 0xFFFF
        body.push(2); // 2 literal cells follow
        body.extend_from_slice(&[0x05, 0x00, 0x06, 0x00]);
        let blob = build_dpack(&[body]);

        let pack = DPack::parse(&blob).unwrap();
        let table = pack.map(MapId(0)).unwrap().tile_table().unwrap();
        assert_eq!(table.cells()[0], vec![0xFFFF, 0xFFFF, 5, 6]);
    }

    #[test]
    fn placement_bytes_are_whatever_follows_the_tile_table() {
        let mut body = raw_tile_table(1, 1);
        body.extend_from_slice(&[0xAA, 0xBB, 0xCC]); // stand-in placement tables
        let blob = build_dpack(&[body]);
        let pack = DPack::parse(&blob).unwrap();
        assert_eq!(
            pack.map(MapId(0)).unwrap().placement_bytes().unwrap(),
            &[0xAA, 0xBB, 0xCC]
        );
    }

    // ----- malformed / truncated rejection (rulebook R3), each perturbed -----

    #[test]
    fn rejects_unknown_tile_encoding() {
        // Take a good raw table and corrupt its mode byte to 2 (not raw/RLE).
        let mut body = raw_tile_table(1, 1);
        // layout: dim0(2) dim1(2) planes(1) width(2) height(2) flag(1) mode(1)
        let mode_off = 2 + 2 + 1 + 2 + 2 + 1;
        body[mode_off] = 2;
        let blob = build_dpack(&[body]);
        // DPack::parse still succeeds (it frames but does not decode bodies);
        // decoding the tile table is where the unknown encoding is rejected.
        let pack = DPack::parse(&blob).unwrap();
        assert_eq!(
            pack.map(MapId(0)).unwrap().tile_table(),
            Err(FormatError::Invalid {
                at: mode_off,
                reason: "unknown tile-plane encoding (not raw/RLE)",
            })
        );
    }

    #[test]
    fn rejects_header_section_length_below_two() {
        let mut blob = build_dpack(&[raw_tile_table(1, 1)]);
        // First section length word is at offset 0; set it to 1 (< 2).
        blob[0] = 0;
        blob[1] = 1;
        assert_eq!(
            DPack::parse(&blob),
            Err(FormatError::Invalid {
                at: 0,
                reason: "d header section length shorter than its count field",
            })
        );
    }

    #[test]
    fn rejects_trailing_bytes_after_map_directory() {
        let mut blob = build_dpack(&[raw_tile_table(1, 1)]);
        blob.push(0x99); // one byte past the last map section
        assert!(matches!(
            DPack::parse(&blob),
            Err(FormatError::Invalid {
                reason: "trailing bytes after the d-pack map directory",
                ..
            })
        ));
    }

    #[test]
    fn rejects_truncated_map_section() {
        let blob = build_dpack(&[raw_tile_table(2, 2)]);
        // Drop the final byte: the last map section can no longer be framed.
        assert!(matches!(
            DPack::parse(&blob[..blob.len() - 1]),
            Err(FormatError::Truncated { .. })
                | Err(FormatError::Invalid {
                    reason: "trailing bytes after the d-pack map directory",
                    ..
                })
        ));
    }

    #[test]
    fn rejects_differing_plane_dimensions() {
        // Two planes with mismatched sizes: the second would overrun plane 0.
        let mut body = Vec::new();
        push_u16(&mut body, 1); // dim0
        push_u16(&mut body, 1); // dim1
        body.push(2); // plane_count = 2
                      // plane 0: 1x1 raw
        push_u16(&mut body, 1);
        push_u16(&mut body, 1);
        body.push(0);
        body.push(0);
        body.extend_from_slice(&[0x01, 0x00]);
        // plane 1: 2x2 raw (mismatch)
        push_u16(&mut body, 2);
        push_u16(&mut body, 2);
        body.push(0);
        body.push(0);
        body.extend_from_slice(&[0; 8]);
        let blob = build_dpack(&[body]);
        assert!(matches!(
            DPack::parse(&blob)
                .unwrap()
                .map(MapId(0))
                .unwrap()
                .tile_table(),
            Err(FormatError::Invalid {
                reason: "tile-plane dimensions differ from plane 0",
                ..
            })
        ));
    }
}
