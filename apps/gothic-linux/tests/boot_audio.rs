//! THE BOOT-AUDIO GATE — the game actually PLAYS the menu music on launch.
//!
//! `tests/audio_engine.rs` proves the engine renders a track once a `Start` reaches it,
//! but it drives `start_sound` directly — it never proves the real BOOT fires music. A
//! human playtest heard nothing on launch: the host booted straight to the menu (state
//! 5), so it (a) never ran `engine_build`'s `init_audio` — no sound bank, the ticker
//! never started; (b) never answered the skipped "Activate sound?" prompt, so the sound
//! context read "no sound" and every request was gated off; and (c) never pumped the
//! background sound ticker (`d.run`), so a queued song was never drained. This gate
//! drives the REAL boot end to end and asserts the menu song reaches AUDIBLE PCM.
//!
//!   * POSITIVE — a real `GameHost` boot, ticked a few frames, has the menu song (track
//!     0) selected on the live engine and renders NON-SILENT samples (the exact graph
//!     the cpal device pulls from).
//!   * R3 CONTROL (proven-red shape) — BEFORE the first tick the song is only ENQUEUED
//!     on the sound ticker; nothing has played. So the audible samples come from the
//!     per-frame ticker pump, not from construction: remove the pump and the post-tick
//!     assertion fails exactly as this pre-tick state shows.
//!
//! Uses the in-memory `with_clock` host (never the on-disk profile) + `enable_audio`, so
//! it touches no user data and stays deterministic. Reads `_originals`; FAILS if absent.

use std::path::PathBuf;

use gothic_jvm::VirtualClock;
use gothic_linux::host::{GameHost, Scene};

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

fn peak(buf: &[f32]) -> f32 {
    buf.iter().fold(0.0f32, |m, &s| m.max(s.abs()))
}

#[test]
fn the_boot_plays_audible_menu_music_through_the_real_ticker_path() {
    let jar = baseline_jar();
    let mut host = GameHost::with_clock(&jar, Scene::Menu, Box::new(VirtualClock::new(0)))
        .expect("construct host");
    // The window path opens the audio device; do the same so the engine exists (a device
    // that can't open degrades to a silent stream, but the engine graph is still fed).
    host.enable_audio();

    // R3 CONTROL — before any tick the menu song is only enqueued on the ticker; nothing
    // has been played yet. This is exactly the state a host with no ticker pump stays in.
    assert_eq!(
        host.current_music_track(),
        None,
        "no music should have played before the first tick (it is only enqueued)"
    );
    assert_eq!(host.audio_started_count(), 0, "nothing played pre-tick");

    // Drive a few frames: the per-frame ticker pump drains the queued menu song, plays it
    // (Start → the engine), and the engine puts real samples on the graph.
    for _ in 0..8 {
        host.tick(&[]);
    }

    assert_eq!(
        host.current_music_track(),
        Some(0),
        "the boot must select the menu song (track 0) on the live engine"
    );
    assert!(
        host.audio_started_count() > 0,
        "the menu song never reached the render path — the boot did not actually play it"
    );

    let mut buf = vec![0.0f32; gothic_linux::audio::SAMPLE_RATE as usize / 4];
    host.render_audio(&mut buf);
    let level = peak(&buf);
    assert!(
        level > 0.01,
        "the boot music produced no audible samples on the graph (peak {level})"
    );
}
