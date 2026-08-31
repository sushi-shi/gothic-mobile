//! The R3 headless LIVE-loop smoke — the native host's gate.
//!
//! Construct [`GameHost`] from the real `_originals` game and drive it through the
//! transliteration's single frame-drive entry (`main_loop_tick`, `c.run` one tick)
//! with NO display, asserting the loop is genuinely LIVE:
//!
//!   * the menu boots to a real, interactive, non-blank frame;
//!   * a **New Game** reaches the in-world state through the loop, paints a real
//!     world, and — with a movement key HELD — the world ADVANCES across frames (the
//!     painted frame changes; the player walks) with no panic;
//!   * proven RED by a *frozen* host (constructed, never driven): its frame never
//!     changes and its player never moves — exactly the predicate the live test
//!     asserts — and by a blank framebuffer, which fails the non-blank predicate.
//!
//! A separate check runs the `--exit-after-frames` binary (menu and in-game) and
//! asserts it exits cleanly (0). No window is opened (a `winit` window needs a
//! display the CI/agent lacks): the windowless [`GameHost`] is driven directly.
//!
//! Reads content from `_originals`; FAILS loudly if absent (R1/R2).

use std::path::PathBuf;
use std::process::Command;

use gothic_jvm::VirtualClock;
use gothic_linux::frame::analyze;
use gothic_linux::host::{GameHost, InputEvent, Scene, H, W};

use gothic_me::canvas::{KEY_DOWN, KEY_FIRE, KEY_RIGHT, KEY_UP};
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

/// Count of pixels that differ between two same-length frames.
fn pixel_diff(a: &[u32], b: &[u32]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x != y).count()
}

/// An in-game host booted through the real New Game path with a deterministic clock.
fn ingame_host() -> GameHost {
    let jar = baseline_jar();
    GameHost::with_clock(&jar, Scene::Ingame, Box::new(VirtualClock::new(0)))
        .expect("construct the in-game host (New Game reaches the world)")
}

/// THE HEADLINE — a New Game runs LIVE through `main_loop_tick`: the loop enters the
/// in-world state, paints a real world, and with a movement key HELD the world
/// advances across frames (the painted frame changes AND the player walks), no panic.
#[test]
fn new_game_walks_live_and_the_world_advances() {
    let mut host = ingame_host();

    // The loop constructed the world and entered the in-world state (state 6).
    assert_eq!(
        host.game_state(),
        6,
        "the New Game drive did not reach the in-world state through the loop"
    );

    // The initial in-world frame is a real, non-blank world.
    let s0 = analyze(host.frame());
    assert!(
        s0.is_real_frame(),
        "the initial in-world frame is blank/degenerate: {s0:?}"
    );

    // New Game now opens the map-13 OPENING NARRATIVE before the world is
    // interactive (G-36: the `c.a(2,..)` map-entry trigger fires the scripted
    // "Xardas!... Xardas!! Help me!!!" conversation under the "Ghost" speaker).
    // It is a MULTI-LINE scripted dialogue; while it is up the movement keys drive
    // the dialogue, not the player. Advance through it one line per FIRE edge (the
    // clock is stepped in case a line arms the 500 ms advance-grace) until the
    // conversation closes, then the player becomes walkable. Bounded so a stuck
    // dialogue fails loudly rather than hanging.
    let mut dismissed = false;
    for _ in 0..40 {
        if !host.in_conversation() {
            dismissed = true;
            break;
        }
        host.advance_clock(1000);
        host.tick(&[InputEvent::Press(KEY_FIRE)]);
        host.tick(&[]);
        host.tick(&[InputEvent::Release(KEY_FIRE)]);
        host.tick(&[]);
        assert_eq!(
            host.game_state(),
            6,
            "left the in-world state while advancing the opening narrative"
        );
    }
    assert!(
        dismissed,
        "the opening narrative never closed after 40 FIRE edges"
    );
    assert!(
        analyze(host.frame()).is_real_frame(),
        "the frame after dismissing the opening narrative is blank/degenerate"
    );

    let initial = host.frame().pixels().to_vec();
    let player_x0 = host.player_x();

    // Drive live gameplay frames with RIGHT HELD: the player walks and the world
    // repaints each frame (the animated tile clock advances). Track the largest
    // change from the initial frame and assert no frame goes unpainted.
    let mut max_frame_diff = 0usize;
    host.tick(&[InputEvent::Press(KEY_RIGHT)]);
    for f in 0..14u32 {
        host.tick(&[]);
        assert_eq!(
            host.game_state(),
            6,
            "left the in-world state on walk frame {f} (a boundary on the common path)"
        );
        assert!(
            analyze(host.frame()).is_real_frame(),
            "walk frame {f} went blank/degenerate (a real world legitimately contains a \
             few white content pixels, so key on distinct-colour richness, not white==0)"
        );
        max_frame_diff = max_frame_diff.max(pixel_diff(&initial, host.frame().pixels()));
    }
    host.tick(&[InputEvent::Release(KEY_RIGHT)]);

    // The world ADVANCED — the painted frame changed across the loop (not frozen)...
    assert!(
        max_frame_diff > 0,
        "the painted frame never changed across the live loop — the world is frozen"
    );
    // ...and the player WALKED (the sim consumed the held movement key).
    assert_ne!(
        host.player_x(),
        player_x0,
        "the player did not move across the held-key frames"
    );

    // A final real frame after the walk.
    assert!(
        analyze(host.frame()).is_real_frame(),
        "the final walk frame is blank/degenerate"
    );
}

/// THE PAUSE SMOKE — the native host opens the pause overlay and resumes, no panic.
/// In-world, pressing the PAUSE key (device 48 → button 5 → action 90) enters pause:
/// `main_loop_tick` paints the uniform pause overlay (`c.n`) in place of the varied
/// world frame, with NO boundary panic (the retired `c.n` boundary + the ported
/// paused input arm). A second press resumes to a real world frame.
#[test]
fn the_pause_key_opens_the_overlay_and_resumes_no_panic() {
    const KEY_PAUSE: i32 = 48; // '0' → button 5 → action 90 (also Digit0 in the keymap)
    let mut host = ingame_host();
    assert_eq!(host.game_state(), 6, "starts in the in-world state");

    // The live world frame is varied.
    assert!(
        analyze(host.frame()).distinct >= 3,
        "the world frame is not varied before pausing"
    );

    // Pause is not active before the key (the before-half of the state control).
    assert!(
        !host.paused(),
        "the host is paused before the pause key is pressed"
    );

    // Press the pause key: arm the edge, then fire → enter pause (no panic).
    host.tick(&[InputEvent::Press(KEY_PAUSE)]);
    host.tick(&[]);

    // The pause MODE genuinely entered (`c.paused`). This is the real teeth: the
    // paused frame's PIXELS cannot prove pause on their own, because the pause fill
    // F[3] equals the black screen-clear in the baseline palette, so a black/blank
    // frame would satisfy `distinct <= 2` regardless. The state flag is unambiguous.
    assert!(host.paused(), "the pause key did not enter pause mode");

    // The paused frame is the uniform pause overlay (a full-screen fill), unlike the
    // varied world frame: the overlay replaced the world (a secondary, weaker check
    // than the state flag above).
    let paused = analyze(host.frame());
    assert!(
        paused.distinct <= 2,
        "the pause overlay did not replace the world ({} colours)",
        paused.distinct
    );

    // Resume: release + re-press → a real varied world frame returns, still no panic.
    host.tick(&[InputEvent::Release(KEY_PAUSE)]);
    host.tick(&[InputEvent::Press(KEY_PAUSE)]);
    host.tick(&[]);
    assert!(
        !host.paused(),
        "the pause key did not resume (pause mode still set)"
    );
    assert_eq!(
        host.game_state(),
        6,
        "still in-world after resume (no boundary)"
    );
    assert!(
        analyze(host.frame()).is_real_frame(),
        "the world frame did not return after resume"
    );
}

/// R3 caused-by control: a *frozen* in-game host (constructed, never driven) neither
/// repaints nor walks — so the very assertions the live test makes (the frame
/// changes; the player moves) are RED without the loop. The change is caused by
/// driving `main_loop_tick`, not by construction.
#[test]
fn a_frozen_ingame_host_neither_repaints_nor_walks() {
    let host = ingame_host();
    let frozen = host.frame().pixels().to_vec();
    let x0 = host.player_x();

    // Wall time passes, but nothing is driven: the frame is fixed and the player is
    // fixed. `pixel_diff > 0` and `player_x != x0` — the live predicate — are false.
    assert_eq!(
        pixel_diff(&frozen, host.frame().pixels()),
        0,
        "an un-driven frame changed on its own"
    );
    assert_eq!(
        host.player_x(),
        x0,
        "an un-driven player moved on its own — the world advanced without the loop"
    );
}

/// The menu boots and is driven by the loop to a real, interactive frame, headless.
/// Feeding DOWN/UP through the R9 serial queue must not panic and must leave a real
/// frame painted each tick.
#[test]
fn menu_scene_drives_a_real_nonblank_frame() {
    let jar = baseline_jar();
    let mut host = GameHost::with_clock(&jar, Scene::Menu, Box::new(VirtualClock::new(0)))
        .expect("construct the menu host");
    assert_eq!(host.scene(), Scene::Menu);

    // Frame 0 (painted at construction) is already real.
    assert!(
        analyze(host.frame()).is_real_frame(),
        "the initial menu frame is blank"
    );

    // Run several frames through the loop, routing a DOWN then an UP (R9 serial queue).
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

/// The main-menu Quit row reaches the matched `menu_action(2)` through real input and
/// exposes its `destroyApp(false)` request to the native window loop. The window loop
/// consumes this predicate after every rendered frame and exits its `winit` event loop.
#[test]
fn main_menu_quit_raises_the_native_host_exit_request() {
    let jar = baseline_jar();
    let mut host = GameHost::with_clock(&jar, Scene::Menu, Box::new(VirtualClock::new(0)))
        .expect("construct the menu host");
    assert!(!host.exit_requested(), "a fresh menu must not request exit");

    // Start / Settings / Help / About / Quit: move from the default Start row to Quit.
    for _ in 0..4 {
        host.tick(&[InputEvent::Press(KEY_DOWN)]);
        host.tick(&[]);
        host.tick(&[InputEvent::Release(KEY_DOWN)]);
        host.tick(&[]);
    }
    assert!(
        !host.exit_requested(),
        "navigation alone must not request application exit"
    );

    host.tick(&[InputEvent::Press(KEY_FIRE)]);
    for _ in 0..4 {
        if host.exit_requested() {
            break;
        }
        host.tick(&[]);
    }
    host.tick(&[InputEvent::Release(KEY_FIRE)]);
    assert!(
        host.exit_requested(),
        "Quit did not surface menu_action(2)'s destroyApp(false) request to the host"
    );
    assert_eq!(host.game_state(), 4, "Quit enters the retail exit state");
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

    // Contrast: the live in-world frame the gate accepts.
    let host = ingame_host();
    assert!(
        analyze(host.frame()).is_real_frame(),
        "the live in-world frame must pass the predicate the blank one fails"
    );
}

/// The process-exit half of the gate: the `--exit-after-frames` binary runs the
/// headless loop and exits 0 for BOTH the menu and a live New Game (proving the host
/// drives the game to completion and tears down cleanly without a display).
#[test]
fn the_headless_binary_exits_cleanly() {
    let jar = baseline_jar();
    let exe = env!("CARGO_BIN_EXE_gothic-linux");
    for scene in ["menu", "ingame"] {
        let status = Command::new(exe)
            .args(["--jar"])
            .arg(&jar)
            .args(["--scene", scene, "--exit-after-frames", "12"])
            .status()
            .expect("run the gothic-linux binary");
        assert!(
            status.success(),
            "the headless binary (scene={scene}) exited with {status} (expected 0)"
        );
    }
}
