//! `.lng` decoder oracle — the highest-value cross-check for this increment.
//!
//! The strict transliteration's `decode_lng_string`/`load_language_table` and the
//! INDEPENDENT reversed parser `gothic_formats::lng` are two separate
//! implementations of the same container. Run over the SAME real `.lng` blobs
//! from `_originals`, they must produce identical strings — a genuine oracle, not
//! a mirror (rulebook R1/R3; the corpus-acceptance pattern).
//!
//! Blobs are read from the immutable `_originals/` archives at runtime via
//! `unzip -p` (never into a tracked path, never mutating `_originals/`). If
//! `_originals/` is missing the test FAILS loudly — it never skips (a skip that
//! reads as a pass is a banned vacuous gate, R3/GATES).
//!
//! Coverage: the baseline EN jar (flag 0 = Latin-1) and the RU jar (flag 2 =
//! UTF-8) exercise both encodings the corpus uses.
//!
//! CR→LF: the game's decoder maps `'\r'`→`'\n'` in every branch (R11); the format
//! parser does not, so the parser's output is normalized the same way before
//! comparing (the single, documented transform between the two).

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_formats::lng::{LngTable, StringId};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::shell_localization::load_language_table;
use gothic_game_xlat::Game;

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
                "could not locate `_originals/` above {} — the .lng oracle requires \
                 the materialized originals (run `just bootstrap`)",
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
    assert!(ok, "`unzip` is required by the .lng oracle");
}

fn list_lng_members(jar: &Path) -> Vec<String> {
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
        .filter(|m| m.ends_with(".lng"))
        .collect()
}

fn read_member(jar: &Path, member: &str) -> Vec<u8> {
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

fn to_i8(bytes: &[u8]) -> Vec<i8> {
    bytes.iter().map(|&b| b as i8).collect()
}

/// The game normalizes CR→LF; normalize the parser's output the same way so the
/// two are compared on equal footing.
fn crlf(s: &str) -> String {
    s.replace('\r', "\n")
}

/// Decode one `.lng` member through the STRICT TRANSLITERATION exactly as the
/// game would: register the blob at the resource path `load_language_table`
/// builds, set a non-zero language mode + the language code, then load the table.
fn translit_decode(lang: &str, table_name: &str, table_index: i32, blob: &[u8]) -> Vec<String> {
    let mut g = Game::default();
    class_init_all(&mut g);
    g.shell.language_mode = 1; // any non-zero mode so decode_lng_string proceeds
    g.shell.current_language_code = lang.to_string();
    let path = format!("/{lang}.{table_name}.lng");
    g.shell.resources.insert(path, to_i8(blob));

    let rc = load_language_table(&mut g, table_index);
    assert_eq!(
        rc, 0,
        "load_language_table({table_name}) returned {rc}, expected 0"
    );
    g.shell.language_strings[table_index as usize]
        .as_ref()
        .expect("table decoded")
        .iter()
        .map(|s| {
            s.clone()
                .expect("every slot is set after load_language_table")
        })
        .collect()
}

/// `LANGUAGE_TABLE_NAMES` order — the table index for a member's table name.
fn table_index_of(table_name: &str) -> Option<i32> {
    [
        "MAIN",
        "DIALOGUE_INITRIA",
        "DIALOGUE_KHORINIS",
        "DIALOGUE_MISC",
        "QUESTS",
    ]
    .iter()
    .position(|&t| t == table_name)
    .map(|i| i as i32)
}

fn check_jar(jar: &Path, expected_min_slots_total: usize) {
    let members = list_lng_members(jar);
    assert!(
        !members.is_empty(),
        "no .lng members in {} — the oracle would pass vacuously",
        jar.display()
    );

    let mut slots_compared = 0usize;
    let mut nonempty_seen = 0usize;

    for member in members {
        let base = member.rsplit('/').next().unwrap_or(&member);
        // "<LANG>.<TABLE>.lng"
        let parts: Vec<&str> = base.trim_end_matches(".lng").split('.').collect();
        assert_eq!(parts.len(), 2, "unexpected .lng member name {base}");
        let (lang, table_name) = (parts[0], parts[1]);
        let table_index =
            table_index_of(table_name).unwrap_or_else(|| panic!("unknown .lng table {table_name}"));

        let blob = read_member(jar, &member);

        // Oracle #1: the independent reversed parser.
        let parsed = LngTable::parse(&blob)
            .unwrap_or_else(|e| panic!("{}!{member}: format parser rejected: {e}", jar.display()));
        // Oracle #2: the strict transliteration.
        let ported = translit_decode(lang, table_name, table_index, &blob);

        assert_eq!(
            ported.len(),
            parsed.len(),
            "{}!{member}: slot count differs (translit {} vs parser {})",
            jar.display(),
            ported.len(),
            parsed.len()
        );

        for (i, ported_s) in ported.iter().enumerate() {
            let expected = crlf(parsed.get(StringId(i as u16)).expect("slot in range"));
            assert_eq!(
                ported_s,
                &expected,
                "{}!{member}: slot {i} differs\n  translit: {:?}\n  parser  : {:?}",
                jar.display(),
                ported_s,
                expected
            );
            slots_compared += 1;
            if !ported_s.is_empty() {
                nonempty_seen += 1;
            }
        }
    }

    // Guard against the "subject vanished" vacuous shape (R3): the run must have
    // actually compared a large number of real, mostly-non-empty strings.
    assert!(
        slots_compared >= expected_min_slots_total,
        "{}: only {slots_compared} slots compared, expected >= {expected_min_slots_total}",
        jar.display()
    );
    assert!(
        nonempty_seen > slots_compared / 2,
        "{}: too few non-empty strings ({nonempty_seen}/{slots_compared}) — suspicious",
        jar.display()
    );
}

#[test]
fn lng_decoder_agrees_with_the_format_parser_on_real_blobs() {
    require_unzip();
    let originals = originals_dir();

    // Baseline EN (flag 0 = Latin-1) and RU (flag 2 = UTF-8).
    let en = originals.join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    let ru = originals.join("Gothic-3-The-Beginning_J2ME_EN_v10(2).jar");
    assert!(en.is_file(), "missing baseline EN jar {}", en.display());
    assert!(ru.is_file(), "missing RU jar {}", ru.display());

    // MAIN alone is 499 slots; the five tables together are ~1800+.
    check_jar(&en, 1800);
    check_jar(&ru, 1800);
}

/// Can-fail proof (R3): the per-slot equality has teeth. A one-slot rotation of
/// the expected strings must break the agreement — proving the check is
/// content-sensitive and would catch a decoder that returned the wrong string.
#[test]
fn lng_oracle_negative_control_rotation_breaks_agreement() {
    require_unzip();
    let originals = originals_dir();
    let en = originals.join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(en.is_file(), "missing baseline EN jar {}", en.display());

    let member = "EN.MAIN.lng";
    let blob = read_member(&en, member);
    let parsed = LngTable::parse(&blob).expect("parse EN.MAIN.lng");
    let ported = translit_decode("EN", "MAIN", 0, &blob);
    let n = ported.len();
    assert!(n > 2, "need several slots for the control");

    // The straight comparison agrees...
    let all_match = ported
        .iter()
        .enumerate()
        .all(|(i, s)| *s == crlf(parsed.get(StringId(i as u16)).unwrap()));
    assert!(all_match, "sanity: the aligned comparison agrees");

    // ...but comparing each slot against the NEXT slot's expected value must NOT
    // all agree (there are distinct strings), so the equality is not vacuous.
    let rotated_all_match = ported
        .iter()
        .enumerate()
        .all(|(i, s)| *s == crlf(parsed.get(StringId(((i + 1) % n) as u16)).unwrap()));
    assert!(
        !rotated_all_match,
        "negative control failed: a one-slot rotation still 'agreed' — the \
         comparison is not content-sensitive"
    );
}
