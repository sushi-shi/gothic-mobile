//! Sprite-atlas loader oracle — the strict transliteration's `/i` reader vs the
//! INDEPENDENT `gothic_formats::pack::ImagePack` parser, over the real baseline
//! atlas from `_originals`.
//!
//! The transliteration's `init_sprite_atlas` + `read_packed_sprite` +
//! `load_sprite_frame` forward-seek the stateful `/i` cursor to each page and
//! copy its PNG into the shared decode buffer. `ImagePack` parses the same
//! container from scratch. Run over the SAME bytes, the transliteration's
//! extracted PNG for a page must equal the parser's slice — a genuine oracle of
//! the stateful seek (R1/R3), not a mirror. The decode is then checked to yield a
//! real image whose dimensions the loader wrote back into `sprite_meta`.
//!
//! Blobs are read from the immutable `_originals/` archives via `unzip -p` (never
//! mutating `_originals/`). If `_originals/` is absent the test FAILS loudly — it
//! never skips.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_formats::pack::{ImagePack, SpriteId};
use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame};
use gothic_game_xlat::Game;

const SPRITE_SLOTS: usize = 273;

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the sprite oracle requires \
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
    assert!(ok, "`unzip` is required by the sprite oracle");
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

fn baseline_jar() -> PathBuf {
    let jar = originals_dir().join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(jar.is_file(), "missing baseline EN jar {}", jar.display());
    jar
}

/// Boot far enough to have the master data and the sprite atlas ready: load `/a`
/// (sprite_meta + menus) and `/i` (the packed atlas), then `init_sprite_atlas`.
fn boot_with_atlas(jar: &Path) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    g.shell
        .resources
        .insert("/a".to_string(), to_i8(&read_member(jar, "a")));
    g.shell
        .resources
        .insert("/i".to_string(), to_i8(&read_member(jar, "i")));

    let failed = load_master_data(&mut g);
    assert!(!failed, "load_master_data reported failure on the real /a");
    // The atlas tables index 273 sprites × 11 shorts, so sprite_meta must be sized
    // for them (the original AIOOBEs otherwise).
    assert!(
        g.canvas.sprite_meta.len() >= SPRITE_SLOTS * 11,
        "sprite_meta only {} shorts, need >= {}",
        g.canvas.sprite_meta.len(),
        SPRITE_SLOTS * 11
    );
    init_sprite_atlas(&mut g);
    g
}

fn meta(g: &Game, i: usize, k: usize) -> i32 {
    g.canvas.sprite_meta[i * 11 + k] as i32
}

#[test]
fn packed_sprite_reader_agrees_with_the_image_pack_parser() {
    require_unzip();
    let jar = baseline_jar();
    let i_bytes = read_member(&jar, "i");
    let pack = ImagePack::parse(&i_bytes).expect("ImagePack parses the real /i");
    assert!(!pack.is_empty(), "the atlas would be vacuous");

    let mut g = boot_with_atlas(&jar);

    let mut loaded = 0usize;
    let mut regions_built = 0usize;
    for i in 0..SPRITE_SLOTS {
        // Only sprites whose page is present in /i are flagged (bit 4); the rest
        // legitimately do not load.
        if (meta(&g, i, 9) & 4) == 0 {
            continue;
        }
        let page = meta(&g, i, 3);
        let oracle_png = match pack.get(SpriteId(page as u16)) {
            Some(p) => p,
            // A flagged sprite must have its page in the pack.
            None => panic!("sprite {i} flagged for page {page}, absent from the ImagePack"),
        };

        // init_sprite_atlas's now-real load pass (c.a(true,0,75)) already loaded
        // this sprite; a second c.c(i,0) early-returns on `f177a[i][0] != null`
        // WITHOUT refreshing the shared extract buffer (retail behavior). Clear
        // the decoded row so the oracle exercises a genuine first-time seek+read.
        g.canvas.sprite_frames[i] = None;
        let ok = load_sprite_frame(&mut g, i as i32, 0);
        assert!(
            ok,
            "load_sprite_frame({i}) failed for a flagged page {page}"
        );

        // Oracle: the transliteration's stateful seek extracted exactly the PNG
        // bytes the independent parser reports for this page.
        let len = g.canvas.image_read_len as usize;
        let extracted: Vec<u8> = g.canvas.image_read_buffer[..len]
            .iter()
            .map(|&b| b as u8)
            .collect();
        assert_eq!(
            extracted.len(),
            oracle_png.len(),
            "sprite {i} page {page}: extracted PNG length differs"
        );
        assert_eq!(
            extracted, oracle_png,
            "sprite {i} page {page}: extracted PNG bytes differ from the parser"
        );

        // The decode produced a real image, and the loader wrote its size back.
        let img = g.canvas.sprite_frames[i]
            .as_ref()
            .and_then(|row| row.first())
            .and_then(|slot| slot.as_ref())
            .unwrap_or_else(|| panic!("sprite {i} image slot empty after a true load"));
        assert!(img.width() > 0 && img.height() > 0, "sprite {i} degenerate");
        assert_eq!(meta(&g, i, 0), img.width(), "sprite {i} width not stored");
        assert_eq!(meta(&g, i, 1), img.height(), "sprite {i} height not stored");

        // The synthesized grid region table has count*7 shorts (no .off resources
        // ship in the baseline jar, so every sprite grids).
        let regions = g.canvas.sprite_regions[i]
            .as_ref()
            .unwrap_or_else(|| panic!("sprite {i} region table not built"));
        let frames = meta(&g, i, 2);
        assert_eq!(
            regions.len() as i32,
            frames * 7,
            "sprite {i} region table length != frames*7"
        );
        assert_eq!(
            frames,
            meta(&g, i, 5) * meta(&g, i, 6),
            "sprite {i} frame count != cols*rows (grid synthesis)"
        );
        if frames > 0 {
            regions_built += 1;
        }
        loaded += 1;
    }

    // Non-vacuous: the real atlas flags and loads many sprites.
    assert!(
        loaded >= 32,
        "only {loaded} sprites loaded — suspiciously few for the real atlas"
    );
    assert!(
        regions_built >= 32,
        "only {regions_built} region tables built"
    );
}

/// R3 content-sensitivity: the extracted PNG matches the CORRECT page and would
/// NOT match a different page — proving the seek finds the right record, not just
/// any bytes. (Distinct pages carry distinct PNGs.)
#[test]
fn extracted_png_is_page_specific() {
    require_unzip();
    let jar = baseline_jar();
    let i_bytes = read_member(&jar, "i");
    let pack = ImagePack::parse(&i_bytes).expect("ImagePack parses /i");
    let mut g = boot_with_atlas(&jar);

    // Collect two flagged sprites with DISTINCT page ids.
    let mut flagged: Vec<(usize, i32)> = (0..SPRITE_SLOTS)
        .filter(|&i| (meta(&g, i, 9) & 4) != 0)
        .map(|i| (i, meta(&g, i, 3)))
        .collect();
    flagged.dedup_by_key(|(_, p)| *p);
    assert!(
        flagged.len() >= 2,
        "need two distinct pages for the control"
    );
    let (a_sprite, a_page) = flagged[0];
    let (_b_sprite, b_page) = flagged[1];
    assert_ne!(a_page, b_page, "the two control pages must differ");

    load_sprite_frame(&mut g, a_sprite as i32, 0);
    let len = g.canvas.image_read_len as usize;
    let extracted: Vec<u8> = g.canvas.image_read_buffer[..len]
        .iter()
        .map(|&b| b as u8)
        .collect();

    // Matches its own page...
    assert_eq!(extracted, pack.get(SpriteId(a_page as u16)).unwrap());
    // ...and does NOT match a different page (the assertion has teeth).
    assert_ne!(
        extracted,
        pack.get(SpriteId(b_page as u16)).unwrap(),
        "extracted bytes match a DIFFERENT page — the seek/compare is vacuous"
    );
}

/// R3 gate: without `init_sprite_atlas` the sprite is neither flagged nor has a
/// decode buffer, so `load_sprite_frame` returns false — proving a real frame
/// depends on the atlas actually being opened (a blank-tolerant proxy would pass
/// here).
#[test]
fn load_without_init_atlas_fails_cleanly() {
    require_unzip();
    let jar = baseline_jar();
    let mut g = Game::default();
    class_init_all(&mut g);
    g.shell
        .resources
        .insert("/a".to_string(), to_i8(&read_member(&jar, "a")));
    g.shell
        .resources
        .insert("/i".to_string(), to_i8(&read_member(&jar, "i")));
    load_master_data(&mut g);
    // Deliberately skip init_sprite_atlas: allocate the frame table so the index
    // is in range, but leave flags/decode-buffer unset.
    g.canvas.sprite_frames = vec![None; SPRITE_SLOTS];
    g.canvas.sprite_regions = vec![None; SPRITE_SLOTS];

    // A page-bearing sprite that WOULD load after init must fail now.
    let sprite = (0..SPRITE_SLOTS)
        .find(|&i| meta(&g, i, 3) >= 0)
        .expect("some sprite has a page id");
    assert!(
        !load_sprite_frame(&mut g, sprite as i32, 0),
        "load_sprite_frame succeeded without init_sprite_atlas — the gate is vacuous"
    );
}
