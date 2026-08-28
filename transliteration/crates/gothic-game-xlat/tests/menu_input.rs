//! The **paint -> input -> paint** gate — the first INTERACTIVE frame.
//!
//! Boots to the real main menu (increment 6's `boot_to_main_menu`), then drives
//! the loop through the `gothic-me` MIDP serial paint/input queue (R9): feed a
//! DOWN key, service the owed paint FIRST, route the key into the transliterated
//! `keyPressed`, run the controller `process_input_actions`, repaint — and assert
//! the SELECTION MOVED (both `menu_selected_index` and the highlight bar in the
//! framebuffer). Then UP returns. R3 controls prove the movement is caused by the
//! routed key, not by the ticks: a non-nav key and an un-routed key both leave the
//! selection where it was.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::load_master_data;
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::input::{key_pressed, process_input_actions};
use gothic_game_xlat::shell_menu::set_menu_state;
use gothic_game_xlat::shell_paint::{load_palette, paint_menu};
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame};
use gothic_game_xlat::Game;

use gothic_me::canvas::{KEY_DOWN, KEY_UP};
use gothic_me::graphics::Graphics;
use gothic_me::{Canvas, CanvasEvent, Display, Font, Image, Key};

const SPRITE_SLOTS: usize = 273;
const W: i32 = 240;
const H: i32 = 320;
/// The main menu runs in `game_state` 5 (loading state, menu overlaid), reached
/// by the boot flow `g(5); set_menu_state(0); hud_overlay_active = true`. Not 1/2/3,
/// so `keyPressed` records button presses.
const MENU_STATE: i32 = 5;

// --- content plumbing (mirrors tests/first_frame.rs) --------------------------

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — this gate requires the \
                 materialized originals (run `just bootstrap`)",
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
    assert!(ok, "`unzip` is required by the paint->input->paint gate");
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
    let dir = originals_dir();
    // The materialized name carries a possible dedup suffix; match by prefix.
    for entry in std::fs::read_dir(&dir).expect("read _originals") {
        let p = entry.expect("dir entry").path();
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name.starts_with("Gothic-3-The-Beginning_J2ME_EN_v10") && name.ends_with(".jar") {
            return p;
        }
    }
    panic!("missing baseline EN v10 jar in {}", dir.display());
}

/// Boot to a painted-ready main menu with the real content (as first_frame), then
/// enter the menu game-state so `keyPressed` records presses.
fn boot_to_main_menu(jar: &Path) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);

    for m in ["a", "i", "c"] {
        g.shell
            .resources
            .insert(format!("/{m}"), to_i8(&read_member(jar, m)));
    }
    g.shell.resources.insert(
        "/EN.MAIN.lng".to_string(),
        to_i8(&read_member(jar, "EN.MAIN.lng")),
    );

    assert!(
        !load_master_data(&mut g),
        "load_master_data failed on real /a"
    );
    init_sprite_atlas(&mut g);
    g.canvas.color_palette = load_palette(&mut g);

    g.canvas.screen_width = W;
    g.canvas.screen_height = H;
    g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    g.canvas.font_metrics = vec![0, 0, 12 << 16]; // (f[2]>>16)&255 = 12px glyph height

    g.shell.language_mode = 1;
    g.shell.current_language_code = "EN".to_string();
    let rc = gothic_game_xlat::shell_localization::load_language_table(&mut g, 0);
    assert_eq!(rc, 0, "load_language_table(MAIN) rc {rc}");

    set_menu_state(&mut g, 0);
    assert_eq!(g.shell.current_menu_id, 0);
    assert!(g.shell.menu_row_count > 0, "main menu built no rows");

    for i in 0..SPRITE_SLOTS {
        if (g.canvas.sprite_meta[i * 11 + 9] & 4) != 0 {
            load_sprite_frame(&mut g, i as i32, 0);
        }
    }

    g.canvas.game_state = MENU_STATE;
    g
}

// --- framebuffer probes -------------------------------------------------------

fn pal_argb(g: &Game, i: usize) -> u32 {
    0xFF00_0000 | (g.canvas.color_palette[i] as u32 & 0x00FF_FFFF)
}

/// The inclusive `[min_y, max_y]` band of rows containing the highlight colour,
/// or `None` if the highlight is absent. The selection bar is a horizontal fill,
/// so its band pins the selected row's vertical position.
fn highlight_band(img: &Image, hl: u32) -> Option<(i32, i32)> {
    let mut min_y = i32::MAX;
    let mut max_y = i32::MIN;
    for y in 0..H {
        for x in 0..W {
            if img.get(x, y) == Some(hl) {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    (min_y <= max_y).then_some((min_y, max_y))
}

fn paint_frame(g: &mut Game, fb: &mut Image) {
    let mut gfx = Graphics::new(fb);
    paint_menu(g, &mut gfx);
}

/// Drain the device queue against `(g, fb)`: an owed paint repaints the frame, a
/// key routes into the transliterated handler. Mirrors the host event pump.
fn pump(dev: &mut Canvas, g: &mut Game, fb: &mut Image) {
    while let Some(ev) = dev.poll_event() {
        match ev {
            CanvasEvent::Paint => paint_frame(g, fb),
            CanvasEvent::KeyPressed(k) => key_pressed(g, k.to_raw()),
            CanvasEvent::KeyReleased(k) => gothic_game_xlat::input::key_released(g, k.to_raw()),
        }
    }
}

/// One run-loop input tick: the controller reconciles edges (`Y(); … P();`) and
/// the loop schedules a repaint — `run()` does `Y(); …; repaint()`.
fn input_tick(dev: &mut Canvas, g: &mut Game) {
    let clock = gothic_jvm::VirtualClock::new(0);
    process_input_actions(g, &clock);
    dev.request_repaint();
}

// --- the gate -----------------------------------------------------------------

#[test]
fn down_key_moves_the_menu_selection_and_the_highlight_bar_then_up_returns() {
    require_unzip();
    let jar = baseline_jar();
    let mut g = boot_to_main_menu(&jar);
    let hl = pal_argb(&g, 10); // the selection-bar colour F[10]

    // The main menu's first selectable row (menus[0] types are 101,100,100,100,101,
    // so every row is a vertical list row — DOWN maps to nav action 60).
    let sel0 = g.shell.menu_selected_index;
    assert!(sel0 >= 0, "no row selected after set_menu_state(0)");

    // Show the canvas: becoming current owes an initial paint (R9).
    let mut dev = Canvas::new(W, H);
    let mut display = Display::get_display();
    display.set_current(&mut dev);
    let mut fb = Image::create_mutable(W, H);
    pump(&mut dev, &mut g, &mut fb); // service the first owed paint -> frame 0

    let band0 = highlight_band(&fb, hl).expect("frame 0 has no selection highlight bar");

    // --- feed DOWN, proving the R9 ordering (owed paint services before the key) ---
    dev.request_repaint();
    dev.key_pressed(KEY_DOWN)
        .expect("KEY_DOWN is a valid Nokia code");
    // The key is sitting behind the owed paint; poll returns the Paint first.
    assert_eq!(dev.poll_event(), Some(CanvasEvent::Paint));
    paint_frame(&mut g, &mut fb); // this paint still shows sel0 (key not yet routed)
    assert_eq!(dev.poll_event(), Some(CanvasEvent::KeyPressed(Key::Down)));
    key_pressed(&mut g, KEY_DOWN); // route it: records the press
    assert_eq!(dev.poll_event(), None);
    assert_eq!(
        g.shell.menu_selected_index, sel0,
        "recording a press must not move the selection by itself"
    );

    // Two controller ticks: the edge machine has a two-tick latency (P() arms the
    // action edge on tick 1, is_action(60) fires navigate_down on tick 2).
    input_tick(&mut dev, &mut g);
    input_tick(&mut dev, &mut g);
    pump(&mut dev, &mut g, &mut fb); // service the owed repaint -> frame 1

    let sel1 = g.shell.menu_selected_index;
    assert_eq!(
        sel1,
        sel0 + 1,
        "DOWN did not advance the selection by one row"
    );
    let band1 = highlight_band(&fb, hl).expect("frame 1 has no highlight bar");
    assert!(
        band1.0 > band0.0,
        "the highlight bar did not move DOWN: frame0 y={:?}, frame1 y={:?}",
        band0,
        band1
    );

    // --- UP returns to the original row (and its bar) ---
    dev.key_pressed(KEY_UP)
        .expect("KEY_UP is a valid Nokia code");
    pump(&mut dev, &mut g, &mut fb); // no owed paint: routes the key
    input_tick(&mut dev, &mut g);
    input_tick(&mut dev, &mut g);
    pump(&mut dev, &mut g, &mut fb); // -> frame 2

    assert_eq!(
        g.shell.menu_selected_index, sel0,
        "UP did not return to the original selection"
    );
    let band2 = highlight_band(&fb, hl).expect("frame 2 has no highlight bar");
    assert_eq!(
        band2, band0,
        "the highlight bar did not return to its original position"
    );

    // Sanity: the interaction did not blank the frame (chrome still painted).
    let colors: HashSet<u32> = fb.pixels().iter().copied().collect();
    assert!(colors.len() >= 5, "frame 2 lost its colour variety");
}

/// R3 can-fail #1 — the device queue REJECTS an unknown code (R10) and a valid
/// but non-navigation key leaves the selection put (the movement is nav-specific).
#[test]
fn a_non_navigation_key_does_not_move_the_selection() {
    require_unzip();
    let jar = baseline_jar();
    let mut g = boot_to_main_menu(&jar);
    let sel0 = g.shell.menu_selected_index;

    let mut dev = Canvas::new(W, H);
    // The queue rejects an unknown Nokia code rather than enqueuing garbage (R10).
    assert!(
        dev.key_pressed(-99).is_err(),
        "unknown code must be rejected"
    );
    assert_eq!(dev.pending_input_len(), 0);

    // A valid key that no menu-nav action listens for ('1' -> button 6) is routed
    // and ticked, but the selection must not move.
    let clock = gothic_jvm::VirtualClock::new(0);
    key_pressed(&mut g, 49); // '1'
    process_input_actions(&mut g, &clock);
    process_input_actions(&mut g, &clock);
    assert_eq!(
        g.shell.menu_selected_index, sel0,
        "a non-navigation key moved the selection"
    );
}

/// R3 can-fail #2 — the movement is caused by ROUTING the key, not by the ticks.
/// The same two controller ticks with NO `keyPressed` leave the selection put, so
/// the "moved" assertion above would fail if the key were not routed.
#[test]
fn ticks_without_a_routed_key_do_not_move_the_selection() {
    require_unzip();
    let jar = baseline_jar();
    let mut g = boot_to_main_menu(&jar);
    let sel0 = g.shell.menu_selected_index;

    // No key routed — just run the controller.
    let clock = gothic_jvm::VirtualClock::new(0);
    process_input_actions(&mut g, &clock);
    process_input_actions(&mut g, &clock);
    process_input_actions(&mut g, &clock);
    assert_eq!(
        g.shell.menu_selected_index, sel0,
        "the selection moved with no key routed — the gate would not isolate input"
    );
}
