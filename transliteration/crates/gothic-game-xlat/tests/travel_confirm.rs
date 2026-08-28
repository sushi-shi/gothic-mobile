//! THE TRAVEL-CONFIRM HEADLINE — the door/travel flow end to end over a REAL world
//! (increment 34). A real New-Game character standing on the real map 71 runs a
//! trigger byte-script that hits **opcode 41** through the TRUE dispatch
//! (`run_scripts` / `c.L` → `run_script_action` / `c.g`). Opcode 41 opens the
//! TRAVEL-CONFIRM message box, blocks the script slot, and stashes the teleport
//! target — then the player answers via the real soft-key input path
//! (`process_input_actions` → `message_box_input` → `menu_action` / `HG.q`):
//!
//!   * **OK** (LEFT soft key `a(80)` → `menu_action(100)`) RESUMES the blocked slot
//!     (the deferred script action runs — a visible global write) and ARMS the real
//!     map-teleport (a genuine map change to a DIFFERENT map, reusing the opcode-45
//!     `configure_map_load` + load-task path).
//!   * **Cancel** (RIGHT soft key `a(85)` → `menu_action(101)`) frees the slot with
//!     NO resume and NO teleport, dismissing the box.
//!
//! R3 negative control (in-test): the SAME script run to the same box, answered OK
//! vs Cancel, produces contrasting owners — OK runs the deferred action (global 77)
//! and teleports; Cancel leaves the global at 0 and the load task idle. Each effect
//! is thus proven caused by the OK arm, not the harness (`assert_ne!` cross-checks).
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{
    alloc_core_arrays, init_new_game_player, load_master_data, run_scripts,
};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::input::{action_row_index, process_input_actions};
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::shell_text::build_font_metrics;
use gothic_game_xlat::sprite::init_sprite_atlas;
use gothic_game_xlat::world::{
    alloc_entity_spatial_grid, build_entity_table, read_map_section, read_pack_header,
};
use gothic_game_xlat::Game;

use gothic_jvm::VirtualClock;
use gothic_me::Font;

const W: i32 = 240;
const H: i32 = 320;

fn originals_dir() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let candidate = dir.join("_originals");
        if candidate.is_dir() {
            return candidate;
        }
        if !dir.pop() {
            panic!(
                "could not locate `_originals/` above {} — the travel-confirm gate \
                 requires the materialized originals (run `just bootstrap`)",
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
    assert!(ok, "`unzip` is required by the travel-confirm gate");
}

fn read_member(jar: &Path, member: &str) -> Vec<u8> {
    let out = Command::new("unzip")
        .arg("-p")
        .arg(jar)
        .arg(member)
        .output()
        .unwrap_or_else(|e| panic!("unzip -p {} {member}: {e}", jar.display()));
    assert!(
        out.status.success(),
        "unzip -p {} {member} failed",
        jar.display()
    );
    out.stdout
}

fn en_jar() -> PathBuf {
    let jar = originals_dir().join("Gothic-3-The-Beginning_J2ME_EN_v10.jar");
    assert!(jar.is_file(), "missing baseline EN jar {}", jar.display());
    jar
}

fn to_i8(bytes: &[u8]) -> Vec<i8> {
    bytes.iter().map(|&b| b as i8).collect()
}

/// Encode a value the interpreter reads as a 2-byte operand (`short`): (hi, lo).
fn short_bytes(v: i32) -> [i8; 2] {
    [((v >> 8) & 0xFF) as u8 as i8, (v & 0xFF) as u8 as i8]
}

/// A real New-Game character standing on the real map 71, booted far enough for the
/// message box to open (master data, sprite atlas, palette, fonts + MEASURED
/// metrics — everything `show_message_box` reads). The character's owners
/// (player_state, inventory, quest table) are preserved; only the tile/entity world
/// is built for map 71 (NOT the player_state reset a fresh map build does), so the
/// character survives.
fn character_on_map71(jar: &Path) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    for m in ["a", "i", "c"] {
        g.shell
            .resources
            .insert(format!("/{m}"), to_i8(&read_member(jar, m)));
    }
    assert!(
        !load_master_data(&mut g),
        "load_master_data failed on real /a"
    );
    // The UI setup `show_message_box` (opcode 41's box) needs: the sprite atlas +
    // palette (font-metric ink scan), the screen geometry, the three fonts, and the
    // measured font metrics.
    init_sprite_atlas(&mut g);
    g.canvas.color_palette = load_palette(&mut g);
    g.canvas.screen_width = W;
    g.canvas.screen_height = H;
    g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    build_font_metrics(&mut g);

    // A real New-Game character (the player record, inventory, quest table, stats).
    alloc_core_arrays(&mut g); // c.z()
    init_new_game_player(&mut g); // c.l()

    // Build the real map-71 tile world + entity table over the character (no
    // player_state reset).
    let d_i8 = to_i8(&read_member(jar, "d"));
    let mut dis = ByteSource::new(d_i8);
    read_pack_header(&mut g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(&mut g, 71, &mut dis)
        .expect("read_map_section")
        .expect("map 71 present in the directory");
    g.world.tile_map = grid;
    alloc_entity_spatial_grid(&mut g);
    build_entity_table(&mut g);
    g.canvas.player_state[11] = 71; // now standing ON map 71
    g.canvas.game_state = 6;
    // A non-empty (dummy) trigger table: its single type-0 row passes the c.L guard
    // and matches nothing on opcode 41's OK-arm type-10 dispatch_trigger scan.
    g.canvas.trigger_table = vec![vec![0i32; 7]];
    g
}

const DEST_MAP: i32 = 5; // a DIFFERENT map than 71 — the level genuinely changes
const SPAWN_X: i32 = 4;
const SPAWN_Y: i32 = 6;

/// Arm a fresh slot with the travel script `[41 destMap spawnX spawnY, 34 global0=77]`
/// and run it through the TRUE dispatch. Opcode 41 OPENS the confirm box and blocks
/// the slot; the trailing opcode 34 is the DEFERRED action that only runs if OK
/// resumes the slot (a visible global write). Asserts the box opened, then returns
/// the game paused on the confirm.
fn open_travel_confirm(jar: &Path, clock: &VirtualClock) -> Game {
    let mut g = character_on_map71(jar);

    let mut script: Vec<i8> = Vec::new();
    script.push(41); // travel-confirm box
    script.extend_from_slice(&short_bytes(DEST_MAP));
    script.push(SPAWN_X as i8);
    script.push(SPAWN_Y as i8);
    script.push(34); // (deferred) set global[0] = 77 — only runs if OK resumes
    script.push(0);
    script.push(77);
    assert_eq!(script.len(), 8, "travel script layout drifted");

    let script_id = g.canvas.placement_blobs.len() as i32;
    g.canvas.placement_blobs.push(script);
    g.canvas.active_scripts[0] = vec![0i32; 20];
    g.canvas.active_scripts[0][0] = 1; // armed
    g.canvas.active_scripts[0][1] = 0; // trigger row 0
    g.canvas.active_scripts[0][2] = script_id;
    g.canvas.active_scripts[0][9] = 16; // eval-stack base

    run_scripts(&mut g, clock);

    // The box OPENED and blocked the slot, with the OK/Cancel soft keys and the
    // teleport target stashed — but NO teleport has fired yet.
    assert!(
        g.canvas.in_message_box,
        "opcode 41 did not open the travel-confirm box"
    );
    assert_eq!(
        g.canvas.active_scripts[0][0], 2,
        "opcode 41 did not block its script slot"
    );
    assert_eq!(
        g.canvas.soft_key_left_action, 100,
        "the box's LEFT soft key is not the OK arm (100)"
    );
    assert_eq!(
        g.canvas.soft_key_right_action, 101,
        "the box's RIGHT soft key is not the Cancel arm (101)"
    );
    assert_eq!(
        g.canvas.travel_resume_slot, 0,
        "opcode 41 did not record the pending resume slot (z/g)"
    );
    assert_eq!(
        g.canvas.dialog_resume_slot, DEST_MAP,
        "opcode 41 did not stash the dest map (M)"
    );
    assert_eq!(
        g.canvas.dialog_resume_r, SPAWN_X,
        "opcode 41 did not stash spawn X (R)"
    );
    assert_eq!(
        g.canvas.dialog_resume_ag, SPAWN_Y,
        "opcode 41 did not stash spawn Y (ag)"
    );
    assert!(
        !g.canvas.load_task_active,
        "the confirm must NOT teleport before the player answers"
    );
    assert_eq!(
        g.canvas.script_global_h, 0,
        "the deferred action (opcode 34) must not have run before the resume"
    );
    g
}

fn fire_action(g: &mut Game, action_id: i32) {
    let row = action_row_index(g, action_id);
    assert!(row >= 0, "action {action_id} is not mapped");
    g.canvas.action_state[row as usize] = 5;
}

/// THE HEADLINE — opcode 41 opens the confirm; OK resumes the deferred script and
/// teleports (a genuine map change); Cancel dismisses with no teleport.
#[test]
fn a_travel_confirm_ok_teleports_and_resumes_while_cancel_does_not() {
    require_unzip();
    let jar = en_jar();
    let clock = VirtualClock::new(0);

    // ---- OK: LEFT soft key a(80) -> message_box_input -> menu_action(100) ----
    let mut ok = open_travel_confirm(&jar, &clock);
    assert_eq!(ok.level_load_task.map_id, -1, "pending map idle before OK");
    fire_action(&mut ok, 80); // soft-left = a(80)
    process_input_actions(&mut ok, &clock); // -> menu_action(100)

    // The box dismissed, and the slot RESUMED — the deferred opcode 34 ran.
    assert!(!ok.canvas.in_message_box, "OK did not dismiss the box");
    assert_eq!(
        ok.canvas.script_global_h, 77,
        "OK did not RESUME the blocked slot (the deferred action did not run)"
    );
    assert_eq!(
        ok.canvas.active_scripts[0][0], 0,
        "OK did not resume+retire the slot (ran off the end)"
    );
    assert_eq!(
        ok.canvas.travel_resume_slot, -1,
        "OK did not clear the pending-resume owner (z/g)"
    );

    // The REAL map-teleport armed — a DIFFERENT map than the one we stood on.
    assert!(
        ok.canvas.load_task_active,
        "OK did not arm the map-teleport load task"
    );
    assert_eq!(
        ok.level_load_task.map_id, DEST_MAP,
        "OK did not set the destination map"
    );
    assert_ne!(
        ok.level_load_task.map_id, ok.canvas.player_state[11],
        "the teleport target must differ from the current map (a real level change)"
    );
    assert_eq!(ok.level_load_task.spawn_x, SPAWN_X, "OK spawn X");
    assert_eq!(ok.level_load_task.spawn_y, SPAWN_Y, "OK spawn Y");

    // ---- Cancel: RIGHT soft key a(85) -> message_box_input -> menu_action(101) ----
    let mut no = open_travel_confirm(&jar, &clock);
    fire_action(&mut no, 85); // soft-right = a(85)
    process_input_actions(&mut no, &clock); // -> menu_action(101)

    assert!(!no.canvas.in_message_box, "Cancel did not dismiss the box");
    assert_eq!(
        no.canvas.script_global_h, 0,
        "Cancel must NOT run the deferred action (no resume)"
    );
    assert_eq!(
        no.canvas.active_scripts[0][0], 0,
        "Cancel did not free the blocked slot"
    );
    assert_eq!(
        no.canvas.travel_resume_slot, -1,
        "Cancel did not clear the pending-resume owner (z/g)"
    );
    assert!(
        !no.canvas.load_task_active,
        "Cancel must NOT arm the load task — no teleport"
    );
    assert_eq!(
        no.level_load_task.map_id, -1,
        "Cancel must leave the pending map at its -1 sentinel (no teleport)"
    );

    eprintln!(
        "travel confirm: OK -> global {}, map {}->{} (load_task {}); \
         Cancel -> global {}, map {} (load_task {})",
        ok.canvas.script_global_h,
        ok.canvas.player_state[11],
        ok.level_load_task.map_id,
        ok.canvas.load_task_active,
        no.canvas.script_global_h,
        no.level_load_task.map_id,
        no.canvas.load_task_active,
    );

    // R3 CROSS-CHECKS — OK and Cancel diverge on BOTH the resume and the teleport,
    // proving each effect is caused by the OK arm and not the harness.
    assert_ne!(
        ok.canvas.script_global_h, no.canvas.script_global_h,
        "OK and Cancel ran the deferred action identically — the resume is not OK-driven"
    );
    assert_ne!(
        ok.canvas.load_task_active, no.canvas.load_task_active,
        "OK and Cancel armed the load task identically — the teleport is not OK-driven"
    );
}
