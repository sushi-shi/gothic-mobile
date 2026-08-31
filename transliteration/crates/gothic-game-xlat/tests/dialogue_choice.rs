//! THE BRANCHING CONVERSATION — the dialogue CHOICE list, over a real world
//! (increment 32). A trigger byte-script appends two dialogue choices (opcode 49,
//! `c.f`), opens a conversation with a prompt line (opcode 50), and — after the player
//! picks a choice — branches on the selection (opcode 51, `if az == n4 goto n5`),
//! setting a script global differently per branch. The choice list PAINTS (real `.lng`
//! text, word-wrapped, a selection highlight) through the TRUE in-world entry
//! (`render_frame` `c.f` → `render_world` `c.d` → `if (q) c.u` → the `B`-mode `c.s`);
//! UP/DOWN move the selection through the real `c.Y` → `c.U` controller; FIRE selects
//! (`c.U` → `c.H` re-arms the slot) and the interpreter takes the chosen branch.
//!
//! Asserts (over real `_originals`):
//!   1. The script appended two choices (`conversation_choices.len() == 2`) and the
//!      conversation opened in reading mode (`!conversation_choice_mode`).
//!   2. The choice list renders glyphs — `F[5]` text ink in the region exceeds the
//!      same frame with the choices blanked to equal-length spaces (identical layout,
//!      only the glyphs vanish, R3).
//!   3. DOWN through the real `c.Y` → `c.U` path moves the selection
//!      (`conversation_choice_index` 0 → 1).
//!   4. FIRE selects → `c.H` re-arms the slot → the interpreter runs opcode 51 and
//!      takes the branch for the SELECTED choice: az=1 sets the global to 77, and the
//!      control selecting az=0 sets it to 33 (R3 — a different choice, a different
//!      effect).
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{compute_conversation_region, load_master_data, run_scripts};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::input::{action_row_index, process_input_actions};
use gothic_game_xlat::jio::ByteSource;
use gothic_game_xlat::shell_localization::load_language_table;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::shell_text::build_font_metrics;
use gothic_game_xlat::sprite::{init_sprite_atlas, load_sprite_frame_default};
use gothic_game_xlat::world::{
    alloc_camera_tile_buffer, alloc_entity_spatial_grid, build_entity_table,
    prefetch_dialogue_texts, read_map_section, read_pack_header,
};
use gothic_game_xlat::world_paint::render_frame;
use gothic_game_xlat::Game;

use gothic_jvm::VirtualClock;
use gothic_me::graphics::Graphics;
use gothic_me::{Font, Image};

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
                "could not locate `_originals/` above {} — the dialogue-choice gate \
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
    assert!(ok, "`unzip` is required by the dialogue-choice gate");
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

fn boot_ingame(jar: &Path) -> Game {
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
    init_sprite_atlas(&mut g);
    g.canvas.color_palette = load_palette(&mut g);
    g.canvas.screen_width = W;
    g.canvas.screen_height = H;
    g.canvas.fonts = vec![Some(Font::get_default_font()); 3];
    build_font_metrics(&mut g);
    g
}

fn build_map71(g: &mut Game, d_i8: &[i8]) {
    g.canvas.player_state = vec![0i32; 55];
    // This direct map fixture bypasses retail's new-game reset.
    g.canvas.player_state[42] = -1;
    g.canvas.player_state[45] = -1;
    g.canvas.player_state[11] = 71;
    let mut dis = ByteSource::new(d_i8.to_vec());
    read_pack_header(g, &mut dis).expect("read_pack_header over real /d");
    let grid = read_map_section(g, 71, &mut dis)
        .expect("read_map_section")
        .expect("map 71 present in the directory");
    g.world.tile_map = grid;
    alloc_entity_spatial_grid(g);
    build_entity_table(g);
}

fn preload_world_sprites(g: &mut Game) {
    let tile0 = (g.world.level_origin & 0xFFFF) as i16 as i32;
    let tile1 = ((g.world.level_origin & (-65536)) >> 16) as i16 as i32;
    load_sprite_frame_default(g, tile0);
    load_sprite_frame_default(g, tile1);
    load_sprite_frame_default(g, 134);
}

fn load_dialogue_misc(g: &mut Game, jar: &Path) -> i32 {
    let table = 3i32; // DIALOGUE_MISC
    g.shell.language_mode = 1;
    g.shell.current_language_code = "EN".to_string();
    g.shell.resources.insert(
        "/EN.DIALOGUE_MISC.lng".to_string(),
        to_i8(&read_member(jar, "EN.DIALOGUE_MISC.lng")),
    );
    let rc = load_language_table(g, table);
    assert_eq!(rc, 0, "load_language_table(DIALOGUE_MISC) returned {rc}");
    prefetch_dialogue_texts(g);
    table
}

fn ingame_world(jar: &Path) -> Game {
    let mut g = boot_ingame(jar);
    build_map71(&mut g, &to_i8(&read_member(jar, "d")));
    preload_world_sprites(&mut g);
    alloc_camera_tile_buffer(&mut g);
    g.canvas.game_state = 6;
    g.shell.hud_overlay_active = false;
    g.canvas.combat_target = -1; // the synthetic build skips teleport_player's target reset
    g.canvas.lockpick_open = false;
    g.canvas.in_message_box = false;
    g.canvas.in_conversation = false;
    g
}

fn paint(g: &mut Game) -> Image {
    let mut fb = Image::create_mutable(W, H);
    {
        let mut gfx = Graphics::new(&mut fb);
        render_frame(g, &mut gfx);
    }
    fb
}

fn pal_argb(g: &Game, i: usize) -> u32 {
    0xFF00_0000 | (g.canvas.color_palette[i] as u32 & 0x00FF_FFFF)
}

/// Encode a value as a 3-byte operand (`i24`): (hi, hi-of-low-short, lo). Matches
/// `script_rd_i24`.
fn i24(v: i32) -> [i8; 3] {
    [
        ((v >> 16) & 0xFF) as u8 as i8,
        ((v >> 8) & 0xFF) as u8 as i8,
        (v & 0xFF) as u8 as i8,
    ]
}

/// Encode a value as a 2-byte operand (`short`): (hi, lo).
fn short_bytes(v: i32) -> [i8; 2] {
    [((v >> 8) & 0xFF) as u8 as i8, (v & 0xFF) as u8 as i8]
}

/// Three distinct short (single-word-wrappable) non-empty slots of a language table,
/// for the two choices and the prompt line. Short slots keep the choice-list content
/// height small so the selection nav stays in the non-scrolling (`G <= z`) regime.
fn pick_short_slots(g: &Game, table: i32) -> (i32, i32, i32) {
    let t = g.shell.language_strings[table as usize]
        .as_ref()
        .expect("table loaded");
    let mut short: Vec<i32> = Vec::new();
    for (i, s) in t.iter().enumerate() {
        if let Some(s) = s {
            let n = s.chars().count();
            if (1..=18).contains(&n) {
                short.push(i as i32);
                if short.len() >= 3 {
                    break;
                }
            }
        }
    }
    assert!(
        short.len() >= 3,
        "need three short non-empty dialogue slots, found {}",
        short.len()
    );
    (short[0], short[1], short[2])
}

fn f5_ink_in_region(g: &Game, img: &Image, color: u32) -> usize {
    let x0 = g.canvas.conversation_region_x.max(0);
    let y0 = g.canvas.conversation_region_y.max(0);
    let x1 = (g.canvas.conversation_region_x + g.canvas.conversation_region_w).min(W);
    let y1 = (g.canvas.conversation_region_y + g.canvas.conversation_region_h).min(H);
    let mut n = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            if img.get(x, y) == Some(color) {
                n += 1;
            }
        }
    }
    n
}

/// Simulate a fresh action-key edge this tick (the inventory-list pattern): set
/// `action_state[row] = 5` so the next `process_input_actions` sees `is_action(id)`
/// fire before `process_key_edges` recomputes the edges.
fn fire_action(g: &mut Game, action_id: i32) {
    let row = action_row_index(g, action_id);
    assert!(row >= 0, "action {action_id} is not mapped");
    g.canvas.action_state[row as usize] = 5;
}

/// Build the branching-conversation script and arm a fresh slot on a real in-world
/// game, then run the interpreter so the conversation OPENS (2 choices appended, the
/// prompt line shown, the slot blocked). The script:
/// ```text
///   [0]  49 choiceA            ; append choice 0
///   [4]  49 choiceB            ; append choice 1
///   [8]  50 speaker=0 prompt   ; open the conversation (blocks the slot)
///   [14] 51 az==1 -> 24        ; if choice 1 selected, jump to the az==1 branch
///   [18] 34 global[0] = 33     ; (az != 1) set the script global to 33
///   [21] 17 -> 27              ; jump to END
///   [24] 34 global[0] = 77     ; (az == 1) set the script global to 77
///   [27] END                  ; off the end -> the slot retires
/// ```
fn setup_choice_conversation(jar: &Path, clock: &VirtualClock) -> Game {
    let mut g = ingame_world(jar);
    let table = load_dialogue_misc(&mut g, jar);
    compute_conversation_region(&mut g); // c.r()
    assert!(
        g.canvas.conversation_region_w > 0 && g.canvas.conversation_region_h > 0,
        "degenerate conversation region"
    );

    let (a, b, prompt) = pick_short_slots(&g, table);
    let id_a = (table << 16) | a;
    let id_b = (table << 16) | b;
    let id_prompt = (table << 16) | prompt;

    let mut script: Vec<i8> = Vec::new();
    script.push(49);
    script.extend_from_slice(&i24(id_a));
    script.push(49);
    script.extend_from_slice(&i24(id_b));
    script.push(50);
    script.extend_from_slice(&short_bytes(0));
    script.extend_from_slice(&i24(id_prompt));
    // 51 az==1 -> PC 24
    script.push(51);
    script.push(1);
    script.extend_from_slice(&short_bytes(24));
    // 34 set global[0] = 33
    script.push(34);
    script.push(0);
    script.push(33);
    // 17 -> PC 27
    script.push(17);
    script.extend_from_slice(&short_bytes(27));
    // 34 set global[0] = 77
    script.push(34);
    script.push(0);
    script.push(77);
    assert_eq!(script.len(), 27, "script layout drifted");

    if g.canvas.trigger_table.is_empty() {
        g.canvas.trigger_table = vec![vec![0i32; 7]];
    }
    let script_id = g.canvas.placement_blobs.len() as i32;
    g.canvas.placement_blobs.push(script);
    prefetch_dialogue_texts(&mut g);
    g.canvas.active_scripts[0] = vec![0i32; 20];
    g.canvas.active_scripts[0][0] = 1; // armed
    g.canvas.active_scripts[0][1] = 0; // trigger row 0
    g.canvas.active_scripts[0][2] = script_id;
    g.canvas.active_scripts[0][9] = 16; // eval-stack base

    run_scripts(&mut g, clock);
    assert!(
        g.canvas.in_conversation,
        "the script did not open the dialogue"
    );
    assert_eq!(
        g.canvas.conversation_choices.len(),
        2,
        "opcode 49 did not append the two choices"
    );
    assert!(
        !g.canvas.conversation_choice_mode,
        "the conversation opened straight into choice mode"
    );
    assert_eq!(
        g.canvas.active_scripts[0][0], 2,
        "the conversation did not block its slot"
    );
    g
}

/// THE HEADLINE — the choice list paints, the selection navigates through the real
/// controller, and FIRE takes the chosen branch in the interpreter.
#[test]
fn a_branching_conversation_paints_choices_navigates_and_takes_the_branch() {
    require_unzip();
    let jar = en_jar();
    let clock = VirtualClock::new(0);

    let mut g = setup_choice_conversation(&jar, &clock);

    // (1) Enter choice mode through the real c.Y -> c.U controller (RIGHT = a(62)).
    fire_action(&mut g, 62);
    process_input_actions(&mut g, &clock);
    assert!(
        g.canvas.conversation_choice_mode,
        "RIGHT did not enter the choice list (B)"
    );

    // (2) The choice list PAINTS through the true c.f -> c.d -> c.u -> c.s entry.
    let text_color = pal_argb(&g, 5); // F[5] glyph pen
    let real = paint(&mut g);
    let ink_real = f5_ink_in_region(&g, &real, text_color);

    // R3 control: blank the choice text to equal-length spaces (identical layout /
    // highlight bar, only the glyphs vanish), repaint.
    let saved = g.canvas.conversation_choices.clone();
    for block in g.canvas.conversation_choices.iter_mut() {
        for line in block.iter_mut() {
            *line = " ".repeat(line.chars().count());
        }
    }
    let blank = paint(&mut g);
    let ink_blank = f5_ink_in_region(&g, &blank, text_color);
    g.canvas.conversation_choices = saved;

    eprintln!(
        "dialogue_choice: choices={} region {}x{} G={} z={} ink real {ink_real} vs blank {ink_blank}",
        g.canvas.conversation_choices.len(),
        g.canvas.conversation_region_w,
        g.canvas.conversation_region_h,
        g.canvas.conversation_content_height,
        g.canvas.conversation_region_h
    );
    assert!(
        ink_real > ink_blank,
        "no choice-list glyph ink: F[5] real {ink_real} <= blanked {ink_blank}"
    );

    // (3) DOWN through the real c.U moves the selection 0 -> 1.
    assert_eq!(
        g.canvas.conversation_choice_index, 0,
        "selection did not start at 0"
    );
    assert!(
        g.canvas.conversation_content_height <= g.canvas.conversation_region_h,
        "choice content overflows the region ({} > {}); pick shorter slots",
        g.canvas.conversation_content_height,
        g.canvas.conversation_region_h
    );
    fire_action(&mut g, 60); // DOWN = a(60)
    process_input_actions(&mut g, &clock);
    assert_eq!(
        g.canvas.conversation_choice_index, 1,
        "DOWN through c.U did not move the choice selection"
    );

    // (4) FIRE selects -> c.H re-arms the slot; the interpreter takes the az==1 branch.
    fire_action(&mut g, 80); // FIRE / soft-left = a(80)
    process_input_actions(&mut g, &clock);
    assert!(
        !g.canvas.in_conversation,
        "FIRE did not advance/close the conversation"
    );
    assert_eq!(
        g.canvas.active_scripts[0][0], 1,
        "c.H did not re-arm the script slot"
    );
    assert!(
        g.canvas.conversation_choices.is_empty(),
        "c.H did not clear the choices"
    );
    run_scripts(&mut g, &clock); // opcode 51 -> az==1 branch
    assert_eq!(
        g.canvas.script_global_h, 77,
        "the interpreter did not take the az==1 branch (global {} != 77)",
        g.canvas.script_global_h
    );

    // (R3 branch control) — the SAME script, selecting choice 0 (no nav) takes the
    // other branch: the global becomes 33, not 77.
    let mut g0 = setup_choice_conversation(&jar, &clock);
    fire_action(&mut g0, 62); // enter choice mode
    process_input_actions(&mut g0, &clock);
    assert_eq!(
        g0.canvas.conversation_choice_index, 0,
        "control: az moved unexpectedly"
    );
    fire_action(&mut g0, 80); // FIRE selects choice 0
    process_input_actions(&mut g0, &clock);
    assert!(!g0.canvas.in_conversation, "control: FIRE did not advance");
    run_scripts(&mut g0, &clock);
    assert_eq!(
        g0.canvas.script_global_h, 33,
        "control: selecting choice 0 did not take the az!=1 branch (global {} != 33)",
        g0.canvas.script_global_h
    );

    assert_ne!(
        g.canvas.script_global_h, g0.canvas.script_global_h,
        "the two choices produced the same effect — the branch is not choice-driven"
    );
}

/// Build a script that pops a yes/no message box (opcode 2, `n6==1`) then pops+branches
/// on the answer, and arm a fresh slot on a real in-world game. The interpreter runs
/// opcode 2, which OPENS the box and blocks the slot. The script:
/// ```text
///   [0]  2  body header yesno    ; open the yes/no box (soft keys 103 yes / 104 no)
///   [8]  18 -> 17                 ; pop the answer; if nonzero (yes) jump to the yes branch
///   [11] 34 global[0] = 33        ; (no)  set the global to 33
///   [14] 17 -> 20                 ; jump to END
///   [17] 34 global[0] = 77        ; (yes) set the global to 77
///   [20] END
/// ```
fn setup_message_box_script(jar: &Path, clock: &VirtualClock) -> Game {
    let mut g = ingame_world(jar);
    let table = load_dialogue_misc(&mut g, jar);
    let (body, header, _) = pick_short_slots(&g, table);
    let id_body = (table << 16) | body;
    let id_header = (table << 16) | header;

    let mut script: Vec<i8> = Vec::new();
    script.push(2);
    script.extend_from_slice(&i24(id_body));
    script.extend_from_slice(&i24(id_header));
    script.push(1); // n6 == 1 -> a yes/no box (soft keys 103/104)
    script.push(18); // pop; jump-if-nonzero (yes)
    script.extend_from_slice(&short_bytes(17));
    script.push(34); // set global[0] = 33 (no)
    script.push(0);
    script.push(33);
    script.push(17); // goto END
    script.extend_from_slice(&short_bytes(20));
    script.push(34); // set global[0] = 77 (yes)
    script.push(0);
    script.push(77);
    assert_eq!(script.len(), 20, "message-box script layout drifted");

    if g.canvas.trigger_table.is_empty() {
        g.canvas.trigger_table = vec![vec![0i32; 7]];
    }
    let script_id = g.canvas.placement_blobs.len() as i32;
    g.canvas.placement_blobs.push(script);
    g.canvas.active_scripts[0] = vec![0i32; 20];
    g.canvas.active_scripts[0][0] = 1;
    g.canvas.active_scripts[0][2] = script_id;
    g.canvas.active_scripts[0][9] = 16; // eval-stack base

    run_scripts(&mut g, clock);
    assert!(
        g.canvas.in_message_box,
        "opcode 2 did not open the message box"
    );
    assert_eq!(
        g.canvas.active_scripts[0][0], 2,
        "opcode 2 did not block its script slot"
    );
    assert_eq!(
        g.canvas.dialog_resume_slot, 0,
        "opcode 2 did not stash the resume slot (M)"
    );
    // The yes/no soft keys were armed on the box.
    assert_eq!(
        g.canvas.soft_key_left_action, 103,
        "left soft key != 103 (yes)"
    );
    assert_eq!(
        g.canvas.soft_key_right_action, 104,
        "right soft key != 104 (no)"
    );
    g
}

/// THE MESSAGE-BOX DIALOGUE (opcode 2) — a scripted yes/no box blocks the slot; the
/// soft-key `menu_action` resume (103/104) pushes the answer and re-arms the slot, and
/// the interpreter branches on it.
#[test]
fn a_scripted_message_box_resumes_the_slot_with_the_players_answer() {
    require_unzip();
    let jar = en_jar();
    let clock = VirtualClock::new(0);

    // YES — dismiss via the LEFT soft key (a(80) -> menu_action(103) -> push 1).
    let mut yes = setup_message_box_script(&jar, &clock);
    fire_action(&mut yes, 80); // soft-left = a(80)
    process_input_actions(&mut yes, &clock); // message_box_input -> menu_action(103)
    assert!(!yes.canvas.in_message_box, "the box did not dismiss");
    assert_eq!(
        yes.canvas.active_scripts[0][0], 1,
        "menu_action(103) did not re-arm the slot"
    );
    run_scripts(&mut yes, &clock); // opcode 18 pops the answer (1) -> the yes branch
    assert_eq!(
        yes.canvas.script_global_h, 77,
        "the YES answer did not take the nonzero branch (global {} != 77)",
        yes.canvas.script_global_h
    );

    // NO (R3 control) — dismiss via the RIGHT soft key (a(85) -> menu_action(104) ->
    // push 0). The SAME script now takes the other branch.
    let mut no = setup_message_box_script(&jar, &clock);
    fire_action(&mut no, 85); // soft-right = a(85)
    process_input_actions(&mut no, &clock); // message_box_input -> menu_action(104)
    assert!(
        !no.canvas.in_message_box,
        "control: the box did not dismiss"
    );
    run_scripts(&mut no, &clock);
    assert_eq!(
        no.canvas.script_global_h, 33,
        "control: the NO answer did not take the zero branch (global {} != 33)",
        no.canvas.script_global_h
    );

    assert_ne!(
        yes.canvas.script_global_h, no.canvas.script_global_h,
        "yes and no produced the same effect — the answer is not carried through the resume"
    );
}
