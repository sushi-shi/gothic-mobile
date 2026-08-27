//! Corpus-acceptance gate: every parser must handle every real blob of its kind
//! from the OFFICIAL builds without panicking, returning a typed `Ok`.
//!
//! Rulebook R1/R2: no game bytes are committed. This test reads the immutable
//! `_originals/` archives **at runtime** (present in the worktree), extracting
//! members to the OS temp dir via `unzip` — never into a tracked path, never
//! mutating `_originals/`. If `_originals/` is missing the test FAILS loudly; it
//! never skips (a skip that reads as a pass is a banned vacuous gate, R3/GATES).
//!
//! Only the official recovery corpus is exercised (the `[[payload]]` builds in
//! `builds.toml`): the three top-level jars plus the two jars nested in
//! `Gothic-3-The-Beginning_J2ME_EN_v10(2).zip`. The `[[archived]]` fan mods are
//! intentionally ignored.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_formats::lng::LngTable;
use gothic_formats::mdl::MdlHeader;
use gothic_formats::pack::{EventUrl, ImagePack, LangDescriptor, Palette};

/// Walk up from this crate to the repository root and return `_originals/`.
fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the corpus-acceptance \
                 gate requires the materialized originals (run `just bootstrap`)",
                env!("CARGO_MANIFEST_DIR")
            );
        }
    }
}

fn require_unzip() {
    let ok = Command::new("unzip")
        .arg("-v")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    assert!(ok, "`unzip` is required by the corpus-acceptance gate");
}

fn list_members(jar: &Path) -> Vec<String> {
    let out = Command::new("unzip")
        .arg("-Z1")
        .arg(jar)
        .output()
        .expect("run unzip -Z1");
    assert!(
        out.status.success(),
        "unzip -Z1 failed for {}",
        jar.display()
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

fn read_member(jar: &Path, member: &str) -> Vec<u8> {
    // `unzip -p` streams the single named member to stdout. The member names in
    // this corpus (`*.lng`, `i`, `c`, `ldf`, `mi`, `NNN.mdl`) carry no glob
    // metacharacters, so they match literally.
    let out = Command::new("unzip")
        .arg("-p")
        .arg(jar)
        .arg(member)
        .output()
        .expect("run unzip -p");
    assert!(
        out.status.success(),
        "unzip -p {member} failed for {}",
        jar.display()
    );
    out.stdout
}

/// Official jars: three top-level, two extracted from the nested distribution
/// zip into the OS temp dir.
fn official_jars(originals: &Path) -> Vec<PathBuf> {
    let mut jars = vec![
        originals.join("Gothic-3-The-Beginning_J2ME_EN_v10.jar"), // handygames_en_v10
        originals.join("Gothic-3-The-Beginning_J2ME_EN_v10(2).jar"), // gothic3_ru_v10
        originals.join("Gothic3-TheBeginningPL.jar"),             // pl_en_v10
    ];
    for j in &jars {
        assert!(j.is_file(), "missing official jar {}", j.display());
    }

    // gothic3_zip_v10 + gothic3_zip_v10a live inside this zip.
    let nested_zip = originals.join("Gothic-3-The-Beginning_J2ME_EN_v10(2).zip");
    assert!(nested_zip.is_file(), "missing {}", nested_zip.display());
    let scratch = std::env::temp_dir().join("gothic-formats-corpus-acceptance");
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).expect("create scratch dir");
    let status = Command::new("unzip")
        .arg("-o")
        .arg("-q")
        .arg(&nested_zip)
        .arg("-d")
        .arg(&scratch)
        .status()
        .expect("extract nested zip");
    assert!(
        status.success(),
        "failed to extract {}",
        nested_zip.display()
    );
    for entry in std::fs::read_dir(&scratch).expect("read scratch dir") {
        let p = entry.expect("dir entry").path();
        if p.extension().and_then(|e| e.to_str()) == Some("jar") {
            jars.push(p);
        }
    }
    assert!(
        jars.len() >= 5,
        "expected >= 5 official jars, found {}",
        jars.len()
    );
    jars
}

/// Tally of blobs accepted per kind, so the gate cannot pass vacuously.
#[derive(Default)]
struct Seen {
    lng: usize,
    mdl: usize,
    image: usize,
    palette: usize,
    ldf: usize,
    mi: usize,
}

#[test]
fn every_official_blob_parses_without_panic() {
    require_unzip();
    let originals = originals_dir();
    let jars = official_jars(&originals);

    let mut seen = Seen::default();

    for jar in &jars {
        for member in list_members(jar) {
            let name = member.rsplit('/').next().unwrap_or(&member);
            if name.ends_with(".lng") {
                let bytes = read_member(jar, &member);
                let table = LngTable::parse(&bytes)
                    .unwrap_or_else(|e| panic!("{}!{member}: .lng rejected: {e}", jar.display()));
                // A real table always carries strings; a zero-length parse would
                // be a silent regression.
                assert!(!table.is_empty(), "{}!{member}: empty .lng", jar.display());
                seen.lng += 1;
            } else if name.ends_with(".mdl") {
                let bytes = read_member(jar, &member);
                MdlHeader::parse(&bytes)
                    .unwrap_or_else(|e| panic!("{}!{member}: .mdl rejected: {e}", jar.display()));
                seen.mdl += 1;
            } else if name == "i" {
                let bytes = read_member(jar, &member);
                let pack = ImagePack::parse(&bytes)
                    .unwrap_or_else(|e| panic!("{}!i: image pack rejected: {e}", jar.display()));
                assert!(!pack.is_empty(), "{}!i: empty image pack", jar.display());
                seen.image += 1;
            } else if name == "c" {
                let bytes = read_member(jar, &member);
                let pal = Palette::parse(&bytes)
                    .unwrap_or_else(|e| panic!("{}!c: palette rejected: {e}", jar.display()));
                assert!(!pal.is_empty(), "{}!c: empty palette", jar.display());
                seen.palette += 1;
            } else if name == "ldf" {
                let bytes = read_member(jar, &member);
                let ld = LangDescriptor::parse(&bytes)
                    .unwrap_or_else(|e| panic!("{}!ldf: rejected: {e}", jar.display()));
                assert!(ld.primary().is_some(), "{}!ldf: no code", jar.display());
                seen.ldf += 1;
            } else if name == "mi" {
                let bytes = read_member(jar, &member);
                let mi = EventUrl::parse(&bytes)
                    .unwrap_or_else(|e| panic!("{}!mi: rejected: {e}", jar.display()));
                assert!(
                    mi.url().starts_with("http"),
                    "{}!mi: not a url",
                    jar.display()
                );
                seen.mi += 1;
            }
        }
    }

    // Guard against the "subject vanished" vacuous shape (R3): the corpus MUST
    // actually contain each kind we claim to cover.
    assert!(
        seen.lng >= 25,
        "expected >= 25 .lng blobs, saw {}",
        seen.lng
    );
    assert!(
        seen.mdl >= 40,
        "expected >= 40 .mdl blobs, saw {}",
        seen.mdl
    );
    assert!(
        seen.image >= 3,
        "expected >= 3 image packs, saw {}",
        seen.image
    );
    assert!(
        seen.palette >= 5,
        "expected >= 5 palettes, saw {}",
        seen.palette
    );
    assert!(seen.ldf >= 5, "expected >= 5 ldf, saw {}", seen.ldf);
    assert!(seen.mi >= 1, "expected >= 1 mi, saw {}", seen.mi);
}
