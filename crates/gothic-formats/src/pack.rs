//! Extension-less data packs (`a`, `c`, `d`, `f`, `i`, `ldf`, `mi`).
//!
//! These siblings of `c.class`/`d.class` are *data*, not classes. Phase 1 decoded
//! four of them confidently; the rest are characterized as hypotheses below and
//! in `docs/FORMATS.md`, and get no speculative parser (rulebook R10/R14).
//!
//! | pack  | size (baseline) | status     | meaning |
//! |-------|-----------------|------------|---------|
//! | `i`   | 122109          | **decoded** | packed sprite atlas ([`ImagePack`]) |
//! | `c`   | 124             | **decoded** | 30-colour palette ([`Palette`]) |
//! | `ldf` | 6               | **decoded** | language descriptor ([`LangDescriptor`]) |
//! | `mi`  | 51 (RU only)    | **decoded** | carrier analytics URL ([`EventUrl`]) |
//! | `d`   | 97550           | hypothesis  | build-constant world/level or master sprite table |
//! | `a`   | 8066            | hypothesis  | fixed-record table, `0xFFFF` = null index |
//! | `f`   | 8               | hypothesis  | build-constant config: four big-endian u16 (`3, 98, 522, 82`) |
//!
//! `d`, `c`, `f`, `ldf` are byte-identical across builds except for `ldf`'s
//! language code; `i` is absent from the builds that ship loose `NNN.png` files,
//! confirming it is the packed form of exactly those sprites.

use crate::{FormatError, Reader};

/// PNG's 8-byte file signature.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

// ===========================================================================
// `i` — packed sprite atlas
// ===========================================================================

/// Sprite slot number, shared with the loose `NNN.png` naming in the builds that
/// do not pack (rulebook R10: newtype every id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpriteId(pub u16);

/// One embedded image: its slot id and the raw PNG bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteImage<'a> {
    pub id: SpriteId,
    pub png: &'a [u8],
}

/// The `i` pack: a directory of sprite ids followed by length-framed PNGs.
///
/// ```text
/// [u16 BE field0]                unknown; reserved (see docs)
/// [u16 BE count]
/// [count × u16 BE slot_id]       directory (ids, ascending)
/// count records:
///   [u16 BE slot_id]             repeats the directory id (self-check)
///   [u16 BE png_len]
///   [u16 BE flags]               always 0 in the corpus
///   [png_len bytes]              a complete PNG
/// [u16 BE 0x7FFF][u16 0][u16 0]  terminator sentinel
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagePack<'a> {
    field0: u16,
    images: Vec<SpriteImage<'a>>,
}

/// The sentinel slot id that marks the end of the image record list.
const IMAGE_TERMINATOR: u16 = 0x7FFF;

impl<'a> ImagePack<'a> {
    /// Parse an `i` pack. Rejects a bad directory/record mismatch, a non-PNG
    /// payload, a missing terminator, or trailing bytes with a typed error.
    pub fn parse(data: &'a [u8]) -> Result<ImagePack<'a>, FormatError> {
        let mut r = Reader::new(data);
        let field0 = r.u16_be()?;
        let count = r.u16_be()? as usize;

        let mut directory = Vec::with_capacity(count);
        for _ in 0..count {
            directory.push(r.u16_be()?);
        }

        let mut images = Vec::with_capacity(count);
        for &dir_id in &directory {
            let rec_at = r.position();
            let slot = r.u16_be()?;
            if slot != dir_id {
                return Err(FormatError::Invalid {
                    at: rec_at,
                    reason: "image record id disagrees with the directory",
                });
            }
            let png_len = r.u16_be()? as usize;
            let _flags = r.u16_be()?;
            let png_at = r.position();
            let png = r.bytes(png_len)?;
            if png.len() < PNG_SIGNATURE.len() || png[..8] != PNG_SIGNATURE {
                return Err(FormatError::Invalid {
                    at: png_at,
                    reason: "image record payload is not a PNG",
                });
            }
            images.push(SpriteImage {
                id: SpriteId(slot),
                png,
            });
        }

        // Terminator sentinel: 0x7FFF then two zero words.
        let term_at = r.position();
        if r.u16_be()? != IMAGE_TERMINATOR {
            return Err(FormatError::Invalid {
                at: term_at,
                reason: "missing image-pack terminator (0x7FFF)",
            });
        }
        let _ = r.u16_be()?;
        let _ = r.u16_be()?;
        if r.remaining() != 0 {
            return Err(FormatError::Invalid {
                at: r.position(),
                reason: "trailing bytes after image-pack terminator",
            });
        }

        Ok(ImagePack { field0, images })
    }

    /// The unknown leading header word.
    pub fn field0(&self) -> u16 {
        self.field0
    }

    /// All images in stored order.
    pub fn images(&self) -> &[SpriteImage<'a>] {
        &self.images
    }

    /// Number of images.
    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// Whether the pack holds no images.
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    /// The PNG bytes for a slot id, or `None` if the slot is absent.
    pub fn get(&self, id: SpriteId) -> Option<&'a [u8]> {
        self.images.iter().find(|im| im.id == id).map(|im| im.png)
    }
}

// ===========================================================================
// `c` — colour palette
// ===========================================================================

/// The `c` pack: a big-endian `u32` count followed by that many `0xAARRGGBB`
/// entries (the high byte is 0 for opaque colours; `0xFF`/`0x80` appear as flags
/// on a few entries). `4 + count*4` equals the file length exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    colors: Vec<u32>,
}

impl Palette {
    /// Parse a `c` palette. Rejects a count that overruns or underruns the blob.
    pub fn parse(data: &[u8]) -> Result<Palette, FormatError> {
        let mut r = Reader::new(data);
        let count = r.u32_be()? as usize;
        let mut colors = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            colors.push(r.u32_be()?);
        }
        if r.remaining() != 0 {
            return Err(FormatError::Invalid {
                at: r.position(),
                reason: "trailing bytes after palette entries",
            });
        }
        Ok(Palette { colors })
    }

    /// The `0xAARRGGBB` entries.
    pub fn colors(&self) -> &[u32] {
        &self.colors
    }

    /// Number of colours.
    pub fn len(&self) -> usize {
        self.colors.len()
    }

    /// Whether the palette is empty.
    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }
}

// ===========================================================================
// `ldf` — language descriptor
// ===========================================================================

/// The `ldf` pack: the build's authoritative language declaration.
///
/// ```text
/// [u8 version=1][u8 code_count=1][ per code: u8 len, len ASCII bytes, u8 0x00 ]
/// ```
///
/// The baseline reads `01 01 02 "EN" 00`; the RU/zip builds read `"RU"`/`"DE"`.
/// This is the honest per-build language key — unlike the `<LANG>.*.lng`
/// *filenames*, which lie (the "PL" build's descriptor says `EN` yet its text is
/// Polish; the "DE" build's says `DE` yet its text is Chinese). Semantics come
/// from this datum, never the filename (rulebook R10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LangDescriptor {
    version: u8,
    codes: Vec<String>,
}

impl LangDescriptor {
    /// Parse an `ldf` descriptor. Rejects a non-ASCII code or trailing bytes.
    pub fn parse(data: &[u8]) -> Result<LangDescriptor, FormatError> {
        let mut r = Reader::new(data);
        let version = r.u8()?;
        let code_count = r.u8()? as usize;
        let mut codes = Vec::with_capacity(code_count);
        for _ in 0..code_count {
            let len = r.u8()? as usize;
            let at = r.position();
            let raw = r.bytes(len)?;
            let code = std::str::from_utf8(raw).map_err(|_| FormatError::Invalid {
                at,
                reason: "non-UTF-8 language code in ldf",
            })?;
            let nul_at = r.position();
            if r.u8()? != 0 {
                return Err(FormatError::Invalid {
                    at: nul_at,
                    reason: "language code not null-terminated in ldf",
                });
            }
            codes.push(code.to_owned());
        }
        if r.remaining() != 0 {
            return Err(FormatError::Invalid {
                at: r.position(),
                reason: "trailing bytes after ldf codes",
            });
        }
        Ok(LangDescriptor { version, codes })
    }

    /// The descriptor version byte (`1` in the corpus).
    pub fn version(&self) -> u8 {
        self.version
    }

    /// All declared language codes.
    pub fn codes(&self) -> &[String] {
        &self.codes
    }

    /// The primary (first) language code, e.g. `"EN"`.
    pub fn primary(&self) -> Option<&str> {
        self.codes.first().map(String::as_str)
    }
}

// ===========================================================================
// `mi` — carrier analytics URL
// ===========================================================================

/// The `mi` pack (RU build only): a big-endian `u16`-length-prefixed ASCII URL,
/// e.g. `http://wapg.playfon.ru/event.php?v=277&d=7977004` — a carrier event ping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventUrl {
    url: String,
}

impl EventUrl {
    /// Parse an `mi` pack. Rejects a length that overruns, a non-UTF-8 body, or
    /// trailing bytes.
    pub fn parse(data: &[u8]) -> Result<EventUrl, FormatError> {
        let mut r = Reader::new(data);
        let len = r.u16_be()? as usize;
        let at = r.position();
        let raw = r.bytes(len)?;
        let url = std::str::from_utf8(raw)
            .map_err(|_| FormatError::Invalid {
                at,
                reason: "non-UTF-8 body in mi url",
            })?
            .to_owned();
        if r.remaining() != 0 {
            return Err(FormatError::Invalid {
                at: r.position(),
                reason: "trailing bytes after mi url",
            });
        }
        Ok(EventUrl { url })
    }

    /// The decoded URL.
    pub fn url(&self) -> &str {
        &self.url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ------- ImagePack -------

    fn tiny_png() -> Vec<u8> {
        // A signature plus a stub body — enough for the pack's PNG check without
        // shipping any real game image (rulebook R1).
        let mut p = PNG_SIGNATURE.to_vec();
        p.extend_from_slice(b"\x00\x00\x00\x00IEND\xae\x42\x60\x82");
        p
    }

    fn build_imagepack(field0: u16, entries: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&field0.to_be_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_be_bytes());
        for (id, _) in entries {
            out.extend_from_slice(&id.to_be_bytes());
        }
        for (id, png) in entries {
            out.extend_from_slice(&id.to_be_bytes());
            out.extend_from_slice(&(png.len() as u16).to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes()); // flags
            out.extend_from_slice(png);
        }
        out.extend_from_slice(&IMAGE_TERMINATOR.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out
    }

    #[test]
    fn parses_image_pack() {
        let png = tiny_png();
        let blob = build_imagepack(0xABCD, &[(0, png.clone()), (100, png.clone())]);
        let pack = ImagePack::parse(&blob).unwrap();
        assert_eq!(pack.field0(), 0xABCD);
        assert_eq!(pack.len(), 2);
        assert_eq!(pack.get(SpriteId(100)), Some(png.as_slice()));
        assert_eq!(pack.get(SpriteId(7)), None);
    }

    #[test]
    fn image_pack_rejects_directory_record_mismatch() {
        let png = tiny_png();
        let mut blob = build_imagepack(0, &[(5, png)]);
        // Flip the record's id (second occurrence of the id) so it disagrees with
        // the directory. Directory id is at offset 4; record id at offset 6.
        blob[7] ^= 0xFF;
        assert!(matches!(
            ImagePack::parse(&blob),
            Err(FormatError::Invalid {
                reason: "image record id disagrees with the directory",
                ..
            })
        ));
    }

    #[test]
    fn image_pack_rejects_non_png_payload() {
        let bad = b"not-a-png-payload".to_vec();
        let blob = build_imagepack(0, &[(1, bad)]);
        assert!(matches!(
            ImagePack::parse(&blob),
            Err(FormatError::Invalid {
                reason: "image record payload is not a PNG",
                ..
            })
        ));
    }

    #[test]
    fn image_pack_rejects_missing_terminator() {
        let png = tiny_png();
        let mut blob = build_imagepack(0, &[(1, png)]);
        let n = blob.len();
        blob[n - 6] ^= 0xFF; // corrupt the sentinel's high byte
        assert!(matches!(
            ImagePack::parse(&blob),
            Err(FormatError::Invalid {
                reason: "missing image-pack terminator (0x7FFF)",
                ..
            })
        ));
    }

    #[test]
    fn image_pack_rejects_truncation() {
        let png = tiny_png();
        let blob = build_imagepack(0, &[(1, png)]);
        assert!(matches!(
            ImagePack::parse(&blob[..blob.len() - 10]),
            Err(FormatError::Truncated { .. }) | Err(FormatError::Invalid { .. })
        ));
    }

    // ------- Palette -------

    fn build_palette(colors: &[u32]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(colors.len() as u32).to_be_bytes());
        for c in colors {
            out.extend_from_slice(&c.to_be_bytes());
        }
        out
    }

    #[test]
    fn parses_palette() {
        let blob = build_palette(&[0x00FFFFFF, 0x00004400, 0xFF000000]);
        let pal = Palette::parse(&blob).unwrap();
        assert_eq!(pal.len(), 3);
        assert_eq!(pal.colors(), &[0x00FFFFFF, 0x00004400, 0xFF000000]);
    }

    #[test]
    fn palette_rejects_short_count() {
        // Claim 4 colours but only ship 1.
        let mut blob = build_palette(&[0x00112233]);
        blob[3] = 0x04;
        assert!(matches!(
            Palette::parse(&blob),
            Err(FormatError::Truncated { .. })
        ));
    }

    #[test]
    fn palette_rejects_trailing_bytes() {
        let mut blob = build_palette(&[0x00112233]);
        blob.push(0x99);
        assert!(matches!(
            Palette::parse(&blob),
            Err(FormatError::Invalid {
                reason: "trailing bytes after palette entries",
                ..
            })
        ));
    }

    // ------- LangDescriptor -------

    fn build_ldf(code: &str) -> Vec<u8> {
        let mut out = vec![1u8, 1u8, code.len() as u8];
        out.extend_from_slice(code.as_bytes());
        out.push(0);
        out
    }

    #[test]
    fn parses_ldf() {
        for code in ["EN", "RU", "DE"] {
            let ld = LangDescriptor::parse(&build_ldf(code)).unwrap();
            assert_eq!(ld.version(), 1);
            assert_eq!(ld.primary(), Some(code));
        }
    }

    #[test]
    fn ldf_rejects_missing_null_terminator() {
        let mut blob = build_ldf("EN");
        let n = blob.len();
        blob[n - 1] = b'!'; // not a NUL
        assert!(matches!(
            LangDescriptor::parse(&blob),
            Err(FormatError::Invalid {
                reason: "language code not null-terminated in ldf",
                ..
            })
        ));
    }

    #[test]
    fn ldf_rejects_truncated_code() {
        // len says 2 but only 1 byte follows.
        let blob = [1u8, 1u8, 2u8, b'E'];
        assert!(matches!(
            LangDescriptor::parse(&blob),
            Err(FormatError::Truncated { .. })
        ));
    }

    // ------- EventUrl -------

    fn build_mi(url: &str) -> Vec<u8> {
        let mut out = (url.len() as u16).to_be_bytes().to_vec();
        out.extend_from_slice(url.as_bytes());
        out
    }

    #[test]
    fn parses_mi_url() {
        let url = "http://wapg.playfon.ru/event.php?v=277&d=7977004";
        let mi = EventUrl::parse(&build_mi(url)).unwrap();
        assert_eq!(mi.url(), url);
    }

    #[test]
    fn mi_rejects_length_overrun() {
        let mut blob = build_mi("abc");
        blob[1] = 0x40; // claim 64 bytes; only 3 present
        assert!(matches!(
            EventUrl::parse(&blob),
            Err(FormatError::Truncated { .. })
        ));
    }

    #[test]
    fn mi_rejects_trailing_bytes() {
        let mut blob = build_mi("abc");
        blob.push(b'X');
        assert!(matches!(
            EventUrl::parse(&blob),
            Err(FormatError::Invalid {
                reason: "trailing bytes after mi url",
                ..
            })
        ));
    }
}
