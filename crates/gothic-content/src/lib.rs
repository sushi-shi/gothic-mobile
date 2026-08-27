//! `gothic-content` — the Phase 4a content-import layer.
//!
//! [`ContentDatabase::import_jar`] takes one OFFICIAL build's JAR bytes and
//! routes every member through the Phase-1 [`gothic_formats`] parsers into typed,
//! id-stable, content-addressed asset arenas. This is the *faithful decode /
//! preprocessing* half of Phase 4 (JAR -> arenas). The authored-definitions /
//! game-balance half is deferred until Phases 2-3 supply game semantics; no
//! gameplay data is invented here.
//!
//! ## Import graph
//!
//! ```text
//!                       import_jar(bytes)
//!                              │
//!            sha256 ──► known_builds::identify ──► build_id + content_language
//!                              │
//!               zip::ZipArchive (in-process, no shelling out)
//!                              │  every member, once, into memory
//!                              ▼
//!   ┌───────────────── route on the member's basename ─────────────────┐
//!   │ <LANG>.<FILE>.lng ─► gothic_formats::lng ─► strings[LngFile]      │
//!   │                       (slot count asserted == LngFile::expected)  │
//!   │ NNN.mdl           ─► gothic_formats::mdl ─► models[ModelId]       │
//!   │ i  (packed atlas) ─► pack::ImagePack ─┐                           │
//!   │ NNN.png (loose)   ─► (numeric stem)  ─┼► png decode ─► sprites[SpriteId]
//!   │ name.png (loose)  ─► (non-numeric)   ─┴► png decode ─► named_images[name]
//!   │ c                 ─► pack::Palette       ─► palette                │
//!   │ ldf               ─► pack::LangDescriptor ─► declared language code │
//!   │ mi                ─► pack::EventUrl       ─► event_url              │
//!   │ a / d / f         ─► (undecoded packs)    ─► raw_packs (kept whole) │
//!   │ *.class, META-INF, *.mid, *.amr ─► ignored (code / host media)     │
//!   └───────────────────────────────────────────────────────────────────┘
//! ```
//!
//! A build ships **either** the packed `i` atlas **or** loose `NNN.png` slots,
//! never both (see `docs/FORMATS.md`); import enforces that dichotomy and rejects
//! a build that mixes the two. Every id is a newtype and every enum a closed set
//! (rulebook R10); a malformed member yields a typed [`ImportError`], never a
//! panic or a coerced default.
//!
//! ## Boundary note
//!
//! The decoded sprite type is [`gothic_me::Image`] (the shared ARGB buffer), so
//! this shipped `crates/` library currently depends on the `gothic-me` crate,
//! which lives in the `transliteration/` tree. That crosses the
//! "production must not depend on transliteration at runtime" boundary in
//! `docs/REPOSITORY_STRUCTURE.md`; it is deliberate for now (the `Image` type is
//! shared infrastructure) and flagged in `docs/CONTENT.md` for review — the type
//! may later move to a neutral shared crate.

use std::collections::BTreeMap;
use std::io::Read;

use gothic_formats::lng::LngTable;
use gothic_formats::mdl::MdlHeader;
use gothic_formats::pack::{EventUrl, ImagePack, LangDescriptor, Palette};
use gothic_formats::FormatError;
use gothic_me::Image;
use thiserror::Error;

pub mod decode;
pub mod ids;
pub mod known_builds;

pub use ids::{ContentLanguage, LngFile, ModelId, PaletteId, SpriteId, StringId};
pub use known_builds::KnownBuild;

/// A `.mdl` model: its validated header fields plus the still-opaque record body
/// owned as bytes. Phase 1 does not decode the body, so it is kept verbatim for a
/// later pass rather than schematized from a guess (rulebook R10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    lead: u16,
    element_count: u16,
    sub_count: u8,
    body: Vec<u8>,
}

impl Model {
    /// The big-endian lead word (`0x0000` in every corpus blob).
    pub fn lead(&self) -> u16 {
        self.lead
    }
    /// The primitive count from the header.
    pub fn element_count(&self) -> u16 {
        self.element_count
    }
    /// The frame/part sub-count byte.
    pub fn sub_count(&self) -> u8 {
        self.sub_count
    }
    /// The raw, undecoded record body.
    pub fn body(&self) -> &[u8] {
        &self.body
    }
}

/// A typed failure from [`ContentDatabase::import_jar`]. Every malformed input
/// produces one of these; the importer never panics and never coerces a bad
/// member into a default (rulebook R10).
#[derive(Debug, Error)]
pub enum ImportError {
    /// The bytes are not a readable zip/JAR archive.
    #[error("could not open JAR as a zip archive: {0}")]
    Zip(String),
    /// A member could not be read out of the archive.
    #[error("could not read zip member {member:?}: {reason}")]
    MemberRead { member: String, reason: String },
    /// A Phase-1 parser rejected a member.
    #[error("malformed {kind} in member {member:?}: {source}")]
    Format {
        kind: &'static str,
        member: String,
        #[source]
        source: FormatError,
    },
    /// A PNG member failed to decode.
    #[error("PNG decode failed for member {member:?}: {reason}")]
    Png { member: String, reason: String },
    /// A `.lng` member's file token is not one of the five known files.
    #[error("member {member:?} is a .lng with an unrecognized file token")]
    UnknownLngFile { member: String },
    /// A `.lng` file's slot count disagrees with the cross-language invariant.
    #[error("{file:?} has {found} string slots, expected {expected} (member {member:?})")]
    StringCount {
        file: LngFile,
        member: String,
        found: usize,
        expected: usize,
    },
    /// The build ships both a packed `i` atlas and loose numbered PNGs.
    #[error("build ships both a packed `i` atlas and loose numbered PNGs; the image sources are mutually exclusive")]
    MixedImageSources,
    /// The same id/slot was defined twice.
    #[error("duplicate {kind} {member:?} in the JAR")]
    DuplicateMember { kind: &'static str, member: String },
    /// A `.mdl`/numbered-`.png` member has a non-numeric or out-of-range stem.
    #[error("member {member:?} does not carry a valid numeric slot id")]
    BadSlot { member: String },
}

/// The imported, id-stable content of one build.
#[derive(Debug, Clone)]
pub struct ContentDatabase {
    build_id: Option<&'static str>,
    content_language: Option<ContentLanguage>,
    declared_code: Option<String>,
    sprites: BTreeMap<SpriteId, Image>,
    named_images: BTreeMap<String, Image>,
    strings: BTreeMap<LngFile, LngTable>,
    palette: Vec<u32>,
    models: BTreeMap<ModelId, Model>,
    event_url: Option<String>,
    raw_packs: BTreeMap<String, Vec<u8>>,
}

impl ContentDatabase {
    /// Import one OFFICIAL build's JAR into typed asset arenas.
    ///
    /// The JAR is read in-process (rulebook: no shelling out). Each member is
    /// routed to its Phase-1 parser; a malformed member returns a typed
    /// [`ImportError`]. The build is content-addressed so its reconciled language
    /// (`builds.toml`) can be recorded even though the `ldf` code and filenames
    /// lie in three of the five official builds.
    pub fn import_jar(bytes: &[u8]) -> Result<ContentDatabase, ImportError> {
        let known = known_builds::identify(bytes);

        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
            .map_err(|e| ImportError::Zip(e.to_string()))?;

        // Read every member once (JARs are a few hundred KB).
        let mut members: Vec<(String, Vec<u8>)> = Vec::with_capacity(archive.len());
        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| ImportError::Zip(e.to_string()))?;
            if file.is_dir() {
                continue;
            }
            let name = file.name().to_owned();
            let mut data = Vec::with_capacity(file.size() as usize);
            file.read_to_end(&mut data)
                .map_err(|e| ImportError::MemberRead {
                    member: name.clone(),
                    reason: e.to_string(),
                })?;
            members.push((name, data));
        }

        // Enforce the EITHER-`i`-OR-loose-PNG dichotomy before decoding anything.
        let has_i = members.iter().any(|(n, _)| basename(n) == "i");
        let has_loose_numeric = members
            .iter()
            .any(|(n, _)| numeric_png_slot(basename(n)).is_some());
        if has_i && has_loose_numeric {
            return Err(ImportError::MixedImageSources);
        }

        let mut declared_code: Option<String> = None;
        let mut palette: Option<Vec<u32>> = None;
        let mut event_url: Option<String> = None;
        let mut sprites: BTreeMap<SpriteId, Image> = BTreeMap::new();
        let mut named_images: BTreeMap<String, Image> = BTreeMap::new();
        let mut strings: BTreeMap<LngFile, LngTable> = BTreeMap::new();
        let mut models: BTreeMap<ModelId, Model> = BTreeMap::new();
        let mut raw_packs: BTreeMap<String, Vec<u8>> = BTreeMap::new();

        for (name, data) in &members {
            let base = basename(name);

            // Code and archive metadata are Phase-2 concerns, not content.
            if name.starts_with("META-INF/") || base == "MANIFEST.MF" || base.ends_with(".class") {
                continue;
            }
            // Music/SFX are standard media the host MMAPI layer decodes (R9).
            if base.ends_with(".mid") || base.ends_with(".amr") {
                continue;
            }

            // `.lng` localization tables.
            if let Some(stem) = base.strip_suffix(".lng") {
                // `<LANG>.<FILE>` — the LANG prefix is unreliable, so identity is
                // the FILE token only (rulebook R10/R11).
                let token = stem.split_once('.').map(|(_, f)| f).unwrap_or(stem);
                let file =
                    LngFile::from_token(token).ok_or_else(|| ImportError::UnknownLngFile {
                        member: name.clone(),
                    })?;
                let table = LngTable::parse(data).map_err(|source| ImportError::Format {
                    kind: ".lng",
                    member: name.clone(),
                    source,
                })?;
                if table.len() != file.expected_slots() {
                    return Err(ImportError::StringCount {
                        file,
                        member: name.clone(),
                        found: table.len(),
                        expected: file.expected_slots(),
                    });
                }
                if strings.insert(file, table).is_some() {
                    return Err(ImportError::DuplicateMember {
                        kind: ".lng file",
                        member: file.token().to_owned(),
                    });
                }
                continue;
            }

            // `.mdl` models.
            if let Some(stem) = base.strip_suffix(".mdl") {
                let id = stem.parse::<u16>().map_err(|_| ImportError::BadSlot {
                    member: name.clone(),
                })?;
                let header = MdlHeader::parse(data).map_err(|source| ImportError::Format {
                    kind: ".mdl",
                    member: name.clone(),
                    source,
                })?;
                let model = Model {
                    lead: header.lead(),
                    element_count: header.element_count(),
                    sub_count: header.sub_count(),
                    body: header.body().to_vec(),
                };
                if models.insert(ModelId(id), model).is_some() {
                    return Err(ImportError::DuplicateMember {
                        kind: ".mdl",
                        member: name.clone(),
                    });
                }
                continue;
            }

            // Loose PNGs: numbered ones are sprite slots, the rest are named
            // images (splash/icon).
            if let Some(stem) = base.strip_suffix(".png") {
                let image = decode::png_to_image(data).map_err(|reason| ImportError::Png {
                    member: name.clone(),
                    reason,
                })?;
                if !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_digit()) {
                    let id = stem.parse::<u16>().map_err(|_| ImportError::BadSlot {
                        member: name.clone(),
                    })?;
                    if sprites.insert(SpriteId(id), image).is_some() {
                        return Err(ImportError::DuplicateMember {
                            kind: "sprite slot",
                            member: name.clone(),
                        });
                    }
                } else if named_images.insert(stem.to_owned(), image).is_some() {
                    return Err(ImportError::DuplicateMember {
                        kind: "named image",
                        member: name.clone(),
                    });
                }
                continue;
            }

            // Extension-less packs.
            match base {
                "i" => {
                    let pack = ImagePack::parse(data).map_err(|source| ImportError::Format {
                        kind: "i pack",
                        member: name.clone(),
                        source,
                    })?;
                    for sprite in pack.images() {
                        let image = decode::png_to_image(sprite.png).map_err(|reason| {
                            ImportError::Png {
                                member: format!("{name}#{}", sprite.id.0),
                                reason,
                            }
                        })?;
                        if sprites.insert(sprite.id, image).is_some() {
                            return Err(ImportError::DuplicateMember {
                                kind: "i pack slot",
                                member: format!("{name}#{}", sprite.id.0),
                            });
                        }
                    }
                }
                "c" => {
                    let parsed = Palette::parse(data).map_err(|source| ImportError::Format {
                        kind: "c palette",
                        member: name.clone(),
                        source,
                    })?;
                    if palette.is_some() {
                        return Err(ImportError::DuplicateMember {
                            kind: "c palette",
                            member: name.clone(),
                        });
                    }
                    palette = Some(parsed.colors().to_vec());
                }
                "ldf" => {
                    let ld = LangDescriptor::parse(data).map_err(|source| ImportError::Format {
                        kind: "ldf",
                        member: name.clone(),
                        source,
                    })?;
                    if declared_code.is_some() {
                        return Err(ImportError::DuplicateMember {
                            kind: "ldf",
                            member: name.clone(),
                        });
                    }
                    declared_code = Some(ld.primary().unwrap_or_default().to_owned());
                }
                "mi" => {
                    let ev = EventUrl::parse(data).map_err(|source| ImportError::Format {
                        kind: "mi",
                        member: name.clone(),
                        source,
                    })?;
                    if event_url.is_some() {
                        return Err(ImportError::DuplicateMember {
                            kind: "mi",
                            member: name.clone(),
                        });
                    }
                    event_url = Some(ev.url().to_owned());
                }
                "a" | "d" | "f" => {
                    // Phase-1 hypotheses with no decoder yet: keep the bytes whole
                    // so nothing is lost for a later pass (rulebook R10).
                    if raw_packs.contains_key(base) {
                        return Err(ImportError::DuplicateMember {
                            kind: "raw pack",
                            member: name.clone(),
                        });
                    }
                    raw_packs.insert(base.to_owned(), data.clone());
                }
                // Anything else is neither an arena kind nor recognized metadata;
                // leave it unrouted rather than decode or claim it.
                _ => {}
            }
        }

        Ok(ContentDatabase {
            build_id: known.map(|k| k.id),
            content_language: known.map(|k| k.language),
            declared_code,
            sprites,
            named_images,
            strings,
            palette: palette.unwrap_or_default(),
            models,
            event_url,
            raw_packs,
        })
    }

    /// The `builds.toml` id of the build, if it was content-addressed as one of
    /// the reviewed official payloads.
    pub fn build_id(&self) -> Option<&'static str> {
        self.build_id
    }

    /// The reconciled *actual* text language (from provenance), or `None` for a
    /// build we cannot content-address.
    pub fn content_language(&self) -> Option<ContentLanguage> {
        self.content_language
    }

    /// The language code declared by the build's `ldf` pack (e.g. `"EN"`). This
    /// can disagree with [`Self::content_language`]; the `ldf` code lies in three
    /// of the five official builds.
    pub fn declared_language_code(&self) -> Option<&str> {
        self.declared_code.as_deref()
    }

    /// A decoded sprite by slot id.
    pub fn sprite(&self, id: SpriteId) -> Option<&Image> {
        self.sprites.get(&id)
    }

    /// All sprites, keyed by slot id.
    pub fn sprites(&self) -> &BTreeMap<SpriteId, Image> {
        &self.sprites
    }

    /// Number of decoded sprite slots.
    pub fn sprite_count(&self) -> usize {
        self.sprites.len()
    }

    /// A decoded non-numbered image (splash/icon) by its member stem.
    pub fn named_image(&self, name: &str) -> Option<&Image> {
        self.named_images.get(name)
    }

    /// All named images, keyed by member stem.
    pub fn named_images(&self) -> &BTreeMap<String, Image> {
        &self.named_images
    }

    /// The parsed string table for a localization file.
    pub fn strings(&self, file: LngFile) -> Option<&LngTable> {
        self.strings.get(&file)
    }

    /// One localized string by file and slot.
    pub fn string(&self, file: LngFile, id: StringId) -> Option<&str> {
        self.strings.get(&file)?.get(id)
    }

    /// The build's colour palette (`0xAARRGGBB`).
    pub fn palette(&self) -> &[u32] {
        &self.palette
    }

    /// One palette colour by index.
    pub fn palette_color(&self, id: PaletteId) -> Option<u32> {
        self.palette.get(id.0 as usize).copied()
    }

    /// A model by id.
    pub fn model(&self, id: ModelId) -> Option<&Model> {
        self.models.get(&id)
    }

    /// All models, keyed by id.
    pub fn models(&self) -> &BTreeMap<ModelId, Model> {
        &self.models
    }

    /// The carrier analytics URL from the `mi` pack, if present (RU build only).
    pub fn event_url(&self) -> Option<&str> {
        self.event_url.as_deref()
    }

    /// The raw bytes of an as-yet-undecoded extension-less pack (`a`, `d`, `f`).
    pub fn raw_pack(&self, name: &str) -> Option<&[u8]> {
        self.raw_packs.get(name).map(Vec::as_slice)
    }
}

/// The last path component of a zip member name.
fn basename(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// If `base` is a purely-numeric `NNN.png`, its slot id — else `None`.
fn numeric_png_slot(base: &str) -> Option<u16> {
    let stem = base.strip_suffix(".png")?;
    if stem.is_empty() || !stem.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    stem.parse::<u16>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    // ---- synthetic JAR + member builders (rulebook R1: no game bytes) --------

    fn jar(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let opts =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            for (name, data) in entries {
                zw.start_file(*name, opts).unwrap();
                zw.write_all(data).unwrap();
            }
            zw.finish().unwrap();
        }
        buf
    }

    /// A `.lng` blob with `count` already-encoded slots.
    fn lng_blob(flag: u8, slots: &[&[u8]]) -> Vec<u8> {
        let count = slots.len();
        let base = 5 + 2 * count;
        let mut offsets = Vec::new();
        let mut pool = Vec::new();
        let mut cursor = base;
        for s in slots {
            offsets.push(cursor as u16);
            pool.extend_from_slice(s);
            cursor += s.len();
        }
        let total = base + 2 + pool.len();
        let mut out = Vec::new();
        out.extend_from_slice(&(total as u16).to_le_bytes());
        out.push(flag);
        out.extend_from_slice(&(count as u16).to_le_bytes());
        for o in &offsets {
            out.extend_from_slice(&o.to_le_bytes());
        }
        out.extend_from_slice(&((total - 2) as u16).to_le_bytes());
        out.extend_from_slice(&pool);
        out
    }

    /// A `.lng` blob with `count` empty slots (for the count invariant).
    fn empty_lng(count: usize) -> Vec<u8> {
        let empty: Vec<&[u8]> = vec![&b""[..]; count];
        lng_blob(2, &empty)
    }

    fn palette_blob(colors: &[u32]) -> Vec<u8> {
        let mut out = (colors.len() as u32).to_be_bytes().to_vec();
        for c in colors {
            out.extend_from_slice(&c.to_be_bytes());
        }
        out
    }

    fn ldf_blob(code: &str) -> Vec<u8> {
        let mut out = vec![1u8, 1u8, code.len() as u8];
        out.extend_from_slice(code.as_bytes());
        out.push(0);
        out
    }

    fn mdl_blob(element_count: u16, sub_count: u8, body: &[u8]) -> Vec<u8> {
        let mut out = 0u16.to_be_bytes().to_vec();
        out.extend_from_slice(&element_count.to_be_bytes());
        out.extend_from_slice(&[0x04, 0x11, 0x07]);
        out.push(sub_count);
        out.extend_from_slice(body);
        out
    }

    fn mi_blob(url: &str) -> Vec<u8> {
        let mut out = (url.len() as u16).to_be_bytes().to_vec();
        out.extend_from_slice(url.as_bytes());
        out
    }

    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    /// A real, decodable 1x1 RGBA PNG (the `png` encoder guarantees validity).
    fn tiny_png() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 1, 1);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[10, 20, 30, 255]).unwrap();
        }
        out
    }

    /// An `i` image pack over `(slot, png)` records.
    fn image_pack(entries: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut out = 0u16.to_be_bytes().to_vec(); // field0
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
        out.extend_from_slice(&0x7FFFu16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out
    }

    // ---- the happy path routes every kind ------------------------------------

    #[test]
    fn routes_all_kinds_into_arenas() {
        let png = tiny_png();
        let jar = jar(&[
            ("EN.MAIN.lng", empty_lng(499)),
            ("EN.QUESTS.lng", empty_lng(72)),
            ("c", palette_blob(&[0x00FF_FFFF, 0x0000_4400, 0xFF00_0000])),
            ("ldf", ldf_blob("EN")),
            ("100.mdl", mdl_blob(0x018e, 2, &[1, 2, 3])),
            ("101.mdl", mdl_blob(0x0042, 1, &[])),
            ("i", image_pack(&[(0, png.clone()), (100, png.clone())])),
            ("icon.png", png.clone()),
            ("a", vec![0xAA; 16]),
            ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\n".to_vec()),
            ("c.class", vec![0xCA, 0xFE, 0xBA, 0xBE]),
            ("00.mid", b"MThd fake".to_vec()),
        ]);

        let db = ContentDatabase::import_jar(&jar).unwrap();

        // Synthetic bytes are not an official payload.
        assert_eq!(db.build_id(), None);
        assert_eq!(db.content_language(), None);
        assert_eq!(db.declared_language_code(), Some("EN"));

        // Sprites from the `i` pack, keyed by slot id.
        assert_eq!(db.sprite_count(), 2);
        assert!(db.sprite(SpriteId(0)).is_some());
        assert!(db.sprite(SpriteId(100)).is_some());
        assert_eq!(db.sprite(SpriteId(0)).unwrap().width(), 1);

        // Named (non-numeric) image kept separately.
        assert!(db.named_image("icon").is_some());
        assert_eq!(db.sprite_count(), 2); // icon did not leak into sprites

        // Strings with the enforced counts.
        assert_eq!(db.strings(LngFile::Main).unwrap().len(), 499);
        assert_eq!(db.strings(LngFile::Quests).unwrap().len(), 72);

        // Palette / models / raw pack.
        assert_eq!(db.palette(), &[0x00FF_FFFF, 0x0000_4400, 0xFF00_0000]);
        assert_eq!(db.palette_color(PaletteId(1)), Some(0x0000_4400));
        assert_eq!(db.models().len(), 2);
        assert_eq!(db.model(ModelId(100)).unwrap().sub_count(), 2);
        assert_eq!(db.model(ModelId(100)).unwrap().body(), &[1, 2, 3]);
        assert_eq!(db.raw_pack("a"), Some(&[0xAA; 16][..]));

        // Ignored kinds landed nowhere.
        assert!(db.event_url().is_none());
        assert!(db.raw_pack("i").is_none());
    }

    #[test]
    fn routes_loose_numbered_pngs_as_sprites() {
        let png = tiny_png();
        let jar = jar(&[
            ("000.png", png.clone()),
            ("007.png", png.clone()),
            ("100.png", png.clone()),
            ("s00.png", png.clone()),
            ("c", palette_blob(&[0x00000000])),
        ]);
        let db = ContentDatabase::import_jar(&jar).unwrap();
        assert_eq!(db.sprite_count(), 3);
        assert!(db.sprite(SpriteId(0)).is_some());
        assert!(db.sprite(SpriteId(7)).is_some());
        assert!(db.sprite(SpriteId(100)).is_some());
        assert!(db.named_image("s00").is_some()); // splash stays out of sprites
    }

    #[test]
    fn routes_mi_and_raw_packs() {
        let jar = jar(&[
            ("mi", mi_blob("http://wapg.playfon.ru/event.php?v=277")),
            ("a", vec![1, 2, 3]),
            ("d", vec![4, 5]),
            ("f", vec![0, 3, 0, 98]),
        ]);
        let db = ContentDatabase::import_jar(&jar).unwrap();
        assert_eq!(
            db.event_url(),
            Some("http://wapg.playfon.ru/event.php?v=277")
        );
        assert_eq!(db.raw_pack("a"), Some(&[1, 2, 3][..]));
        assert_eq!(db.raw_pack("d"), Some(&[4, 5][..]));
        assert_eq!(db.raw_pack("f"), Some(&[0, 3, 0, 98][..]));
    }

    // ---- malformed rejection; each is a negative control (rulebook R3) -------

    #[test]
    fn rejects_non_zip_bytes() {
        assert!(matches!(
            ContentDatabase::import_jar(b"this is not a zip"),
            Err(ImportError::Zip(_))
        ));
    }

    #[test]
    fn rejects_mixed_image_sources() {
        let png = tiny_png();
        // Both a packed `i` atlas AND a loose numbered PNG present.
        let mixed = jar(&[
            ("i", image_pack(&[(0, png.clone())])),
            ("000.png", png.clone()),
        ]);
        assert!(matches!(
            ContentDatabase::import_jar(&mixed),
            Err(ImportError::MixedImageSources)
        ));
        // Negative control: drop the loose PNG and it imports fine.
        let ok = jar(&[("i", image_pack(&[(0, png)]))]);
        assert!(ContentDatabase::import_jar(&ok).is_ok());
    }

    #[test]
    fn enforces_lng_slot_count() {
        // Correct count imports.
        let good = jar(&[("EN.MAIN.lng", empty_lng(499))]);
        assert!(ContentDatabase::import_jar(&good).is_ok());
        // One slot short is rejected, not coerced.
        let bad = jar(&[("EN.MAIN.lng", empty_lng(498))]);
        assert!(matches!(
            ContentDatabase::import_jar(&bad),
            Err(ImportError::StringCount {
                file: LngFile::Main,
                found: 498,
                expected: 499,
                ..
            })
        ));
    }

    #[test]
    fn rejects_unknown_lng_file_token() {
        let jar = jar(&[("EN.BOGUS.lng", empty_lng(3))]);
        assert!(matches!(
            ContentDatabase::import_jar(&jar),
            Err(ImportError::UnknownLngFile { .. })
        ));
    }

    #[test]
    fn rejects_corrupt_lng() {
        let mut blob = empty_lng(499);
        blob[0] = blob[0].wrapping_add(1); // corrupt the file_size self-check
        let jar = jar(&[("EN.MAIN.lng", blob)]);
        assert!(matches!(
            ContentDatabase::import_jar(&jar),
            Err(ImportError::Format { kind: ".lng", .. })
        ));
    }

    #[test]
    fn rejects_corrupt_image_pack() {
        let png = tiny_png();
        let mut blob = image_pack(&[(0, png)]);
        let n = blob.len();
        blob[n - 6] ^= 0xFF; // wreck the terminator sentinel
        let jar = jar(&[("i", blob)]);
        assert!(matches!(
            ContentDatabase::import_jar(&jar),
            Err(ImportError::Format { kind: "i pack", .. })
        ));
    }

    #[test]
    fn rejects_bad_png_member() {
        let mut not_png = PNG_SIG.to_vec();
        not_png.extend_from_slice(b"garbage, not real chunks");
        let jar = jar(&[("005.png", not_png)]);
        assert!(matches!(
            ContentDatabase::import_jar(&jar),
            Err(ImportError::Png { .. })
        ));
    }

    #[test]
    fn rejects_duplicate_slot_in_image_pack() {
        // A directory with two records for the same slot id parses (the pack only
        // self-checks record-vs-directory), so the arena insert catches the dup.
        let png = tiny_png();
        let jar = jar(&[("i", image_pack(&[(5, png.clone()), (5, png)]))]);
        assert!(matches!(
            ContentDatabase::import_jar(&jar),
            Err(ImportError::DuplicateMember {
                kind: "i pack slot",
                ..
            })
        ));
    }

    #[test]
    fn rejects_corrupt_mdl() {
        let mut blob = mdl_blob(4, 2, &[0xAA]);
        blob[5] ^= 0xFF; // corrupt a magic byte
        let jar = jar(&[("100.mdl", blob)]);
        assert!(matches!(
            ContentDatabase::import_jar(&jar),
            Err(ImportError::Format { kind: ".mdl", .. })
        ));
    }
}
