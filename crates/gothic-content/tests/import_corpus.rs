//! Corpus import gate: import real OFFICIAL builds from `_originals/` and assert
//! the arena shapes.
//!
//! Rulebook R1/R2/R3: no game bytes are committed. This test reads the immutable
//! `_originals/` archives **at runtime** with the same in-process zip reader the
//! library uses (never shelling out, never mutating `_originals/`). Builds are
//! located by content hash — identity is the payload `sha256`, never the filename
//! (R10): every top-level `*.jar` and every `*.jar` nested inside an `_originals`
//! `*.zip` is hashed, and the reviewed official digests are picked out.
//!
//! If `_originals/` is absent the test FAILS LOUDLY; it never skips (a skip that
//! reads as a pass is a banned vacuous gate). Per-kind floors and exact counts
//! keep it from passing vacuously.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;

use gothic_content::known_builds::sha256_hex;
use gothic_content::{ContentDatabase, ContentLanguage, LngFile, ModelId, SpriteId, StringId};

// Reviewed official payload digests (mirror `java/reconstruction/builds.toml`).
const BASELINE_SHA: &str = "284d5a5c13f0707527b33a62f9cb9147c0ec7ab6df2c74431efd899a7b7d33ff";
const RU_SHA: &str = "d69f5a6dfb23bd1e81354f975a45e4cf16ca46b0262bb799c807920f60c30dae";
// The Chinese multi-device SKU inside `…v10(2).zip`; it ships loose numbered
// PNGs and NO `i` pack, so importing it exercises the loose-sprite path on real
// data (the task allows skipping nested builds; doing it proves the dichotomy).
const ZIP_ZH_SHA: &str = "3f92345a6357339fdb1f6e6438747ae190d82e6654ba3eca792b5015384853dc";

/// Walk up from this crate to the repository root and return `_originals/`,
/// failing loudly if it is missing (never skip — rulebook R3).
fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        assert!(
            dir.pop(),
            "could not locate `_originals/` above {} — the corpus import gate \
             requires the materialized originals (run `just bootstrap`)",
            env!("CARGO_MANIFEST_DIR")
        );
    }
}

/// Every candidate JAR payload reachable from `_originals/`, keyed by sha256:
/// the top-level `*.jar` files plus every `*.jar` nested inside an `*.zip`.
fn candidate_jars() -> BTreeMap<String, Vec<u8>> {
    let originals = originals_dir();
    let mut out = BTreeMap::new();
    let entries = std::fs::read_dir(&originals)
        .unwrap_or_else(|e| panic!("read {}: {e}", originals.display()));
    for entry in entries {
        let path = entry.expect("dir entry").path();
        match path.extension().and_then(|e| e.to_str()) {
            Some("jar") => {
                let bytes = std::fs::read(&path).expect("read jar");
                out.insert(sha256_hex(&bytes), bytes);
            }
            Some("zip") => {
                let bytes = std::fs::read(&path).expect("read zip");
                let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
                    .unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
                for i in 0..archive.len() {
                    let mut member = archive.by_index(i).expect("zip member");
                    if member.is_dir() || !member.name().ends_with(".jar") {
                        continue;
                    }
                    let mut data = Vec::new();
                    member.read_to_end(&mut data).expect("read nested jar");
                    out.insert(sha256_hex(&data), data);
                }
            }
            _ => {}
        }
    }
    out
}

fn import(jars: &BTreeMap<String, Vec<u8>>, sha: &str) -> ContentDatabase {
    let bytes = jars
        .get(sha)
        .unwrap_or_else(|| panic!("official payload {sha} not present under _originals/"));
    ContentDatabase::import_jar(bytes).unwrap_or_else(|e| panic!("import {sha} failed: {e}"))
}

/// The slot counts every localization file carries in every official build.
fn assert_lng_counts(db: &ContentDatabase, label: &str) {
    let expected = [
        (LngFile::Main, 499usize),
        (LngFile::Quests, 72),
        (LngFile::DialogueInitria, 260),
        (LngFile::DialogueKhorinis, 439),
        (LngFile::DialogueMisc, 553),
    ];
    for (file, count) in expected {
        let table = db
            .strings(file)
            .unwrap_or_else(|| panic!("{label}: missing {file:?}"));
        assert_eq!(table.len(), count, "{label}: {file:?} slot count");
    }
}

/// The eight models (ids 100..=107) are present in every build.
fn assert_models(db: &ContentDatabase, label: &str) {
    assert_eq!(db.models().len(), 8, "{label}: model count");
    for id in 100u16..=107 {
        assert!(
            db.model(ModelId(id)).is_some(),
            "{label}: missing model {id}"
        );
    }
}

#[test]
fn imports_official_baseline_and_ru_and_loose_png_build() {
    let jars = candidate_jars();
    // Floor: the three reviewed official payloads must all be reachable, so the
    // gate cannot pass with an empty corpus.
    for sha in [BASELINE_SHA, RU_SHA, ZIP_ZH_SHA] {
        assert!(
            jars.contains_key(sha),
            "official payload {sha} not found under _originals/ (corpus incomplete)"
        );
    }

    // ---- baseline (handygames_en_v10): packed `i` atlas, English ------------
    let base = import(&jars, BASELINE_SHA);
    assert_eq!(base.build_id(), Some("handygames_en_v10"));
    assert_eq!(base.content_language(), Some(ContentLanguage::English));
    assert_eq!(base.declared_language_code(), Some("EN"));
    assert_eq!(base.sprite_count(), 158, "baseline i-pack sprite count");
    assert!(base.sprite(SpriteId(0)).is_some());
    assert!(base.sprite(SpriteId(857)).is_some());
    for named in ["icon", "s00", "s01"] {
        assert!(base.named_image(named).is_some(), "baseline named {named}");
    }
    assert_lng_counts(&base, "baseline");
    assert_eq!(base.palette().len(), 30, "baseline palette");
    assert_models(&base, "baseline");
    assert!(base.event_url().is_none(), "baseline has no mi");
    for pack in ["a", "d", "f"] {
        assert!(base.raw_pack(pack).is_some(), "baseline raw pack {pack}");
    }
    // Assert real decoded content, not a proxy (GATES rule): pin MAIN[0].
    assert_eq!(
        base.string(LngFile::Main, StringId(0)),
        Some("Admiral's lucky charm"),
        "baseline MAIN[0]"
    );

    // ---- RU (gothic3_ru_v10): packed `i` atlas, Russian, carries `mi` -------
    let ru = import(&jars, RU_SHA);
    assert_eq!(ru.build_id(), Some("gothic3_ru_v10"));
    assert_eq!(ru.content_language(), Some(ContentLanguage::Russian));
    assert_eq!(ru.declared_language_code(), Some("RU"));
    assert_eq!(ru.sprite_count(), 256, "RU i-pack sprite count");
    assert_lng_counts(&ru, "ru");
    assert_eq!(ru.palette().len(), 30, "RU palette");
    assert_models(&ru, "ru");
    assert!(
        ru.event_url()
            .map(|u| u.starts_with("http"))
            .unwrap_or(false),
        "RU mi url"
    );
    assert_eq!(
        ru.string(LngFile::Main, StringId(0)),
        Some("Счастливый талисман адмирала"),
        "RU MAIN[0]"
    );

    // ---- Chinese zip SKU (gothic3_zip_v10): LOOSE numbered PNGs, no `i` -----
    let zh = import(&jars, ZIP_ZH_SHA);
    assert_eq!(zh.build_id(), Some("gothic3_zip_v10"));
    assert_eq!(zh.content_language(), Some(ContentLanguage::Chinese));
    assert_eq!(zh.declared_language_code(), Some("DE")); // ldf lies; content is Chinese
    assert_eq!(zh.sprite_count(), 159, "Chinese loose-PNG sprite count");
    assert!(zh.sprite(SpriteId(0)).is_some());
    for named in ["icon", "s00", "s01"] {
        assert!(zh.named_image(named).is_some(), "zh named {named}");
    }
    assert_lng_counts(&zh, "zh");
    assert_eq!(zh.palette().len(), 30, "zh palette");
    assert_models(&zh, "zh");

    // A cross-build floor: the packed baseline and the loose Chinese build are
    // genuinely two different image sources, both non-trivially populated.
    assert!(base.sprite_count() >= 150 && zh.sprite_count() >= 150);
}
