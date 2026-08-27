//! Newtyped ids and closed enums for the content arenas (rulebook R10: newtype
//! every id, keep enums closed, and never infer a semantic fact from a filename).
//!
//! [`SpriteId`] and [`StringId`] are re-used from `gothic-formats` so a slot's
//! identity is the same value whether it arrived packed (the `i` atlas) or loose
//! (`NNN.png`), and whether a string is addressed in the parser or in the
//! database. [`ModelId`], [`PaletteId`], [`LngFile`] and [`ContentLanguage`] are
//! defined here because they are meaningful only once members are assembled into
//! arenas.

pub use gothic_formats::lng::StringId;
pub use gothic_formats::pack::SpriteId;

/// Identity of one `.mdl` model, taken from its numeric filename stem
/// (`100.mdl` -> `ModelId(100)`). The corpus ships `100..=107`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelId(pub u16);

/// Index of one colour in a build's `c` palette. The corpus palette has 30
/// entries in every build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PaletteId(pub u16);

/// The five localization files every build ships, one closed set. The `<LANG>`
/// prefix of a `.lng` member name is *unreliable* (it lies in two builds), so
/// the file identity is taken from the middle token only and the language is
/// read from `ldf` / reconciled from provenance instead (rulebook R10/R11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LngFile {
    /// `*.MAIN.lng` — item/UI strings. 499 slots.
    Main,
    /// `*.QUESTS.lng` — quest text. 72 slots.
    Quests,
    /// `*.DIALOGUE_INITRIA.lng` — Initria dialogue. 260 slots.
    DialogueInitria,
    /// `*.DIALOGUE_KHORINIS.lng` — Khorinis dialogue. 439 slots.
    DialogueKhorinis,
    /// `*.DIALOGUE_MISC.lng` — miscellaneous dialogue. 553 slots.
    DialogueMisc,
}

impl LngFile {
    /// Map the middle token of a `<LANG>.<FILE>.lng` member name to a file, or
    /// `None` for an unknown token (the caller rejects it rather than guessing).
    pub fn from_token(token: &str) -> Option<LngFile> {
        Some(match token {
            "MAIN" => LngFile::Main,
            "QUESTS" => LngFile::Quests,
            "DIALOGUE_INITRIA" => LngFile::DialogueInitria,
            "DIALOGUE_KHORINIS" => LngFile::DialogueKhorinis,
            "DIALOGUE_MISC" => LngFile::DialogueMisc,
            _ => return None,
        })
    }

    /// The token as it appears in a member name.
    pub fn token(self) -> &'static str {
        match self {
            LngFile::Main => "MAIN",
            LngFile::Quests => "QUESTS",
            LngFile::DialogueInitria => "DIALOGUE_INITRIA",
            LngFile::DialogueKhorinis => "DIALOGUE_KHORINIS",
            LngFile::DialogueMisc => "DIALOGUE_MISC",
        }
    }

    /// The slot count this file carries in every official build. Enforced as an
    /// import invariant: the same slot is the same concept across languages
    /// (rulebook R11), so a count that disagrees is a decode error, not data.
    pub fn expected_slots(self) -> usize {
        match self {
            LngFile::Main => 499,
            LngFile::Quests => 72,
            LngFile::DialogueInitria => 260,
            LngFile::DialogueKhorinis => 439,
            LngFile::DialogueMisc => 553,
        }
    }

    /// All five files, for iteration.
    pub const ALL: [LngFile; 5] = [
        LngFile::Main,
        LngFile::Quests,
        LngFile::DialogueInitria,
        LngFile::DialogueKhorinis,
        LngFile::DialogueMisc,
    ];
}

/// The *actual* text language of a build's string pool, reconciled from
/// provenance (`builds.toml`) by content hash — NOT from the `ldf` code or the
/// `.lng` filenames, which lie in three of the five official builds (rulebook
/// R10/R11). A closed set: only these four languages occur across the official
/// corpus. Absence (a build we cannot content-address) is modelled as `None` at
/// the call site rather than a guessed value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentLanguage {
    /// `handygames_en_v10`.
    English,
    /// `gothic3_ru_v10`.
    Russian,
    /// `pl_en_v10` (its `ldf`/filenames both say EN).
    Polish,
    /// `gothic3_zip_v10` / `gothic3_zip_v10a` (their `ldf`/filenames say DE).
    Chinese,
}
