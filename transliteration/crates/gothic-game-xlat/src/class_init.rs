//! Class initializers (`<clinit>`) and the one-shot instance constructors for
//! the collapsed singletons, modeled as explicit functions called in JVM-trigger
//! order.
//!
//! Implementation #1: strict transliteration. In Java each `<clinit>` runs when
//! its class is first touched; the boot sequence touches `HG` (the MIDlet) first,
//! which constructs `c`, and `a`/`b`/`d` follow. These functions set exactly the
//! static (and collapsed-instance) fields the recovered code initializes with a
//! non-default value; everything else is left at Rust's zero/empty default, which
//! matches Java's default field values.

use crate::game::Game;

/// Run every class initializer in JVM-trigger order (HG, c, a, b, d).
pub fn class_init_all(g: &mut Game) {
    class_init_hg(g);
    class_init_c(g);
    class_init_a(g);
    class_init_b(g);
    class_init_d(g);
}

/// `HG.<clinit>` — the localization tables, audio tables, the RNG, and the -1
/// sentinels the shell starts with.
pub fn class_init_hg(g: &mut Game) {
    let s = &mut g.shell;

    // static char[] a = {'\n',' ',',','?','-',':',';','/','.','!'};
    s.text_break_chars = vec![
        '\n' as u16,
        ' ' as u16,
        ',' as u16,
        '?' as u16,
        '-' as u16,
        ':' as u16,
        ';' as u16,
        '/' as u16,
        '.' as u16,
        '!' as u16,
    ];
    // static String[] d = {"MAIN","DIALOGUE_INITRIA","DIALOGUE_KHORINIS","DIALOGUE_MISC","QUESTS"};
    s.language_table_names = vec![
        "MAIN".to_string(),
        "DIALOGUE_INITRIA".to_string(),
        "DIALOGUE_KHORINIS".to_string(),
        "DIALOGUE_MISC".to_string(),
        "QUESTS".to_string(),
    ];
    // static byte[] c = {1,2,2,2,2};
    s.language_table_load_policy = vec![1, 2, 2, 2, 2];
    // static boolean[] a = new boolean[d.length];
    s.language_table_wanted = vec![false; s.language_table_names.len()];
    // static String[][] b = new String[d.length][];
    s.language_strings = (0..s.language_table_names.len()).map(|_| None).collect();
    // static byte a = 0; String a = ""; String[][] a = null; String c = "";
    s.language_mode = 0;
    s.default_language_code = String::new();
    s.language_code_map = None;
    s.current_language_code = String::new();
    // int i = 0;
    s.rms_status = 0;
    // int g = -1;
    s.color_table_count = -1;

    // static final String[] c = {".mid",".amr",".wav",".mp3",".ott",".mmf",".spf",".wav"};
    s.audio_extensions = [
        ".mid", ".amr", ".wav", ".mp3", ".ott", ".mmf", ".spf", ".wav",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    // static final String[] a = {"audio/midi","audio/amr","audio/x-wav","audio/mpeg","","audio/mmf","","audio/x-wav"};
    s.audio_mime_types = [
        "audio/midi",
        "audio/amr",
        "audio/x-wav",
        "audio/mpeg",
        "",
        "audio/mmf",
        "",
        "audio/x-wav",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    // int u = 0;
    s.sound_channel_count = 0;
    // int x = -1;
    s.deferred_sound_id = -1;

    // private byte[7] e — the game-context register.
    s.context_register = vec![0i8; 7];

    // static boolean l = true — the HUD/menu overlay starts drawn (f39l).
    s.hud_overlay_active = true;
    // static int v = 0; static int j = 0 — left at Rust's default (0), matching
    // Java. (menu_flags, menu_selected_index.)

    // static short a = -1 (f40a) — no menu shown yet (current_menu_id).
    s.current_menu_id = -1;
    // static int h = 1 (f37h) — the quest tab starts on ACTIVE.
    s.quest_tab = 1;
    // static int E = s = z = r = y = t = -1 — the two decorative-row cursor sets
    // start at the -1 sentinel; build_menu_strings resets them each build.
    s.menu_row2_f0 = -1; // t
    s.menu_row2_f1 = -1; // s
    s.menu_row2_f3 = -1; // r
    s.menu_row3_f0 = -1; // y
    s.menu_row3_f1 = -1; // E
    s.menu_row3_f3 = -1; // z
                         // static int b = -1 (f31b) — the item-detail highlighted value-line
                         // cursor starts at the -1 sentinel; the detail builders reset it.
    s.info_value_cursor = -1;
    // f43b/f44c/f47a start null; the layout/scroll/height ints start 0 (defaults).

    // static final Random a = new Random(); (seedable; production seeds from
    // wall time — a run seeds this deterministically, R3).
    s.rng = crate::jrandom::JavaRandom::default();
}

/// `c.<clinit>`/`c.<init>` — the game canvas. Most named fields start at their
/// Java defaults (0 / null / false); the ones the recovered `<clinit>` gives a
/// non-default value (an allocated array here) are set explicitly.
pub fn class_init_c(g: &mut Game) {
    // static final byte[][] d = {{15,15,0,7}, ...}  (jadx `d`) — action_key_map:
    // per-action row `[actionId, repeatFlag, key0, key1, ...]`. `repeatFlag == 15`
    // makes a held key (action_state 10) still fire in is_action; the trailing
    // entries are logical BUTTON indices (0..18) that keyPressed maps device codes
    // to. Verbatim from the recovered `c.<clinit>` literal.
    g.canvas.action_key_map = vec![
        vec![15, 15, 0, 7],
        vec![20, 15, 3, 13],
        vec![25, 15, 1, 9],
        vec![30, 15, 2, 11],
        vec![31, 15, 8],
        vec![32, 15, 14],
        vec![33, 15, 6],
        vec![34, 15, 12],
        vec![35, 15, 4, 10],
        vec![50, 0, 17],
        vec![45, 0, 18],
        vec![40, 0, 5],
        vec![55, 0, 0, 7],
        vec![60, 0, 3, 13],
        vec![61, 0, 1, 9],
        vec![62, 0, 2, 11],
        vec![65, 0, 4, 10],
        vec![85, 0, 17],
        vec![80, 0, 18],
        vec![90, 0, 5],
        vec![95, 0, 15],
        vec![100, 0, 16],
        vec![101, 0, 6],
        vec![102, 0, 7],
        vec![103, 0, 8],
        vec![104, 0, 9],
        vec![115, 0, 10],
        vec![105, 0, 11],
        vec![106, 0, 12],
        vec![107, 0, 13],
        vec![108, 0, 14],
        vec![109, 0, 16],
        vec![110, 0, 6],
        vec![111, 0, 8],
        vec![112, 0, 12],
        vec![113, 0, 14],
        vec![114, 0, 15],
        vec![116, 15, 0],
        vec![117, 15, 3],
        vec![118, 0, 5],
    ];
    // static int al = d.length; — NOT stored (R4): `al` is derived from
    // `action_key_map.len()` by `crate::input::action_row_count`, never mirrored.
    // static byte[] e = new byte[al]  (jadx f104e) — action_state, one per action.
    g.canvas.action_state = vec![0i8; g.canvas.action_key_map.len()];
    // static byte[] d = new byte[20]  (jadx f105d) — key_down_state; elements 0.
    g.canvas.key_down_state = vec![0i8; 20];
    // static byte[] c = new byte[20]  (jadx f106c) — key_up_state, reset to 10 by
    // reset_key_release_state (c.A). Allocated at <clinit>; the elements default 0.
    g.canvas.key_up_state = vec![0i8; 20];
    // static short[] f = new short[165] (f107f) — 15 layout regions × 11 shorts.
    g.canvas.scroll_region_table = vec![0i16; 165];
    g.canvas.marquee_direction = vec![0i16; 15]; // c.c = new short[15] (f109c)
                                                 // static short[] g = new short[45] (f108g) — 15 font slots × 3 shorts.
    g.canvas.font_offset_table = vec![0i16; 45];
    // static int S = 4 (jadx f138S) — quickslot_gap_x, recomputed by the layout.
    g.canvas.quickslot_gap_x = 4;
    // static int[][] k = new int[4][20] (jadx f201k) — active_scripts: the 4 active
    // trigger/script slots the trigger-fire (`c.a:(IIIIIZ)Z`) arms and `run_active_triggers`
    // (`c.L`) drives. Allocated at <clinit>; elements default 0, so slot col-0 (the
    // "active" flag) is 0 (idle) until a trigger fires.
    g.canvas.active_scripts = vec![vec![0i32; 20]; 4];
    // aC/l (screen_width/height) are set by the c(HG) constructor from
    // getWidth()/getHeight(), not <clinit>; they default 0 (a host/test supplies).

    // The player-sim -1 sentinels (field initializers / c.<clinit>). The movement
    // intent flags + sim_frozen + the combat bools default false; the combat lock
    // target (C) starts at its explicit -1 sentinel.
    g.canvas.walk_anim_counter = -1; // private static int aA = -1
    g.canvas.pick_object_kind = -1; // static int b (jadx f148b) = -1 — probe key dormant
    g.canvas.pick_object_style = -1; // static int V = -1
    g.canvas.melee_lock_target = -1; // static int C = -1 — no swing target locked
    g.canvas.attack_cooldown = -1; // private static int f161d = -1
    g.canvas.hud_action_id = -1; // c.<clinit>: Q = -1 (jadx f253Q — the ONE c.Q:I)
    g.canvas.quest_marker_icon = -1; // c.<clinit>: ax = -1 (no quest-objective marker)
    g.canvas.quest_marker_spawn_x = -1; // c.<clinit>: Y = -1
    g.canvas.quest_marker_spawn_y = -1; // c.<clinit>: aw = -1
    g.canvas.soft_key_left_action = -1; // c.<clinit>: L = -1 (message-box soft keys)
    g.canvas.soft_key_right_action = -1; // c.<clinit>: aB = -1
    g.canvas.spinner_count_line = -1; // c.<clinit>: ay = -1 (no @x quantity line yet)
    g.canvas.spinner_price_line = -1; // c.<clinit>: f218T = -1 (no @1 price line yet)

    // LP-training state, c.<clinit> offsets 2419..2448. The speaker/source is the
    // ordinary conversation_speaker (`c.an:I`); retail has no second training-only
    // speaker field.
    g.canvas.training_cost_item_v = -1; // v = -1
    g.canvas.training_item_factor_aq = 0; // aq = 0
    g.canvas.training_stat_av = -1; // av = -1
    g.canvas.training_outcome_at = -1; // at = -1
    g.canvas.script_scratch_ah = 0; // ah = 0
    g.canvas.training_option_count_m = 0; // m = 0
    g.canvas.training_tier_ac = 1; // ac = 1
    g.canvas.training_just_paid_w = false; // w = false

    // The travel-confirm resume slot (c.g:I / c.z:[I one owner): -1 = no pending
    // confirm (Java `c.z` null / `c.g` cleared). Set to a slot by opcode 41, cleared
    // by menu_action 100/101.
    g.canvas.travel_resume_slot = -1;

    // c.<clinit>: `ldc2_w -1L; putstatic d:J` / `putstatic a:J` (baseline bytecode,
    // offsets 2627/2633) — the two save-slot timestamp sentinels (slot 3 = f265d /
    // slot 2 = f266a). A >= 0 timestamp means "a save exists": these gate the
    // in-game/load-game menus' continue/load rows (`set_menu_entry`, the 373/374
    // "Load ..." labels vs the type-4 fillers) and the death-continue box
    // (`player_move_tick`). Left at the Rust i64 default 0 they read as an existing
    // save, so a FRESH New Game wrongly showed the "Load manual save"/"Load autosave"
    // rows the emulator omits (frame oracle route 05-ingame-menu — G-38).
    g.canvas.save_time_slot3 = -1; // c.<clinit>: d:J = -1L
    g.canvas.save_time_slot2 = -1; // c.<clinit>: a:J = -1L

    // static byte[][][][] f188b = new byte[8][][][]; (and the seven peer model
    // tables) — the eight composed-character model slots, all null (unloaded).
    // Collapsed into one `Option<Model>` owner per slot (R4).
    g.canvas.models = (0..8).map(|_| None).collect();
}

/// `a.<clinit>` — the World loader statics. The `d`-pack geometry starts at its
/// `<clinit>` sentinels: `r = F = -1`, `i = p = 16`, `N = 0`, `a = true`. The
/// scratch counters and tables are left at Rust's zero/empty default (Java's
/// default field values).
pub fn class_init_a(g: &mut Game) {
    let w = &mut g.world;
    w.dim0 = -1; // static int r = -1
    w.dim1 = -1; // static int F = -1
    w.tile_w = 16; // static int i = 16
    w.tile_h = 16; // static int p = 16
    w.level_origin = 0; // static int N = 0
    w.rebuild_tiles = true; // static boolean a = true
    w.departed_level = 0; // static int d = 0 (default)
    w.door_facing = -1; // static int e = -1 (the door-facing override sentinel)
}

/// `b.<clinit>` + the one-shot instance constructor. `PROGRESS_PERCENT` is the
/// static; the map/spawn/op fields are the instance defaults (-1 sentinels).
pub fn class_init_b(g: &mut Game) {
    let t = &mut g.level_load_task;
    t.progress_percent = 0; // static a = 0
    t.deferred_op = -1; // c = -1
    t.map_id = -1; // e = -1
    t.spawn_x = -1; // b = -1
    t.spawn_y = -1; // d = -1
    t.use_saved_spawn = false;
}

/// `d.<clinit>` — the ticker statics: no queue, not running, not aborted, not
/// idle, zero ticks.
pub fn class_init_d(g: &mut Game) {
    let d = &mut g.background_ticker;
    d.command_queue = None; // Vector a = null (lazily created)
    d.thread_running = false; // b = false
    d.queue_aborted = false; // f267a = false
    d.idle = false; // c = false
    d.tick_count = 0; // f268a = 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hg_static_tables_match_the_bytecode_constants() {
        let mut g = Game::default();
        class_init_hg(&mut g);
        assert_eq!(g.shell.language_table_names.len(), 5);
        assert_eq!(g.shell.language_table_load_policy, vec![1, 2, 2, 2, 2]);
        assert_eq!(g.shell.text_break_chars[0], '\n' as u16);
        assert_eq!(g.shell.text_break_chars.last(), Some(&('!' as u16)));
        assert_eq!(g.shell.color_table_count, -1);
        assert_eq!(g.shell.deferred_sound_id, -1);
        assert_eq!(g.shell.context_register.len(), 7);
        assert_eq!(g.shell.audio_extensions.len(), 8);
        // Every language-strings slot starts unloaded.
        assert!(g.shell.language_strings.iter().all(|t| t.is_none()));
    }

    #[test]
    fn b_and_d_start_at_their_sentinels() {
        let mut g = Game::default();
        class_init_all(&mut g);
        assert_eq!(g.canvas.melee_lock_target, -1);
        assert_eq!(g.canvas.training_cost_item_v, -1);
        assert_eq!(g.canvas.training_stat_av, -1);
        assert_eq!(g.canvas.training_outcome_at, -1);
        assert_eq!(g.canvas.training_tier_ac, 1);
        assert_eq!(g.canvas.script_scratch_ah, 0);
        assert!(!g.canvas.training_just_paid_w);
        assert_eq!(g.level_load_task.map_id, -1);
        assert_eq!(g.level_load_task.deferred_op, -1);
        assert_eq!(g.level_load_task.progress_percent, 0);
        assert!(g.background_ticker.command_queue.is_none());
        assert!(!g.background_ticker.thread_running);
    }

    #[test]
    fn save_slot_timestamps_start_unset_so_a_fresh_game_offers_no_load_rows() {
        // c.<clinit>: `ldc2_w -1L; putstatic d:J` / `putstatic a:J` (baseline
        // bytecode, offsets 2627/2633). A >= 0 timestamp means "a save exists": the
        // in-game/load menus' `set_menu_entry` emits the 373/374 "Load ..." rows for
        // a >= 0 slot and type-4 fillers for a -1 slot. The Rust i64 default 0 read
        // as an existing save, so a FRESH New Game wrongly showed "Load manual save"
        // / "Load autosave" (frame oracle route 05-ingame-menu — G-38). Red before
        // the class_init_c fix (both defaulted to 0).
        let mut g = Game::default();
        class_init_all(&mut g);
        assert_eq!(
            g.canvas.save_time_slot3, -1,
            "slot-3 (autosave) timestamp must start at the -1 no-save sentinel"
        );
        assert_eq!(
            g.canvas.save_time_slot2, -1,
            "slot-2 (manual save) timestamp must start at the -1 no-save sentinel"
        );
    }
}
