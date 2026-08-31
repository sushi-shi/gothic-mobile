//! THE CONVERSATION SCREEN + the trigger-script interpreter, over a real world
//! (increment 29). A trigger byte-script `[53 set-speaker-name, 50 line-1,
//! 50 line-2]` run through the interpreter (`run_script_action` / `c.g`, dispatched
//! by `run_scripts` / `c.L`) opens the scrolling dialogue: the speaker's line — real
//! `DIALOGUE_MISC.lng` text resolved via `localized_text`, word-wrapped — paints
//! through the TRUE in-world entry (`render_frame` `c.f`, state 6 → `render_world`
//! `c.d` → its HUD tail's `if (q) u(graphics)` conversation overlay), and the FIRE
//! key advances (`c.U` → `c.H`) so the script runs the NEXT line.
//!
//! Asserts (over real `_originals`):
//!   1. The script fired a ported effect: the conversation opened (`in_conversation`)
//!      and blocked its slot; the line word-wrapped into `conversation_text`.
//!   2. The dialogue line renders glyphs — the `F[5]` text ink inside the text region
//!      exceeds the same frame with the line blanked to equal-length spaces (identical
//!      layout, only the glyphs vanish, R3).
//!   3. The FIRE key advances through the true `c.Y` → `c.U` input path, re-arming the
//!      slot; running the driver again shows a DIFFERENT next line.
//!
//! Reads content from `_originals` via `unzip -p`; FAILS loudly if absent.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use gothic_game_xlat::canvas::{compute_conversation_region, load_master_data, run_scripts};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::input::{key_pressed, process_input_actions};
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
                "could not locate `_originals/` above {} — the conversation gate requires \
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
    assert!(ok, "`unzip` is required by the conversation gate");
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

/// Load the real `DIALOGUE_MISC` table (index 3) so `localized_text` returns real
/// dialogue strings, exactly as the game loads it (the `.lng` resource + decode).
fn load_dialogue_misc(g: &mut Game, jar: &Path) -> i32 {
    let table = 3i32; // DIALOGUE_MISC
    g.shell.language_mode = 1; // any non-zero mode so decode_lng_string proceeds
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
    g.shell.hud_overlay_active = false; // the c.d HUD-tail overlay path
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

fn distinct_colors(img: &Image) -> HashSet<u32> {
    img.pixels().iter().copied().collect()
}

/// Encode a value the interpreter reads as a 3-byte operand (`i24`): the high byte,
/// then the low-16 short (hi, lo). Matches `script_rd_i24`.
fn i24(v: i32) -> [i8; 3] {
    [
        ((v >> 16) & 0xFF) as u8 as i8,
        ((v >> 8) & 0xFF) as u8 as i8,
        (v & 0xFF) as u8 as i8,
    ]
}

/// Encode a value the interpreter reads as a 2-byte operand (`short`): (hi, lo).
fn short_bytes(v: i32) -> [i8; 2] {
    [((v >> 8) & 0xFF) as u8 as i8, (v & 0xFF) as u8 as i8]
}

/// The index of the longest non-empty slot in a loaded language table (a line that
/// is guaranteed to word-wrap), plus a distinct shorter non-empty slot.
fn pick_slots(g: &Game, table: i32) -> (i32, i32, i32) {
    let t = g.shell.language_strings[table as usize]
        .as_ref()
        .expect("table loaded");
    let mut longest = (0i32, 0usize);
    for (i, s) in t.iter().enumerate() {
        if let Some(s) = s {
            let n = s.chars().count();
            if n > longest.1 {
                longest = (i as i32, n);
            }
        }
    }
    assert!(longest.1 > 40, "no dialogue line long enough to wrap");
    // A distinct non-empty slot for line 2 (any that differs from line 1's text).
    let line1_text = t[longest.0 as usize].clone().unwrap();
    let mut line2 = -1i32;
    for (i, s) in t.iter().enumerate() {
        if let Some(s) = s {
            if !s.is_empty() && i as i32 != longest.0 && *s != line1_text {
                line2 = i as i32;
                if s.chars().count() > 10 {
                    break;
                }
            }
        }
    }
    assert!(line2 >= 0, "no distinct second dialogue slot");
    // A short non-empty slot for the speaker name.
    let mut name = longest.0;
    for (i, s) in t.iter().enumerate() {
        if let Some(s) = s {
            if !s.is_empty() && s.chars().count() <= 24 {
                name = i as i32;
                break;
            }
        }
    }
    (longest.0, line2, name)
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

/// THE HEADLINE — a scripted conversation opens, paints its wrapped `.lng` line, and
/// the fire key advances it to the next line.
#[test]
fn a_scripted_conversation_paints_the_line_and_advances() {
    require_unzip();
    let jar = en_jar();
    let mut g = ingame_world(&jar);
    let table = load_dialogue_misc(&mut g, &jar);
    compute_conversation_region(&mut g); // c.r()
    assert!(
        g.canvas.conversation_region_w > 0 && g.canvas.conversation_region_h > 0,
        "degenerate conversation region {}x{}",
        g.canvas.conversation_region_w,
        g.canvas.conversation_region_h
    );

    let (idx1, idx2, idx_name) = pick_slots(&g, table);
    let text1_id = (table << 16) | idx1;
    let text2_id = (table << 16) | idx2;
    let name_id = (table << 16) | idx_name;

    // The byte-script: set the speaker name, then two dialogue lines.
    // [53, name_id(i24), 50, speaker(short=0), text1(i24), 50, speaker(0), text2(i24)]
    let mut script: Vec<i8> = vec![53];
    script.extend_from_slice(&i24(name_id));
    script.push(50);
    script.extend_from_slice(&short_bytes(0));
    script.extend_from_slice(&i24(text1_id));
    script.push(50);
    script.extend_from_slice(&short_bytes(0));
    script.extend_from_slice(&i24(text2_id));

    // Arm a fresh active-script slot pointing at the script (appended so the map's
    // own blobs are preserved). A non-empty trigger table passes the `c.L` guard.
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
    g.canvas.active_scripts[0][9] = 16; // stack base

    // (1) Run the true dispatch (`c.L`): the interpreter runs 53 then 50, opening the
    // conversation and blocking the slot.
    let clock = VirtualClock::new(0);
    run_scripts(&mut g, &clock);
    assert!(
        g.canvas.in_conversation,
        "the script did not open the conversation"
    );
    assert_eq!(
        g.canvas.active_scripts[0][0], 2,
        "the conversation did not block its script slot"
    );
    let line1 = g.canvas.conversation_text.clone();
    assert!(
        line1.len() >= 2,
        "line 1 did not word-wrap: {} line(s)",
        line1.len()
    );
    assert_eq!(
        g.canvas.conversation_name_id, name_id,
        "opcode 53 did not set the speaker name id"
    );

    // (2) The line paints glyphs through the true c.f → c.d → c.u entry.
    let text_color = pal_argb(&g, 5); // F[5] — the glyph pen
    let real = paint(&mut g);
    let ink_real = f5_ink_in_region(&g, &real, text_color);

    // R3 control: blank the LINE to equal-length spaces (identical layout, region 9
    // font 9), repaint — only the line glyphs vanish (the header name stays).
    let saved = g.canvas.conversation_text.clone();
    for l in g.canvas.conversation_text.iter_mut() {
        *l = " ".repeat(l.chars().count());
    }
    let blank = paint(&mut g);
    let ink_blank = f5_ink_in_region(&g, &blank, text_color);
    g.canvas.conversation_text = saved;

    eprintln!(
        "conversation: line1 {} lines, {} distinct colours, F[5] ink real {ink_real} vs blank {ink_blank}",
        line1.len(),
        distinct_colors(&real).len()
    );
    assert!(
        distinct_colors(&real).len() >= 8,
        "only {} distinct colours — the overlay did not render real content",
        distinct_colors(&real).len()
    );
    assert!(
        ink_real > ink_blank,
        "no dialogue-line glyph ink: F[5] real {ink_real} <= blanked {ink_blank}"
    );

    // (3) The FIRE key advances through the true c.Y → c.U input path. The message-box
    // edge cadence: press, one tick arms the edge, the next fires is_action(80) →
    // c.H (re-arm the slot, close the conversation).
    key_pressed(&mut g, -6); // LEFT soft key (device -6 → button 18 → action 80)
    process_input_actions(&mut g, &clock); // arms the edge
    assert!(g.canvas.in_conversation, "advanced before the edge armed");
    process_input_actions(&mut g, &clock); // is_action(80) → c.H
    assert!(
        !g.canvas.in_conversation,
        "the fire key did not advance/close the conversation"
    );
    assert_eq!(
        g.canvas.active_scripts[0][0], 1,
        "c.H did not re-arm the script slot"
    );

    // Running the driver again shows the NEXT line (opcode 50 #2 → a different text).
    run_scripts(&mut g, &clock);
    assert!(
        g.canvas.in_conversation,
        "the next line did not open after advancing"
    );
    let line2 = g.canvas.conversation_text.clone();
    assert_ne!(line1, line2, "advancing did not show a different next line");
}

/// THE CAMPAIGN ENDING, end to end through the live sim (batch 5): the real map-40
/// BOSS (npc 0, def 56, 400 HP) dies inside `update_npcs` → `handle_entity_death`'s
/// type-4 death trigger (the retired collapse) arms the real ending script (blob 2:
/// latch → sound 73 → quest-16 complete (81, the G-4 decode) → +1000 XP (64) →
/// info-overlay close (76, ported batch 4) → the finale dialogue/waits → the actor
/// move/despawn tail → run-off-end) — and `run_scripts` frames drive it to the
/// terminal state with each finale line dismissed through the real
/// `conversation_advance`.
#[test]
fn boss_death_arms_and_completes_the_campaign_ending() {
    require_unzip();
    let jar = en_jar();
    let mut g = boot_ingame(&jar);
    // The real map-40 world over a live player.
    g.canvas.player_state = vec![0i32; 55];
    g.canvas.player_state[42] = -1;
    g.canvas.player_state[45] = -1;
    g.canvas.player_state[3] = 0x10; // the player-actor flag
    g.canvas.player_state[11] = 40; // standing on map 40
    g.canvas.player_state[12] = 50 | (50 << 16); // alive
    g.canvas.quest_table = vec![vec![0i32; 4]; 19]; // c.s = new int[19][4]
    g.canvas.progress_mask_d = vec![0i32; 23]; // c.D = new int[23] (new-game init)
    {
        let mut dis = ByteSource::new(to_i8(&read_member(&jar, "d")));
        read_pack_header(&mut g, &mut dis).expect("read_pack_header over real /d");
        let grid = read_map_section(&mut g, 40, &mut dis)
            .expect("read_map_section")
            .expect("map 40 present");
        g.world.tile_map = grid;
    }
    alloc_entity_spatial_grid(&mut g);
    build_entity_table(&mut g);
    // This focused fixture injects only /a, /i, and /c; unlike the normal level
    // load it does not publish the referenced .mdl resources.  NPC initialization
    // nevertheless reaches the live weapon-pose selector, so provide structurally
    // valid models for every slot instead of leaving model-flagged rows bound to
    // `None` slots.
    let model = gothic_game_xlat::game::Model {
        streams: vec![vec![Vec::new(); 17]; 4],
        attach: vec![vec![Vec::new()]; 4],
        ..gothic_game_xlat::game::Model::default()
    };
    g.canvas.models = vec![Some(model); 8];
    // The NPC/equipment init `finish_build_level` runs (as `build_npc_states`, progress 50)
    // BEFORE any creature can die: it seeds the idle columns (incl. col 16 = -1) and rolls
    // each creature's worn gear (`equipment_roll`, D29) into the cat0/cat1 instance tables,
    // so the boss's cols 14/15/16 become real instance slots (or -1) — not the raw stream
    // bytes. Without it the boss's death-loot spawn (`spawn_death_loot`, G-162) would read
    // an un-materialized instance row (`def_e[placement_category_0[raw][4]==-1]`).
    gothic_game_xlat::npc::init_entities_after_load(&mut g);
    // The container tables `finish_build_level` builds before any creature can die:
    // `build_door_stock`/`build_container_stock` allocate `container_contents` (sized by
    // the placement tally, which restarts as the slot cursor). Without them the boss's
    // death-loot spawn (`spawn_death_loot`, G-161) has no slot to reserve.
    gothic_game_xlat::world::build_door_stock(&mut g);
    gothic_game_xlat::world::build_container_stock(&mut g);
    // The c.S occupancy/A* grid exactly as build_level allocates it (the pursuit
    // pathfinding reads it).
    g.canvas.tile_render = vec![0i32; (g.world.dim1 * 2 * g.world.dim0 * 2 * 3) as usize];
    g.canvas.game_state = 6;
    let _table = load_dialogue_misc(&mut g, &jar);
    compute_conversation_region(&mut g);

    // The real data facts this test rides on.
    assert_eq!(
        g.canvas.trigger_table[2],
        vec![4, 1, 0, 0, 0, 0, 2],
        "map 40 carries the type-4 death trigger on entity 0 -> script blob 2"
    );
    assert_eq!(
        (g.canvas.npc_entities[0][12] & 0xFFFF) as i16,
        400,
        "the boss (npc 0) has its 400 HP"
    );
    // Opcode 64[25,1000]: apply_stat_delta maps STAT index 25 -> COLUMN 17
    // (the full-word XP counter; stat 17 is a different, split stat on col 25).
    let xp0 = g.canvas.player_state[17];
    assert_eq!(
        (g.canvas.quest_table[16][0] & 0xFFFF) as i16,
        0,
        "quest 16 untouched before the ending"
    );

    let clock = VirtualClock::new(1_000_000);
    // The killing blow lands: drop the boss to 0 HP (the swing's outcome), then the
    // live sim's next tick detects the death and runs the FULL commit.
    g.canvas.npc_entities[0][12] &= 0xFFFF0000u32 as i32; // HP low short = 0
    gothic_game_xlat::npc::update_npcs(&mut g, &clock);
    let armed: Vec<usize> = (0..4)
        .filter(|&s| g.canvas.active_scripts[s][0] != 0)
        .collect();
    assert_eq!(
        armed.len(),
        1,
        "the boss death armed exactly one script slot"
    );
    assert_eq!(
        g.canvas.active_scripts[armed[0]][2], 2,
        "the armed slot carries the ENDING script (blob 2)"
    );
    assert_ne!(
        g.canvas.enemies_killed_mask[40] & 1,
        0,
        "the persistent kill bit for entity 0 is set"
    );

    // Drive the ending to completion: run_scripts frames; dismiss each finale
    // dialogue line through the real conversation_advance (the FIRE-key path).
    let mut frames = 0;
    loop {
        run_scripts(&mut g, &clock);
        if g.canvas.in_conversation {
            gothic_game_xlat::canvas::conversation_advance(&mut g);
        }
        let live = (0..4).any(|s| g.canvas.active_scripts[s][0] != 0);
        frames += 1;
        if !live {
            break;
        }
        assert!(frames < 2000, "the ending script must terminate (no spin)");
    }

    // The terminal state.
    assert_eq!(
        (g.canvas.quest_table[16][0] & 0xFFFF) as i16,
        2,
        "opcode 81 marked quest 16 DONE"
    );
    assert_eq!(
        g.canvas.player_state[17] - xp0,
        1000,
        "opcode 64 granted the +1000 XP ending reward (stat 25 -> col 17)"
    );
    assert_ne!(
        g.canvas.progress_mask_d[5] & (1 << 4),
        0,
        "the ending latch (flag D[5] bit 4) is set - a re-trigger jumps straight off-end"
    );
    assert!(
        !g.canvas.scripted_input_lock,
        "the off-end retire released the opcode-76 scripted lock"
    );
    assert!(!g.canvas.in_conversation, "no dangling finale dialogue");
}
