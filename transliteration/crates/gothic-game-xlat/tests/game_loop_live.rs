//! THE INCREMENT-24 HEADLINE — the game loop runs live end-to-end.
//!
//! Two gates, both driving the game through the single frame-drive entry
//! `main_loop_tick` (`c.run`, one tick) over the REAL `_originals` content:
//!
//! 1. `new_game_walks_live_through_main_loop_tick` — boot to the real main menu
//!    (state 5), feed the New-Game selection through the real input path
//!    (`keyPressed` → `process_input_actions` → `select_menu_row` →
//!    `menu_action(31 → 1)`), which spawns the level-load task; the loop pumps it
//!    (`b.run`, the New-Game load over the real `d` pack), constructing and entering
//!    the playable start map (13); then keep ticking with a movement key so the
//!    player WALKS, painting each frame through the composed canvas paint. Asserts:
//!    the loop reaches the in-world state 6 (no boundary on the common path), a real
//!    world is built, the player advances across frames, and the painted frame is a
//!    non-blank world. (Map 13 places no creatures, so the creature sim runs as a
//!    no-op here — gate 2 exercises a live creature.)
//!
//! 2. `a_creature_updates_live_through_main_loop_tick` — build a real world, stand an
//!    idle creature adjacent to the player, and drive `main_loop_tick`: the creature
//!    ACQUIRES the player (its AI link/waypoint advance) and the melee sim lowers the
//!    player's HP across frames — all through the loop, no boundary. R3: an
//!    identical no-tick world neither acquires nor damages.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{load_master_data, main_loop_tick};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::game::{EntityRef, EntitySource};
use gothic_game_xlat::input::{key_pressed, key_released};
use gothic_game_xlat::level_load_task::{configure_map_load, run as run_load_task};
use gothic_game_xlat::shell_menu::set_menu_state;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame};
use gothic_game_xlat::Game;

use gothic_jvm::VirtualClock;
use gothic_me::canvas::{KEY_FIRE, KEY_RIGHT};
use gothic_me::graphics::Graphics;
use gothic_me::{Font, Image};

const SPRITE_SLOTS: usize = 273;
const W: i32 = 240;
const H: i32 = 320;
const MENU_STATE: i32 = 5;
const INGAME_STATE: i32 = 6;

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the live-loop gate requires \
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
    assert!(ok, "`unzip` is required by the live-loop gate");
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

/// Boot to the real, painted-ready main menu (state 5, the menu overlaid) with the
/// full baseline content — including the `d` map pack the New-Game load reads.
fn boot_to_main_menu(jar: &Path) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);

    // Real content packs.
    for m in ["a", "i", "c"] {
        g.shell
            .resources
            .insert(format!("/{m}"), to_i8(&read_member(jar, m)));
    }
    // The live player/NPC initialization binds composed-character slots 0..7
    // to these resources.  Keep this end-to-end bootstrap genuinely complete:
    // update_player_pose and weapon_anim_select must observe populated models,
    // just as they do after the device resource loader runs.
    for id in 100..=107 {
        let member = format!("{id}.mdl");
        g.shell
            .resources
            .insert(format!("/{member}"), to_i8(&read_member(jar, &member)));
    }
    // The `d` map/level pack the load task reads — under the bare key `"d"`
    // (`getResourceAsStream("d")`, no leading slash, unlike the others).
    g.shell
        .resources
        .insert("d".to_string(), to_i8(&read_member(jar, "d")));
    // The MAIN string table, so the menu labels resolve.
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

    // Device-runtime setup the boot's font/canvas init supplies.
    g.canvas.screen_width = W;
    g.canvas.screen_height = H;
    g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    g.canvas.font_metrics = vec![0, 0, 12 << 16];

    // The language table for the labels.
    g.shell.language_mode = 1;
    g.shell.current_language_code = "EN".to_string();
    let rc = gothic_game_xlat::shell_localization::load_language_table(&mut g, 0);
    assert_eq!(rc, 0, "load_language_table(MAIN) rc {rc}");

    // Build the main-menu model and overlay it (the boot's `g(5); set_menu_state(0);
    // hud_overlay_active = true`).
    set_menu_state(&mut g, 0);
    assert_eq!(g.shell.current_menu_id, 0);
    assert!(g.shell.menu_row_count > 0, "main menu built no rows");
    g.canvas.game_state = MENU_STATE;
    g.shell.hud_overlay_active = true;

    // Preload the menu's sprite frames (the loading screen does this before the menu).
    for i in 0..SPRITE_SLOTS {
        if (g.canvas.sprite_meta[i * 11 + 9] & 4) != 0 {
            load_sprite_frame(&mut g, i as i32, 0);
        }
    }
    g
}

/// One driven frame: the single entry `main_loop_tick` with the host's framebuffer.
fn tick(g: &mut Game, fb: &mut Image, clock: &VirtualClock) {
    let mut gfx = Graphics::new(fb);
    main_loop_tick(g, &mut gfx, clock);
}

fn distinct_colors(img: &Image) -> usize {
    let mut set = HashSet::new();
    for &p in img.pixels() {
        set.insert(p);
    }
    set.len()
}

/// New Game opens the map-13 OPENING NARRATIVE (G-36): the `c.a(2,..)` map-entry
/// trigger fires a scripted, MULTI-LINE conversation that blocks the world sim and
/// movement until dismissed. Advance through it one line per FIRE edge (two ticks
/// form the action edge; a line may arm a 500 ms advance-grace, so step the clock)
/// until it closes. Bounded so a stuck dialogue fails loudly rather than hanging.
fn dismiss_opening_narrative(g: &mut Game, fb: &mut Image, clock: &VirtualClock) {
    for _ in 0..40 {
        if !g.canvas.in_conversation {
            return;
        }
        clock.advance(1000);
        key_pressed(g, KEY_FIRE);
        tick(g, fb, clock); // register the press
        tick(g, fb, clock); // is_action(65) fires → conversation_advance
        key_released(g, KEY_FIRE);
        tick(g, fb, clock); // clear the edge before the next line
    }
    panic!("the opening narrative never closed after 40 FIRE edges");
}

#[test]
fn new_game_walks_live_through_main_loop_tick() {
    require_unzip();
    let jar = baseline_jar();
    let mut g = boot_to_main_menu(&jar);
    let clock = VirtualClock::new(0);
    let mut fb = Image::create_mutable(W, H);

    assert_eq!(g.canvas.game_state, MENU_STATE, "boots into the menu state");

    // --- Feed the New-Game selection through the real input path ---
    // FIRE on the default-selected main-menu row (the Play row → New Game with no
    // save). The two-tick edge latency fires the action on the second serviced tick;
    // release it before the world so the state-6 fire arm is not spuriously entered.
    key_pressed(&mut g, KEY_FIRE);
    tick(&mut g, &mut fb, &clock); // register the press / form the edge
    tick(&mut g, &mut fb, &clock); // is_action(65) fires → select → menu_action(31 → 1)
    key_released(&mut g, KEY_FIRE);

    assert!(
        g.shell.game_in_progress,
        "the New-Game action ran (menu_action case 1)"
    );
    assert_eq!(
        g.canvas.player_state[11], 13,
        "the New-Game start map (13) is set"
    );

    // --- Pump the load + enter the world through the loop ---
    for _ in 0..3 {
        tick(&mut g, &mut fb, &clock);
    }

    assert_eq!(
        g.canvas.game_state, INGAME_STATE,
        "the loop constructed the world and entered the in-world state through main_loop_tick"
    );
    assert!(
        !g.shell.hud_overlay_active,
        "the menu overlay is cleared in-world"
    );
    assert!(g.world.dim0 > 0 && g.world.dim1 > 0, "a real map is loaded");
    assert!(
        g.world.entities.len() > 1,
        "the world's entity table was built ({} entities)",
        g.world.entities.len()
    );
    assert!(
        distinct_colors(&fb) >= 3,
        "the in-world frame is blank ({} colours)",
        distinct_colors(&fb)
    );

    // New Game now opens the map-13 opening narrative (G-36); advance through it
    // before the world accepts movement.
    dismiss_opening_narrative(&mut g, &mut fb, &clock);

    // --- Run live gameplay frames with a movement key: the player WALKS ---
    let player_x0 = g.canvas.player_state[4];
    key_pressed(&mut g, KEY_RIGHT);
    for _ in 0..14 {
        tick(&mut g, &mut fb, &clock);
    }
    key_released(&mut g, KEY_RIGHT);
    for _ in 0..2 {
        tick(&mut g, &mut fb, &clock);
    }

    assert_eq!(
        g.canvas.game_state, INGAME_STATE,
        "the game is still running in-world after the walk frames (no boundary)"
    );
    assert_ne!(
        g.canvas.player_state[4], player_x0,
        "the player did not move across the walk frames"
    );
    assert!(
        distinct_colors(&fb) >= 3,
        "the final walk frame is blank ({} colours)",
        distinct_colors(&fb)
    );
}

/// THE PAUSE HEADLINE (real `_originals`, through the live loop): New Game → the
/// in-world state, then the PAUSE key (device 48 → button 5 → action 90) enters
/// pause — `main_loop_tick` paints the pause overlay (`c.n`: a full-screen `F[3]`
/// fill) in place of the world, WITH NO boundary panic — and a second press resumes,
/// returning the world frame. R3: the paused frame is F[3]-dominated where the world
/// frame is not.
#[test]
fn the_pause_key_opens_the_pause_overlay_and_resumes() {
    require_unzip();
    let jar = baseline_jar();
    let mut g = boot_to_main_menu(&jar);
    let clock = VirtualClock::new(0);
    let mut fb = Image::create_mutable(W, H);

    // New Game → enter the world (as in the walk headline).
    key_pressed(&mut g, KEY_FIRE);
    tick(&mut g, &mut fb, &clock);
    tick(&mut g, &mut fb, &clock);
    key_released(&mut g, KEY_FIRE);
    for _ in 0..3 {
        tick(&mut g, &mut fb, &clock);
    }
    assert_eq!(
        g.canvas.game_state, INGAME_STATE,
        "entered the in-world state"
    );

    // The live world frame (not paused) carries real, multi-coloured content. Snapshot
    // it so we can prove the pause overlay REPLACED it (a differential — the honest
    // check here, since the overlay fill F[3] happens to equal the black screen-clear,
    // so a blank frame would satisfy any "the paused frame is F[3]/black" assertion;
    // gate-audit finding). The load-bearing evidence is the `paused` STATE + this diff.
    let dc_world = distinct_colors(&fb);
    assert!(
        dc_world >= 3,
        "the world frame is blank ({dc_world} colours)"
    );

    // Press the pause key: arm the edge, then fire → enter pause.
    const KEY_PAUSE: i32 = 48; // '0' → button 5 → action 90
    key_pressed(&mut g, KEY_PAUSE);
    tick(&mut g, &mut fb, &clock); // arm action 90
    tick(&mut g, &mut fb, &clock); // is_action(90) → enter_pause; paints the overlay
                                   // The PRIMARY, non-blank-tolerant evidence: the real pause input drove the state.
    assert!(g.canvas.paused, "the pause key did not enter pause");

    // Frame sanity: the pause overlay simplified the varied world to a near-uniform
    // fill. NOTE (gate-audit): the overlay fill F[3] equals the black screen-clear, so
    // NO pixel-based check can distinguish the correct black overlay from a blank frame
    // — the `paused` state above is the real evidence; this only guards "the varied
    // world is no longer showing". A distinct pause tint (the modern engine) would
    // allow a stronger content check.
    let dc_paused = distinct_colors(&fb);
    assert!(
        dc_paused < dc_world,
        "the pause frame is not more uniform than the varied world ({dc_paused} vs {dc_world}) — the world still shows"
    );

    // Resume: release + re-press the pause key.
    key_released(&mut g, KEY_PAUSE);
    tick(&mut g, &mut fb, &clock);
    key_pressed(&mut g, KEY_PAUSE);
    tick(&mut g, &mut fb, &clock); // arm
    tick(&mut g, &mut fb, &clock); // fire → resume; repaints the world
    assert!(!g.canvas.paused, "the pause key did not resume");
    assert_eq!(
        g.canvas.game_state, INGAME_STATE,
        "still in-world after resume (no boundary)"
    );

    // The varied world frame is back — no longer the uniform overlay.
    let dc_resumed = distinct_colors(&fb);
    assert!(
        dc_resumed >= 3,
        "the world frame did not return after resume ({dc_resumed} colours)"
    );
}

/// Stand an idle, unarmed creature adjacent to the player over the current world, so
/// the ported AI acquire runs (and, in range, the melee sim) without reaching the
/// unported weapon path (`col14 = -1`). Mirrors `level_build`'s inc-17 injection.
fn place_idle_creature_and_player(g: &mut Game, nx: i32, ny: i32, px: i32, py: i32) {
    let (dim0, dim1) = (g.world.dim0, g.world.dim1);
    g.world.entity_spatial_grid = vec![vec![-1i32; dim0 as usize]; dim1 as usize];
    g.world.entities = vec![
        EntityRef {
            src: EntitySource::Player,
            row: 0,
        },
        EntityRef {
            src: EntitySource::Npc,
            row: 0,
        },
    ];
    let mut def = vec![0i32; 30];
    def[9] = 5000; // speed
    def[11] = 100; // aggro range (tiles) — reaches the adjacent player
    def[29] = 8192; // base melee range — the adjacent player is in attack range
    def[7] = 6; // attacker damage stat
    def[8] = 200; // attacker hit-chance stat — always hits
    def[2] = (-512i16 as i32 & 0xFFFF) | ((-512i16 as i32) << 16); // bbox x0/y0
    def[3] = (512 & 0xFFFF) | (512 << 16); // bbox x1/y1
    g.canvas.npc_defs = vec![def];

    g.canvas.player_state[2] = 0; // a.d[0] = the player ⇒ acquire links col20 low = 0
    g.canvas.player_state[3] |= 16 | 8; // player marker | movable
    g.canvas.player_state[4] = px * 4096 + 2048;
    g.canvas.player_state[5] = py * 4096 + 2048;
    g.canvas.player_state[11] = 13; // a live map (non-zero)
    g.canvas.player_state[12] = (200 & 0xFFFF) | (200 << 16); // 200/200 HP (survives the melee test)
    g.canvas.player_state[18] = 1; // level 1 (XP threshold 60 > 0 ⇒ no level-up)
    g.canvas.player_state[17] = 0; // XP 0

    let mut row = vec![0i32; 32];
    row[3] = 8 | 32; // movable | npc-def-linked (active, alive)
    row[4] = nx * 4096 + 2048;
    row[5] = ny * 4096 + 2048;
    row[0] = (nx & 0xFFFF) | ((ny & 0xFFFF) << 16);
    row[1] = -1;
    row[12] = (100 & 0xFFFF) | (100 << 16); // alive
    row[13] = 0; // not idle-scripted (runs the AI)
    row[14] = -1; // no weapon slot — avoids the (unported) weapon-range boundary
    row[15] = -1;
    row[20] = -1; // no AI link ⇒ the acquire arm runs
    row[21] = -1;
    row[22] = -1; // no waypoint yet
    g.canvas.npc_entities = vec![row];
    g.canvas.creature_aux = vec![Vec::new()]; // f123b sized with q (null rows = empty)
    g.canvas.frame_counter = 1;
    g.canvas.game_state = INGAME_STATE;
    g.shell.hud_overlay_active = false; // in-world (world_step runs)
}

#[test]
fn a_creature_updates_live_through_main_loop_tick() {
    require_unzip();
    let jar = baseline_jar();
    let clock = VirtualClock::new(0);

    // Build a real world (via the New-Game load task over the real `d` pack), then
    // stand an idle creature one tile west of the player.
    let build = || -> Game {
        let mut g = boot_to_main_menu(&jar);
        // The New-Game character reset (allocates player_state + the start stats),
        // as menu_action case 1 does, then the fresh map load.
        gothic_game_xlat::canvas::alloc_core_arrays(&mut g);
        gothic_game_xlat::canvas::init_new_game_player(&mut g);
        configure_map_load(&mut g, 13, 7, 3, false);
        run_load_task(&mut g, &clock);
        assert_eq!(g.canvas.game_state, INGAME_STATE, "the world must build");
        place_idle_creature_and_player(&mut g, 3, 3, 4, 3); // npc at (3,3), player east at (4,3)
        g
    };

    let mut g = build();
    let mut fb = Image::create_mutable(W, H);

    // New Game's map-entry trigger opens the opening narrative (G-36), which gates
    // the AI sim (`update_npcs` runs only when `!in_conversation`); advance past it
    // so the creature can act. The idle creature stays put while it is up.
    dismiss_opening_narrative(&mut g, &mut fb, &clock);

    // R3 caused-by control: an identical world with NO tick neither acquires nor damages.
    {
        let g2 = build();
        assert_eq!(
            g2.canvas.npc_entities[0][20], -1,
            "no AI link before a tick"
        );
        assert_eq!(
            g2.canvas.npc_entities[0][22], -1,
            "no waypoint before a tick"
        );
        assert_eq!(
            g2.canvas.player_state[12] & 0xFFFF,
            200,
            "full HP before a tick"
        );
    }

    let player_hp0 = g.canvas.player_state[12] & 0xFFFF;

    // Drive the loop: no key input (the creature acts on its own). Track whether the
    // creature ever ACQUIRED the player (its AI link `col20 low` resolving to a.d[0],
    // the player, or a col-22 waypoint appearing) across the frames — the engagement
    // flag latches, so the final state may already have re-cycled.
    let mut ever_acquired = false;
    for _ in 0..16 {
        tick(&mut g, &mut fb, &clock);
        let link = (g.canvas.npc_entities[0][20] & 0xFFFF) as i16 as i32;
        if link == 0 || g.canvas.npc_entities[0][22] != -1 {
            ever_acquired = true;
        }
    }

    // The game never left the in-world state — no boundary on the creature path.
    assert_eq!(
        g.canvas.game_state, INGAME_STATE,
        "the creature sim ran live without hitting a boundary"
    );
    // The creature's AI advanced: it acquired the player at some point in the run.
    assert!(
        ever_acquired,
        "the creature never acquired the player across the live frames — its AI did not advance"
    );
    // The melee sim advanced the player's HP down (the creature attacked): the full
    // acquire → move → attack → apply-damage AI ran live through the loop.
    let player_hp1 = g.canvas.player_state[12] & 0xFFFF;
    assert!(
        player_hp1 < player_hp0,
        "the creature's attack did not lower the player's HP ({player_hp0} -> {player_hp1})"
    );
    // (The non-blank WORLD paint is gate 1's assertion — its real map places the
    // sprite-path entities that carry the frame's colour. This minimal injected world
    // holds only the two model-path entities (player + creature), which render through
    // the collapsed composed-character path (D6), so its frame is intentionally flat;
    // asserting a non-blank frame here would test the tile palette, not the loop.)
    let _ = &fb;
}
