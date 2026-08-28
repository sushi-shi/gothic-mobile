//! The R3 headless loop smoke — the native host's gate.
//!
//! Construct [`GameHost`] from the real `_originals` game, run N frames with NO
//! display, and assert the framebuffer is a REAL non-blank frame (several distinct
//! colours, no leftover unpainted white, not one flat fill) — proven RED against a
//! blank framebuffer, which fails the very same predicate. A separate check runs the
//! `--exit-after-frames` binary and asserts it exits cleanly (0).
//!
//! This gate needs no window (a `winit` window needs a display the CI/agent lacks):
//! it drives the windowless `GameHost` directly. The actual windowed run is
//! `cargo run -p gothic-linux` on a machine with a display.
//!
//! Reads content from `_originals`; FAILS loudly if absent (R1/R2).

use std::path::PathBuf;
use std::process::Command;

use gothic_linux::frame::analyze;
use gothic_linux::host::{GameHost, InputEvent, Scene, H, W};

use gothic_me::canvas::{KEY_DOWN, KEY_UP};
use gothic_me::Image;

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
            panic!(
                "could not locate `_originals/` above {} — run `just bootstrap`",
                env!("CARGO_MANIFEST_DIR")
            );
        }
    }
}

/// THE HEADLINE — the host drives the transliterated MENU to a real, interactive
/// frame, headless. Feeding DOWN/UP through the serial queue must not panic and must
/// leave a real frame painted.
#[test]
fn menu_scene_drives_a_real_nonblank_frame() {
    let jar = baseline_jar();
    let mut host = GameHost::new(&jar, Scene::Menu).expect("construct the menu host");
    assert_eq!(host.scene(), Scene::Menu);

    // Frame 0 (painted at construction) is already real.
    assert!(
        analyze(host.frame()).is_real_frame(),
        "the initial menu frame is blank"
    );

    // Run several frames, routing a DOWN then an UP through the R9 serial queue.
    for f in 0..8u64 {
        let inputs: Vec<InputEvent> = match f {
            1 => vec![InputEvent::Press(KEY_DOWN), InputEvent::Release(KEY_DOWN)],
            4 => vec![InputEvent::Press(KEY_UP), InputEvent::Release(KEY_UP)],
            _ => Vec::new(),
        };
        host.tick(&inputs);
        assert!(
            analyze(host.frame()).is_real_frame(),
            "menu frame {f} went blank"
        );
    }

    let stats = analyze(host.frame());
    assert!(
        stats.distinct >= 5,
        "only {} distinct colours after driving the menu",
        stats.distinct
    );
}

/// R3 proven-red: a blank framebuffer FAILS the same `is_real_frame` predicate the
/// live frame passes — so the gate genuinely rejects a blank frame.
#[test]
fn a_blank_framebuffer_is_rejected() {
    let blank = Image::create_mutable(W, H);
    let blank_stats = analyze(&blank);
    assert!(
        !blank_stats.is_real_frame(),
        "a blank (all-white) framebuffer wrongly passed as a real frame: {blank_stats:?}"
    );
    assert_eq!(
        blank_stats.white, blank_stats.total,
        "blank must be all white"
    );

    // Contrast: the live frame the gate accepts.
    let jar = baseline_jar();
    let host = GameHost::new(&jar, Scene::Menu).expect("construct the menu host");
    assert!(
        analyze(host.frame()).is_real_frame(),
        "the live menu frame must pass the predicate the blank one fails"
    );
}

/// The in-world MAP PREVIEW: the host builds a real gameplay map and paints it
/// through the true state-6 entry (`c.f`/`render_frame`). The tile world renders as
/// a real non-blank frame.
#[test]
fn ingame_scene_renders_the_tile_world() {
    let jar = baseline_jar();
    let mut host = GameHost::new(&jar, Scene::Ingame).expect("construct the in-game host");
    assert_eq!(host.scene(), Scene::Ingame);

    for _ in 0..4 {
        host.tick(&[]); // the preview takes no input
    }
    let stats = analyze(host.frame());
    // The preview builds a real gameplay map and paints it through the true state-6
    // entry. Since inc-25's camera-follow centres the viewport on the player, this
    // tiny 6x6-tile room (map 71) paints in a corner with the rest as the clear —
    // a real but clear-dominated frame — so assert real atlas content (distinct
    // colours, not near-all-white) rather than the general is_real_frame() dominant
    // bound, which suits a screen-filling map. (The live-loop preview asserts the
    // stronger property.)
    assert!(
        stats.distinct >= 8 && stats.white < 1000,
        "the in-world tile frame did not render real atlas pixels: {stats:?}"
    );
}

/// The process-exit half of the gate: the `--exit-after-frames` binary runs the
/// headless loop and exits 0 (proving the host drives the game to completion and
/// tears down cleanly without a display).
#[test]
fn the_headless_binary_exits_cleanly() {
    let jar = baseline_jar();
    let exe = env!("CARGO_BIN_EXE_gothic-linux");
    let status = Command::new(exe)
        .args(["--jar"])
        .arg(&jar)
        .args(["--scene", "menu", "--exit-after-frames", "8"])
        .status()
        .expect("run the gothic-linux binary");
    assert!(
        status.success(),
        "the headless binary exited with {status} (expected 0)"
    );
}
