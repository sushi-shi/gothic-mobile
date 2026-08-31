//! THE SAVE-PERSISTENCE GATE — a save survives a full host lifecycle over disk.
//!
//! The transliteration's RMS record store is in-memory; the native host mirrors it to
//! a per-user file keyed by the build and restores it at construction. This gate
//! proves the round trip end to end through the REAL `GameHost`:
//!
//!   New Game (host A) -> walk to mutate the campaign -> `save_slot(2)` (the sim's
//!   real `c.e` save) -> DROP host A -> construct a FRESH host B from the SAME on-disk
//!   directory -> `load_slot(2)` (the sim's real `c.d` load) -> the campaign matches.
//!
//! R3 proven-red controls (in this file, the native-smoke discipline):
//!   * a host pointed at a DIFFERENT (empty) directory does NOT see the save — the
//!     slot does not exist, the load fails, and the state does NOT match — so the
//!     match is CAUSED by the persisted file, not by construction; and
//!   * a CORRUPT on-disk file is rejected (R10): the host still constructs, boots
//!     fresh, and simply has no save — never a panic.
//!
//! Reads content from `_originals`; FAILS loudly if absent.

use std::path::PathBuf;

use gothic_jvm::VirtualClock;
use gothic_linux::host::{GameHost, InputEvent, Scene};
use gothic_linux::persist;

use gothic_me::canvas::{KEY_FIRE, KEY_RIGHT};

/// New Game now opens the map-13 OPENING NARRATIVE (G-36) — a scripted, multi-line
/// conversation (with a tutorial CHOICE) that blocks the world sim and movement until
/// dismissed. Advance through it one line per FIRE edge, stepping the host's clock past
/// the 500 ms advance-grace each line, until the world becomes walkable. Bounded so a
/// stuck dialogue fails loudly. Needed before a walk can mutate the campaign.
fn dismiss_opening_narrative(h: &mut GameHost) {
    for _ in 0..60 {
        if !h.in_conversation() {
            return;
        }
        h.advance_clock(1000);
        h.tick(&[InputEvent::Press(KEY_FIRE)]);
        h.tick(&[InputEvent::Release(KEY_FIRE)]);
    }
    panic!("the opening narrative never closed");
}

/// Walk up from this crate to `_originals/` and return the baseline EN v10 JAR.
fn baseline_jar() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let originals = dir.join("_originals");
        if originals.is_dir() {
            for entry in std::fs::read_dir(&originals).expect("read _originals") {
                let p = entry.expect("dir entry").path();
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if name.starts_with("Gothic-3-The-Beginning_J2ME_EN_v10") && name.ends_with(".jar")
                {
                    return p;
                }
            }
            panic!("no baseline EN v10 JAR under {}", originals.display());
        }
        if !dir.pop() {
            panic!("could not locate `_originals/` — run `just bootstrap`");
        }
    }
}

/// A unique, cleaned-up scratch data directory for one test.
struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> TempDir {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!("g3save-{}-{tag}-{nanos}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        TempDir(p)
    }
    fn path(&self) -> &std::path::Path {
        &self.0
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn clock() -> Box<VirtualClock> {
    Box::new(VirtualClock::new(0))
}

/// Boot a persistent in-game host over the baseline build, storing to `dir`.
fn ingame_host(dir: &std::path::Path) -> GameHost {
    GameHost::with_clock_persistent(&baseline_jar(), Scene::Ingame, clock(), dir)
        .expect("construct the persistent in-game host")
}

/// Boot a persistent MENU host over the baseline build, storing to `dir`. A menu boot
/// does not auto-start a New Game, so it is the fresh-relaunch surface a player returns
/// to before choosing Load/Continue.
fn menu_host(dir: &std::path::Path) -> GameHost {
    GameHost::with_clock_persistent(&baseline_jar(), Scene::Menu, clock(), dir)
        .expect("construct the persistent menu host")
}

/// THE HEADLINE — a save made in one host is restored, byte-for-byte on the save wire,
/// by a fresh host constructed from the same on-disk directory.
#[test]
fn a_save_survives_dropping_and_reconstructing_the_host() {
    let data = TempDir::new("headline");

    // --- host A: New Game, WALK to mutate the campaign, SAVE slot 2 ---------------
    let saved = {
        let mut a = ingame_host(data.path());
        assert_eq!(a.game_state(), 6, "host A reaches the in-world state");
        // New Game opens the opening narrative (G-36) which blocks movement; advance
        // past it so the world accepts the walk below.
        dismiss_opening_narrative(&mut a);
        let spawn_x = a.player_x();

        // Hold RIGHT for several frames so the player walks EAST — a real change to the
        // one `player_state` owner that the save must carry.
        a.tick(&[InputEvent::Press(KEY_RIGHT)]);
        for _ in 0..12 {
            a.tick(&[]);
        }
        a.tick(&[InputEvent::Release(KEY_RIGHT)]);
        assert_ne!(a.player_x(), spawn_x, "the walk must move the player");

        assert!(
            a.save_slot(2),
            "save_slot(2) must commit (c.e over the real tables)"
        );
        assert!(a.save_slot_exists(2), "slot 2 exists after saving");
        a.player_state().to_vec()
        // host A is dropped here — its Drop flushes, but save_slot already persisted.
    };

    // The save file for this build now exists on disk.
    let rms_file = persist::rms_path(data.path(), &baseline_jar()).expect("rms path");
    assert!(
        rms_file.is_file(),
        "the persisted RMS file must exist at {}",
        rms_file.display()
    );

    // --- host B: a FRESH host from the SAME directory restores the save -----------
    // A menu host is the real relaunch surface (a player picks Load/Continue). Its
    // pre-load player record differs from the walked save (sanity).
    let mut b = menu_host(data.path());
    assert_ne!(
        b.player_state(),
        saved.as_slice(),
        "a fresh relaunch must differ from the walked save before loading"
    );
    assert!(
        b.save_slot_exists(2),
        "host B sees the persisted slot 2 restored from disk"
    );
    assert!(
        b.boot_contract_snapshot().save_time_slot2 >= 0,
        "boot_engine must peek slot 2 before constructing the fresh menu"
    );

    // Player-visible reload path: activating Play on the fresh process must open
    // the load/continue menu (id 1). This is stronger than calling load_slot below:
    // it proves the boot timestamp/menu side effects expose the save in the UI.
    b.tick(&[InputEvent::Press(KEY_FIRE)]);
    for _ in 0..4 {
        if b.current_menu_id() == 1 {
            break;
        }
        b.tick(&[]);
    }
    b.tick(&[InputEvent::Release(KEY_FIRE)]);
    assert_eq!(
        b.current_menu_id(),
        1,
        "Play did not expose the persisted save through the load/continue menu"
    );
    assert!(
        b.load_slot(2),
        "load_slot(2) must restore the persisted campaign"
    );

    // The whole player record round-tripped through disk byte-for-byte.
    assert_eq!(
        b.player_state(),
        saved.as_slice(),
        "the loaded campaign must match the saved one across the host lifecycle"
    );
}

/// R3 CAUSED-BY CONTROL — a host pointed at a DIFFERENT, empty directory does NOT see
/// the save: the very predicate the headline asserts (slot exists, load succeeds,
/// state matches) is RED without the persisted file. So the match is caused by the
/// on-disk state, not by construction.
#[test]
fn without_the_persisted_file_the_load_fails() {
    let data = TempDir::new("saved");

    // Make a real save in `data`.
    let saved = {
        let mut a = ingame_host(data.path());
        dismiss_opening_narrative(&mut a);
        a.tick(&[InputEvent::Press(KEY_RIGHT)]);
        for _ in 0..12 {
            a.tick(&[]);
        }
        a.tick(&[InputEvent::Release(KEY_RIGHT)]);
        assert!(a.save_slot(2));
        a.player_state().to_vec()
    };

    // A DIFFERENT directory has no such file: the same operations fail.
    let empty = TempDir::new("empty");
    let mut c = ingame_host(empty.path());
    assert!(
        !c.save_slot_exists(2),
        "the empty directory must NOT expose slot 2 — the save was never persisted here"
    );
    assert!(
        !c.load_slot(2),
        "load_slot(2) must return false with no persisted file (never a panic)"
    );
    assert_ne!(
        c.player_state(),
        saved.as_slice(),
        "without the persisted file the campaign does NOT match — the headline's match \
         is caused by persistence"
    );
}

/// R10 — a CORRUPT persisted file is rejected: the host still constructs and boots a
/// fresh profile (no save present), never panicking on bad bytes.
#[test]
fn a_corrupt_persisted_file_is_rejected_and_the_host_still_boots() {
    let data = TempDir::new("corrupt");
    let rms_file = persist::rms_path(data.path(), &baseline_jar()).expect("rms path");
    std::fs::create_dir_all(rms_file.parent().unwrap()).expect("mkdir");
    std::fs::write(&rms_file, b"this is not a valid RMS file \x00\x01\x02").expect("write garbage");

    // The host constructs cleanly over the garbage file (R10: rejected, not trusted).
    let mut host = ingame_host(data.path());
    assert_eq!(
        host.game_state(),
        6,
        "the host booted despite the corrupt file"
    );
    assert!(
        !host.save_slot_exists(2),
        "a corrupt file exposes no saved slot — it was rejected, not misread"
    );

    // And it can still save + reload afresh over the (now-overwritten) file.
    assert!(
        host.save_slot(2),
        "a fresh save still commits after rejecting the corrupt file"
    );
}
