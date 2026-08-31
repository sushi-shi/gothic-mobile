//! Native-host boot contract gate.
//!
//! A host may legitimately collapse the MIDlet's asynchronous boot states, but it
//! must not bypass their side effects.  This test treats the translated
//! `boot_engine` call as one contract and checks every effect that previously went
//! missing when the host called a few convenient callees by hand.

use std::path::PathBuf;

use gothic_jvm::VirtualClock;
use gothic_linux::host::{GameHost, Scene};

fn baseline_jar() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let originals = dir.join("_originals");
        if originals.is_dir() {
            for entry in std::fs::read_dir(&originals).expect("read _originals") {
                let path = entry.expect("dir entry").path();
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if name.starts_with("Gothic-3-The-Beginning_J2ME_EN_v10") && name.ends_with(".jar")
                {
                    return path;
                }
            }
            panic!("no baseline EN v10 JAR under {}", originals.display());
        }
        if !dir.pop() {
            panic!("could not locate `_originals/` — run `just bootstrap`");
        }
    }
}

#[test]
fn native_boot_honors_every_translated_boot_engine_side_effect() {
    let host = GameHost::with_clock(&baseline_jar(), Scene::Menu, Box::new(VirtualClock::new(0)))
        .expect("construct menu host");
    let boot = host.boot_contract_snapshot();

    assert_eq!(boot.language_code, "EN", "the /ldf language was selected");
    assert_eq!(
        boot.language_table_wanted,
        vec![false, false, false, false, true],
        "boot_engine must mark QUESTS wanted before selecting the language"
    );
    assert_eq!(
        boot.language_table_loaded,
        vec![true, false, false, false, true],
        "resident MAIN and wanted QUESTS must be decoded during language selection"
    );
    assert!(
        boot.language_table_nonempty[0] > 300,
        "MAIN must contain real menu strings"
    );
    assert!(
        boot.language_table_nonempty[4] > 0,
        "QUESTS must contain real journal text, not empty rows"
    );
    assert!(
        boot.boot_strings_ready,
        "localized boot strings were not built"
    );
    assert!(
        !boot.promo_url_ready,
        "this baseline ships no /mi member, so the translated caught/missing path must leave no URL"
    );

    // An in-memory fresh profile has no saves, but boot must still perform both
    // timestamp peeks and preserve their -1 sentinels for menu construction.
    assert_eq!(boot.save_time_slot3, -1);
    assert_eq!(boot.save_time_slot2, -1);

    assert!(
        boot.sprite_slot_count > 159,
        "sprite atlas was not allocated"
    );
    assert_eq!(boot.model_slot_count, 8, "model slots were not allocated");
    assert_eq!(
        boot.sound_bank_rows, 7,
        "the seven shipped MIDI rows must survive"
    );
    assert_eq!(boot.sound_channel_count, 7);
    assert!(boot.audio_ready, "audio initialization was skipped");
    assert!(boot.ticker_started, "the sound ticker was not armed");
    assert!(boot.loading_sprite_ready, "sprite 159 was not warmed");
    assert!(boot.present_sprite_count > 0);
    assert_eq!(
        boot.present_sprite_frame0_ready_count, boot.present_sprite_count,
        "the direct-to-menu host boundary must materialize every present sprite before layout"
    );

    assert_eq!(
        boot.current_menu_id, 0,
        "the host tail did not enter menu 0"
    );
    assert!(boot.menu_row_count > 0, "menu 0 was not constructed");
}
