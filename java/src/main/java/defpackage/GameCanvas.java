package defpackage;

import java.io.DataInputStream;
import com.nokia.mid.ui.DirectGraphics;
import com.nokia.mid.ui.DirectUtils;
import com.nokia.mid.ui.FullCanvas;
import javax.microedition.lcdui.Graphics;
import javax.microedition.lcdui.Image;

/**
 * The game engine — obfuscated class {@code c} of the {@code handygames_en_v10}
 * baseline.
 *
 * <p>The original class extends {@code com.nokia.mid.ui.FullCanvas}, implements
 * {@code Runnable}, and owns the ~110ms game loop, the state machine, the
 * tile/sprite/model renderer, key input, the entity/AI/combat simulation, and
 * the campaign-save serialization. This canonical source is recovered
 * incrementally from the baseline bytecode (the authority) with the jadx/CFR
 * decompiles as drafting aids; every member name comes from the reviewed ledger
 * {@code java/reconstruction/symbols.toml} and is written verbatim (snake_case)
 * so ledger, Java, and Rust share one name per member.
 *
 * <p>Recovered so far: the campaign-save wire (save/load/exists) and the
 * constructor. Members marked {@code NOT YET RECOVERED} exist in the original;
 * only their bodies are still pending review.
 */
public final class GameCanvas extends FullCanvas implements Runnable {

    // -----------------------------------------------------------------------
    // Lifecycle singletons.
    // -----------------------------------------------------------------------

    /** {@code c.a:LHG;} — back-reference to the application shell. */
    public static GameShell shell;

    /** {@code c.aC:I} — the canvas width captured at construction. */
    public static int screen_width;

    /** {@code c.l:I} — the canvas height captured at construction. */
    public static int screen_height;

    /** {@code c.u:I} — {@code hud_top_margin}: the top info-plate height the plate-layout builder stamps. */
    public static int hud_top_margin;

    // -----------------------------------------------------------------------
    // The campaign-save wire — every owner below rides the save record whole,
    // in the exact order save_game writes them.
    // -----------------------------------------------------------------------

    /** {@code c.w:[I} — the player-state array (position, health, flags, ...). */
    public static int[] player_state;

    /** {@code c.D:[I} — campaign progress bitmask. */
    public static int[] progress_mask_D;

    /** {@code c.n:[I} — per-level campaign bitmask. */
    public static int[] level_bitmask_n;

    /** {@code c.O:[I} — per-level campaign bitmask. */
    public static int[] level_bitmask_o;

    /** {@code c.K:[I} — per-level campaign bitmask. */
    public static int[] level_bitmask_k;

    /** {@code c.s:[I} — enemies-killed bitmask. */
    public static int[] enemies_killed_mask;

    /** {@code c.t:[I} — per-level campaign bitmask. */
    public static int[] level_bitmask_t;

    /** {@code c.M:[I} — per-level campaign bitmask. */
    public static int[] level_bitmask_m;

    /** {@code c.J:[I} — per-level campaign bitmask. */
    public static int[] level_bitmask_j;

    /** {@code c.p:[I} — per-level campaign bitmask. */
    public static int[] level_bitmask_p;

    /** {@code c.a:[[[I} — the inventory: [6 categories][15 slots] of item stacks. */
    public static int[][][] inventory;

    /** {@code c.s:[[I} — the quest table: 19 quest records. */
    public static int[][] quest_table;

    /** {@code c.b:[[B} — the level placement blobs (spawn points and entity placement). */
    public static byte[][] placement_blobs;

    /**
     * {@code c.d:J} — the autosave (slot 3) timestamp. {@code <clinit>} seeds it to
     * {@code -1L} (bytecode {@code ldc2_w -1L; putstatic d:J}): a {@code >= 0} value
     * means "a save exists" and reveals the in-game/load menus' load rows
     * ({@link GameShell#set_menu_entry}). Omitting the sentinel (defaulting to 0)
     * makes a fresh game read as having a save — frame oracle G-38.
     */
    public static long save_time_slot3 = -1L;

    /** {@code c.a:J} — the manual-save timestamp; {@code <clinit>} seeds it to {@code -1L} (see {@link #save_time_slot3}). */
    public static long save_time_slot2 = -1L;

    // -----------------------------------------------------------------------
    // The trigger byte-script interpreter's world (opcode dispatch surface).
    // -----------------------------------------------------------------------

    /** {@code c.t:[[I} — the trigger table; row {@code [1]} arms/disarms a trigger. */
    public static int[][] triggers;

    /** {@code c.k:[[I} — the four active-script slots: their cells are the VM registers. */
    public static int[][] active_scripts = new int[4][20];

    /** {@code c.q:[[I} — runtime NPC/creature records. */
    public static int[][] npc_entities;

    /** {@code c.a:[[I} — {@code npc_defs}: the creature def rows. */
    public static int[][] npc_defs;

    /** {@code c.S:[I} — the tile render grid; non-null only while a map is live. */
    public static int[] tile_render;

    /** {@code c.a:Lb;} — the level-load task the map-teleport opcode starts. */
    public static LevelLoadTask load_task;

    /** {@code c.e:I} — the live counted-actor tally the spawn/despawn sound tails keep. */
    public static int active_enemy_count;

    /** {@code c.ad:I} — the region music track id. */
    public static int region_music_track;

    /**
     * {@code c.o:Z} — a script gate the interpreter raises on a wait (opcode 1) and at
     * script end, and the conversation setup (opcode 50) lowers. Behavioral name (low
     * confidence, mirrored from the Rust owner; deliberately not in symbols.toml yet).
     */
    public static boolean script_gate_o;

    /** {@code c.p:Z} — the scripted input lock, dropped at script end. Behavioral name (low). */
    public static boolean scripted_input_lock;

    /** {@code c.h:I} — script global variable 0 (opcodes 33/34/35). Behavioral name (low). */
    public static int script_global_h;

    /** {@code c.B:I} — script global variable 1. Behavioral name (low). */
    public static int script_global_b;

    /** {@code c.N:I} — script global variable 2. Behavioral name (low). */
    public static int script_global_n;

    /** {@code c.ak:I} — script global variable 3. Behavioral name (low). */
    public static int script_global_ak;

    /** {@code c.A:I} — script global variable 4. Behavioral name (low). */
    public static int script_global_a;

    /** {@code c.n:I} — the conversation speaker's name text id; -1 at script end. */
    public static int conversation_name_id;

    /** {@code c.an:I} — {@code conversation_speaker}: the speaker portrait sprite id
     * (opcode 50's first operand), stashed when a dialogue line opens. */
    public static int conversation_speaker;

    /** {@code c.n:Z} — the world redraw flag the door-consume opcode raises. */
    public static boolean world_flag_n;

    /** {@code c.az:I} — the selected conversation choice (opcode 51 branches on it). */
    public static int conversation_choice_index;

    /** {@code c.B:Z} — choice-list mode (vs the reading mode) in a conversation. */
    public static boolean conversation_choice_mode;

    /** {@code c.a:Ljava/util/Vector;} — the choices: one word-wrapped String[] per entry. */
    public static java.util.Vector conversation_choices;

    /** {@code c.c:[I} — {@code conversation_script_row}: the owning trigger-script row the open conversation runs (an alias into {@code active_scripts}; null = none). */
    public static int[] conversation_script_row;

    /** {@code c.b:J} — the reading-mode advance deadline (-1: immediate). */
    public static long conversation_advance_after;

    /** {@code c.G:I} — the choice list's total content height. */
    public static int conversation_content_height;

    /** {@code c.z:I} (int) — the conversation region's height. */
    public static int conversation_region_h;

    /** {@code c.r:I} — {@code conversation_region_w}: the dialogue text-window width. */
    public static int conversation_region_w;

    /** {@code c.au:I} — the conversation region's top y. */
    public static int conversation_region_y;

    /** {@code c.aj:I} — {@code conversation_region_x}: the dialogue text-window left x. */
    public static int conversation_region_x;

    /** {@code c.b:[Ljava/lang/String;} — {@code conversation_text}: the current
     * dialogue line, word-wrapped into rows for scroll region 9. */
    public static String[] conversation_text;

    /** {@code c.i:I} (int) — the choice-list scroll offset (&lt;= 0). */
    public static int conversation_scroll_i;

    /** {@code c.L:I} — the modal box's LEFT soft-key action id (106: none). */
    public static int soft_key_left_action = -1;

    /** {@code c.aB:I} — the modal box's RIGHT soft-key action id (106: none). */
    public static int soft_key_right_action = -1;

    /** {@code c.ar:I} — the quantity spinner's minimum. */
    public static int spinner_min;

    /** {@code c.K:I} — the quantity spinner's maximum. */
    public static int spinner_max;

        /** {@code c.a:Ljava/lang/String;} — {@code quickslot_info_text}: the quickslot overlay line. */
    public static String quickslot_info_text;

    /** {@code c.e:[S} — {@code quickslot_slot_pos}: the eight (x,y) quickslot cell positions. */
    public static short[] quickslot_slot_pos;

    /** {@code c.S:I} — {@code quickslot_gap_x}: the horizontal cell gap (min 4). */
    public static int quickslot_gap_x = 4;

    /** {@code c.x:I} — {@code quickslot_gap_y}: the vertical row gap (min 4). */
    public static int quickslot_gap_y;

    /** {@code c.d:S} — {@code quickslot_caption_x}: the caption box left. */
    public static short quickslot_caption_x;

    /** {@code c.b:S} — {@code quickslot_caption_y}: the caption box top. */
    public static short quickslot_caption_y;

    /** {@code c.c:S} — {@code quickslot_caption_w}: the caption box width. */
    public static short quickslot_caption_w;

    /** {@code c.a:S} — {@code quickslot_caption_h}: the caption box height. */
    public static short quickslot_caption_h;

/** {@code c.b:Ljava/lang/String;} — the spinner's typed digit buffer. */
    public static String spinner_input_buffer;

    /** {@code c.g:[S} — per-region font scroll offsets. */
    public static short[] font_offset_table = new short[45];

    /**
     * {@code c.H:()V} — {@code conversation_advance}: dismiss the current dialogue
     * line. Re-arm the owning script row ({@code conversation_script_row[0] = 1}, so
     * {@code run_scripts} runs the next opcode next frame), close the conversation
     * ({@code in_conversation} off), clear the choices, drop the row alias, and — when
     * the line came from a world interaction ({@code dialogue_from_world_e}) — reset the
     * speaker name id.
     */
    public static void conversation_advance() {
        if (conversation_script_row != null) {
            conversation_script_row[0] = 1;
        }
        in_conversation = false;
        conversation_choices.removeAllElements();
        conversation_script_row = null;
        if (dialogue_from_world_e) {
            conversation_name_id = -1;
        }
        dialogue_from_world_e = false;
    }

    /** {@code c.z:[I} — the blocked travel-confirm script's registers (resumed by menu OK). */
    public static int[] travel_resume_regs;

    /** {@code c.g:I} — the blocked travel-confirm script's slot index. */
    public static int travel_resume_slot = -1;

    /**
     * {@code c.M:I} — the active-script slot a message box blocked (the
     * dialogue resume re-arms it); doubles as the travel-confirm destination
     * map id.
     */
    public static int dialog_resume_slot;

    /** {@code c.R:I} — the travel-confirm destination spawn x. */
    public static int dialog_resume_r;

    /** {@code c.ag:I} — the travel-confirm destination spawn y. */
    public static int dialog_resume_ag;

    /** {@code c.Q:I} — the quest-marker destination area (the HUD action id). */
    public static int hud_action_id = -1;

    /** {@code c.Q:[I} — the flat container-contents list (per-container slot runs). */
    public static int[] container_contents;

    /** {@code c.ax:I} — the quest-marker icon. */
    public static int quest_marker_icon = -1;

    /** {@code c.Y:I} — the quest-marker teleport spawn X. */
    public static int quest_marker_spawn_x = -1;

    /** {@code c.aw:I} — the quest-marker teleport spawn Y. */
    public static int quest_marker_spawn_y = -1;

    /** {@code c.ah:I} — the LP-training opcode 54's restart PC (55 jumps back to it). */
    public static int script_scratch_ah = 0;

    /** {@code c.r:[[I} — the 7-column {@code def_r} table ({@code a.q} fills it). */
    public static int[][] def_r;

    // The LP-training statics (opcodes 54/55). Behavioral names, LOW confidence —
    // this subsystem is still a recorded boundary in the Rust; the names mirror the
    // mechanical roles visible in these two opcodes only.

    /** {@code c.at:I} — the training-menu outcome (-1 pending / 0 repeat-done / 1 no LP / 2 no cost item). */
    public static int training_outcome_at = -1;

    /** {@code c.av:I} — the trained stat selector ({@code player_stat} argument). */
    public static int training_stat_av = -1;

    /** {@code c.aq:I} — the per-tier cost factor of the training's item/gold price. */
    public static int training_item_factor_aq = 0;

    /** {@code c.ac:I} — the training tier (1/2/3/4) derived from the current stat. */
    public static int training_tier_ac = 1;

    /** {@code c.m:I} — how many training options opcode 54 appended. */
    public static int training_option_count_m = 0;

    /** {@code c.v:I} — the cost item id ({@code <= 0} means the price is gold). */
    public static int training_cost_item_v = -1;

    /** {@code c.w:Z} — set when 55 just charged a training step; 54 re-opens with prompt 472. */
    public static boolean training_just_paid_w = false;

    // -----------------------------------------------------------------------
    // Construction.
    // -----------------------------------------------------------------------

    /**
     * {@code c.<init>:(LHG;)V} — {@code construct_canvas}. Capture the shell
     * back-reference and the full-screen canvas extent.
     */
    public GameCanvas(GameShell hg) {
        shell = hg;
        screen_width = getWidth();
        screen_height = getHeight();
    }

    // -----------------------------------------------------------------------
    // Campaign save/load.
    // -----------------------------------------------------------------------

    /**
     * {@code c.e:(I)Z} — {@code save_game}. Serialize the whole campaign into
     * save slot {@code slot}'s RMS record and report whether it committed.
     * Slot 3 is the autosave (timestamp {@link #save_time_slot3}); every other
     * slot stamps {@link #save_time_slot2}.
     *
     * <p>Before the owners are written, a {@code player_state[11] == -1} spawn
     * marker is resolved to a concrete position packed from placement blob 0's
     * bytes 3 (low 16 bits) and 4 (high 16 bits). Both the try tail and the
     * whole-body {@code catch (Exception)} null all four shell stream handles;
     * the catch returns {@code false}, the tail {@code true}.
     */
    public static boolean save_game(int slot) {
        try {
            int category;
            GameShell.begin_save_buffer();
            if (slot == 3) {
                save_time_slot3 = System.currentTimeMillis();
                GameShell.save_out.writeLong(save_time_slot3);
            } else {
                save_time_slot2 = System.currentTimeMillis();
                GameShell.save_out.writeLong(save_time_slot2);
            }
            if (player_state[11] == -1) {
                player_state[11] = 0;
                player_state[0] =
                        (short) placement_blobs[0][3] & 0xFFFF
                                | (short) placement_blobs[0][4] << 16 & 0xFFFF0000;
            }
            GameShell.write_int_array(player_state);
            GameShell.write_int_array(progress_mask_D);
            GameShell.write_int_array(level_bitmask_n);
            GameShell.write_int_array(level_bitmask_o);
            GameShell.write_int_array(level_bitmask_k);
            GameShell.write_int_array(enemies_killed_mask);
            GameShell.write_int_array(level_bitmask_t);
            GameShell.write_int_array(level_bitmask_m);
            GameShell.write_int_array(level_bitmask_j);
            GameShell.write_int_array(level_bitmask_p);
            for (category = 0; category < 6; ++category) {
                for (int item = 0; item < 15; ++item) {
                    GameShell.write_int_array(inventory[category][item]);
                }
            }
            for (category = 0; category < 19; ++category) {
                GameShell.write_int_array(quest_table[category]);
            }
            GameShell.flush_save_buffer(slot);
        } catch (Exception exception) {
            GameShell.save_buffer = null;
            GameShell.save_out = null;
            GameShell.load_buffer = null;
            GameShell.load_in = null;
            return false;
        }
        GameShell.save_buffer = null;
        GameShell.save_out = null;
        GameShell.load_buffer = null;
        GameShell.load_in = null;
        return true;
    }

    /**
     * {@code c.d:(I)Z} — {@code load_game}. Restore the campaign from save
     * slot {@code slot}'s RMS record, assigning every owner in the exact order
     * {@link #save_game} wrote it, and report whether the restore completed.
     *
     * <p>A slot whose record store does not open returns {@code false} without
     * touching anything. Otherwise the reads assign their owners as they go, so
     * a malformed record leaves the already-read owners overwritten — the
     * original's behavior, faithfully kept. Both the try tail and the
     * whole-body {@code catch (Exception)} null all four shell stream handles.
     */
    public static boolean load_game(int slot) {
        if (save_slot_exists(slot)) {
            try {
                int category;
                GameShell.begin_load_buffer(slot);
                GameShell.load_in.readLong();
                player_state = GameShell.read_int_array();
                progress_mask_D = GameShell.read_int_array();
                level_bitmask_n = GameShell.read_int_array();
                level_bitmask_o = GameShell.read_int_array();
                level_bitmask_k = GameShell.read_int_array();
                enemies_killed_mask = GameShell.read_int_array();
                level_bitmask_t = GameShell.read_int_array();
                level_bitmask_m = GameShell.read_int_array();
                level_bitmask_j = GameShell.read_int_array();
                level_bitmask_p = GameShell.read_int_array();
                inventory = new int[6][15][];
                for (category = 0; category < 6; ++category) {
                    for (int item = 0; item < 15; ++item) {
                        inventory[category][item] = GameShell.read_int_array();
                    }
                }
                quest_table = new int[19][];
                for (category = 0; category < 19; ++category) {
                    quest_table[category] = GameShell.read_int_array();
                }
                GameShell.save_buffer = null;
                GameShell.save_out = null;
                GameShell.load_buffer = null;
                GameShell.load_in = null;
                return true;
            } catch (Exception exception) {
                GameShell.save_buffer = null;
                GameShell.save_out = null;
                GameShell.load_buffer = null;
                GameShell.load_in = null;
                return false;
            }
        }
        return false;
    }

    /**
     * {@code c.o:(I)Z} — {@code save_slot_exists}. A bare delegate to
     * {@link GameShell#save_slot_openable}: true when the slot's record store
     * opens (i.e. the slot exists).
     */
    public static boolean save_slot_exists(int slot) {
        return GameShell.save_slot_openable(slot);
    }

    /**
     * {@code c.ac:()V} — {@code load_save_times}: peek the 8-byte save timestamp out
     * of slots 3 and 2 (the {@link #save_time_slot3} / {@link #save_time_slot2} longs)
     * when the slot's record store opens. Each read is a faithful try/catch with the
     * four shell stream handles nulled afterwards either way; a missing slot is skipped
     * and a truncated record leaves the previous timestamp.
     */
    public static void load_save_times() {
        if (save_slot_exists(3)) {
            try {
                GameShell.begin_load_buffer(3);
                save_time_slot3 = GameShell.load_in.readLong();
                GameShell.save_buffer = null;
                GameShell.save_out = null;
                GameShell.load_buffer = null;
                GameShell.load_in = null;
            } catch (Exception exception) {
                GameShell.save_buffer = null;
                GameShell.save_out = null;
                GameShell.load_buffer = null;
                GameShell.load_in = null;
            }
        }
        if (save_slot_exists(2)) {
            try {
                GameShell.begin_load_buffer(2);
                save_time_slot2 = GameShell.load_in.readLong();
                GameShell.save_buffer = null;
                GameShell.save_out = null;
                GameShell.load_buffer = null;
                GameShell.load_in = null;
            } catch (Exception exception) {
                GameShell.save_buffer = null;
                GameShell.save_out = null;
                GameShell.load_buffer = null;
                GameShell.load_in = null;
            }
        }
    }

    // -----------------------------------------------------------------------
    // The trigger byte-script interpreter.
    // -----------------------------------------------------------------------

    /**
     * {@code c.g:([II)V} — {@code run_script_action}: the per-trigger byte-script
     * interpreter, a tiny stack machine driving the story beats. It executes the
     * byte-script {@code placement_blobs[slot_regs[2]]} for the armed
     * active-script slot {@code slot_regs} (= {@code active_scripts[slot]}),
     * stepping opcodes until it yields (a wait / dialogue / conversation blocks
     * the slot) or runs off the end of the script.
     *
     * <p>The slot's own cells are its registers: {@code [3]} the PC, {@code [4]}
     * the pending opcode, {@code [5..8]} the decoded operands, {@code [9]} the
     * evaluation-stack pointer (the stack lives in the same array, base 16).
     * Each step first DECODES the opcode's operands, then EXECUTES it. On a
     * yield only {@code [3..6]} are written back — the stack pointer is NOT
     * persisted, so any net push/pop across a yield is deliberately lost (it
     * re-reads {@code [9]} on the next entry, exactly as the original does).
     * {@code [0] == 2} at the loop top means the slot is blocked on a modal.
     */
    public static void run_script_action(int[] slot_regs, int slot) {
        int[] trigger = triggers[slot_regs[1]];
        byte[] script = placement_blobs[slot_regs[2]];
        int pc = slot_regs[3];
        int opcode = slot_regs[4];
        int op1 = slot_regs[5];
        int op2 = slot_regs[6];
        int op3 = slot_regs[7];
        int op4 = slot_regs[8];
        int sp = slot_regs[9];
        boolean ended = false;
        boolean yielded = false;
        do {
            if (slot_regs[0] == 2) {
                return;
            }
            if (opcode == 0) {
                if (pc >= script.length) {
                    ended = true;
                    break;
                }
                opcode = script[pc++];
                switch (opcode) {
                    case 1:
                    case 4:
                    case 5:
                    case 33:
                    case 46:
                    case 72:
                    case 73: {
                        op1 = script[pc++];
                        break;
                    }
                    case 17:
                    case 18:
                    case 19:
                    case 27: {
                        op1 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        break;
                    }
                    case 48: {
                        op1 = script[pc++];
                        break;
                    }
                    case 20:
                    case 21:
                    case 22: {
                        op1 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op2 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        break;
                    }
                    case 2: {
                        op1 = script[pc++] << 16 & 0xFF0000
                                | (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op2 = script[pc++] << 16 & 0xFF0000
                                | (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op3 = script[pc++];
                        break;
                    }
                    case 34:
                    case 35: {
                        op1 = script[pc++];
                        op2 = script[pc++];
                        break;
                    }
                    case 54: {
                        script_scratch_ah = pc - 1;
                        op1 = script[pc++];
                        op2 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op3 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        break;
                    }
                    case 51: {
                        op1 = script[pc++];
                        op2 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        break;
                    }
                    case 40: {
                        op1 = script[pc++];
                        op2 = script[pc++];
                        break;
                    }
                    case 39: {
                        op1 = script[pc++];
                        op2 = script[pc++];
                        break;
                    }
                    case 41:
                    case 45: {
                        op1 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op2 = script[pc++];
                        op3 = script[pc++];
                        break;
                    }
                    case 49: {
                        op1 = script[pc++] << 16 & 0xFF0000
                                | (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        break;
                    }
                    case 50: {
                        op1 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op2 = script[pc++] << 16 & 0xFF0000
                                | (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        break;
                    }
                    case 53: {
                        op1 = script[pc++] << 16 & 0xFF0000
                                | (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        break;
                    }
                    case 44: {
                        op1 = script[pc++];
                        op2 = script[pc++];
                        op3 = script[pc++];
                        op4 = script[pc++];
                        break;
                    }
                    case 42:
                    case 43:
                    case 74: {
                        op1 = script[pc++];
                        op2 = script[pc++];
                        op3 = script[pc++];
                        break;
                    }
                    case 36:
                    case 37:
                    case 38: {
                        op1 = script[pc++];
                        op2 = script[pc++];
                        break;
                    }
                    case 64:
                    case 65: {
                        op1 = script[pc++];
                        op2 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        break;
                    }
                    case 47:
                    case 66:
                    case 67: {
                        op1 = script[pc++];
                        op2 = script[pc++];
                        break;
                    }
                    case 68:
                    case 69: {
                        op1 = script[pc++];
                        op2 = script[pc++];
                        op3 = script[pc++];
                        break;
                    }
                    case 81: {
                        op1 = script[pc++];
                        op2 = script[pc++] << 16 & 0xFF0000
                                | (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        break;
                    }
                    case 80: {
                        op1 = script[pc++];
                        op2 = script[pc++] << 16 & 0xFF0000
                                | (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op3 = script[pc++] << 16 & 0xFF0000
                                | (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op4 = script[pc++];
                        break;
                    }
                    case 75: {
                        op1 = script[pc++];
                        op2 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op3 = script[pc++];
                        op4 = script[pc++];
                        break;
                    }
                    case 55: {
                        op1 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op2 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                        op3 = (short) (script[pc++] << 8 & 0xFF00 | script[pc++] & 0xFF);
                    }
                }
            }
            boolean consumed = true;
            switch (opcode) {
                case 1: {
                    // wait one frame per remaining count; raise the input gate.
                    if (--op1 < 0) break;
                    consumed = false;
                    yielded = true;
                    script_gate_o = true;
                    break;
                }
                case 17: {
                    pc = op1;
                    break;
                }
                case 18: {
                    if (slot_regs[--sp] == 0) break;
                    pc = op1;
                    break;
                }
                case 19: {
                    if (slot_regs[--sp] != 0) break;
                    pc = op1;
                    break;
                }
                case 20: {
                    if (slot_regs[--sp] >= op1) break;
                    pc = op2;
                    break;
                }
                case 21: {
                    if (slot_regs[--sp] <= op1) break;
                    pc = op2;
                    break;
                }
                case 22: {
                    if (slot_regs[--sp] != op1) break;
                    pc = op2;
                    break;
                }
                case 23: {
                    if (slot_regs[--sp] == op1) break;
                    pc = op2;
                    break;
                }
                case 51: {
                    // conversation-choice branch: jump when the selection == op1.
                    if (conversation_choice_index != op1) break;
                    pc = op2;
                    break;
                }
                case 26: {
                    op1 = slot_regs[--sp];
                    // deliberate fall-through into 27: pop the other side and compare.
                }
                case 27: {
                    op2 = slot_regs[--sp];
                    int sign = 0;
                    if (op2 > op1) {
                        sign = 1;
                    } else if (op2 < op1) {
                        sign = -1;
                    }
                    slot_regs[sp++] = sign;
                    break;
                }
                case 33: {
                    switch (op1) {
                        case 0: {
                            slot_regs[sp++] = script_global_h;
                            break;
                        }
                        case 1: {
                            slot_regs[sp++] = script_global_b;
                            break;
                        }
                        case 2: {
                            slot_regs[sp++] = script_global_n;
                            break;
                        }
                        case 3: {
                            slot_regs[sp++] = script_global_ak;
                            break;
                        }
                        case 4: {
                            slot_regs[sp++] = script_global_a;
                        }
                    }
                    break;
                }
                case 34: {
                    switch (op1) {
                        case 0: {
                            script_global_h = op2;
                            break;
                        }
                        case 1: {
                            script_global_b = op2;
                            break;
                        }
                        case 2: {
                            script_global_n = op2;
                            break;
                        }
                        case 3: {
                            script_global_ak = op2;
                            break;
                        }
                        case 4: {
                            script_global_a = op2;
                        }
                    }
                    break;
                }
                case 35: {
                    switch (op1) {
                        case 0: {
                            script_global_h += op2;
                            break;
                        }
                        case 1: {
                            script_global_b += op2;
                            break;
                        }
                        case 2: {
                            script_global_n += op2;
                            break;
                        }
                        case 3: {
                            script_global_ak += op2;
                            break;
                        }
                        case 4: {
                            script_global_a += op2;
                        }
                    }
                    break;
                }
                case 47: {
                    // consume a type-5 door: record its two mask bits, flag it consumed,
                    // and re-probe the interaction under the player.
                    int[] door = resolve_instance(op1, op2);
                    if ((door[3] & 0x1000) == 0 || (byte) (door[8] & 0xFF) != 5) break;
                    int mask = World.door_mask_read();
                    byte bit = (byte) (door[8] >> 8 & 0xFF);
                    mask |= 1 << bit;
                    mark_entity_anim_dirty(door, false);
                    door[3] = door[3] | 0x8000;
                    register_in_occupancy_grid(door, true);
                    world_flag_n = true;
                    World.door_mask_write(mask |= 1 << bit + 1);
                    probe_interaction(
                            (short) (player_state[0] & 0xFFFF),
                            (short) ((player_state[0] & 0xFFFF0000) >> 16));
                    break;
                }
                case 3: {
                    trigger[1] = 0;
                    break;
                }
                case 4: {
                    triggers[op1][1] = 0;
                    break;
                }
                case 5: {
                    triggers[op1][1] = 1;
                    break;
                }
                case 2: {
                    // pop a message-box dialogue line and block this slot; the menu
                    // soft-key arms (103/104 yes-no, 105 acknowledge) re-arm it.
                    set_dialog_context(slot, 0, 0);
                    slot_regs[0] = 2;
                    if (op3 == 1) {
                        show_message_box_localized(op1, op2, 103, 104);
                    } else {
                        show_message_box_localized(op1, op2, 105, 105);
                    }
                    yielded = true;
                    break;
                }
                case 45: {
                    // MAP TELEPORT: fire the type-10 leave triggers inline, configure
                    // the destination load, start the load task, end this script.
                    dispatch_trigger(10, 0, 0, 0, 0, true);
                    load_task.configure_map_load(GameShell.canvas, op1, op2, op3, false);
                    new Thread(load_task).start();
                    ended = true;
                    break;
                }
                case 41: {
                    // TRAVEL-CONFIRM: stash the teleport target, open the OK/Cancel
                    // box named after the destination, block, and record this slot as
                    // the pending travel confirm.
                    set_dialog_context(op1, op2, op3);
                    String body = null;
                    int header_id = 0;
                    if (player_state[11] == -1) {
                        body = GameShell.localized_text(85) + " " + GameShell.localized_text(86);
                        header_id = World.gen_terrain_kind == 2 ? 435 : 436;
                    } else if (player_state[11] <= op1) {
                        body = GameShell.localized_text(84);
                        header_id = 315 + op1;
                    } else {
                        body = GameShell.localized_text(85);
                        header_id = 315 + player_state[11];
                    }
                    show_message_box(body, GameShell.localized_text(header_id), 100, 101);
                    slot_regs[0] = 2;
                    travel_resume_regs = slot_regs;
                    travel_resume_slot = slot;
                    yielded = true;
                    break;
                }
                case 46: {
                    player_state[30] = op1;
                    World.door_facing = op1;
                    break;
                }
                case 48: {
                    npc_entities[op1][12] = npc_entities[op1][12] & 0xFFFF0000;
                    npc_entities[op1][12] = npc_entities[op1][12] | 0xFFFF;
                    break;
                }
                case 40: {
                    // ENTITY DESPAWN: hide, unlink if linked; a counted non-hostile
                    // 0x20 actor decrements the tally and may restore region music.
                    int[] gone = resolve_instance(op1, op2);
                    gone[3] = gone[3] | 0x10000;
                    if ((gone[3] & 2) != 0) {
                        World.unlink_entity(gone);
                    }
                    if ((gone[3] & 0x20) == 0
                            || entity_def_type_is_hostile((short) ((gone[2] & 0xFFFF0000) >> 16))
                            || --active_enemy_count > 0
                            || GameShell.sound_state(region_music_track) == 0) break;
                    GameShell.stop_all_sounds();
                    GameShell.request_sound(region_music_track);
                    break;
                }
                case 39: {
                    // ENTITY SPAWN: un-hide and link — unless a story-progress mask
                    // says this instance was already consumed; a counted non-hostile
                    // 0x20 actor bumps the tally and may start the battle sound.
                    int flags;
                    int area;
                    int bit;
                    int[] born = resolve_instance(op1, op2);
                    int[] descriptor = entity_descriptor(born);
                    int spawn = 1;
                    if (descriptor != null && player_state[11] >= 0) {
                        flags = born[3];
                        area = player_state[11];
                        bit = (short) ((born[2] & 0xFFFF0000) >> 16);
                        if ((flags & 0x80) != 0 && (level_bitmask_m[area] & 1 << bit) != 0
                                || (flags & 0x40) != 0 && (level_bitmask_t[area] & 1 << bit) != 0
                                || (flags & 0x20) != 0 && (enemies_killed_mask[area] & 1 << bit) != 0
                                || (flags & 0x100) != 0 && (level_bitmask_o[area] & 1 << bit) != 0
                                || (flags & 0x200) != 0 && (level_bitmask_k[area] & 1 << bit) != 0
                                || (flags & 0x400) != 0 && (level_bitmask_p[area] & 1 << bit) != 0
                                || (flags & 0x2000) != 0 && (level_bitmask_j[area] & 1 << bit) != 0) {
                            spawn = 0;
                        }
                    }
                    if (spawn != 0) {
                        born[3] = born[3] & 0xFFFEFFFF;
                        if ((born[3] & 2) == 0) {
                            World.link_entity(born);
                        }
                    }
                    if ((born[3] & 0x20) == 0
                            || entity_def_type_is_hostile((short) ((born[2] & 0xFFFF0000) >> 16))) break;
                    ++active_enemy_count;
                    if (GameShell.sound_state(2) == 0) break;
                    GameShell.stop_all_sounds();
                    GameShell.request_sound(2);
                    break;
                }
                case 49: {
                    choice_append(op1);
                    break;
                }
                case 53: {
                    conversation_name_id = op1;
                    break;
                }
                case 50: {
                    start_conversation(op1, op2, slot_regs);
                    script_gate_o = false;
                    yielded = true;
                    break;
                }
                case 74: {
                    // On-map: the col-13 0x20000 order bit + a cleared col-20 low short.
                    // Off-map: the immediate reposition + type-14 trigger scan. NO
                    // break — the original falls through into case 42's body, so the
                    // 42 action ALWAYS runs after (doubling the off-map reposition).
                    if (tile_render != null) {
                        npc_entities[op1][13] = npc_entities[op1][13] | 0x20000;
                        npc_entities[op1][20] = npc_entities[op1][20] & 0xFFFF0000;
                        npc_entities[op1][20] = npc_entities[op1][20] | 0xFFFF;
                    } else {
                        reposition_npc(op1, op2, op3);
                        dispatch_trigger(14, op1, op2, op3, 0, false);
                    }
                    // deliberate fall-through into case 42
                }
                case 42: {
                    if (tile_render != null) {
                        npc_entities[op1][22] = (short) (op2 * 2) & 0xFFFF
                                | (short) (op3 * 2) << 16 & 0xFFFF0000;
                        npc_entities[op1][13] = npc_entities[op1][13] | 0x10000;
                        break;
                    }
                    reposition_npc(op1, op2, op3);
                    dispatch_trigger(14, op1, op2, op3, 0, false);
                    break;
                }
                case 43: {
                    reposition_npc(op1, op2, op3);
                    break;
                }
                case 44: {
                    // move entity (op1,op2) to the packed position of entity (op3,op4).
                    int[] target = resolve_instance(op3, op4);
                    int[] mover = resolve_instance(op1, op2);
                    if ((mover[3] & 2) != 0) {
                        World.place_entity(
                                mover,
                                (short) (target[0] & 0xFFFF),
                                (short) ((target[0] & 0xFFFF0000) >> 16));
                        break;
                    }
                    mover[0] = (short) (target[0] & 0xFFFF) & 0xFFFF
                            | (short) ((target[0] & 0xFFFF0000) >> 16) << 16 & 0xFFFF0000;
                    break;
                }
                case 36: {
                    if ((progress_mask_D[op1] & 1 << op2) != 0) {
                        slot_regs[sp++] = 1;
                        break;
                    }
                    slot_regs[sp++] = 0;
                    break;
                }
                case 37: {
                    progress_mask_D[op1] = progress_mask_D[op1] | 1 << op2;
                    break;
                }
                case 38: {
                    progress_mask_D[op1] = progress_mask_D[op1] & ~(1 << op2);
                    break;
                }
                case 64: {
                    apply_stat_delta(op1, op2, true, false, player_state);
                    break;
                }
                case 65: {
                    apply_stat_delta(op1, op2, false, false, player_state);
                    break;
                }
                case 72: {
                    slot_regs[sp++] = player_stat(op1, false);
                    break;
                }
                case 66: {
                    // GIVE ITEM: collect when the category has room (the intake result
                    // is popped — retail calls c.c:(I[I)Z, NOT the same-letter
                    // direction helper c.c:(I[I)V; finding G-25), else drop the
                    // entity into the world at the player tile after the full-box.
                    int[] given = resolve_instance(op1, op2);
                    if (inventory_has_room(op1, given)) {
                        given[3] = given[3] & 0xFFFEFFFF;
                        add_inventory_item(op1, given);
                        break;
                    }
                    show_message_box(
                            GameShell.localized_text(227), GameShell.localized_text(230), 101, 106);
                    given[3] = given[3] & 0xFFFEFFFF;
                    World.place_entity(
                            given,
                            (short) (player_state[0] & 0xFFFF),
                            (short) ((player_state[0] & 0xFFFF0000) >> 16));
                    break;
                }
                case 68: {
                    int held = item_count(op1, op2);
                    if (held >= op3) {
                        slot_regs[sp++] = 1;
                        break;
                    }
                    slot_regs[sp++] = 0;
                    break;
                }
                case 70: {
                    if (player_state[42] >= 0) {
                        slot_regs[sp++] = 1;
                        break;
                    }
                    slot_regs[sp++] = 0;
                    break;
                }
                case 71: {
                    if (player_state[41] >= 0) {
                        slot_regs[sp++] = 1;
                        break;
                    }
                    slot_regs[sp++] = 0;
                    break;
                }
                case 69: {
                    take_item((short) op2 & 0xFFFF | (short) op1 << 16 & 0xFFFF0000, op3);
                    break;
                }
                case 67: {
                    int[] wanted = resolve_instance(op1, op2);
                    if (inventory_has_room(op1, wanted)) {
                        slot_regs[sp++] = 1;
                        break;
                    }
                    slot_regs[sp++] = 0;
                    break;
                }
                case 52: {
                    GameShell.container_tab = World.first_occupied_q_slot();
                    GameShell.info_lines.removeAllElements();
                    GameShell.set_menu_state(21);
                    GameShell.hud_overlay_active = true;
                    break;
                }
                case 73: {
                    GameShell.request_sound(op1);
                    break;
                }
                case 80: {
                    // QUEST objective start/advance over the one quest table.
                    quest_table[op1][1] = op2;
                    int span = op3 - op2;
                    if (span > quest_table[op1][2]) {
                        quest_table[op1][2] = span;
                    }
                    if ((short) (quest_table[op1][0] & 0xFFFF) == 0) {
                        quest_table[op1][0] = quest_table[op1][0] & 0xFFFF0000;
                        quest_table[op1][0] = quest_table[op1][0] | 1;
                    }
                    quest_table[op1][0] = quest_table[op1][0] & 0xFFFF;
                    quest_table[op1][0] = quest_table[op1][0] | (short) op4 << 16 & 0xFFFF0000;
                    break;
                }
                case 81: {
                    // QUEST objective COMPLETE.
                    quest_table[op1][0] = quest_table[op1][0] & 0xFFFF0000;
                    quest_table[op1][0] = quest_table[op1][0] | 2;
                    if (op2 <= quest_table[op1][2]) break;
                    quest_table[op1][2] = op2 - quest_table[op1][1];
                    break;
                }
                case 75: {
                    // QUEST-OBJECTIVE HUD MARKER; a changed destination re-scrolls the
                    // area label (text region 10).
                    if (hud_action_id != op1) {
                        set_font_slot(10, -2, 0);
                    }
                    hud_action_id = op1;
                    quest_marker_icon = op2;
                    quest_marker_spawn_x = op3;
                    quest_marker_spawn_y = op4;
                    break;
                }
                case 55: {
                    // LP-TRAINING commit: charge the selected tier, then route by the
                    // menu outcome (or loop back to the opcode-54 restart PC).
                    int cost_paid;
                    int step;
                    int index;
                    int lp_cost;
                    int gain_scale;
                    if (conversation_choice_index < training_option_count_m
                            && training_outcome_at == -1) {
                        gain_scale = 1;
                        if (training_stat_av == 2 || training_stat_av == 3) {
                            gain_scale = 2;
                        }
                        lp_cost = 1;
                        for (index = 0; index < conversation_choice_index; ++index) {
                            if (lp_cost == 1) {
                                lp_cost = 5;
                                continue;
                            }
                            lp_cost += 5;
                        }
                        index = lp_cost * training_tier_ac;
                        step = lp_cost * training_item_factor_aq * training_tier_ac;
                        apply_stat_delta(training_stat_av, lp_cost * gain_scale, true, false, player_state);
                        apply_stat_delta(24, -index, true, false, player_state);
                        if (training_item_factor_aq > 0) {
                            if (training_cost_item_v > 0) {
                                cost_paid = (short) training_cost_item_v & 0xFFFF | 0x20000;
                                take_item(cost_paid, step);
                            } else {
                                add_gold(-step);
                            }
                        }
                        training_just_paid_w = true;
                    }
                    if (training_outcome_at == 1) {
                        pc = op2;
                        training_just_paid_w = false;
                    } else if (training_outcome_at == 2) {
                        pc = op3;
                        training_just_paid_w = false;
                    } else if (conversation_choice_index >= training_option_count_m
                            || training_outcome_at == 0) {
                        pc = op1;
                        training_just_paid_w = false;
                    } else {
                        pc = script_scratch_ah;
                    }
                    training_outcome_at = -1;
                    training_stat_av = -1;
                    training_cost_item_v = -1;
                    training_item_factor_aq = 0;
                    break;
                }
                case 54: {
                    // LP-TRAINING menu: derive the tier from the trained stat, refuse
                    // on missing LP / cost item, else append up to three step options
                    // and open the training conversation (471; 472 after a payment).
                    training_stat_av = op1;
                    training_cost_item_v = op2;
                    training_item_factor_aq = op3;
                    int stat_now = player_stat(training_stat_av, true);
                    int tier = 1;
                    int stat_scale = 1;
                    if (training_stat_av == 2 || training_stat_av == 3) {
                        stat_scale = 2;
                    }
                    int base = 0;
                    if (training_stat_av == 2) {
                        base = 50 + player_state[18] * 10;
                    }
                    if (stat_now - base >= 80 * stat_scale) {
                        tier = 4;
                    } else if (stat_now - base >= 65 * stat_scale) {
                        tier = 3;
                    } else if (stat_now - base >= 50 * stat_scale) {
                        tier = 2;
                    }
                    training_tier_ac = tier;
                    if (player_state[19] < tier) {
                        if (training_just_paid_w) {
                            training_outcome_at = 0;
                            break;
                        }
                        training_outcome_at = 1;
                        break;
                    }
                    int held = 0;
                    if (training_item_factor_aq > 0
                            && (held = training_cost_item_v > 0
                                    ? item_count(2, training_cost_item_v)
                                    : player_state[46]) < training_item_factor_aq) {
                        if (training_just_paid_w) {
                            training_outcome_at = 0;
                            break;
                        }
                        training_outcome_at = 2;
                        break;
                    }
                    String cost_name = "";
                    if (training_item_factor_aq > 0) {
                        cost_name = GameShell.localized_text(def_r[training_cost_item_v][0]);
                    }
                    int step = 1;
                    training_option_count_m = 0;
                    for (int i = 0; i < 3; ++i) {
                        int lp_cost = step * tier;
                        int item_cost = step * training_item_factor_aq * tier;
                        if (player_state[19] < lp_cost || held < item_cost) break;
                        String option = GameShell.localized_text(training_stat_av + 29)
                                + " +" + step * stat_scale + "\n(LP: " + lp_cost;
                        if (training_item_factor_aq > 0) {
                            option = option + " " + cost_name + ": " + item_cost;
                        }
                        option = option + " )";
                        choice_append_string(option);
                        ++training_option_count_m;
                        if (step == 1) {
                            step = 5;
                            continue;
                        }
                        step += 5;
                    }
                    choice_append(83);
                    start_conversation(conversation_speaker, 471, slot_regs);
                    if (training_just_paid_w) {
                        start_conversation(conversation_speaker, 472, slot_regs);
                    }
                    yielded = true;
                    break;
                }
                case 76: {
                    scripted_input_lock = true;
                    GameShell.info_lines.removeAllElements();
                    GameShell.hud_overlay_active = false;
                    GameShell.menu_flags = 0;
                    GameShell.menu_selected_index = -1;
                }
            }
            if (!consumed) continue;
            opcode = 0;
        } while (!yielded && !ended);
        if (ended) {
            slot_regs[0] = 0;
            conversation_name_id = -1;
            script_gate_o = true;
            scripted_input_lock = false;
            return;
        }
        slot_regs[3] = pc;
        slot_regs[4] = opcode;
        slot_regs[5] = op1;
        slot_regs[6] = op2;
    }

    // -----------------------------------------------------------------------
    // Interpreter callees — declared surface, bodies NOT YET RECOVERED.
    // -----------------------------------------------------------------------

    /**
     * {@code c.b:(II)[I} — {@code resolve_instance}: category+index to the owning
     * runtime-instance row (0 cat0, 1 cat1, 2 object, 3 cat2, 4 marker, 5 item,
     * 6 npc, 7 exit), or null for an unknown category.
     */
    public static int[] resolve_instance(int category, int index) {
        int[][] table;
        switch (category) {
            case 0:
                table = placement_category_0;
                break;
            case 1:
                table = placement_category_1;
                break;
            case 2:
                table = placement_objects;
                break;
            case 3:
                table = placement_category_2;
                break;
            case 4:
                table = placement_markers;
                break;
            case 5:
                table = placement_items;
                break;
            case 6:
                table = npc_entities;
                break;
            case 7:
                table = placement_exits;
                break;
            default:
                return null;
        }
        return table[index];
    }

    /**
     * {@code c.a:([I)Z} — {@code item_requirement_met}: the player's attribute
     * (col-8 low short: 0 selects attribute 4, 1 attribute 5, anything else has
     * no requirement) meets the required value in the col-8 high short.
     */
    public static boolean item_requirement_met(int[] slot) {
        short kind = (short) (slot[8] & 0xFFFF);
        short required = (short) ((slot[8] & 0xFFFF0000) >> 16);
        int have;
        switch (kind) {
            case 0:
                have = player_stat(4, false);
                break;
            case 1:
                have = player_stat(5, false);
                break;
            default:
                return true;
        }
        return have >= required;
    }

    /**
     * {@code c.a:([[I)I} — {@code free_instance_row}: the first row of a runtime
     * instance table whose key col-4 is free ({@code < 0}), else -1.
     */
    /**
     * {@code c.e:(I)I} — {@code alloc_master_slot}: the first free master-table
     * slot (col 4 < 0) scanning from the def-flag category's partition base in
     * the fixed build order (player, npc, exit, cat0, cat1, object, item, cat2,
     * marker), or -1.
     */
    public static int alloc_master_slot(int flags) {
        int base;
        if ((flags & 0x20) != 0) {
            base = 1;
        } else if ((flags & 0x1000) != 0) {
            base = 1 + npc_entities.length;
        } else if ((flags & 0x40) != 0) {
            base = 1 + npc_entities.length + placement_exits.length;
        } else if ((flags & 0x80) != 0) {
            base = 1 + npc_entities.length + placement_exits.length + placement_category_0.length;
        } else if ((flags & 0x100) != 0) {
            base = 1 + npc_entities.length + placement_exits.length + placement_category_0.length
                    + placement_category_1.length;
        } else if ((flags & 0x200) != 0) {
            base = 1 + npc_entities.length + placement_exits.length + placement_category_0.length
                    + placement_category_1.length + placement_objects.length;
        } else if ((flags & 0x2000) != 0) {
            base = 1 + npc_entities.length + placement_exits.length + placement_category_0.length
                    + placement_category_1.length + placement_objects.length
                    + placement_items.length;
        } else if ((flags & 0x400) != 0) {
            base = 1 + npc_entities.length + placement_exits.length + placement_category_0.length
                    + placement_category_1.length + placement_objects.length
                    + placement_items.length + placement_category_2.length;
        } else {
            base = 1;
        }
        for (int i = base; i < World.entities.length; i++) {
            if (World.entities[i][4] < 0) {
                return i;
            }
        }
        return -1;
    }

    public static int free_instance_row(int[][] table) {
        for (int i = 0; i < table.length; ++i) {
            if (table[i][4] < 0) {
                return i;
            }
        }
        return -1;
    }

    /**
     * {@code c.a:([[I)V} — {@code clear_placement_table}: reset every row's id
     * columns 4 and 0 to -1 (the reserved tail included) — the seed the placement
     * parsers apply before writing rows.
     */
    public static void clear_placement_table(int[][] table) {
        for (int i = 0; i < table.length; ++i) {
            table[i][4] = -1;
            table[i][0] = -1;
        }
    }

    /**
     * {@code c.c:(I)I} — {@code creature_init}: a creature's rolled initial derived
     * stat (col 19): six RNG draws over the def's size/100 budget plus a fixed
     * floor; 0 for a def without the 0x800 stat flag. Bumps {@code World.tally_j}.
     */
    public static int creature_init(int index) {
        int def = npc_entities[index][11];
        if ((npc_defs[def][13] & 0x800) == 0) {
            return 0;
        }
        int fifth = npc_defs[def][12] / 5;
        int capped = fifth;
        if (fifth > 2500) {
            capped = 2500;
        }
        int budget = capped / 20;
        int rolled = (GameShell.random_below(budget) >> 2) + GameShell.random_below(2)
                + (GameShell.random_below(budget) >> 2) + GameShell.random_below(2)
                + (GameShell.random_below(budget) >> 2) + GameShell.random_below(2);
        int floor = (budget >> 2) + 2;
        World.tally_j++;
        return floor + rolled;
    }

    /**
     * {@code c.a:([I)[I} — {@code entity_descriptor}: the def row of an entity —
     * the first matching flag bit picks the owning table ({@code 0x20} npc_defs by
     * col 11; the rest by col 4) — or null for an undescribed row.
     */
    public static int[] entity_descriptor(int[] entity) {
        int flags = entity[3];
        if ((flags & 0x20) != 0) {
            return npc_defs[entity[11]];
        }
        if ((flags & 0x40) != 0) {
            return def_e[entity[4]];
        }
        if ((flags & 0x80) != 0) {
            return def_p[entity[4]];
        }
        if ((flags & 0x100) != 0) {
            return def_r[entity[4]];
        }
        if ((flags & 0x200) != 0) {
            return def_c[entity[4]];
        }
        if ((flags & 0x1000) != 0) {
            return def_w[entity[4]];
        }
        if ((flags & 0x2000) != 0) {
            return def_h[entity[4]];
        }
        if ((flags & 0x400) != 0) {
            return def_u[entity[4]];
        }
        return null;
    }

    /**
     * {@code c.b:(III)V} — {@code reposition_npc}: move npc {@code index} to tile
     * {@code (x, y)} (relinking a linked row); a 0x20 actor also drops its patrol
     * bits/cursor and re-commits its patrol path.
     */
    public static void reposition_npc(int index, int x, int y) {
        int[] row = resolve_instance(6, index);
        if ((row[3] & 0x2) != 0) {
            World.unlink_entity(row);
            row[0] = (short) x & 0xFFFF | (short) y << 16 & 0xFFFF0000;
            row[4] = x * 4096 + 2048;
            row[5] = y * 4096 + 2048;
            World.link_entity(row);
        } else {
            row[0] = (short) x & 0xFFFF | (short) y << 16 & 0xFFFF0000;
            row[4] = x * 4096 + 2048;
            row[5] = y * 4096 + 2048;
        }
        if ((row[3] & 0x20) != 0) {
            row[13] = row[13] & ~0x40;
            row[13] = row[13] & ~0x200;
            row[24] = 0;
            commit_patrol_path((short) ((row[2] & 0xFFFF0000) >> 16));
        }
    }

    /** {@code c.a:(IIIIIZ)Z} — {@code dispatch_trigger}: scan and arm matching triggers. */
    public static boolean dispatch_trigger(int type, int x, int y, int x2, int y2, boolean run_now) {
        if ((player_state[3] & 0x800000) != 0 || (short) (player_state[12] & 0xFFFF) <= 0) {
            return false;
        }
        boolean fired = false;
        for (int i = triggers.length - 1; i >= 0; i--) {
            int[] trigger = triggers[i];
            boolean match;
            if (trigger[0] == 13) {
                match = trigger[0] == type
                        && (x < trigger[2] || x > trigger[3] || y < trigger[4] || y > trigger[5])
                        && x2 >= trigger[2]
                        && x2 <= trigger[3]
                        && y2 >= trigger[4]
                        && y2 <= trigger[5]
                        && trigger[1] == 1;
            } else if (trigger[0] == 8) {
                match = trigger[0] == type
                        && x >= trigger[2]
                        && x <= trigger[3]
                        && y >= trigger[4]
                        && y <= trigger[5]
                        && (x2 < trigger[2] || x2 > trigger[3] || y2 < trigger[4] || y2 > trigger[5])
                        && trigger[1] == 1;
            } else if (trigger[0] == 18) {
                match = trigger[0] == type
                        && x >= trigger[2]
                        && x <= trigger[3]
                        && y >= trigger[4]
                        && y <= trigger[5]
                        && trigger[1] == 1;
            } else {
                match = trigger[0] == type
                        && trigger[2] == x
                        && trigger[3] == y
                        && trigger[4] == x2
                        && trigger[1] == 1;
            }
            if (match) {
                int[] slot = null;
                int slot_index = -1;
                for (int s = 4 - 1; s >= 0; s--) {
                    if (active_scripts[s][0] != 0) {
                        continue;
                    }
                    slot = active_scripts[s];
                    slot_index = s;
                    break;
                }
                if (slot == null) {
                    return fired;
                }
                slot[0] = 1;
                slot[1] = i;
                slot[2] = trigger[6];
                slot[3] = 0;
                slot[4] = 0;
                slot[9] = 16;
                if (run_now) {
                    run_script_action(slot, slot_index);
                }
                fired = true;
            }
        }
        return fired;
    }

    /** {@code c.c:(III)V} — {@code set_dialog_context}: stash the M/R/ag resume context. */
    public static void set_dialog_context(int m, int r, int ag) {
        dialog_resume_slot = m;
        dialog_resume_r = r;
        dialog_resume_ag = ag;
    }

    /** {@code c.b:(IIII)V} — {@code show_message_box_localized}: the by-id forwarder. */
    public static void show_message_box_localized(int body_id, int header_id, int key1, int key2) {
        show_message_box(GameShell.localized_text(body_id), GameShell.localized_text(header_id), key1, key2);
    }

    /** {@code c.a:(Ljava/lang/String;Ljava/lang/String;II)V} — {@code show_message_box}. */
    public static void show_message_box(String body, String header, int key1, int key2) {
        pause_key_armed = false;
        spinner_count_line = -1;
        spinner_price_line = -1;
        javax.microedition.lcdui.Font font = fonts[2];
        message_box_body = GameShell.word_wrap(body, font, screen_width - 5 - 5, 0);
        message_box_header = header;
        int panel = (byte) ((font_metrics[2] >> 16) & 0xFF) * message_box_body.length + 4;
        if (panel < (screen_height >> 2)) {
            panel = screen_height >> 2;
        } else if (panel > (screen_height * 2) / 3) {
            panel = (screen_height * 2) / 3;
        }
        int headerHeight = (byte) ((font_metrics[2] >> 16) & 0xFF) + 3;
        message_box_height = panel + headerHeight + sprite_meta[1486] + 3 + 2;
        message_box_top = (screen_height - message_box_height) >> 1;
        set_scroll_region_bounds(
                8, 5, message_box_top + 2, screen_width - 5 - 5, headerHeight + 5, 532);
        set_scroll_region_bounds(
                7,
                5,
                message_box_top + headerHeight + 2,
                screen_width - 5 - 5,
                panel + 5,
                33);
        set_font_slot(8, -2, 0);
        soft_key_left_action = key1;
        soft_key_right_action = key2;
        in_message_box = true;
    }

    /** {@code c.f:(I)V} — {@code choice_append}: append a dialogue choice by text id. */
    public static void choice_append(int text_id) {
        choice_append_string(dialogue_text(text_id));
    }

    /**
     * {@code c.a:(Ljava/lang/String;)V} — {@code choice_append_string}: word-wrap
     * the option (font 2) to the choice column ({@code conversation_region_w} less
     * the bullet inset) and append the line block to the choice list.
     */
    public static void choice_append_string(String option) {
        int inset = sprite_meta[1683] + 16;
        conversation_choices.addElement(
                GameShell.word_wrap(option, fonts[2], conversation_region_w - inset, 0));
    }

    /** {@code c.a:(II[I)V} — {@code start_conversation}: open the scrolling dialogue. */
    public static void start_conversation(int source, int text_id, int[] slot_regs) {
        set_font_slot(10, -2, 0);
        if (conversation_name_id < 0) {
            if (interaction_mode_b == 1 && interaction_target_id >= 0) {
                int[] descriptor = entity_descriptor(World.entities[interaction_target_id]);
                if (descriptor != null) {
                    conversation_name_id = descriptor[0];
                }
            }
            if (conversation_name_id < 0) {
                conversation_name_id = 0;
            }
        }
        javax.microedition.lcdui.Font font = fonts[2];
        byte glyph_advance = (byte) ((font_metrics[2] >> 16) & 255);
        conversation_text =
                GameShell.word_wrap(dialogue_text(text_id), font, conversation_region_w, 0);
        set_scroll_region_bounds(
                9,
                conversation_region_x,
                conversation_region_y,
                conversation_region_w,
                conversation_region_h,
                113);
        set_font_slot(9, 0, -2);
        set_scroll_region_pad(9, 15 + sprite_meta[1695]);
        conversation_content_height = 0;
        for (int i = 0; i < conversation_choices.size(); i++) {
            String[] choice = (String[]) conversation_choices.elementAt(i);
            conversation_content_height += glyph_advance * choice.length + 10;
        }
        conversation_choice_index = 0;
        in_conversation = true;
        conversation_script_row = slot_regs;
        conversation_scroll_i = 0;
        conversation_speaker = source;
        if (conversation_script_row != null) {
            conversation_script_row[0] = 2;
        }
        conversation_content_height += 10 + sprite_meta[1695];
        conversation_choice_mode = false;
        if (conversation_script_row != null && script_gate_o) {
            conversation_advance_after = System.currentTimeMillis() + 500L;
            return;
        }
        conversation_advance_after = -1L;
    }

    /**
     * {@code c.a:(IZ)I} — {@code player_stat}: read a packed player attribute;
     * {@code hi} picks the high short of a two-value pack (selectors 2/3 return
     * the same short on both branches, kept faithfully).
     */
    public static int player_stat(int selector, boolean hi) {
        switch (selector) {
            case 0:
                return (short) (player_state[12] & 0xFFFF);
            case 1:
                return (short) (player_state[13] & 0xFFFF);
            case 2:
                return hi ? (short) (player_state[54] & 0xFFFF) : (short) (player_state[54] & 0xFFFF);
            case 3:
                return hi
                        ? (short) ((player_state[54] & 0xFFFF0000) >> 16)
                        : (short) ((player_state[54] & 0xFFFF0000) >> 16);
            case 4:
                return hi
                        ? (short) ((player_state[14] & 0xFFFF0000) >> 16)
                        : (short) (player_state[14] & 0xFFFF);
            case 5:
                return hi
                        ? (short) ((player_state[15] & 0xFFFF0000) >> 16)
                        : (short) (player_state[15] & 0xFFFF);
            case 6:
                return player_state[47];
            case 7:
                return player_state[49];
            case 8:
                return player_state[50];
            case 9:
                return (short) (player_state[26] & 0xFFFF);
            case 10:
                return player_state[27];
            case 11:
                return player_state[28];
            case 12:
                return hi
                        ? (short) ((player_state[20] & 0xFFFF0000) >> 16)
                        : (short) (player_state[20] & 0xFFFF);
            case 13:
                return hi
                        ? (short) ((player_state[21] & 0xFFFF0000) >> 16)
                        : (short) (player_state[21] & 0xFFFF);
            case 14:
                return hi
                        ? (short) ((player_state[22] & 0xFFFF0000) >> 16)
                        : (short) (player_state[22] & 0xFFFF);
            case 15:
                return hi
                        ? (short) ((player_state[23] & 0xFFFF0000) >> 16)
                        : (short) (player_state[23] & 0xFFFF);
            case 16:
                return player_state[51];
            case 17:
                return hi
                        ? (short) ((player_state[25] & 0xFFFF0000) >> 16)
                        : (short) (player_state[25] & 0xFFFF);
            case 18:
                return (short) (player_state[24] & 0xFFFF);
            case 19:
                return player_state[29];
            case 20:
            default:
                return 0;
            case 21:
                return player_state[46];
            case 22:
                return player_state[16];
            case 23:
                return player_state[48];
            case 24:
                return player_state[19];
            case 25:
                return player_state[17];
        }
    }

    /**
     * {@code c.a:(II)I} — {@code item_count}: how many of item {@code item_id}
     * the player holds in inventory category {@code category}. The stackable
     * category 2 returns the FIRST matching row's stack count (column 6) and
     * stops; every other category counts matching rows. The match key is
     * column 4 (the item id).
     */
    public static int item_count(int category, int item_id) {
        int count = 0;
        for (int i = 0; i < inventory[category].length; ++i) {
            if (inventory[category][i][4] != item_id) continue;
            if (category == 2) {
                count += inventory[category][i][6];
                break;
            }
            ++count;
        }
        return count;
    }

    /**
     * {@code c.b:(I[I)Z} — {@code inventory_has_room}: whether category
     * {@code category} can accept the resolved item row {@code entity} (whose
     * column 4 is the item id). The stackable category 2 reports room when an
     * existing row already holds the id (the stack merges); ANY category
     * reports room at the first free slot (column 4 == -1). A pure read.
     */
    public static boolean inventory_has_room(int category, int[] entity) {
        int[][] rows = inventory[category];
        for (int i = 0; i < rows.length; ++i) {
            if (category == 2 && rows[i][4] == entity[4]) {
                return true;
            }
            if (rows[i][4] != -1) continue;
            return true;
        }
        return false;
    }

    /**
     * {@code c.t:()V} — {@code reconcile_category2_stacks}: clamp the occupied
     * category-2 stacks against the two-half ammo budget packed in
     * {@code player_state[53]} (low = type 26, high = type 27); excess beyond the
     * budget is removed via {@code take_item}, and an untouched budget half
     * resets to 0.
     */
    public static void reconcile_category2_stacks() {
        short budget26 = (short) (player_state[53] & 0xFFFF);
        short budget27 = (short) ((player_state[53] & 0xFFFF0000) >> 16);
        boolean touched27 = false;
        boolean touched26 = false;
        for (int i = 0; i < 15; i++) {
            if (inventory[2][i][4] >= 0) {
                int[] def = entity_descriptor(inventory[2][i]);
                int excess = 0;
                if (def[6] == 26) {
                    excess = inventory[2][i][6] - budget26;
                    if (excess < 0) {
                        player_state[53] = player_state[53] & 0xFFFF0000;
                        player_state[53] = player_state[53] | (short) (budget26 + excess) & 0xFFFF;
                    }
                    budget26 = 0;
                    touched26 = true;
                } else if (def[6] == 27) {
                    excess = inventory[2][i][6] - budget27;
                    if (excess < 0) {
                        player_state[53] = player_state[53] & 0xFFFF;
                        player_state[53] =
                                player_state[53] | (short) (budget27 + excess) << 16 & 0xFFFF0000;
                    }
                    budget27 = 0;
                    touched27 = true;
                }
                if (excess > 0) {
                    take_item((short) inventory[2][i][4] & 0xFFFF | 0x20000, excess);
                }
            }
        }
        if (!touched27) {
            player_state[53] = player_state[53] & 0xFFFF;
            player_state[53] = player_state[53] | 0;
        }
        if (touched26) {
            return;
        }
        player_state[53] = player_state[53] & 0xFFFF0000;
        player_state[53] = player_state[53] | 0;
    }

    /**
     * {@code c.a:(II)V} — {@code take_item}: remove {@code count} of the packed
     * item (category in the high short of {@code packed_id}, item id in the
     * low). Category 2 decrements the first matching stack in place when more
     * than {@code count} is held, removes the whole slot when exactly
     * {@code count} is held, and does nothing when less is held; every other
     * category removes matching one-per-row slots until {@code count} are gone.
     */
    public static void take_item(int packed_id, int count) {
        short category = (short) ((packed_id & 0xFFFF0000) >> 16);
        short item_id = (short) (packed_id & 0xFFFF);
        int held = item_count(category, item_id);
        if (category == 2) {
            for (int i = 0; i < inventory[category].length; ++i) {
                if (inventory[category][i][4] != item_id) continue;
                if (held > count) {
                    inventory[category][i][6] = inventory[category][i][6] - count;
                    return;
                }
                if (held == count) {
                    remove_item_slot(category, i, held, true, false);
                }
                return;
            }
        } else {
            for (int i = 0; i < inventory[category].length; ++i) {
                if (inventory[category][i][4] != item_id) continue;
                remove_item_slot(category, i, 1, true, false);
                if (--held != 0) continue;
                return;
            }
        }
    }

    /** {@code c.a:(IIIZZ)I} — {@code remove_item_slot}. */
    public static int remove_item_slot(
            int category, int slot, int count, boolean unequip, boolean drop) {
        int master = -1;
        int remaining = -1;
        switch (category) {
            case 0:
                if (!unequip) {
                    int row = free_instance_row(placement_category_0);
                    master = alloc_master_slot(inventory[category][slot][3]);
                    if (row >= 0 && master >= 0) {
                        System.arraycopy(
                                inventory[category][slot],
                                0,
                                placement_category_0[row],
                                0,
                                inventory[category][slot].length);
                        World.entities[master] = placement_category_0[row];
                        int[] entity = World.entities[master];
                        entity[2] = entity[2] & 0xFFFF0000;
                        int[] entity2 = World.entities[master];
                        entity2[2] = entity2[2] | (short) master & 0xFFFF;
                        int[] entity3 = World.entities[master];
                        entity3[2] = entity3[2] & 0xFFFF;
                        int[] entity4 = World.entities[master];
                        entity4[2] = entity4[2] | (short) row << 16 & 0xFFFF0000;
                        World.entities[master][1] = -1;
                        int[] entity5 = World.entities[master];
                        entity5[3] = entity5[3] | 0x40;
                        if (drop) {
                            World.place_entity(
                                    placement_category_0[row],
                                    (short) (player_state[0] & 0xFFFF),
                                    (short) ((player_state[0] & 0xFFFF0000) >> 16));
                        }
                    }
                }
                if (player_state[42] == slot) {
                    apply_equip_effect(category, player_state[42], false);
                    player_state[42] = -1;
                }
                break;
            case 1:
                if (!unequip) {
                    int row = free_instance_row(placement_category_1);
                    master = alloc_master_slot(inventory[category][slot][3]);
                    if (row >= 0 && master >= 0) {
                        System.arraycopy(
                                inventory[category][slot],
                                0,
                                placement_category_1[row],
                                0,
                                inventory[category][slot].length);
                        World.entities[master] = placement_category_1[row];
                        int[] entity = World.entities[master];
                        entity[2] = entity[2] & 0xFFFF0000;
                        int[] entity2 = World.entities[master];
                        entity2[2] = entity2[2] | (short) master & 0xFFFF;
                        int[] entity3 = World.entities[master];
                        entity3[2] = entity3[2] & 0xFFFF;
                        int[] entity4 = World.entities[master];
                        entity4[2] = entity4[2] | (short) row << 16 & 0xFFFF0000;
                        World.entities[master][1] = -1;
                        int[] entity5 = World.entities[master];
                        entity5[3] = entity5[3] | 0x80;
                        if (drop) {
                            World.place_entity(
                                    placement_category_1[row],
                                    (short) (player_state[0] & 0xFFFF),
                                    (short) ((player_state[0] & 0xFFFF0000) >> 16));
                        }
                    }
                }
                if (player_state[41] == slot) {
                    apply_equip_effect(category, player_state[41], false);
                    player_state[41] = -1;
                }
                break;
            case 2:
                if (!unequip) {
                    int row = free_instance_row(placement_objects);
                    master = alloc_master_slot(inventory[category][slot][3]);
                    if (row >= 0 && master >= 0) {
                        System.arraycopy(
                                inventory[category][slot],
                                0,
                                placement_objects[row],
                                0,
                                inventory[category][slot].length);
                        placement_objects[row][6] = count;
                        remaining = inventory[category][slot][6] - count;
                        inventory[category][slot][6] = remaining;
                        World.entities[master] = placement_objects[row];
                        int[] entity = World.entities[master];
                        entity[2] = entity[2] & 0xFFFF0000;
                        int[] entity2 = World.entities[master];
                        entity2[2] = entity2[2] | (short) master & 0xFFFF;
                        int[] entity3 = World.entities[master];
                        entity3[2] = entity3[2] & 0xFFFF;
                        int[] entity4 = World.entities[master];
                        entity4[2] = entity4[2] | (short) row << 16 & 0xFFFF0000;
                        World.entities[master][1] = -1;
                        int[] entity5 = World.entities[master];
                        entity5[3] = entity5[3] | 0x100;
                        if (drop) {
                            World.place_entity(
                                    placement_objects[row],
                                    (short) (player_state[0] & 0xFFFF),
                                    (short) ((player_state[0] & 0xFFFF0000) >> 16));
                        }
                    }
                }
                break;
            case 3:
                if (!unequip) {
                    int row = free_instance_row(placement_category_2);
                    master = alloc_master_slot(inventory[category][slot][3]);
                    if (row >= 0 && master >= 0) {
                        System.arraycopy(
                                inventory[category][slot],
                                0,
                                placement_category_2[row],
                                0,
                                inventory[category][slot].length);
                        World.entities[master] = placement_category_2[row];
                        int[] entity = World.entities[master];
                        entity[2] = entity[2] & 0xFFFF0000;
                        int[] entity2 = World.entities[master];
                        entity2[2] = entity2[2] | (short) master & 0xFFFF;
                        int[] entity3 = World.entities[master];
                        entity3[2] = entity3[2] & 0xFFFF;
                        int[] entity4 = World.entities[master];
                        entity4[2] = entity4[2] | (short) row << 16 & 0xFFFF0000;
                        World.entities[master][1] = -1;
                        int[] entity5 = World.entities[master];
                        entity5[3] = entity5[3] | 0x2000;
                        if (drop) {
                            World.place_entity(
                                    placement_category_2[row],
                                    (short) (player_state[0] & 0xFFFF),
                                    (short) ((player_state[0] & 0xFFFF0000) >> 16));
                        }
                    }
                    if ((short) (player_state[43] & 0xFFFF) == slot) {
                        apply_equip_effect(
                                category, (short) (player_state[43] & 0xFFFF), false);
                        int[] low = player_state;
                        low[43] = low[43] & 0xFFFF0000;
                        int[] low2 = player_state;
                        low2[43] = low2[43] | 0xFFFF;
                    } else if ((short) ((player_state[43] & 0xFFFF0000) >> 16) == slot) {
                        apply_equip_effect(
                                category,
                                (short) ((player_state[43] & 0xFFFF0000) >> 16),
                                false);
                        int[] high = player_state;
                        high[43] = high[43] & 0xFFFF;
                        int[] high2 = player_state;
                        high2[43] = high2[43] | 0xFFFF0000;
                    } else if (player_state[44] == slot) {
                        apply_equip_effect(category, player_state[44], false);
                        player_state[44] = -1;
                    }
                }
                break;
        }
        if (remaining <= 0) {
            int packed =
                    ((short) category & 0xFFFF) | ((short) slot << 16 & 0xFFFF0000);
            for (int quick = 0; quick < 8; ++quick) {
                if (packed == player_state[31 + quick]) {
                    int[] enabled = player_state;
                    enabled[39] = enabled[39] & ((1 << quick) ^ -1);
                    int[] binding = player_state;
                    int bindingIndex = 31 + quick;
                    binding[bindingIndex] = binding[bindingIndex] & 0xFFFF;
                    int[] binding2 = player_state;
                    int bindingIndex2 = 31 + quick;
                    binding2[bindingIndex2] =
                            binding2[bindingIndex2]
                                    | (short) inventory[category][slot][4] << 16 & 0xFFFF0000;
                }
            }
            inventory[category][slot][4] = -1;
        }
        if (drop) {
            int x = (short) (player_state[0] & 0xFFFF);
            int y = (short) ((player_state[0] & 0xFFFF0000) >> 16);
            int current = World.entity_spatial_grid[y][x];
            boolean overlap = false;
            while (current != -1) {
                int flags = World.entities[current][3];
                if ((flags & 0x27C0) > 0 && current != master) {
                    int[] hidden = World.entities[current];
                    hidden[3] = hidden[3] | 0x80000;
                    overlap = true;
                    break;
                }
                current = (short) (World.entities[current][1] & 0xFFFF);
            }
            if (overlap) {
                int[] hidden = World.entities[master];
                hidden[3] = hidden[3] | 0x80000;
                int[] culled = World.entities[master];
                culled[3] = culled[3] | 0x100000;
            }
            probe_interaction(
                    (short) (player_state[0] & 0xFFFF),
                    (short) ((player_state[0] & 0xFFFF0000) >> 16));
        }
        return master;
    }

    /**
     * {@code c.a:(IIZZ[I)V} — {@code apply_stat_delta}: apply a signed {@code amount}
     * to entity {@code w}'s stat {@code selector}. Two flag-setting arms pick the
     * target column and packing: the creature arm ({@code w[3] & 0x20}) handles only
     * stat 0; the player arm ({@code w[3] & 0x10}) maps every stat id to its packed
     * {@code int[]} column, low/high short, and cap/floor rules. The shared apply body
     * then updates the column: {@code add} adds to the current value (else sets it),
     * the low/high flags pick the packed short (else the whole int), the cap flag caps
     * at the companion max ({@code capCol}), the floor flag floors at 1, and the
     * companion flag also writes the companion column. God mode ({@link #god_mode})
     * makes the player's stat-0 apply a no-op. Pure arithmetic (no deep calls).
     * Reached by the movement tick's periodic HP regen and the combat/level-up
     * appliers.
     */
    public static void apply_stat_delta(int selector, int amount, boolean add, boolean silent, int[] w) {
        int col = -1;
        int capCol = -1;
        boolean capHigh = false;
        boolean doCap = true;
        boolean writeLow = false;
        boolean writeHigh = false;
        boolean writeCompanion = false;
        boolean floorOne = false;
        boolean currentVsMax = false;
        if ((w[3] & 0x20) != 0 && selector == 0) {
            col = 12;
            writeLow = true;
            capCol = 12;
            capHigh = true;
        }
        if ((w[3] & 0x10) != 0) {
            switch (selector) {
                case 0:
                    if (god_mode) {
                        return;
                    }
                    col = 12;
                    writeLow = true;
                    capCol = 12;
                    capHigh = true;
                    break;
                case 1:
                    col = 13;
                    writeLow = true;
                    capCol = 13;
                    capHigh = true;
                    break;
                case 2:
                    col = 12;
                    if (!silent) {
                        capCol = 54;
                        capHigh = false;
                        doCap = false;
                        writeLow = true;
                        writeHigh = true;
                        writeCompanion = true;
                    } else {
                        capCol = 12;
                        capHigh = true;
                        writeLow = true;
                        writeCompanion = true;
                        floorOne = true;
                    }
                    break;
                case 3:
                    col = 13;
                    if (!silent) {
                        capCol = 54;
                        capHigh = true;
                        doCap = false;
                        writeLow = true;
                        writeHigh = true;
                        writeCompanion = true;
                    } else {
                        capCol = 13;
                        capHigh = true;
                        writeLow = true;
                        writeCompanion = true;
                        floorOne = true;
                    }
                    break;
                case 4:
                    col = 14;
                    currentVsMax = true;
                    break;
                case 5:
                    col = 15;
                    currentVsMax = true;
                    break;
                case 22:
                    col = 16;
                    break;
                case 24:
                    col = 19;
                    break;
                case 6:
                    col = 47;
                    break;
                case 23:
                    col = 48;
                    break;
                case 7:
                    col = 49;
                    break;
                case 8:
                    col = 50;
                    break;
                case 9:
                    col = 26;
                    currentVsMax = true;
                    break;
                case 16:
                    col = 51;
                    break;
                case 12:
                    col = 20;
                    currentVsMax = true;
                    break;
                case 13:
                    col = 21;
                    currentVsMax = true;
                    break;
                case 14:
                    col = 22;
                    currentVsMax = true;
                    break;
                case 15:
                    col = 23;
                    currentVsMax = true;
                    break;
                case 18:
                    col = 24;
                    currentVsMax = true;
                    break;
                case 17:
                    col = 25;
                    currentVsMax = true;
                    break;
                case 10:
                    col = 27;
                    break;
                case 11:
                    col = 28;
                    break;
                case 19:
                    col = 29;
                    break;
                case 20:
                    col = 25;
                    currentVsMax = true;
                    break;
                case 21:
                    col = 46;
                    break;
                case 25:
                    col = 17;
                    break;
            }
        }
        if (currentVsMax) {
            if (silent) {
                writeLow = true;
                writeHigh = false;
            } else {
                writeLow = true;
                writeHigh = true;
            }
        }
        if (col < 0) {
            return;
        }
        int cap = -1;
        if (capCol != -1) {
            if (!capHigh) {
                cap = (short) (w[capCol] & 0xFFFF);
            } else {
                cap = (short) ((w[capCol] & 0xFFFF0000) >> 16);
            }
            if (writeCompanion) {
                cap = add ? cap + amount : amount;
                if (!capHigh) {
                    w[capCol] = w[capCol] & 0xFFFF0000;
                    w[capCol] = w[capCol] | (short) cap & 0xFFFF;
                } else {
                    w[capCol] = w[capCol] & 0xFFFF;
                    w[capCol] = w[capCol] | (short) cap << 16 & 0xFFFF0000;
                }
            }
        }
        if (add) {
            if (writeLow) {
                int value = (short) (w[col] & 0xFFFF) + amount;
                if (value > cap && cap >= 0 && doCap) {
                    value = cap;
                }
                if (value <= 0 && floorOne) {
                    value = 1;
                }
                w[col] = w[col] & 0xFFFF0000;
                w[col] = w[col] | (short) value & 0xFFFF;
            }
            if (writeHigh) {
                int value = (short) ((w[col] & 0xFFFF0000) >> 16) + amount;
                if (value > cap && cap >= 0 && doCap) {
                    value = cap;
                }
                if (value <= 0 && floorOne) {
                    value = 1;
                }
                w[col] = w[col] & 0xFFFF;
                w[col] = w[col] | (short) value << 16 & 0xFFFF0000;
            }
            if (!writeHigh && !writeLow) {
                int value = w[col] + amount;
                if (value > cap && cap >= 0 && doCap) {
                    value = cap;
                }
                if (value <= 0 && floorOne) {
                    value = 1;
                }
                w[col] = value;
            }
        } else {
            int value = amount;
            if (value > cap && cap >= 0 && doCap) {
                value = cap;
            }
            if (value <= 0 && floorOne) {
                value = 1;
            }
            if (writeLow) {
                w[col] = w[col] & 0xFFFF0000;
                w[col] = w[col] | (short) value & 0xFFFF;
            }
            if (writeHigh) {
                w[col] = w[col] & 0xFFFF;
                w[col] = w[col] | (short) value << 16 & 0xFFFF0000;
            }
            if (!writeHigh && !writeLow) {
                w[col] = value;
            }
        }
    }

    /**
     * {@code c.d:([I)V} — {@code apply_consumable_effect}: apply a consumable item
     * slot's effect over the player record. The item's {@code def_r} row
     * ({@code def_r[slot[4]]}) carries the stat column (col 3) and signed magnitude
     * (col 6), applied by {@link #apply_stat_delta}, then the use sound
     * {@code request_sound(33)}. Reached by {@code use_inventory_item} case 2.
     */
    public static void apply_consumable_effect(int[] slot) {
        int[] def = def_r[slot[4]];
        apply_stat_delta(def[6], def[3], true, false, player_state);
        GameShell.request_sound(33);
    }

    /**
     * {@code c.c:([IZ)V} — {@code apply_item_stat_effect}: apply ({@code apply}) or
     * remove the worn item {@code slot}'s stat contributions over the player record
     * ({@link #player_state}). The flat armour bonus (def cols 11..13 into
     * {@code w[27..29]}, when flag {@code 0x80}) is applied directly; the item's
     * socketed-rune (slot cols 6/7 resolved through {@link #def_g}) plus inherent (def
     * cols 5..9) effects are gathered into the seven-entry effect scratch (the
     * {@code c.h:[I} static, cleared to -1 before use — it carries no cross-call state,
     * so it is modelled call-local), each packed as {@code stat | magnitude << 16} and
     * applied through {@link #apply_stat_delta} with the magnitude negated on removal.
     */
    public static void apply_item_stat_effect(int[] slot, boolean apply) {
        int[] def = entity_descriptor(slot);
        if ((slot[3] & 128) != 0) {
            if (apply) {
                player_state[27] = player_state[27] + def[11];
                player_state[28] = player_state[28] + def[12];
                player_state[29] = player_state[29] + def[13];
            } else {
                player_state[27] = player_state[27] - def[11];
                player_state[28] = player_state[28] - def[12];
                player_state[29] = player_state[29] - def[13];
            }
        }
        int[] scratch = new int[7];
        for (int i = 0; i < scratch.length; ++i) {
            scratch[i] = -1;
        }
        if ((slot[3] & 64) != 0 || (slot[3] & 128) != 0 || (slot[3] & 8192) != 0) {
            for (int i = 0; i < 2; ++i) {
                if (slot[6 + i] != -1) {
                    int rune = (short) ((slot[6 + i] & 0xFFFF0000) >> 16);
                    scratch[i] =
                            (short) def_g[rune][3] & 0xFFFF
                                    | (short) (slot[6 + i] & 0xFFFF) << 16 & 0xFFFF0000;
                }
            }
            for (int i = 0; i < 5; ++i) {
                if (def[5 + i] != -1) {
                    scratch[2 + i] = def[5 + i];
                }
            }
        }
        for (int i = 0; i < scratch.length; ++i) {
            if (scratch[i] == -1) {
                continue;
            }
            int stat = (short) (scratch[i] & 0xFFFF);
            int magnitude = (short) ((scratch[i] & 0xFFFF0000) >> 16);
            if (!apply) {
                magnitude = magnitude * -1;
            }
            apply_stat_delta(stat, magnitude, true, true, player_state);
        }
    }

    /**
     * {@code c.a:(IIZ)V} — {@code apply_equip_effect}: apply ({@code apply}) or remove
     * the stat effect of the item worn in inventory {@code category}/{@code ref}. A
     * {@code -1} category or ref, or a slot already vacated ({@code col 4 == -1}), does
     * nothing; otherwise the item row is applied through
     * {@link #apply_item_stat_effect}. Distinct from the same-shaped requirement query
     * {@code can_equip} ({@code c.a:(IIZ)Z}), which the bytecode keeps apart by return
     * descriptor.
     */
    public static void apply_equip_effect(int category, int ref, boolean apply) {
        if (category == -1) {
            return;
        }
        if (ref == -1) {
            return;
        }
        if (inventory[category][ref][4] == -1) {
            return;
        }
        apply_item_stat_effect(inventory[category][ref], apply);
    }

    /**
     * {@code c.a:(IIZ)Z} — {@code can_equip}: whether the player meets the equip
     * requirement of the item at slot {@code slot} of inventory {@code category}
     * (only categories 0/1 reach here). The slot's col-8 low short is the
     * required attribute KIND ({@code 0} → attribute 4, {@code 1} → attribute 5,
     * any other → no requirement), its high short the required VALUE, compared
     * against {@link #player_stat} over the one {@code player_state} owner. On
     * failure, when {@code show}, raise the requirement message box (line 80 for
     * attribute 4, 79 for attribute 5); the silent form is the post-equip
     * re-validation check. Distinct by return descriptor from the same-shaped
     * {@link #apply_equip_effect} ({@code c.a:(IIZ)V}).
     */
    public static boolean can_equip(int category, int slot, boolean show) {
        short kind = (short) (inventory[category][slot][8] & 65535);
        short req = (short) ((inventory[category][slot][8] & -65536) >> 16);
        if (kind == 0) {
            if (player_stat(4, false) >= req) {
                return true;
            }
            if (show) {
                show_message_box(
                    GameShell.localized_text(80), GameShell.localized_text(230), 101, 106);
            }
            return false;
        }
        if (kind != 1 || player_stat(5, false) >= req) {
            return true;
        }
        if (show) {
            show_message_box(
                GameShell.localized_text(79), GameShell.localized_text(230), 101, 106);
        }
        return false;
    }

    /**
     * {@code c.j:(I)Z} — {@code entity_def_type_is_hostile}: creature
     * {@code index}'s def class byte (col 27) is one of the story-hostile types
     * 6..9 (a negative def index is never hostile).
     */
    public static boolean entity_def_type_is_hostile(int index) {
        int kind = npc_defs[npc_entities[index][11]][27];
        if (npc_entities[index][11] >= 0) {
            return kind == 6 || kind == 7 || kind == 8 || kind == 9;
        }
        return false;
    }

    /** {@code c.f:(III)V} — {@code set_font_slot}: store font slot {@code slot}'s (dx, dy) offset and clear its scroll. */
    public static void set_font_slot(int slot, int dx, int dy) {
        font_offset_table[slot * 3 + 0] = (short) dx;
        font_offset_table[slot * 3 + 1] = (short) dy;
        font_offset_table[slot * 3 + 2] = 0;
    }

    /** {@code c.h:(I)I} — {@code random_door_mask}: {@code n} independent coin flips into a bitmask. */
    public static int random_door_mask(int n) {
        int mask = 0;
        for (int bit = 0; bit < n; bit++) {
            if (GameShell.random_below(2) == 1) {
                mask |= 1 << bit;
            }
        }
        return mask;
    }

    /**
     * {@code c.a:([IZ)V} — {@code mark_entity_anim_dirty}: set the col-10 redraw
     * bit 0x10000 (always) and 0x20000 (when {@code flag}).
     */
    public static void mark_entity_anim_dirty(int[] entity, boolean flag) {
        entity[10] = entity[10] | 0x10000;
        if (flag) {
            entity[10] = entity[10] | 0x20000;
        }
    }

    /**
     * {@code c.b:([IZ)V} — {@code register_in_occupancy_grid}: stamp an entity's
     * tile occupancy/collision bits into the {@code c.S} ({@code tile_render})
     * render/collision grid. Faithful early return when {@code c.S} is
     * unallocated ({@code S == null}). Three flag-selected footprints, checked in
     * the bytecode order: bit {@code 0x10} sprites stamp a 2x2 cell around the
     * combat-tile anchor; bit {@code 0x20} movable actors stamp their
     * def-bbox-scaled ({@code >> 11}) cell; bit {@code 0x1000} blockers stamp the
     * projected bbox from the {@code entity_point} scratch with the stronger
     * {@code 0x8000} block value. The {@code 0x10}/{@code 0x20} writes skip cells
     * already fully blocked ({@code (col2 & 0xC000) == 0x8000}); the
     * {@code 0x1000} write does not. {@code flag} or the row's {@code 0x8000}
     * flag pick the passable-vs-blocking value. Each occupied cell's col-2 slot
     * is {@code S[row*tgw*2*3 + col*3 + 2]} (the occupancy index). {@code a.F} =
     * {@code World.tile_grid_height}; {@code a.r} = {@code World.tile_grid_width};
     * {@code b:([I)I} = {@code entity_combat_tile}; {@code a:([I)[I} =
     * {@code entity_descriptor}; {@code a.c:([I[I)V} = {@code World.entity_point}
     * into {@code World.scratch_q}. The {@code iArr[3] = i6} write-backs (0x10 and
     * 0x1000 branches) are no-ops ({@code i6} already equals {@code iArr[3]}); the
     * 0x20 branch omits even that.
     */
    public static void register_in_occupancy_grid(int[] iArr, boolean flag) {
        if (tile_render == null) {
            return;
        }
        int i2 = 0;
        int i3 = 0;
        int i4 = 0;
        int i5 = 0;
        int i6 = iArr[3];
        if ((i6 & 16) != 0) {
            int i7 = entity_combat_tile(iArr);
            i2 = (short) (i7 & 65535);
            i4 = (short) ((i7 & -65536) >> 16);
            i3 = i2 + 1;
            i5 = i4 + 1;
            int i8 = 16384;
            if (flag) {
                i8 = 0;
            }
            for (int i9 = i4; i9 <= i5; i9++) {
                for (int i10 = i2; i10 <= i3; i10++) {
                    if (i9 >= 0
                            && i10 >= 0
                            && i9 <= World.tile_grid_height * 2
                            && i10 < World.tile_grid_width * 2) {
                        if ((tile_render[i9 * World.tile_grid_width * 2 * 3 + i10 * 3 + 2] & 49152)
                                != 32768) {
                            tile_render[i9 * World.tile_grid_width * 2 * 3 + i10 * 3 + 2] &= -49153;
                            tile_render[i9 * World.tile_grid_width * 2 * 3 + i10 * 3 + 2] |=
                                    i8 & 49152;
                        }
                    }
                }
            }
            iArr[3] = i6;
            return;
        }
        if ((i6 & 32) != 0) {
            int[] iArr2 = entity_descriptor(iArr);
            int i8 = entity_combat_tile(iArr);
            i2 = (short) (i8 & 65535);
            i4 = (short) ((i8 & -65536) >> 16);
            i3 = i2 + ((short) (iArr2[3] & 65535) - (short) (iArr2[2] & 65535) >> 11);
            i5 =
                    i4
                            + ((short) ((iArr2[3] & -65536) >> 16)
                                            - (short) ((iArr2[2] & -65536) >> 16)
                                    >> 11);
            int i9 = 16384;
            if (flag || (i6 & 32768) != 0) {
                i9 = 0;
            }
            for (int i10 = i4; i10 <= i5; i10++) {
                for (int i11 = i2; i11 <= i3; i11++) {
                    if (i10 >= 0
                            && i11 >= 0
                            && i10 <= World.tile_grid_height * 2
                            && i11 < World.tile_grid_width * 2) {
                        if ((tile_render[i10 * World.tile_grid_width * 2 * 3 + i11 * 3 + 2] & 49152)
                                != 32768) {
                            tile_render[i10 * World.tile_grid_width * 2 * 3 + i11 * 3 + 2] &= -49153;
                            tile_render[i10 * World.tile_grid_width * 2 * 3 + i11 * 3 + 2] |=
                                    i9 & 49152;
                        }
                    }
                }
            }
            return;
        }
        if ((i6 & 4096) != 0) {
            int[] iArr2 = entity_descriptor(iArr);
            World.entity_point(iArr, World.scratch_q);
            i2 = World.scratch_q[0] + (short) (iArr2[2] & 65535) >> 11;
            i4 = World.scratch_q[1] + (short) ((iArr2[2] & -65536) >> 16) >> 11;
            i3 = World.scratch_q[0] + (short) (iArr2[3] & 65535) >> 11;
            i5 = World.scratch_q[1] + (short) ((iArr2[3] & -65536) >> 16) >> 11;
            int i8 = 32768;
            if (flag || (i6 & 32768) != 0) {
                i8 = 16384;
            }
            for (int i9 = i4; i9 <= i5; i9++) {
                for (int i10 = i2; i10 <= i3; i10++) {
                    if (i9 >= 0
                            && i10 >= 0
                            && i9 <= World.tile_grid_height * 2
                            && i10 < World.tile_grid_width * 2) {
                        tile_render[i9 * World.tile_grid_width * 2 * 3 + i10 * 3 + 2] &= -49153;
                        tile_render[i9 * World.tile_grid_width * 2 * 3 + i10 * 3 + 2] |= i8 & 49152;
                    }
                }
            }
            iArr[3] = i6;
        }
    }

    /**
     * {@code c.a:(II)[I} — {@code pick_object_at_tile}: pick the topmost pickable
     * OBJECT / region entity at tile {@code (x, y)}. Walks the entity spatial-grid
     * list at that tile (skipping culled {@code 0x100000} rows); for the first
     * entity whose flag bits mark it a region/object it stamps
     * {@code interaction_target_id} (the running index), {@code pick_object_kind},
     * and {@code pick_object_style}, and returns that entity's DEFINITION row; else
     * {@code null}. The sole caller is {@link #probe_interaction}. See crosswalk
     * G-20 (the creature-container branch is un-nested from the creature gate),
     * G-21 (the chest-DOOR type-8 pick resolves through {@code a.a:(I[I)I}), and
     * G-160 (the CREATURE-container type-0x20 pick reads the entity's OWN col 17,
     * NOT the resolver — faithful to the bytecode).
     */
    public static int[] pick_object_at_tile(int x, int y) {
        if (x < 0
                || x >= World.tile_grid_width
                || y < 0
                || y >= World.tile_grid_height) {
            return null;
        }
        int idx = World.entity_spatial_grid[y][x];
        while (true) {
            if (idx == -1) {
                return null;
            }
            int[] row = World.entities[idx];
            int flags = row[3];
            if ((flags & 0x100000) != 0) {
                idx = (short) (row[1] & 0xFFFF);
                continue;
            }
            if ((flags & 0x80000) != 0) {
                interaction_target_id = idx;
                pick_object_kind = 7;
                pick_object_style = 1;
                return entity_descriptor(row);
            }
            if ((flags & 0x100) != 0) {
                interaction_target_id = idx;
                pick_object_kind = 0;
                pick_object_style = 3;
                return def_r[row[4]];
            }
            if ((flags & 0x40) != 0) {
                interaction_target_id = idx;
                pick_object_kind = 0;
                pick_object_style = 3;
                return def_e[row[4]];
            }
            if ((flags & 0x80) != 0) {
                interaction_target_id = idx;
                pick_object_kind = 0;
                pick_object_style = 3;
                return def_p[row[4]];
            }
            if ((flags & 0x2000) != 0) {
                interaction_target_id = idx;
                pick_object_kind = 0;
                pick_object_style = 3;
                return def_h[row[4]];
            }
            if ((flags & 0x400) != 0) {
                interaction_target_id = idx;
                pick_object_kind = 0;
                pick_object_style = 3;
                return def_u[row[4]];
            }
            if ((flags & 0x200) != 0) {
                interaction_target_id = idx;
                pick_object_kind = 0;
                pick_object_style = 3;
                return def_c[row[4]];
            }
            if ((flags & 0x20) != 0) {
                if (entity_def_type_is_hostile((short) ((row[2] & 0xFFFF0000) >> 16))
                        && (row[13] & 2) == 0
                        && (row[3] & 0x10000) == 0) {
                    interaction_target_id = idx;
                    pick_object_kind = 1;
                    pick_object_style = 2;
                    return npc_defs[row[11]];
                }
                if ((row[13] & 2) != 0) {
                    int i4 = (short) (row[17] & 0xFFFF);
                    int i5 = (short) ((container_contents[i4] & 0xFFFF0000) >> 16);
                    if (i5 > 0) {
                        interaction_target_id = idx;
                        pick_object_kind = 7;
                        pick_object_style = 1;
                        return npc_defs[row[11]];
                    }
                }
                idx = (short) (row[1] & 0xFFFF);
                continue;
            }
            if ((flags & 0x1000) != 0) {
                int i4 = (byte) (row[8] & 0xFF);
                switch (i4) {
                    case 8: {
                        int i5 = World.resolve_container_slot_base(idx, null);
                        int hi = (short) ((container_contents[i5] & 0xFFFF0000) >> 16);
                        if (hi == 0) {
                            idx = (short) (row[1] & 0xFFFF);
                            continue;
                        }
                        pick_object_kind = 7;
                        pick_object_style = 1;
                        interaction_target_id = idx;
                        return def_w[row[4]];
                    }
                    case 4:
                    case 5: {
                        int i6 = (byte) (row[8] >> 8 & 0xFF);
                        int i7 = World.door_mask_read();
                        if ((i7 & 1 << i6) != 0) {
                            if (i4 != 4) {
                                idx = (short) (row[1] & 0xFFFF);
                                continue;
                            }
                            pick_object_kind = 7;
                            pick_object_style = 1;
                        } else if ((i7 & 1 << i6 + 1) != 0) {
                            int i8 = (byte) (row[8] >> 16 & 0xFF);
                            int i9 = (byte) (row[8] >> 24 & 0xFF);
                            pick_object_kind = 6;
                            pick_object_style = 0;
                            if (i9 > 0) {
                                pick_object_kind = 4;
                                pick_object_style = 6;
                            }
                            if (i8 > 0) {
                                int i10 = 0;
                                while (i10 < inventory[5].length) {
                                    int i11 = inventory[5][i10][4];
                                    if (i11 >= 0 && def_c[i11][4] == i8) {
                                        pick_object_kind = 5;
                                        pick_object_style = 5;
                                        break;
                                    }
                                    i10++;
                                }
                            }
                        } else {
                            pick_object_kind = 3;
                            pick_object_style = 4;
                        }
                        interaction_target_id = idx;
                        return def_w[row[4]];
                    }
                    default:
                        idx = (short) (row[1] & 0xFFFF);
                        continue;
                }
            }
            idx = (short) (row[1] & 0xFFFF);
        }
    }

    /** {@code c.c:(II)V} — {@code probe_interaction} at a tile. */
    public static void probe_interaction(int x, int y) {
        boolean i2 = false;
        boolean i3 = false;
        int saved_ai = interaction_target_id;
        int saved_b = pick_object_kind;
        int[] obj = null;
        interaction_target_id = -1;
        pick_object_kind = -1;
        pick_object_style = -1;
        probe_scan_priority = -1;
        int facing = player_state[30];
        int dx = -1;
        while (dx < 2) {
            int dy = -1;
            while (dy < 2) {
                int i8;
                if (facing == 0 && dy < 0
                        || facing == 2 && dy > 0
                        || facing == 3 && dx < 0
                        || facing == 1 && dx > 0) {
                    i8 = 2;
                } else if ((facing == 0 || facing == 2) && dy == 0
                        || (facing == 3 || facing == 1) && dx == 0) {
                    i8 = 1;
                } else {
                    i8 = 0;
                }
                if (i8 >= probe_scan_priority) {
                    int[] cell = pick_object_at_tile(x + dx, y + dy);
                    if (cell != null) {
                        if (i8 > probe_scan_priority) {
                            i2 = false;
                            i3 = false;
                        }
                        if (i2 && i8 == probe_scan_priority) {
                            i3 = true;
                        } else {
                            probe_scan_priority = i8;
                            obj = cell;
                            i2 = true;
                        }
                    }
                }
                dy++;
            }
            dx++;
        }
        if (i3) {
            interaction_target_id = -1;
            pick_object_kind = -1;
            switch (player_state[30]) {
                case 0:
                    y--;
                    break;
                case 1:
                    x++;
                    break;
                case 2:
                    y++;
                    break;
                case 3:
                    x--;
                    break;
            }
            if (x < 0 || x >= World.tile_grid_width || y < 0 || y >= World.tile_grid_height) {
                interaction_target_id = -1;
                pick_object_kind = -1;
                return;
            }
            int idx = World.entity_spatial_grid[y][x];
            while (idx != -1) {
                obj = pick_object_at_tile(x, y);
                idx = (short) (World.entities[idx][1] & 0xFFFF);
            }
        }
        if (saved_ai == interaction_target_id && saved_b == pick_object_kind) {
            return;
        }
        if (interaction_target_id < 0) {
            return;
        }
        int ai = interaction_target_id;
        tooltip_text = "";
        int flags3 = World.entities[ai][3];
        if ((flags3 & 0x1000) == 0 && (flags3 & 0x80000) == 0) {
            if ((flags3 & 0x100) != 0) {
                int col6 = World.entities[ai][6];
                if (col6 > 1) {
                    tooltip_text =
                            new StringBuffer().append(col6).append("x ").toString();
                }
            }
            tooltip_text =
                    new StringBuffer()
                            .append(tooltip_text)
                            .append(GameShell.localized_text(obj[0]))
                            .toString();
        }
        set_font_slot(6, -2, 0);
    }

    /** {@code c.k:(I)Z} — {@code add_gold}: adjust {@code w[46]}, refusing a negative balance. */
    public static boolean add_gold(int delta) {
        if (player_state[46] + delta < 0) {
            return false;
        }
        player_state[46] = player_state[46] + delta;
        return true;
    }

    /**
     * {@code c.c:(I[I)V} — {@code marker_direction}: write the normalized
     * direction (x2048 / (magnitude + 1)) from the entity {@code v[i]} toward
     * the marker row {@code m[i]} (or the entity's own col-9/10 point when no
     * marker is bound) into {@code out[0..1]} — the {@code b}/{@code d} scratch
     * pair feeds {@code r([I)I}. NOT the give-item intake (that is the
     * same-letter {@code c.c:(I[I)Z} {@code add_inventory_item} — finding
     * G-25). NOT YET RECOVERED.
     */
    public static void marker_direction(int category, int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: c.c:(I[I)V");
    }

    // -----------------------------------------------------------------------
    // Level-build surface (driven by World.build_level) — bodies pending.
    // -----------------------------------------------------------------------

    /** {@code c.y:Z} — the simulation pause flag the level build clears. */
    public static boolean paused;

    /**
     * {@code c.V:()V} — {@code build_vertical_runs}: the tile vertical-run / occlusion
     * builder. Three passes over the level tile grid {@code World.tile_map} ({@code a.b}):
     * pass 1 clears each cell's top marker bit ({@code & Integer.MAX_VALUE}) and its 12-14
     * run bits ({@code & -28673}); pass 2 walks each column upward (window 7) accumulating
     * the length of the unobstructed run of matching floor tiles into bits 12-14 (the near
     * cell) and bits 28-30 (the far cell, top-bit-tagged); pass 3 caps every still-untagged
     * cell at the max run ({@code 0x70000000}) and clears the top marker bit. Pure {@code a.b}
     * bit-manipulation; the {@code (i8 & 7) << {12,28}} runs never touch bit 31. An empty
     * {@code a.b} deref-NPEs (never on a real map, whose grid is non-empty).
     */
    public static void build_vertical_runs() {
        // Pass 1: clear the top marker bit and the 12-14 run bits (the trailing `| 0` is an
        // identity kept faithful to the bytecode).
        for (int i2 = 0; i2 < World.tile_map[0].length; ++i2) {
            for (int i3 = 0; i3 < World.tile_map.length; ++i3) {
                World.tile_map[i3][i2] = World.tile_map[i3][i2] & Integer.MAX_VALUE;
                World.tile_map[i3][i2] = World.tile_map[i3][i2] & -28673 | 0;
            }
        }
        // Pass 2: accumulate the upward vertical run per cell.
        for (int i5 = 0; i5 < World.tile_map[0].length; ++i5) {
            for (int i6 = 0; i6 < World.tile_map.length; ++i6) {
                int i7 = -1;
                for (int i8 = 0; i8 < 7 && i6 - i8 >= 0; ++i8) {
                    if ((World.tile_map[i6 - i8][i5] & Integer.MIN_VALUE) == 0
                            && (World.tile_map[i6 - i8][i5] >> 28 & 7) == i8) {
                        if (i7 == -1) {
                            World.tile_map[i6][i5] =
                                    World.tile_map[i6][i5] & -28673 | (i8 & 7) << 12;
                        } else {
                            World.tile_map[i6 - i7][i5] =
                                    World.tile_map[i6 - i7][i5] & -1879048193 | (i8 & 7) << 28;
                            World.tile_map[i6 - i7][i5] =
                                    World.tile_map[i6 - i7][i5] | Integer.MIN_VALUE;
                        }
                        i7 = i8;
                    }
                }
                if (i7 == -1) {
                    World.tile_map[i6][i5] = World.tile_map[i6][i5] & -28673 | 28672;
                } else {
                    World.tile_map[i6 - i7][i5] =
                            World.tile_map[i6 - i7][i5] & -1879048193 | 1879048192;
                }
            }
        }
        // Pass 3: cap untagged cells at the max run; clear the top marker bit.
        for (int i10 = 0; i10 < World.tile_map[0].length; ++i10) {
            for (int i11 = 0; i11 < World.tile_map.length; ++i11) {
                if ((World.tile_map[i11][i10] & Integer.MIN_VALUE) == 0) {
                    World.tile_map[i11][i10] =
                            World.tile_map[i11][i10] & -1879048193 | 1879048192;
                }
                World.tile_map[i11][i10] = World.tile_map[i11][i10] & Integer.MAX_VALUE;
            }
        }
    }

    /** {@code c.X:I} — {@code cache_cols}: the tile-cache width in tiles ({@code screen/tile + 2}). */
    public static int cache_cols;

    /** {@code c.s:I} — {@code cache_rows}: the tile-cache height in tiles. */
    public static int cache_rows;

    /** {@code c.H:I} — {@code cache_col_origin}: the cached view's tile-column origin (-1 = invalid). */
    public static int cache_col_origin;

    /** {@code c.af:I} — {@code cache_row_origin}: the cached view's tile-row origin (-1 = invalid). */
    public static int cache_row_origin;

    /** {@code c.a:Z} — {@code cache_dirty_full}: force a full tile-cache redraw. */
    public static boolean cache_dirty_full;

    /** {@code c.a:Ljavax/microedition/lcdui/Image;} — {@code tile_buffer}: the camera tile back-buffer. */
    public static Image tile_buffer;

    /** {@code c.a:Ljavax/microedition/lcdui/Graphics;} — {@code tile_buffer_gfx}: its graphics handle. */
    public static Graphics tile_buffer_gfx;

    /**
     * {@code c.K:()V} — {@code alloc_camera_tile_buffer}: (re)allocate the camera
     * tile cache ({@code screen/tile + 2} cells each way), grab its Graphics, and
     * reset the scroll scratch to a full redraw.
     */
    public static void alloc_camera_tile_buffer() {
        cache_cols = screen_width / World.tile_cell_width + 2;
        cache_rows = screen_height / World.tile_cell_height + 2;
        tile_buffer = Image.createImage(cache_cols * World.tile_cell_width, cache_rows * World.tile_cell_height);
        tile_buffer_gfx = tile_buffer.getGraphics();
        cache_col_origin = -1;
        cache_row_origin = -1;
        cache_dirty_full = true;
        System.gc();
    }

    /**
     * {@code c.c:(IIII)V} — {@code render_tiles_to_buffer}: paint tile columns
     * {@code [x0, x1)} x rows {@code [y0, y1)} into the camera tile cache
     * ({@code tile_buffer} via its retained {@code tile_buffer_gfx}). Each cell wraps
     * modulo the cache tile extents, is blacked, then (in map bounds) has each layer's
     * tile (2 layers on the overworld {@code player_state[11] == 0}, else 1) blitted from
     * its atlas page in the cell's 4-bit orientation. The fill color is set once before
     * the loop; the blit is byte-for-byte the {@link #render_tile} switch (dest = the
     * cache cell).
     */
    public static void render_tiles_to_buffer(int x0, int y0, int x1, int y1) {
        tile_buffer_gfx.setColor(0);
        for (int col = x0; col < x1; col++) {
            for (int row = y0; row < y1; row++) {
                int cx = col % cache_cols * World.tile_cell_width;
                int cy = row % cache_rows * World.tile_cell_height;
                tile_buffer_gfx.fillRect(cx, cy, World.tile_cell_width, World.tile_cell_height);
                if (col >= 0 && col < World.tile_map[0].length && row >= 0
                        && row < World.tile_map.length) {
                    short page_sprite = (short) (World.level_origin_id & 0xFFFF);
                    for (int layer = 0; layer < (player_state[11] == 0 ? 2 : 1); layer++) {
                        byte cell = (byte) (World.tile_map[row][col] >> (layer << 4) & 0xFF);
                        byte orient = (byte) (World.tile_map[row][col] >> 8 + (layer << 4) & 0xF);
                        if (cell >= 0) {
                            short atlas_cols = sprite_meta[page_sprite * 11 + 5];
                            short atlas_rows = sprite_meta[page_sprite * 11 + 6];
                            int src_x = cell % atlas_cols * World.tile_cell_width;
                            int src_y = cell / atlas_cols % atlas_rows * World.tile_cell_height;
                            int page_col = 0;
                            if (sprite_meta[page_sprite * 11 + 4] == 5) {
                                page_col = World.animated_page_column_b;
                            }
                            DirectGraphics direct = tile_buffer_gfx instanceof DirectGraphics
                                    ? (DirectGraphics) tile_buffer_gfx
                                    : DirectUtils.getDirectGraphics(tile_buffer_gfx);
                            int u = src_x;
                            int v = src_y;
                            int clip_x = tile_buffer_gfx.getClipX();
                            int clip_y = tile_buffer_gfx.getClipY();
                            int clip_w = tile_buffer_gfx.getClipWidth();
                            int clip_h = tile_buffer_gfx.getClipHeight();
                            int manip = 0;
                            int off_u = 0;
                            int off_v = 0;
                            int img_w = sprite_frames[page_sprite][page_col].getWidth();
                            int img_h = sprite_frames[page_sprite][page_col].getHeight();
                            int tw = World.tile_cell_width;
                            int th = World.tile_cell_height;
                            switch (orient) {
                                case 0: {
                                    off_u = -u;
                                    off_v = -v;
                                    break;
                                }
                                case 5: {
                                    off_u = -(img_h - v - th);
                                    off_v = -u;
                                    int t = tw;
                                    tw = th;
                                    th = t;
                                    manip = 270;
                                    break;
                                }
                                case 3: {
                                    off_u = -(img_w - u - tw);
                                    off_v = -(img_h - v - th);
                                    manip = 180;
                                    break;
                                }
                                case 6: {
                                    off_u = -v;
                                    off_v = -(img_w - u - tw);
                                    int t = tw;
                                    tw = th;
                                    th = t;
                                    manip = 90;
                                    break;
                                }
                                case 2: {
                                    off_u = -(img_w - u - tw);
                                    off_v = -v;
                                    manip = 8192;
                                    break;
                                }
                                case 7: {
                                    off_u = -(img_h - v - th);
                                    off_v = -(img_w - u - tw);
                                    int t = tw;
                                    tw = th;
                                    th = t;
                                    manip = 16654;
                                    break;
                                }
                                case 1: {
                                    off_u = -u;
                                    off_v = -(img_h - v - th);
                                    manip = 8372;
                                    break;
                                }
                                case 4: {
                                    off_u = -v;
                                    off_v = -u;
                                    int t = tw;
                                    tw = th;
                                    th = t;
                                    manip = 16474;
                                }
                            }
                            tile_buffer_gfx.clipRect(cx, cy, tw, th);
                            direct.drawImage(sprite_frames[page_sprite][page_col], cx + off_u,
                                    cy + off_v, 20, manip);
                            tile_buffer_gfx.setClip(clip_x, clip_y, clip_w, clip_h);
                        }
                        page_sprite = (short) ((World.level_origin_id & 0xFFFF0000) >> 16);
                    }
                }
            }
        }
    }

    /**
     * {@code c.E:()V} — {@code scroll_tile_cache}: recompute the cache tile origin
     * ({@code cache_col_origin} / {@code cache_row_origin}) from the camera by floor
     * division (Java {@code /} truncates; the {@code < 0} decrement floors), then either
     * repaint the whole cache once (a full-redraw request) or incrementally repaint only
     * the newly-exposed columns and rows.
     */
    public static void scroll_tile_cache() {
        int oldCol = cache_col_origin;
        int oldRow = cache_row_origin;
        cache_col_origin = camera_x / World.tile_cell_width;
        if (camera_x < 0) {
            cache_col_origin = cache_col_origin - 1;
        }
        cache_row_origin = camera_y / World.tile_cell_height;
        if (camera_y < 0) {
            cache_row_origin = cache_row_origin - 1;
        }
        if (cache_dirty_full) {
            render_tiles_to_buffer(cache_col_origin, cache_row_origin,
                    cache_col_origin + cache_cols, cache_row_origin + cache_rows);
            cache_dirty_full = false;
            return;
        }
        if (cache_col_origin != oldCol) {
            if (oldCol < cache_col_origin) {
                while (oldCol + cache_cols < cache_col_origin) {
                    oldCol = oldCol + cache_cols;
                }
                render_tiles_to_buffer(oldCol + cache_cols, oldRow,
                        cache_col_origin + cache_cols, oldRow + cache_rows);
            } else {
                while (oldCol - cache_cols > cache_col_origin) {
                    oldCol = oldCol - cache_cols;
                }
                render_tiles_to_buffer(cache_col_origin, oldRow, oldCol, oldRow + cache_rows);
            }
            oldCol = cache_col_origin;
        }
        if (cache_row_origin != oldRow) {
            if (oldRow < cache_row_origin) {
                while (oldRow + cache_rows < cache_row_origin) {
                    oldRow = oldRow + cache_rows;
                }
                render_tiles_to_buffer(oldCol, oldRow + cache_rows,
                        oldCol + cache_cols, cache_row_origin + cache_rows);
            } else {
                while (oldRow - cache_rows > cache_row_origin) {
                    oldRow = oldRow - cache_rows;
                }
                render_tiles_to_buffer(oldCol, cache_row_origin, oldCol + cache_cols, oldRow);
            }
        }
    }

    /** {@code c.D:()V} — {@code free_tile_buffer}: drop the buffer and its graphics (the unload path). */
    public static void free_tile_buffer() {
        tile_buffer = null;
        tile_buffer_gfx = null;
    }

    /**
     * {@code c.n:()V} — {@code build_table_j}: allocate the level-build particle table
     * ({@code new int[1 + npc_entities.length][15]}), every cell -1, then col 3 =
     * {@code 0x10000} (the flag {@code build_entity_table} reads to skip these rows from
     * the spatial-grid registration). The col 0/4/5 re-stores repeat the fill (kept).
     */
    public static void build_table_j() {
        table_j = new int[1 + npc_entities.length][15];
        for (int i = 0; i < table_j.length; i++) {
            for (int k = 0; k < table_j[i].length; k++) {
                table_j[i][k] = -1;
            }
            table_j[i][0] = -1;
            table_j[i][4] = -1;
            table_j[i][5] = -1;
            table_j[i][3] = 65536;
        }
    }

    /** {@code c.F:()V} — {@code free_table_j}: null the projectile table (the unload path). */
    public static void free_table_j() {
        table_j = null;
    }

    /**
     * {@code c.T:()V} — {@code build_table_o}: the effect arena — eight 13-col
     * rows (all -1, col 3 = 0), the 8x60 particle table, the cursor reset.
     */
    public static void build_table_o() {
        table_o = new int[8][13];
        effect_particles = new short[8][60];
        for (int row = 0; row < table_o.length; ++row) {
            for (int col = 0; col < table_o[row].length; ++col) {
                table_o[row][col] = -1;
            }
            table_o[row][0] = -1;
            table_o[row][3] = 0;
        }
        effect_cursor = 0;
    }

    /** {@code c.W:()V} — {@code free_effect_tables}: the arena teardown (the unload path). */
    public static void free_effect_tables() {
        table_o = null;
        effect_particles = null;
    }

    /** {@code c.b:[[S} — {@code effect_particles}: ten 6-short particle records per effect row. */
    public static short[][] effect_particles;

    /** {@code c.w:I} — {@code effect_cursor}: the round-robin effect slot cursor. */
    public static int effect_cursor;

    /**
     * {@code c.m:[[I} — {@code spell_targets}: the per-slot spell TARGET row
     * reference ({@code w}, a {@code q} row, or the master row a flying bolt
     * locks); allocated with {@code table_v}.
     */
    public static int[][] spell_targets;

    /** {@code c.i:[I} — {@code effect_follow_scratch_i}: the kind-14 follow point (D6 scratch). */
    public static int[] effect_follow_scratch_i = new int[2];

    /** {@code c.V:[I} — {@code effect_follow_scratch_v}: the kind-8 follow point (D6 scratch). */
    public static int[] effect_follow_scratch_v = new int[2];

    /** {@code c.a:[I} — {@code effect_follow_scratch_a}: the kind-9 follow point (D6 scratch). */
    public static int[] effect_follow_scratch_a = new int[2];

    /** {@code c.u:[I} — {@code effect_follow_scratch_u}: the kind-13 follow point (D6 scratch). */
    public static int[] effect_follow_scratch_u = new int[2];

    /**
     * {@code c.j:()V} — {@code build_table_v}: (re)initialize the status-effect build
     * table. On the first build only ({@code table_v == null}) allocate
     * {@code new int[10][11]} and the companion {@code spell_targets} ({@code new int[10][]},
     * null rows); every build re-seeds cols 6/0/4/5 = -1 and col 3 = 0.
     */
    public static void build_table_v() {
        if (table_v == null) {
            table_v = new int[10][11];
            spell_targets = new int[10][];
        }
        for (int i = 0; i < table_v.length; i++) {
            table_v[i][6] = -1;
            table_v[i][0] = -1;
            table_v[i][4] = -1;
            table_v[i][5] = -1;
            table_v[i][3] = 0;
        }
    }

    /**
     * {@code c.f:(II)V} — {@code teleport_player} to the spawn tile
     * {@code (spawn_x, spawn_y)}. Set the player's pixel position
     * {@code w[4]/w[5]} to the tile centre {@code (tile << 12) + 2048}, consume
     * the pending door-facing override, reset the combat/target locks, rebuild
     * the composed-character model (bind the hero model, reset its frame/state,
     * clear all three animation channels, and reset the walk anim), then
     * {@link World#place_entity} the player at the spawn tile.
     */
    public static void teleport_player(int spawn_x, int spawn_y) {
        player_state[4] = (spawn_x << 12) + 2048;
        player_state[5] = (spawn_y << 12) + 2048;
        if (World.door_facing >= 0) {
            player_state[30] = World.door_facing;
            World.door_facing = -1;
        }
        combat_target = -1;
        melee_lock_target = -1;
        attack_cooldown = -1;
        auto_target_suppressed = true;
        set_model(player_state, 0);
        set_model_frame(player_state, 0);
        set_model_state(player_state, 0);
        for (int i = 0; i < model_channel_a_count(player_state); ++i) {
            set_model_channel_a(player_state, i, 0);
        }
        for (int i = 0; i < model_channel_b_count(player_state); ++i) {
            set_model_channel_b(player_state, i, 0);
        }
        for (int i = 0; i < model_channel_c_count(player_state); ++i) {
            set_model_channel_c(player_state, i, 0);
        }
        set_anim(player_state, 0);
        World.place_entity(player_state, spawn_x, spawn_y);
    }

    /** {@code c.e:()V} — {@code init_entities_after_load}: the NPC/AI init pass. */
    public static void init_entities_after_load() {
        active_enemy_count = 0;
        int quest_item = 0;
        for (int i = 0; i < npc_entities.length; i++) {
            npc_entities[i][21] = -1;
            npc_entities[i][20] = -1;
            npc_entities[i][16] = -1;
            npc_entities[i][22] = -1;
            npc_entities[i][26] = 1376256;
            npc_entities[i][31] = GameShell.random_in_range(20, 50);
            npc_entities[i][29] = npc_defs[npc_entities[i][11]][29];
            npc_entities[i][23] = entity_combat_tile(npc_entities[i]);
            short hp = (short) (npc_entities[i][12] & 0xFFFF);
            if (player_state[11] >= 0) {
                int outstanding = 0;
                for (int carried = 0; carried < 2; carried++) {
                    if ((short) (npc_entities[i][17 + carried] & 0xFFFF) == 5) {
                        if ((level_bitmask_k[player_state[11]]
                                        & 1 << (World.placement_item_count + quest_item))
                                == 0) {
                            outstanding++;
                        }
                        quest_item++;
                    }
                }
                if (outstanding == 0 && hp < 0) {
                    npc_entities[i][3] = npc_entities[i][3] | 0x10000;
                    if ((npc_entities[i][3] & 2) != 0) {
                        World.unlink_entity(npc_entities[i]);
                    }
                    npc_entities[i][0] = -1;
                    enemies_killed_mask[player_state[11]] =
                            enemies_killed_mask[player_state[11]] | 1 << i;
                }
            }
            if (player_state[11] != -1
                    && (enemies_killed_mask[player_state[11]] & 1 << i) != 0) {
                continue;
            }
            if ((npc_entities[i][3] & 0x10000) == 0
                    && !entity_def_type_is_hostile(i)
                    && hp > 0) {
                active_enemy_count++;
            }
            int def_index = npc_entities[i][11];
            short model_id = (short) (npc_defs[def_index][1] & 0xFFFF);
            short variant_a = (short) ((npc_defs[def_index][1] & 0xFFFF0000) >> 16);
            byte variant_b = (byte) (npc_defs[def_index][4] & 0xFF);
            byte variant_c = (byte) ((npc_defs[def_index][4] >> 8) & 0xFF);
            int variant_d = (byte) ((npc_defs[def_index][4] >> 16) & 0xFF);
            set_model(npc_entities[i], (1 + model_id) - 134);
            set_model_frame(npc_entities[i], model_anim_state_map[0][0]);
            set_model_state(npc_entities[i], 0);
            int channel_a_count = model_channel_a_count(npc_entities[i]);
            if (model_channel_a_count(npc_entities[i]) > 0) {
                set_model_channel_a(npc_entities[i], 0, variant_a);
            }
            if (npc_defs[def_index][4] != -1) {
                if (channel_a_count >= 1) {
                    set_model_channel_a(npc_entities[i], 1, variant_b);
                }
                if (variant_d < 0) {
                    variant_d = (variant_d * -1) - 1;
                    if (model_channel_c_count(npc_entities[i]) > 0) {
                        set_model_channel_c(npc_entities[i], 0, 1);
                    }
                } else if (channel_a_count >= 2) {
                    set_model_channel_a(npc_entities[i], 2, variant_c);
                }
                if (model_channel_b_bound(npc_entities[i], 0) > 0) {
                    set_model_channel_b(npc_entities[i], 0, variant_d);
                }
            }
            if (npc_defs[npc_entities[i][11]][27] != 7
                    && npc_defs[npc_entities[i][11]][27] != 8) {
                World.equipment_roll(i);
            }
            int weapon_slot = npc_entities[i][14];
            if (weapon_slot >= 0) {
                npc_entities[i][29] = weapon_range(placement_category_0[weapon_slot]);
                weapon_anim_select(
                        i, entity_descriptor(placement_category_0[weapon_slot]));
            }
            set_anim(npc_entities[i], 0 + (short) (npc_entities[i][27] & 0xFFFF));
        }
    }

    /**
     * {@code c.m:()V} — {@code build_particles} (behavioral name; the body is
     * {@code build_info_plate_layout}): the overworld location-banner plate. Resolve
     * the banner text (id 315) into {@code location_banner}, read the plate sprite
     * metrics (155/152 loaded by default), pick the wide or narrow layout by the
     * banner width against the screen, stamp {@code hud_top_margin}, and arm the
     * region-11 scroll bounds + font slot 11.
     */
    public static void build_particles() {
        int plate_left = 0;
        int plate_right = 0;
        int cap_h = 0;
        location_banner = GameShell.localized_text(315);
        if (load_sprite_frame_default(155) && load_sprite_frame_default(152)) {
            plate_left = sprite_meta[1705];
            plate_right = sprite_meta[1672];
            cap_h = sprite_meta[1673];
        }
        int wider = plate_left > plate_right ? plate_left : plate_right;
        int glyph_h = (byte) ((font_metrics[2] >> 16) & 255);
        int x;
        int y;
        if (fonts[2].stringWidth(location_banner) >= screen_width - ((4 + wider) << 1)) {
            x = 4;
            y = 4 + cap_h;
            hud_top_margin = glyph_h + (cap_h << 1) + 8;
        } else {
            x = 4 + wider;
            y = 4;
            if (glyph_h < cap_h) {
                glyph_h = cap_h;
            }
            hud_top_margin = glyph_h + 8;
        }
        int w = screen_width - (x << 1);
        set_scroll_region_bounds(11, x, y, w, glyph_h, 156);
        set_font_slot(11, -2, 0);
    }

    /**
     * {@code c.R:()V} — {@code init_quickslot_layout}: alloc the 16-short cell
     * position table and compute the layout (nee the placeholder
     * build_projectiles). Called by the level build at progress 79.
     */
    public static void init_quickslot_layout() {
        quickslot_slot_pos = new short[16];
        build_quickslot_layout();
    }

    /**
     * {@code c.d:()V} — {@code build_quickslot_layout}: the 2x4 quickslot grid —
     * the horizontal/vertical gaps (min 4), the centred bottom-anchored origin
     * with the per-row x reset, and the caption box under the grid; scroll
     * region 5 + font slot 5 arm the caption draw.
     */
    public static void build_quickslot_layout() {
        int cell = 0;
        quickslot_gap_x = screen_width - (sprite_regions[126][3] << 1) - sprite_regions[150][3] * 4;
        quickslot_gap_x /= 5;
        if (quickslot_gap_x < 4) {
            quickslot_gap_x = 4;
        }
        quickslot_gap_y = (sprite_meta[1530] + sprite_meta[1607] - (sprite_regions[150][4] << 1)) >> 1;
        if (quickslot_gap_y < 4) {
            quickslot_gap_y = 4;
        }
        int x = (screen_width - sprite_regions[150][3] * 4 - quickslot_gap_x * 3) >> 1;
        int y = screen_height - sprite_meta[1530];
        int y_cap = screen_height - (sprite_regions[150][4] + quickslot_gap_y) * 2;
        if (y > y_cap) {
            y = y_cap;
        }
        int top = y;
        int x0 = x;
        for (int row = 0; row < 2; ++row) {
            for (int col = 0; col < 4; ++col) {
                quickslot_slot_pos[(cell << 1) + 0] = (short) x;
                quickslot_slot_pos[(cell << 1) + 1] = (short) y;
                ++cell;
                x += sprite_regions[150][3] + quickslot_gap_x;
            }
            x = x0;
            y += sprite_regions[150][4] + quickslot_gap_y;
        }
        quickslot_caption_w = (short) ((sprite_regions[150][3] + quickslot_gap_x) * 4 - quickslot_gap_x);
        quickslot_caption_h = (short) ((byte) (font_metrics[1] >> 16 & 0xFF) + 4);
        quickslot_caption_x = (short) x;
        quickslot_caption_y = (short) (top - quickslot_caption_h - quickslot_gap_y);
        set_scroll_region_bounds(
                5, quickslot_caption_x, quickslot_caption_y, quickslot_caption_w, quickslot_caption_h, 156);
        set_font_slot(5, -2, 0);
    }

    /** {@code c.c:()V} — {@code clear_quickslot_name}: null the caption (the unload path). */
    public static void clear_quickslot_name() {
        quickslot_info_text = null;
    }

    /** {@code c.d:Ljava/lang/String;} — {@code location_banner}: the map-name banner line (text id 315). */
    public static String location_banner;

    /** {@code c.J:()V} — {@code clear_location_banner}: null the banner (the unload path). */
    public static void clear_location_banner() {
        location_banner = null;
    }

    /**
     * {@code c.i:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * paint_quickslot_bar}: each cell draws sprite 150 frame 49 (empty /
     * unbound / voided) or the bound item's descriptor col-2 icon frame, the
     * active slot overdraws frame 59, then the caption box.
     */
    public static void paint_quickslot_bar(Graphics graphics) {
        int active = player_state[40];
        for (int slot = 0; slot < 8; ++slot) {
            short cat = (short) (player_state[31 + slot] & 0xFFFF);
            short idx = (short) ((player_state[31 + slot] & 0xFFFF0000) >> 16);
            if (cat == -1
                    || idx == -1
                    || (player_state[39] & 1 << slot) == 0
                    || inventory[cat][idx][4] == -1) {
                draw_sprite_frame(
                        quickslot_slot_pos[(slot << 1) + 0],
                        quickslot_slot_pos[(slot << 1) + 1],
                        150,
                        49,
                        graphics);
            } else {
                draw_sprite_frame(
                        quickslot_slot_pos[(slot << 1) + 0],
                        quickslot_slot_pos[(slot << 1) + 1],
                        150,
                        entity_descriptor(inventory[cat][idx])[2],
                        graphics);
            }
        }
        draw_sprite_frame(
                quickslot_slot_pos[(active << 1) + 0],
                quickslot_slot_pos[(active << 1) + 1],
                150,
                59,
                graphics);
        paint_quickslot_caption(graphics);
    }

    /**
     * {@code c.r:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * paint_quickslot_caption}: the 22/23 double border, the 24 fill, the 25
     * text color, then the caption line into scroll region 5.
     */
    public static void paint_quickslot_caption(Graphics graphics) {
        graphics.setColor(color_palette[22]);
        graphics.drawRect(
                quickslot_caption_x - 1,
                quickslot_caption_y - 1,
                quickslot_caption_w + 2,
                quickslot_caption_h + 2);
        graphics.setColor(color_palette[23]);
        graphics.drawRect(
                quickslot_caption_x - 2,
                quickslot_caption_y - 2,
                quickslot_caption_w + 2,
                quickslot_caption_h + 2);
        graphics.setColor(color_palette[24]);
        graphics.fillRect(
                quickslot_caption_x, quickslot_caption_y, quickslot_caption_w, quickslot_caption_h);
        graphics.setColor(color_palette[25]);
        draw_text_line(quickslot_info_text, 5, 1, graphics);
    }

    /**
     * {@code c.v:()V} — {@code build_spells} (behavioral name; the body is
     * {@code build_prompt_layout}): reset the interaction probe
     * ({@code interaction_target_id} / {@code pick_object_kind} to -1,
     * {@code tooltip_text} to "") and arm the region-6 interaction-prompt scroll
     * bounds from the frame sprite metrics + the font-1 glyph height, clamped above
     * the bottom chrome.
     */
    public static void build_spells() {
        interaction_target_id = -1;
        pick_object_kind = -1;
        tooltip_text = "";
        int i2 = sprite_meta[1518] + sprite_meta[1386] + 5;
        int i3 = (byte) ((font_metrics[1] >> 16) & 255) + 4 + 5;
        int i4 = screen_height - (sprite_meta[1387] + sprite_meta[1607] - 7);
        int i5 = screen_width - 2 * i2 - 1;
        int i6 = screen_height - (i3 + 5);
        if (i4 > i6) {
            i4 = i6;
        }
        set_scroll_region_bounds(6, i2 + 4, i4 + 4, i5 - 8, i3, 532);
    }

    /**
     * {@code c.q:()V} — {@code init_target_plate_layout}: run the target-plate
     * layout (nee the placeholder build_scripts). Called by the level build at
     * progress 84.
     */
    public static void init_target_plate_layout() {
        build_target_plate_layout();
    }

    /**
     * {@code c.b:()V} — {@code build_target_plate_layout}: the top-of-screen
     * target plate — x = width/8, width = the rest, height = the slot-2 font
     * byte + 4; scroll region 4 + font slot 4 arm the label draw.
     */
    public static void build_target_plate_layout() {
        int x = screen_width >> 3;
        int w = screen_width - (x << 1);
        int h = (byte) (font_metrics[2] >> 16 & 0xFF) + 4;
        set_scroll_region_bounds(4, x + 4, 4, w - 8, h, 156);
        set_font_slot(4, -2, 0);
        target_plate_x = x;
        target_plate_w = screen_width - (x << 1);
        target_plate_h = h;
    }

    /**
     * {@code c.d:(I)V} — {@code set_target_plate}: refresh the TARGET plate
     * from NPC row {@code npc} — -1 clears the label; else the label is the
     * def's display name and the fill is the HP fraction of the plate width
     * (col-12 low/high; a 0 max fills whole, out-of-range clamps to 0).
     */
    public static void set_target_plate(int npc) {
        if (npc == -1) {
            target_plate_text = null;
            return;
        }
        target_plate_text = GameShell.localized_text(npc_defs[npc_entities[npc][11]][0]);
        short hp = (short) (npc_entities[npc][12] & 0xFFFF);
        short max_hp = (short) ((npc_entities[npc][12] & 0xFFFF0000) >> 16);
        if (max_hp != 0) {
            target_plate_fill = target_plate_w * hp / max_hp;
        } else {
            target_plate_fill = target_plate_w;
        }
        if (target_plate_fill < 0) {
            target_plate_fill = 0;
        }
        if (target_plate_fill > target_plate_w) {
            target_plate_fill = 0;
        }
    }

    /** {@code c.O:()V} — {@code clear_target_plate}: null the label (the unload path). */
    public static void clear_target_plate() {
        target_plate_text = null;
    }

    /** {@code c.a:Ljava/util/Hashtable;} — {@code text_cache}: the packed-string cache keyed by text id. */
    private static java.util.Hashtable text_cache = new java.util.Hashtable();

    /** {@code c.a:B} — {@code text_encoding_mode}: 0 Latin-1, 1 UTF-16LE, 2 readUTF (from the lng header). */
    private static byte text_encoding_mode = 0;

    /**
     * {@code c.a:(I)Ljava/lang/String;} — {@code dialogue_text}: a dialogue-table
     * id (table selector {@code ((id >> 16) & 0xFF) - 1} in 0..2) decodes its
     * cached raw bytes per {@code text_encoding_mode} ("lol :D" for a missing
     * slot); any other id falls back to {@code GameShell.localized_text}.
     */
    public static String dialogue_text(int id) {
        int table = ((id & 0xFF0000) >> 16) - 1;
        if (table < 0 || table >= 3) {
            return GameShell.localized_text(id);
        }
        byte[] raw = (byte[]) text_cache.get(new Integer(id));
        String decoded = null;
        if (raw == null) {
            return "lol :D";
        }
        switch (text_encoding_mode) {
            case 0:
                decoded = new String(raw, 0, raw.length).replace('\r', '\n');
                break;
            case 1:
                StringBuffer chars = new StringBuffer(raw.length / 2);
                for (int i = 0; i < raw.length - 1; i += 2) {
                    chars.append((char) ((raw[i + 1] & 255) << 8 | raw[i] & 255));
                }
                decoded = chars.toString().replace('\r', '\n');
                break;
            case 2:
                byte[] framed = new byte[raw.length + 2];
                framed[0] = (byte) (raw.length >>> 8);
                framed[1] = (byte) raw.length;
                System.arraycopy(raw, 0, framed, 2, raw.length);
                try {
                    decoded =
                            new java.io.DataInputStream(new java.io.ByteArrayInputStream(framed))
                                    .readUTF()
                                    .replace('\r', '\n');
                } catch (Exception ignored) {
                }
                break;
        }
        return decoded;
    }

    /** {@code c.aa:()V} — {@code clear_text_cache}: {@code text_cache.clear()} (the unload path). */
    public static void clear_text_cache() {
        text_cache.clear();
    }

    /** {@code c.o:()V} — prefetch the dialogue strings referenced by the loaded script blobs. */
    public static void prefetch_dialogue_texts() {
        System.gc();
        if (placement_blobs == null) {
            return;
        }
        text_cache.clear();
        java.util.Vector ids = new java.util.Vector();
        for (int blob = 0; blob < placement_blobs.length; ++blob) {
            byte[] script = placement_blobs[blob];
            int cursor = 0;
            while (cursor < script.length) {
                byte opcode = script[cursor++];
                switch (opcode) {
                    case 1:
                    case 4:
                    case 5:
                    case 33:
                    case 46:
                    case 72:
                    case 73:
                        ++cursor;
                        break;
                    case 2:
                        ids.addElement(
                                new Integer(
                                        script[cursor++] << 16 & 0xFF0000
                                                | (short) (script[cursor++] << 8 & 0xFF00
                                                        | script[cursor++] & 0xFF)));
                        ids.addElement(
                                new Integer(
                                        script[cursor++] << 16 & 0xFF0000
                                                | (short) (script[cursor++] << 8 & 0xFF00
                                                        | script[cursor++] & 0xFF)));
                        ++cursor;
                        break;
                    case 17:
                    case 18:
                    case 19:
                    case 27:
                        cursor = cursor + 1 + 1;
                        break;
                    case 20:
                    case 21:
                    case 22:
                        cursor = cursor + 1 + 1 + 1 + 1;
                        break;
                    case 34:
                    case 35:
                        cursor = cursor + 1 + 1;
                        break;
                    case 36:
                    case 37:
                    case 38:
                        cursor = cursor + 1 + 1;
                        break;
                    case 39:
                        cursor = cursor + 1 + 1;
                        break;
                    case 40:
                        cursor = cursor + 1 + 1;
                        break;
                    case 41:
                    case 45:
                        cursor = cursor + 1 + 1 + 1 + 1;
                        break;
                    case 42:
                    case 43:
                    case 74:
                        cursor = cursor + 1 + 1 + 1;
                        break;
                    case 44:
                        cursor = cursor + 1 + 1 + 1 + 1;
                        break;
                    case 47:
                    case 66:
                    case 67:
                        cursor = cursor + 1 + 1;
                        break;
                    case 48:
                        ++cursor;
                        break;
                    case 49:
                        ids.addElement(
                                new Integer(
                                        script[cursor++] << 16 & 0xFF0000
                                                | (short) (script[cursor++] << 8 & 0xFF00
                                                        | script[cursor++] & 0xFF)));
                        break;
                    case 50:
                        cursor = cursor + 1 + 1;
                        ids.addElement(
                                new Integer(
                                        script[cursor++] << 16 & 0xFF0000
                                                | (short) (script[cursor++] << 8 & 0xFF00
                                                        | script[cursor++] & 0xFF)));
                        break;
                    case 51:
                        cursor = cursor + 1 + 1 + 1;
                        break;
                    case 53:
                        ids.addElement(
                                new Integer(
                                        script[cursor++] << 16 & 0xFF0000
                                                | (short) (script[cursor++] << 8 & 0xFF00
                                                        | script[cursor++] & 0xFF)));
                        break;
                    case 54:
                        cursor = cursor + 1 + 1 + 1 + 1 + 1;
                        break;
                    case 55:
                        cursor = cursor + 1 + 1 + 1 + 1 + 1 + 1;
                        break;
                    case 64:
                    case 65:
                        cursor = cursor + 1 + 1 + 1;
                        break;
                    case 68:
                    case 69:
                        cursor = cursor + 1 + 1 + 1;
                        break;
                    case 75:
                        cursor = cursor + 1 + 1 + 1 + 1 + 1;
                        break;
                    case 80:
                        cursor = cursor + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1;
                        break;
                    case 81:
                        cursor = cursor + 1 + 1 + 1 + 1;
                        break;
                }
            }
        }

        int sort = 1;
        while (true) {
            if (sort == 0) {
                ++sort;
            } else if (sort >= ids.size()) {
                break;
            } else {
                Integer current = (Integer) ids.elementAt(sort);
                Integer previous = (Integer) ids.elementAt(sort - 1);
                if ((current.intValue() & 0xFFFF) < (previous.intValue() & 0xFFFF)) {
                    ids.setElementAt(current, sort - 1);
                    ids.setElementAt(previous, sort);
                    --sort;
                } else {
                    ++sort;
                }
            }
        }

        for (int table = 0; table < 3; ++table) {
            try {
                String path =
                        "/"
                                + GameShell.current_language_code
                                + "."
                                + GameShell.LANGUAGE_TABLE_NAMES[1 + table]
                                + "."
                                + "lng";
                java.io.InputStream stream =
                        GameShell.instance.getClass().getResourceAsStream(path);
                if (stream == null) {
                    System.err.println("couldn't open lang file");
                    continue;
                }
                int available = stream.available();
                byte[] header = new byte[5];
                stream.read(header, 0, 5);
                text_encoding_mode = header[2];
                int count = (header[4] & 0xFF) << 8 | header[3] & 0xFF;
                int[] offsets = new int[count + 1];
                for (int index = 0; index < count + 1; ++index) {
                    stream.read(header, 0, 2);
                    offsets[index] = ((header[1] & 0xFF) << 8 | header[0] & 0xFF) + 2;
                }
                int position = 5 + 2 * (count + 1);
                for (int ref = 0; ref < ids.size(); ++ref) {
                    int id = ((Integer) ids.elementAt(ref)).intValue();
                    int index = id & 0xFFFF;
                    if (((id & 0xFF0000) >> 16) - 1 == table
                            && index >= 0
                            && index < count) {
                        int start = offsets[index];
                        int end = offsets[index + 1];
                        if (start >= position && end >= start && start >= 0 && end <= available) {
                            byte[] raw = new byte[end - start];
                            stream.skip(start - position);
                            stream.read(raw, 0, raw.length);
                            position = end;
                            text_cache.put(ids.elementAt(ref), raw);
                        }
                    }
                }
                stream.close();
                System.gc();
            } catch (Exception exception) {
                exception.printStackTrace();
            }
        }
        System.gc();
        Thread.yield();
        System.gc();
        Thread.yield();
        System.gc();
    }

    /**
     * {@code c.k:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * paint_target_plate} (the ledger's earlier hud_status_plate guess): the
     * target name + HP plate — early-return while the label is null; the 14/15
     * double border, the 17 back fill, the 16 HP fill, the 18-colored label
     * into scroll region 4.
     */
    public static void paint_target_plate(Graphics graphics) {
        if (target_plate_text == null) {
            return;
        }
        graphics.setClip(0, 0, screen_width, screen_height);
        graphics.setColor(color_palette[15]);
        graphics.drawRect(target_plate_x - 1, 3, target_plate_w + 2, target_plate_h + 2);
        graphics.setColor(color_palette[14]);
        graphics.drawRect(target_plate_x - 2, 2, target_plate_w + 2, target_plate_h + 2);
        graphics.setColor(color_palette[17]);
        graphics.fillRect(target_plate_x, 4, target_plate_w, target_plate_h);
        graphics.setColor(color_palette[16]);
        graphics.fillRect(target_plate_x, 4, target_plate_fill, target_plate_h);
        graphics.setColor(color_palette[18]);
        draw_text_line(target_plate_text, 4, 2, graphics);
    }

    /** {@code c.c:Ljava/lang/String;} — {@code target_plate_text}: the plate label (null hides it). */
    public static String target_plate_text;

    /** {@code c.Z:I} — {@code target_plate_fill}: the HP-fraction fill width. */
    public static int target_plate_fill;

    /** {@code c.p:I} — {@code target_plate_x}: the plate left. */
    public static int target_plate_x;

    /** {@code c.aa:I} — {@code target_plate_w}: the plate width. */
    public static int target_plate_w;

    /** {@code c.ao:I} — {@code target_plate_h}: the plate height. */
    public static int target_plate_h;

    /** {@code c.r:()V} — {@code compute_conversation_region} (see crosswalk G-7). */
    public static void compute_conversation_region() {
        conversation_region_x = sprite_meta[1617] / sprite_meta[1622] >> 1;
        conversation_region_y = sprite_meta[1618] / sprite_meta[1623];
        conversation_region_w = screen_width - (2 * conversation_region_x + 8 + 8);
        conversation_region_h =
                screen_height
                        - (sprite_meta[1607] + sprite_meta[1387] + 2 * conversation_region_y + 5 + 4);
        conversation_region_x = conversation_region_x + 8;
        conversation_region_y = conversation_region_y + 5;
        conversation_name_id = -1;
    }

    /**
     * {@code c.ad:()V} — {@code snap_camera_to_player}: centre the camera on the
     * player's fixed-point anchor and run one {@code update_camera} step.
     */
    public static void snap_camera_to_player() {
        camera_x = (player_state[4] * World.tile_cell_width >> 12) - (screen_width >> 1);
        camera_y = (player_state[5] * World.tile_cell_width >> 12) - (screen_height >> 1);
        update_camera();
    }

    /** {@code c.a:(IIIIZ)V} — {@code rebuild_occupancy_region} over a cell rectangle. */
    public static void rebuild_occupancy_region(int x, int y, int w, int h, boolean full) {
        if (tile_render == null) {
            return;
        }
        if (x < 0) {
            x = 0;
        }
        if (y < 0) {
            y = 0;
        }
        if (w > World.tile_grid_width * 2) {
            w = World.tile_grid_width * 2;
        }
        if (h > World.tile_grid_height * 2) {
            h = World.tile_grid_height * 2;
        }
        for (int cell_x = x; cell_x < w; ++cell_x) {
            for (int cell_y = y; cell_y < h; ++cell_y) {
                int idx = cell_y * World.tile_grid_width * 2 * 3 + cell_x * 3 + 2;
                tile_render[idx] = tile_render[idx] & -49153;
                int idx2 = cell_y * World.tile_grid_width * 2 * 3 + cell_x * 3 + 2;
                tile_render[idx2] = tile_render[idx2] | 0;
                if (full) {
                    int idx3 = cell_y * World.tile_grid_width * 2 * 3 + cell_x * 3 + 2;
                    tile_render[idx3] = tile_render[idx3] & 65535;
                    int idx4 = cell_y * World.tile_grid_width * 2 * 3 + cell_x * 3 + 2;
                    tile_render[idx4] = tile_render[idx4] | -65536;
                }
                if ((World.tile_map[cell_y >> 1][cell_x >> 1] & 32768) == 0
                        || (World.tile_map[cell_y >> 1][cell_x >> 1] & 255) == 255) {
                    int idx5 = cell_y * World.tile_grid_width * 2 * 3 + cell_x * 3 + 2;
                    tile_render[idx5] = tile_render[idx5] & -49153;
                    int idx6 = cell_y * World.tile_grid_width * 2 * 3 + cell_x * 3 + 2;
                    tile_render[idx6] = tile_render[idx6] | 32768;
                } else {
                    World.scratch_e[0] = cell_x << 11;
                    World.scratch_e[2] = (cell_x << 11) + 2048;
                    World.scratch_e[1] = cell_y << 11;
                    World.scratch_e[3] = (cell_y << 11) + 2048;
                    int entity = World.scan_entities(World.scratch_e, 4144);
                    while (entity != -1) {
                        if ((World.entities[entity][3] & 4096) != 0) {
                            if ((World.entities[entity][3] & 32768) == 0) {
                                int idx7 = cell_y * World.tile_grid_width * 2 * 3 + cell_x * 3 + 2;
                                tile_render[idx7] = tile_render[idx7] & -49153;
                                int idx8 = cell_y * World.tile_grid_width * 2 * 3 + cell_x * 3 + 2;
                                tile_render[idx8] = tile_render[idx8] | 32768;
                            }
                        } else if ((tile_render[
                                                cell_y * World.tile_grid_width * 2 * 3
                                                        + cell_x * 3 + 2]
                                        & 49152)
                                != 32768
                                && ((World.entities[entity][3] & 32) != 0
                                        || (World.entities[entity][3] & 16) != 0)
                                && (World.entities[entity][3] & 32768) == 0) {
                            register_in_occupancy_grid(World.entities[entity], false);
                        }
                        entity = (short) ((World.entities[entity][1] & 0xFFFF0000) >> 16);
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // The key-edge input machine + the per-tick input controller (c.Y).
    // -----------------------------------------------------------------------

    /** {@code c.hideNotify:()V} — the LCDUI hide callback: enter the pause screen. */
    public final void hideNotify() {
        enter_pause();
    }

    /** {@code c.showNotify:()V} — empty. */
    public final void showNotify() {}

    /** {@code c.sizeChanged:(II)V} — track the live screen dimensions. */
    public final void sizeChanged(int w, int h) {
        screen_width = w;
        screen_height = h;
    }

    /** {@code c.I:I} — the top-level game state (1 boot / 2 intro / 3 map load / 6 world). */
    public static int game_state;

    /** {@code c.f:J} — the splash/intro attract timer (behavioral name, mirrored from Rust). */
    public static long attract_timer_ms;

    /** {@code c.d:[B} — per-button press state {0,10,20,30}: 20 fresh, 30 held. */
    public static byte[] key_down_state = new byte[20];

    /** {@code c.c:[B} — per-button release state {0,10,40}. */
    public static byte[] key_up_state = new byte[20];

    /** {@code c.d:[[B} — the action→buttons map: row = {actionId, repeatFlag, buttons...}. */
    public static byte[][] action_key_map = {
        {15, 15, 0, 7},
        {20, 15, 3, 13},
        {25, 15, 1, 9},
        {30, 15, 2, 11},
        {31, 15, 8},
        {32, 15, 14},
        {33, 15, 6},
        {34, 15, 12},
        {35, 15, 4, 10},
        {50, 0, 17},
        {45, 0, 18},
        {40, 0, 5},
        {55, 0, 0, 7},
        {60, 0, 3, 13},
        {61, 0, 1, 9},
        {62, 0, 2, 11},
        {65, 0, 4, 10},
        {85, 0, 17},
        {80, 0, 18},
        {90, 0, 5},
        {95, 0, 15},
        {100, 0, 16},
        {101, 0, 6},
        {102, 0, 7},
        {103, 0, 8},
        {104, 0, 9},
        {115, 0, 10},
        {105, 0, 11},
        {106, 0, 12},
        {107, 0, 13},
        {108, 0, 14},
        {109, 0, 16},
        {110, 0, 6},
        {111, 0, 8},
        {112, 0, 12},
        {113, 0, 14},
        {114, 0, 15},
        {116, 15, 0},
        {117, 15, 3},
        {118, 0, 5},
    };

    /** {@code c.al:I} — the populated {@code action_key_map} row count (behavioral name). */
    public static int action_row_count_al = action_key_map.length;

    /** {@code c.e:[B} — per-action edge state {0,5,10} (behavioral name). */
    public static byte[] action_state = new byte[action_key_map.length];

    /** {@code c.A:Z} — the pause-key arming guard (behavioral name, mirrored). */
    public static boolean pause_key_armed;

    /** {@code c.t:Z} — a message box is open. */
    public static boolean in_message_box;

    /** {@code c.q:Z} — a conversation is open. */
    public static boolean in_conversation;

    /**
     * {@code c.j:Z} — {@code lockpick_open}: the LOCKPICK minigame modal is open
     * (raised by {@code open_lockpick}, consumed by {@code lockpick_input};
     * nee the N-3 mislabel quick_menu_open).
     */
    public static boolean lockpick_open;

    /**
     * {@code c.r:Z} — {@code quickslot_assign_open}: the quickslot ASSIGN
     * overlay is open (raised by {@code menu_action(15)}, consumed by
     * {@code quickslot_assign_input}; nee the N-3 mislabel info_overlay_open).
     */
    public static boolean quickslot_assign_open;

    /**
     * {@code c.h:Z} — {@code quickslot_use_open}: the quickslot USE overlay is
     * open (raised by the world {@code a(95)} arm, consumed by
     * {@code quickslot_use_input}; nee the N-3 mislabel map_overlay_open).
     */
    public static boolean quickslot_use_open;

    /**
     * {@code c.z:Z} — {@code quickslot_digit_pick}: a digit action (101..108)
     * picked a quickslot directly in {@code navigate_selection} — the overlay
     * handlers treat it as an activation edge.
     */
    public static boolean quickslot_digit_pick;

    /** {@code c.f:Z} — movement intent: walk modifier. */
    public static boolean move_intent_walk;

    /** {@code c.d:Z} — movement intent: up. */
    public static boolean move_intent_up;

    /** {@code c.u:Z} — movement intent: down. */
    public static boolean move_intent_down;

    /** {@code c.l:Z} — movement intent: left. */
    public static boolean move_intent_left;

    /** {@code c.b:Z} — movement intent: right. */
    public static boolean move_intent_right;

    /** {@code c.c:Z} — movement intent: action/attack. */
    public static boolean move_intent_action;

    /** {@code c.e:J} — the paused cheat-code accumulator (behavioral name, mirrored). */
    public static long cheat_code_accum;

    /** {@code c.b:I} — the kind of object under the interaction cursor (-1 none). */
    public static int pick_object_kind = -1;

    /** {@code c.V:I} — {@code pick_object_style}: the picked object's outline style. */
    public static int pick_object_style = -1;

    /** {@code c.o:I} — {@code probe_scan_priority}: the best facing-relative priority the interaction probe found this sweep. */
    public static int probe_scan_priority;

    /** {@code c.v:[[I} — {@code table_v}: the status-effect rows (col 6 = -1 inactive). */
    public static int[][] table_v;

    /** {@code c.j:[[I} — {@code table_j}: the level-build particle rows. */
    public static int[][] table_j;

    /** {@code c.o:[[I} — {@code table_o}: the level-build projectile rows. */
    public static int[][] table_o;

    /** {@code c.v:Z} — {@code god_mode}: the cheat flag suppressing player HP loss. */
    public static boolean god_mode;

    /** {@code c.n:[[I} — {@code placement_category_1}: the worn-equipment placement rows. */
    public static int[][] placement_category_1;

    /** {@code c.y:[[I} — {@code placement_category_2}: the third placement-category rows. */
    public static int[][] placement_category_2;

    /** {@code c.f:[[I} — {@code placement_markers}: the marker placement rows. */
    public static int[][] placement_markers;

    /** {@code c.x:[[I} — {@code placement_exits}: the exit/door placement rows. */
    public static int[][] placement_exits;

    /** {@code c.i:[[I} — {@code placement_category_0}: the carried-item placement rows. */
    public static int[][] placement_category_0;

    /** {@code c.l:[[I} — {@code placement_objects}: the object/loose-item placement rows (G-23: was mislabeled placement_items). */
    public static int[][] placement_objects;

    /** {@code c.d:[[I} — {@code placement_items}: the item placement rows. */
    public static int[][] placement_items;

    /** {@code c.v:[I} (1-D) — {@code dist_scratch_v}: the first dist_sq operand. */
    public static int[] dist_scratch_v = new int[2];

    /** {@code c.y:[I} (1-D) — {@code dist_scratch_y}: the second dist_sq operand. */
    public static int[] dist_scratch_y = new int[2];

    /** {@code c.q:[I} (1-D) — {@code dist_scratch_q}: the third scratch vector (target pos / step out). */
    public static int[] dist_scratch_q = new int[2];

    /** {@code c.e:[I} (1-D) — {@code los_scratch_e}: the los_clear hit-point out vector. */
    public static int[] los_scratch_e = new int[2];

    /** {@code c.b:[[I} — {@code creature_aux}: the per-creature patrol waypoint rows (f123b; null = none). */
    public static int[][] creature_aux;

    /** {@code c.ae:I} — the current combat target (-1 none). */
    public static int combat_target;

    /** {@code c.C:I} — {@code melee_lock_target}: the npc row the started swing locked (-1 none). */
    public static int melee_lock_target = -1;

    /** {@code c.i:Z} — {@code melee_in_progress}: the started swing has a live target. */
    public static boolean melee_in_progress;

    /** {@code c.g:Z} — {@code has_combat_target}: {@code combat_target} resolves to an attackable npc. */
    public static boolean has_combat_target;

    /** {@code c.m:Z} — {@code auto_target_suppressed}: block re-acquiring until fire is pressed. */
    public static boolean auto_target_suppressed;

    /** {@code c.s:Z} — {@code sim_frozen}: the scripted freeze (no regen/move/anim select). */
    public static boolean sim_frozen;

    /** {@code c.aA:I} — {@code walk_anim_counter}: the 4-frame walk cadence. */
    public static int walk_anim_counter = -1;

    /** {@code c.d:I} (int) — {@code attack_cooldown}: frames until the next swing may start. */
    public static int attack_cooldown = -1;


    /** {@code c.ai:I} — the entity index under the interaction cursor. */
    public static int interaction_target_id;

    /** {@code c.b:I} — {@code interaction_mode_b}: the interaction mode the
     * conversation setup consults ({@code == 1} plus an interaction target derives the
     * speaker name); {@code 0} on the script path. Behavioral home (low). */
    public static int interaction_mode_b;

    /** {@code c.i:Ljava/lang/String;} — {@code tooltip_text}: the interaction-prompt line (reset to "" when the probe re-arms). */
    public static String tooltip_text;

    /** {@code c.e:Z} — set when a conversation opens from a world interaction (low). */
    public static boolean dialogue_from_world_e;

    /**
     * {@code c.J:I} — {@code lockpick_start_count}: the pick count latched by
     * {@code open_lockpick}; {@code commit_lockpick_use} derives the used picks
     * from it, and the door arm reads it as the opened-at-all signal (STALE on
     * a 0-pick open — retail; nee the placeholder interact_result_j).
     */
    public static int lockpick_start_count;

    /** {@code c.k:I} — {@code lockpick_count}: the live pick count during the minigame. */
    public static int lockpick_count;

    /** {@code c.D:I} — {@code lockpick_pattern_len}: the pattern length (door col-8 byte 3). */
    public static int lockpick_pattern_len;

    /** {@code c.P:I} — {@code lockpick_progress}: the current pin index; a wrong step resets it. */
    public static int lockpick_progress;

    /**
     * {@code c.ap:I} — {@code lockpick_pattern}: LOW = the door's pattern bits
     * (col-9 HIGH short), HIGH = the door's master index.
     */
    public static int lockpick_pattern;

    /** {@code c.f:Ljava/lang/String;} — {@code lockpick_caption}: the " x N" remaining-picks line. */
    public static String lockpick_caption;

    /** {@code c.c:[[I} — the 5-column {@code def_c} item-def table ({@code a.d} fills it). */
    public static int[][] def_c;

    /**
     * {@code c.keyPressed:(I)V} — device key down. Reconcile the prior edges
     * ({@code A(); P();}), map the Nokia code to a logical button 0..18, and —
     * outside the boot/intro/map-load states — stamp a fresh press. In the boot
     * (1) / intro (2) states a keypress only resets the attract timer; the
     * map-load state (3) ignores it. An unmapped code leaves -1 and is dropped.
     */
    public final void keyPressed(int code) {
        boolean unused = false; // dead local — present in the original bytecode
        reset_key_release_state();
        process_key_edges();
        int button = -1;
        switch (code) {
            case -1: {
                button = 0;
                break;
            }
            case -3: {
                button = 1;
                break;
            }
            case -4: {
                button = 2;
                break;
            }
            case -2: {
                button = 3;
                break;
            }
            case -5: {
                button = 4;
                break;
            }
            case 48: {
                button = 5;
                break;
            }
            case 49: {
                button = 6;
                break;
            }
            case 50: {
                button = 7;
                break;
            }
            case 51: {
                button = 8;
                break;
            }
            case 52: {
                button = 9;
                break;
            }
            case 53: {
                button = 10;
                break;
            }
            case 54: {
                button = 11;
                break;
            }
            case 55: {
                button = 12;
                break;
            }
            case 56: {
                button = 13;
                break;
            }
            case 57: {
                button = 14;
                break;
            }
            case 35: {
                button = 15;
                break;
            }
            case 42: {
                button = 16;
                break;
            }
            case -7: {
                button = 17;
                break;
            }
            case -6: {
                button = 18;
            }
        }
        if (button >= 0) {
            if (game_state == 2 || game_state == 1) {
                attract_timer_ms = 0L;
                return;
            }
            if (game_state != 3) {
                key_down_state[button] = 20;
                key_up_state[button] = 0;
            }
        }
    }

    /** {@code c.keyRepeated:(I)V} — empty (repeat is synthesized by the edge machine). */
    public final void keyRepeated(int code) {}

    /** {@code c.keyReleased:(I)V} — device key up: stamp the release edge (10). */
    public final void keyReleased(int code) {
        switch (code) {
            case -1: {
                key_up_state[0] = 10;
                return;
            }
            case -3: {
                key_up_state[1] = 10;
                return;
            }
            case -4: {
                key_up_state[2] = 10;
                return;
            }
            case -2: {
                key_up_state[3] = 10;
                return;
            }
            case -5: {
                key_up_state[4] = 10;
                return;
            }
            case 48: {
                key_up_state[5] = 10;
                return;
            }
            case 49: {
                key_up_state[6] = 10;
                return;
            }
            case 50: {
                key_up_state[7] = 10;
                return;
            }
            case 51: {
                key_up_state[8] = 10;
                return;
            }
            case 52: {
                key_up_state[9] = 10;
                return;
            }
            case 53: {
                key_up_state[10] = 10;
                return;
            }
            case 54: {
                key_up_state[11] = 10;
                return;
            }
            case 55: {
                key_up_state[12] = 10;
                return;
            }
            case 56: {
                key_up_state[13] = 10;
                return;
            }
            case 57: {
                key_up_state[14] = 10;
                return;
            }
            case 35: {
                key_up_state[15] = 10;
                return;
            }
            case 42: {
                key_up_state[16] = 10;
                return;
            }
            case -7: {
                key_up_state[17] = 10;
                return;
            }
            case -6: {
                key_up_state[18] = 10;
            }
        }
    }

    /** {@code c.A:()V} — {@code reset_key_release_state}: mark every button released. */
    public static void reset_key_release_state() {
        for (int i = 0; i < 20; ++i) {
            key_up_state[i] = 10;
        }
    }

    /**
     * {@code c.P:()V} — {@code process_key_edges}. Reconcile the 20 button edges
     * into {@code action_state} via {@code action_key_map}: retire consumed
     * press→release pairs, fold each action row (any fresh press → 5, any held →
     * 10, else 0), and promote fresh presses to held.
     */
    public static void process_key_edges() {
        for (int i = 0; i < 20; ++i) {
            if (key_down_state[i] != 30 || key_up_state[i] != 10 && key_up_state[i] != 40) {
                continue;
            }
            key_down_state[i] = 10;
            key_up_state[i] = 0;
        }
        for (int row = 0; row < action_row_count_al; ++row) {
            byte[] map_row = action_key_map[row];
            byte action_id = map_row[0];
            int index = action_row_index(action_id);
            boolean unused = false; // dead local — present in the original bytecode
            int length = map_row.length;
            boolean unused2 = false; // dead local
            boolean any_held = false;
            boolean any_fresh = false;
            for (int i = 2; i < length; ++i) {
                byte button = map_row[i];
                if (key_down_state[button] == 20) {
                    any_fresh = true;
                    continue;
                }
                if (key_down_state[button] != 30) continue;
                any_held = true;
            }
            action_state[index] = (byte) (any_fresh ? 5 : (any_held ? 10 : 0));
        }
        for (int i = 0; i < 20; ++i) {
            if (key_down_state[i] != 20) continue;
            key_down_state[i] = 30;
        }
    }

    /**
     * {@code c.b:(I)I} — {@code action_row_index}: the LAST row whose field-0
     * action id matches (a later duplicate wins), else -1.
     */
    public static int action_row_index(int action_id) {
        int found = -1;
        for (int i = action_row_count_al - 1; i >= 0; --i) {
            byte[] map_row = action_key_map[i];
            if (action_id != map_row[0]) continue;
            found = i;
            break;
        }
        return found;
    }

    /**
     * {@code c.a:(I)Z} — {@code is_action}: a fresh edge (5), or — for a row
     * whose field 1 marks auto-repeat (15) — while held (10).
     */
    public static boolean is_action(int action_id) {
        int index = 0;
        boolean fired = false;
        index = action_row_index(action_id);
        if (index >= 0 && !(fired = action_state[index] == 5)) {
            boolean held = false;
            byte[] map_row = action_key_map[index];
            held = action_state[index] == 10;
            if (held) {
                boolean repeat = false;
                repeat = map_row[1] == 15;
                fired = repeat;
            }
        }
        return fired;
    }

    /** {@code c.C:()V} — {@code clear_action_state}: drop every pending action edge. */
    public static void clear_action_state() {
        int length = action_state.length;
        for (int i = 0; i < length; ++i) {
            action_state[i] = 0;
        }
    }

    /**
     * {@code c.Y:()V} — {@code process_input_actions}: the per-tick input
     * controller. A pause-toggle probe, then a nest of modal locks selecting
     * exactly one input arm (paused cheat entry / message box / conversation /
     * quick menu / info overlay / map overlay / the HUD menu / the world), and
     * {@code process_key_edges} at the end.
     */
    public static void process_input_actions() {
        if (is_action(90) && (!pause_key_armed || pause_key_armed && paused)) {
            boolean now_paused = paused = !paused;
            if (paused) {
                enter_pause();
            } else {
                resume_from_pause();
            }
        }
        if (paused) {
            // Accumulate a cheat code from fresh presses; a match resets it.
            for (int i = 0; i < 20; ++i) {
                if (key_down_state[i] != 20) continue;
                cheat_code_accum = (cheat_code_accum << 4) + (long) i;
                if (!check_cheat_code()) continue;
                cheat_code_accum = 0L;
            }
        } else if (in_message_box) {
            message_box_input();
        } else if (in_conversation) {
            conversation_input();
        } else if (lockpick_open && !scripted_input_lock) {
            lockpick_input();
        } else if (quickslot_assign_open && !scripted_input_lock) {
            quickslot_assign_input();
        } else if (quickslot_use_open && !scripted_input_lock) {
            quickslot_use_input();
        } else if (GameShell.hud_overlay_active) {
            int entry_kind;
            if (GameShell.current_menu_id >= 0 && GameShell.menu_selected_index >= 0) {
                entry_kind = GameShell.menus[GameShell.current_menu_id]
                        [(GameShell.menu_selected_index << 2) + 2];
                if (entry_kind == 107 || entry_kind == 106) {
                    if (is_action(61)) {
                        GameShell.navigate_up();
                    }
                    if (is_action(62)) {
                        GameShell.navigate_down();
                    }
                } else {
                    if (is_action(60)) {
                        GameShell.navigate_down();
                    }
                    if (is_action(55)) {
                        GameShell.navigate_up();
                    }
                }
            }
            if (GameShell.current_menu_id == 19) {
                // The INVENTORY screen: category cycling + the four soft actions.
                if (is_action(61)) {
                    if (--GameShell.inventory_category < 0) {
                        GameShell.inventory_category = 5;
                    }
                    GameShell.menu_selected_index = -1;
                    GameShell.build_menu_strings(GameShell.current_menu_id);
                }
                if (is_action(62)) {
                    if (++GameShell.inventory_category >= 6) {
                        GameShell.inventory_category = 0;
                    }
                    GameShell.menu_selected_index = -1;
                    GameShell.build_menu_strings(GameShell.current_menu_id);
                }
                if (GameShell.test_context(6)) {
                    if (is_action(110) && GameShell.menu_selected_index >= 0) {
                        GameShell.selected_item_ref = GameShell.menus[GameShell.current_menu_id]
                                        [GameShell.menu_selected_index * 4 + 3]
                                & Short.MAX_VALUE;
                        GameShell.info_subject_item =
                                inventory[GameShell.inventory_category][GameShell.selected_item_ref];
                        entry_kind = 1;
                        if (GameShell.inventory_category == 2
                                && def_r[GameShell.info_subject_item[4]][3] == 0) {
                            entry_kind = 0;
                        }
                        if (entry_kind != 0) {
                            GameShell.menu_action(14);
                        }
                    }
                    if (is_action(111)) {
                        entry_kind = GameShell.inventory_category == 5
                                        || GameShell.inventory_category == 4
                                        || player_state[11] == 0
                                ? -1
                                : ((GameShell.menu_flags & 1) != 0 ? 22 : 13);
                        if (GameShell.menu_selected_index >= 0 && entry_kind >= 0) {
                            GameShell.selected_item_ref =
                                    GameShell.menus[GameShell.current_menu_id]
                                                    [GameShell.menu_selected_index * 4 + 3]
                                            & Short.MAX_VALUE;
                            GameShell.info_subject_item = inventory[GameShell.inventory_category]
                                    [GameShell.selected_item_ref];
                            GameShell.menu_action(entry_kind);
                        }
                    }
                    if (is_action(112) && GameShell.menu_selected_index >= 0) {
                        GameShell.selected_item_ref = GameShell.menus[GameShell.current_menu_id]
                                        [GameShell.menu_selected_index * 4 + 3]
                                & Short.MAX_VALUE;
                        GameShell.info_subject_item =
                                inventory[GameShell.inventory_category][GameShell.selected_item_ref];
                        GameShell.info_title = World.entity_display_name(GameShell.info_subject_item);
                        GameShell.menu_action(27);
                    }
                    if (is_action(114) && GameShell.menu_selected_index >= 0) {
                        GameShell.selected_item_ref = GameShell.menus[GameShell.current_menu_id]
                                        [GameShell.menu_selected_index * 4 + 3]
                                & Short.MAX_VALUE;
                        GameShell.info_subject_item =
                                inventory[GameShell.inventory_category][GameShell.selected_item_ref];
                        if (GameShell.inventory_category != 1
                                && GameShell.inventory_category != 5
                                && (GameShell.menu_flags & 1) == 0
                                && (GameShell.inventory_category != 2
                                        || def_r[GameShell.info_subject_item[4]][3] != 0)) {
                            GameShell.menu_action(15);
                        }
                    }
                }
            } else if (GameShell.current_menu_id == 21) {
                // The CONTAINER/SHOP screen: examine/take rows + the tab cycle.
                if (GameShell.test_context(6)) {
                    if (is_action(112) && GameShell.menu_selected_index >= 0) {
                        entry_kind = GameShell.menus[GameShell.current_menu_id]
                                        [GameShell.menu_selected_index * 4 + 3]
                                & Short.MAX_VALUE;
                        GameShell.info_subject_item = World.entities[entry_kind];
                        GameShell.shop_row_B = GameShell.menu_selected_index - 1;
                        GameShell.menu_action(27);
                    }
                    if (is_action(113) && GameShell.menu_selected_index >= 0) {
                        entry_kind = GameShell.menus[GameShell.current_menu_id]
                                        [GameShell.menu_selected_index * 4 + 3]
                                & Short.MAX_VALUE;
                        GameShell.info_subject_item = World.entities[entry_kind];
                        GameShell.shop_row_B = GameShell.menu_selected_index - 1;
                        GameShell.menu_action(19);
                    }
                }
                if (GameShell.screen_tabs_visible) {
                    if (is_action(61)) {
                        World.cycle_menu_slot_back();
                        GameShell.menu_selected_index = -1;
                        GameShell.build_menu_strings(GameShell.current_menu_id);
                    }
                    if (is_action(62)) {
                        World.cycle_menu_slot_forward();
                        GameShell.menu_selected_index = -1;
                        GameShell.build_menu_strings(GameShell.current_menu_id);
                    }
                }
            } else if (GameShell.current_menu_id == 24) {
                if (GameShell.test_context(6) && is_action(112)) {
                    GameShell.menu_action(6);
                    if (GameShell.current_menu_id == 20) {
                        GameShell.menu_action(6);
                    }
                }
            } else if (GameShell.current_menu_id == 23) {
                if (is_action(61)) {
                    if (--GameShell.stats_page < 0) {
                        GameShell.stats_page = 3;
                    }
                    GameShell.build_menu_strings(GameShell.current_menu_id);
                }
                if (is_action(62)) {
                    if (++GameShell.stats_page >= 4) {
                        GameShell.stats_page = 0;
                    }
                    GameShell.build_menu_strings(GameShell.current_menu_id);
                }
            } else if (GameShell.current_menu_id == 25) {
                if (is_action(61)) {
                    if (--GameShell.quest_tab < 1) {
                        GameShell.quest_tab = 2;
                    }
                    GameShell.build_menu_strings(GameShell.current_menu_id);
                }
                if (is_action(62)) {
                    if (++GameShell.quest_tab >= 3) {
                        GameShell.quest_tab = 1;
                    }
                    GameShell.build_menu_strings(GameShell.current_menu_id);
                }
            }
            if (is_action(80)) {
                if (GameShell.menu_row3_f1 >= 0) {
                    GameShell.menu_action(GameShell.menu_row3_f1);
                } else {
                    GameShell.select_menu_row();
                }
            }
            if (is_action(65)) {
                GameShell.select_menu_row();
            }
            if (is_action(85)) {
                if (GameShell.menu_row2_f1 >= 0) {
                    GameShell.menu_action(GameShell.menu_row2_f1);
                } else {
                    GameShell.menu_back();
                }
            }
            if (is_action(109)
                    && ((GameShell.menu_flags & 2) != 0 || (GameShell.menu_flags & 1) != 0)) {
                if (GameShell.current_menu_id == 21) {
                    GameShell.set_menu_state(19);
                } else if ((GameShell.menu_flags & 1) != 0) {
                    GameShell.set_menu_state(21);
                }
            }
        } else if (is_action(50)) {
            GameShell.info_lines.removeAllElements();
            GameShell.set_menu_state(14);
            GameShell.hud_overlay_active = true;
        } else if (!scripted_input_lock) {
            switch (game_state) {
                case 6: {
                    if (is_action(45)) {
                        if (hud_action_id >= 0) {
                            dispatch_trigger(10, 0, 0, 0, 0, true);
                            load_task.configure_map_load(
                                    GameShell.canvas,
                                    hud_action_id,
                                    quest_marker_spawn_x,
                                    quest_marker_spawn_y,
                                    false);
                            new Thread(load_task).start();
                            break;
                        }
                        if ((short) (player_state[12] & 0xFFFF) <= 0) break;
                        GameShell.info_lines.removeAllElements();
                        GameShell.set_menu_state(18);
                        GameShell.hud_overlay_active = true;
                        break;
                    }
                    if (is_action(65)) {
                        if (hud_action_id >= 0) {
                            dispatch_trigger(10, 0, 0, 0, 0, true);
                            load_task.configure_map_load(
                                    GameShell.canvas,
                                    hud_action_id,
                                    quest_marker_spawn_x,
                                    quest_marker_spawn_y,
                                    false);
                            new Thread(load_task).start();
                            break;
                        }
                        if (pick_object_kind >= 0 && combat_target == -1) {
                            switch (pick_object_kind) {
                                case 0: {
                                    // PICK UP the object under the cursor.
                                    pick_up_object(interaction_target_id);
                                    pick_object_kind = -1;
                                    interaction_target_id = -1;
                                    probe_interaction(
                                            (short) (player_state[0] & 0xFFFF),
                                            (short) ((player_state[0] & 0xFFFF0000) >> 16));
                                    break;
                                }
                                case 1: {
                                    // TALK: face the NPC toward the player, run its
                                    // type-9 trigger, else open its stock dialogue.
                                    short npc = (short) ((World.entities[interaction_target_id][2]
                                                    & 0xFFFF0000)
                                            >> 16);
                                    short px = (short) (player_state[0] & 0xFFFF);
                                    short py = (short) ((player_state[0] & 0xFFFF0000) >> 16);
                                    short nx = (short) (npc_entities[npc][0] & 0xFFFF);
                                    short ny = (short) ((npc_entities[npc][0] & 0xFFFF0000) >> 16);
                                    if (py > ny) {
                                        npc_entities[npc][27] = npc_entities[npc][27] & 0xFFFF0000;
                                        npc_entities[npc][27] = npc_entities[npc][27] | 2;
                                    } else if (py < ny) {
                                        npc_entities[npc][27] = npc_entities[npc][27] & 0xFFFF0000;
                                        npc_entities[npc][27] = npc_entities[npc][27] | 0;
                                    } else if (px < nx) {
                                        npc_entities[npc][27] = npc_entities[npc][27] & 0xFFFF0000;
                                        npc_entities[npc][27] = npc_entities[npc][27] | 3;
                                    } else {
                                        npc_entities[npc][27] = npc_entities[npc][27] & 0xFFFF0000;
                                        npc_entities[npc][27] = npc_entities[npc][27] | 1;
                                    }
                                    if (dispatch_trigger(9, npc, 0, 0, 0, false)) break;
                                    int def_flags = entity_descriptor(
                                            World.entities[interaction_target_id])[13];
                                    int line = 0;
                                    int speaker = 114;
                                    conversation_name_id = -1;
                                    if ((def_flags & 8) != 0) {
                                        line = GameShell.random_in_range(114, 116);
                                        speaker = 125;
                                    } else if ((def_flags & 4) != 0) {
                                        line = GameShell.random_in_range(111, 113);
                                        speaker = 114;
                                    } else if ((def_flags & 2) != 0) {
                                        line = GameShell.random_in_range(108, 110);
                                        speaker = 116;
                                    } else if ((def_flags & 1) != 0) {
                                        line = GameShell.random_in_range(104, 107);
                                        speaker = 116;
                                    }
                                    if (entity_descriptor(npc_entities[npc])[0] == 149) {
                                        speaker = 123;
                                    }
                                    dialogue_from_world_e = true;
                                    start_conversation(speaker, line, null);
                                    break;
                                }
                                case 3:
                                case 4:
                                case 5:
                                case 6: {
                                    // DOOR/LOCK: try the key item, else report locked.
                                    int mask = World.door_mask_read();
                                    byte bit = (byte) (World.entities[interaction_target_id][8] >> 8
                                            & 0xFF);
                                    if ((mask & 1 << bit) == 0) {
                                        byte key_item = (byte) (World.entities[interaction_target_id][8]
                                                        >> 16
                                                & 0xFF);
                                        byte pick_item =
                                                (byte) (World.entities[interaction_target_id][8] >> 24
                                                        & 0xFF);
                                        if ((mask & 1 << bit + 1) != 0) {
                                            if (key_item > 0) {
                                                for (int i = 0; i < inventory[5].length; ++i) {
                                                    int slot_ref = inventory[5][i][4];
                                                    if (slot_ref < 0
                                                            || def_c[slot_ref][4] != key_item) {
                                                        continue;
                                                    }
                                                    mask |= 1 << bit;
                                                    dispatch_trigger(
                                                            12,
                                                            7,
                                                            (short) ((World.entities
                                                                                    [interaction_target_id][2]
                                                                            & 0xFFFF0000)
                                                                    >> 16),
                                                            (byte) (World.entities
                                                                            [interaction_target_id][8]
                                                                    & 0xFF),
                                                            0,
                                                            false);
                                                    mark_entity_anim_dirty(
                                                            World.entities[interaction_target_id],
                                                            false);
                                                    if ((byte) (World.entities[interaction_target_id][8]
                                                                    & 0xFF)
                                                            == 5) {
                                                        World.entities[interaction_target_id][3] =
                                                                World.entities[interaction_target_id][3]
                                                                        | 0x8000;
                                                        register_in_occupancy_grid(
                                                                World.entities[interaction_target_id],
                                                                true);
                                                        world_flag_n = true;
                                                    }
                                                    GameShell.request_sound(9);
                                                    pick_item = 0;
                                                    World.door_mask_write(mask);
                                                    break;
                                                }
                                                if ((mask & 1 << bit) == 0) {
                                                    GameShell.request_sound(31);
                                                    dispatch_trigger(
                                                            12,
                                                            7,
                                                            (short) ((World.entities
                                                                                    [interaction_target_id][2]
                                                                            & 0xFFFF0000)
                                                                    >> 16),
                                                            1,
                                                            0,
                                                            false);
                                                }
                                            }
                                            if (pick_item > 0) {
                                                open_lockpick(interaction_target_id);
                                                if (lockpick_start_count == 0) {
                                                    GameShell.request_sound(31);
                                                }
                                            }
                                        } else if (key_item > 0 || pick_item > 0) {
                                            mask |= 1 << bit + 1;
                                            dispatch_trigger(
                                                    12,
                                                    7,
                                                    (short) ((World.entities[interaction_target_id][2]
                                                                    & 0xFFFF0000)
                                                            >> 16),
                                                    1,
                                                    0,
                                                    false);
                                            GameShell.request_sound(31);
                                        } else {
                                            mask |= 1 << bit;
                                            dispatch_trigger(
                                                    12,
                                                    7,
                                                    (short) ((World.entities[interaction_target_id][2]
                                                                    & 0xFFFF0000)
                                                            >> 16),
                                                    (byte) (World.entities[interaction_target_id][8]
                                                            & 0xFF),
                                                    0,
                                                    false);
                                            mark_entity_anim_dirty(
                                                    World.entities[interaction_target_id], false);
                                            if ((byte) (World.entities[interaction_target_id][8] & 0xFF)
                                                    == 5) {
                                                World.entities[interaction_target_id][3] =
                                                        World.entities[interaction_target_id][3]
                                                                | 0x8000;
                                                register_in_occupancy_grid(
                                                        World.entities[interaction_target_id], true);
                                                world_flag_n = true;
                                            }
                                            GameShell.request_sound(9);
                                        }
                                    }
                                    World.door_mask_write(mask);
                                    probe_interaction(
                                            (short) (player_state[0] & 0xFFFF),
                                            (short) ((player_state[0] & 0xFFFF0000) >> 16));
                                    break;
                                }
                                case 7: {
                                    // SHOP/TRADE partner under the cursor.
                                    if (dispatch_trigger(
                                            12,
                                            7,
                                            (short) ((World.entities[interaction_target_id][2]
                                                            & 0xFFFF0000)
                                                    >> 16),
                                            8,
                                            0,
                                            false)) break;
                                    GameShell.container_tab =
                                            (World.entities[interaction_target_id][3] & 0x20) != 0
                                                            && (World.entities[interaction_target_id][13]
                                                                            & 2)
                                                                    == 0
                                                    ? World.first_occupied_q_slot()
                                                    : 0;
                                    GameShell.info_lines.removeAllElements();
                                    GameShell.set_menu_state(21);
                                    GameShell.hud_overlay_active = true;
                                }
                            }
                            reset_key_release_state();
                            clear_action_state();
                        }
                    }
                    if (is_action(35)) {
                        move_intent_walk = true;
                    }
                    if (is_action(15)) {
                        move_intent_up = true;
                    }
                    if (is_action(20)) {
                        move_intent_down = true;
                    }
                    if (is_action(25)) {
                        move_intent_left = true;
                    }
                    if (is_action(30)) {
                        move_intent_right = true;
                    }
                    if (is_action(33)) {
                        move_intent_left = true;
                        move_intent_up = true;
                    }
                    if (is_action(34)) {
                        move_intent_left = true;
                        move_intent_down = true;
                    }
                    if (is_action(31)) {
                        move_intent_right = true;
                        move_intent_up = true;
                    }
                    if (is_action(32)) {
                        move_intent_right = true;
                        move_intent_down = true;
                    }
                    if (is_action(100)) {
                        move_intent_action = true;
                    }
                    if (is_action(95) && (short) (player_state[12] & 0xFFFF) > 0) {
                        quickslot_use_open = true;
                        build_quickslot_name();
                    }
                    break;
                }
            }
        }
        process_key_edges();
    }

    // The Y() modal handlers — separate original bodies, pending recovery.

    /**
     * {@code c.f:()V} — {@code build_quickslot_name}: the quickslot overlay text —
     * an unassigned slot shows the localized 429 line; otherwise the affix
     * prefix/suffix names (category 0, {@code def_g} keyed by the item's col-6/7
     * high shorts) around the category def table's col-0 name.
     */
    public static void build_quickslot_name() {
        int slot = player_state[40];
        if ((player_state[39] & (1 << slot)) == 0) {
            quickslot_info_text = GameShell.localized_text(429);
            return;
        }
        short cat = (short) (player_state[31 + slot] & 0xFFFF);
        short idx = (short) ((player_state[31 + slot] & 0xFFFF0000) >> 16);
        int[][] items = inventory[cat];
        int[][] defs = null;
        int prefix = -1;
        int suffix = -1;
        switch (cat) {
            case 0: {
                defs = def_e;
                for (int affix = 6; affix <= 7; ++affix) {
                    if (items[idx][affix] > 0) {
                        if (def_g[(short) ((items[idx][affix] & 0xFFFF0000) >> 16)][1] == 0) {
                            prefix = def_g[(short) ((items[idx][affix] & 0xFFFF0000) >> 16)][0];
                        } else {
                            suffix = def_g[(short) ((items[idx][affix] & 0xFFFF0000) >> 16)][0];
                        }
                    }
                }
                break;
            }
            case 1: {
                defs = def_p;
                break;
            }
            case 2: {
                defs = def_r;
                break;
            }
            case 3: {
                defs = def_h;
                break;
            }
            case 4: {
                defs = def_u;
                break;
            }
        }
        quickslot_info_text = "";
        if (prefix >= 0) {
            quickslot_info_text =
                    new StringBuffer().append(quickslot_info_text).append(GameShell.localized_text(prefix)).append(" ").toString();
        }
        quickslot_info_text =
                new StringBuffer().append(quickslot_info_text).append(GameShell.localized_text(defs[items[idx][4]][0])).toString();
        if (suffix >= 0) {
            quickslot_info_text =
                    new StringBuffer().append(quickslot_info_text).append(" ").append(GameShell.localized_text(suffix)).toString();
        }
    }

    /**
     * {@code c.d:()Z} — {@code check_cheat_code}: match the paused accumulator
     * against the nine cheat codes and apply the effect (god-mode toggle, HP to
     * zero, the stat grants, kill the locked target, 1000 gold), buzzing the
     * vibra when enabled; true resets the accumulator — except the stat-24 code,
     * which faithfully returns false (it re-fires until shifted out).
     */
    public static boolean check_cheat_code() {
        if (cheat_code_accum == 2579220938L) {
            god_mode = !god_mode;
        if (GameShell.test_context(3)) {
            try {
                com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
            return true;
        }
        if (cheat_code_accum == 2578033336L) {
            player_state[12] = player_state[12] & 0xFFFF0000;
            player_state[12] = player_state[12] | 0;
        if (GameShell.test_context(3)) {
            try {
                com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
            return true;
        }
        if (cheat_code_accum == 41284439224L) {
            apply_stat_delta(4, 5, true, false, player_state);
        if (GameShell.test_context(3)) {
            try {
                com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
            return true;
        }
        if (cheat_code_accum == 659427265720L) {
            apply_stat_delta(5, 5, true, false, player_state);
        if (GameShell.test_context(3)) {
            try {
                com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
            return true;
        }
        if (cheat_code_accum == 10555380766664L) {
            apply_stat_delta(2, 10, true, false, player_state);
        if (GameShell.test_context(3)) {
            try {
                com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
            return true;
        }
        if (cheat_code_accum == 41297607096L) {
            apply_stat_delta(24, 10, true, false, player_state);
        if (GameShell.test_context(3)) {
            try {
                com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
            return false;
        }
        if (cheat_code_accum == 41217071517L) {
            apply_stat_delta(3, 10, true, false, player_state);
        if (GameShell.test_context(3)) {
            try {
                com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
            return true;
        }
        if (cheat_code_accum == 659437426872L) {
            if (combat_target >= 0) {
                apply_hp_damage(10000, npc_entities[combat_target], player_state);
            }
        if (GameShell.test_context(3)) {
            try {
                com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
            return true;
        }
        if (cheat_code_accum != 41230911865L) {
            return false;
        }
        add_gold(1000);
        if (GameShell.test_context(3)) {
            try {
                com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
        return true;
    }

    /**
     * {@code c.I:()V} — {@code enter_pause}: raise the pause flag past the
     * loading states, then pause (music enabled) or stop the audio.
     */
    public static void enter_pause() {
        if (game_state > 3) {
            paused = true;
        }
        if (GameShell.test_context(1)) {
            GameShell.pause_all_sounds();
            return;
        }
        GameShell.stop_all_sounds();
    }

    /**
     * {@code c.a:()V} — {@code resume_from_pause}: clear the pause flag,
     * resume the paused audio, and drop the cheat-code accumulator.
     */
    public static void resume_from_pause() {
        paused = false;
        GameShell.resume_all_sounds();
        cheat_code_accum = 0L;
    }


    /**
     * {@code c.B:()V} — {@code lockpick_input}: the LOCKPICK minigame input —
     * 61/62 walk the pattern bits (a wrong step resets the progress and burns a
     * pick with sound 32), 85 closes; completing the pattern opens the door
     * (trigger 12, the type-5 hide, the door-mask bit, sound 9, the re-probe);
     * running out of picks shows the 239 box and consumes the used picks (nee
     * the N-3 mislabel quick_menu_input).
     */
    public static void lockpick_input() {
        if (is_action(61)) {
            if ((lockpick_pattern & 1 << lockpick_progress) != 0) {
                lockpick_progress = 0;
                if (lockpick_break_roll()) {
                    --lockpick_count;
                    GameShell.request_sound(32);
                    lockpick_caption = " x " + lockpick_count;
                }
            } else {
                ++lockpick_progress;
            }
        } else if (is_action(62)) {
            if ((lockpick_pattern & 1 << lockpick_progress) == 0) {
                lockpick_progress = 0;
                if (lockpick_break_roll()) {
                    --lockpick_count;
                    GameShell.request_sound(32);
                    lockpick_caption = " x " + lockpick_count;
                }
            } else {
                ++lockpick_progress;
            }
        } else if (is_action(85)) {
            lockpick_open = false;
            commit_lockpick_use();
        }
        if (lockpick_progress >= lockpick_pattern_len) {
            short door = (short) ((lockpick_pattern & 0xFFFF0000) >> 16);
            byte bit = (byte) (World.entities[door][8] >> 8 & 0xFF);
            byte kind = (byte) (World.entities[door][8] & 0xFF);
            dispatch_trigger(
                    12, 7, (short) ((World.entities[door][2] & 0xFFFF0000) >> 16), kind, 0, false);
            if (kind == 5) {
                World.entities[door][3] = World.entities[door][3] | 0x8000;
                register_in_occupancy_grid(World.entities[door], true);
                world_flag_n = true;
            }
            World.door_mask_write(World.door_mask_read() | 1 << bit);
            mark_entity_anim_dirty(World.entities[door], false);
            GameShell.request_sound(9);
            lockpick_open = false;
            commit_lockpick_use();
            probe_interaction(
                    (short) (player_state[0] & 0xFFFF),
                    (short) ((player_state[0] & 0xFFFF0000) >> 16));
        }
        if (lockpick_count <= 0) {
            show_message_box_localized(239, 230, 101, 106);
            commit_lockpick_use();
            lockpick_open = false;
        }
    }

    /**
     * {@code c.y:()V} — {@code quickslot_assign_input}: the quickslot ASSIGN
     * overlay handler — navigate the 2x4 grid, bind the selected inventory
     * item on fire/digit-pick (deduping the binding from the other slots),
     * close on 95/85/assigned with the 19/21 list rebuild else back.
     */
    public static void quickslot_assign_input() {
        int slot = navigate_selection(player_state[40]);
        boolean assigned = false;
        if (is_action(65) || quickslot_digit_pick) {
            int binding = (short) GameShell.inventory_category & 0xFFFF
                    | (short) GameShell.selected_item_ref << 16 & 0xFFFF0000;
            player_state[31 + slot] = binding;
            player_state[39] = player_state[39] | 1 << slot;
            for (int other = 0; other < 8; ++other) {
                if (other != slot && binding == player_state[31 + other]) {
                    player_state[31 + other] = -1;
                    player_state[39] = player_state[39] & ~(1 << other);
                }
            }
            assigned = true;
        }
        if (is_action(95) || is_action(85) || assigned) {
            quickslot_assign_open = false;
            reset_key_release_state();
            if (GameShell.current_menu_id == 19 || GameShell.current_menu_id == 21) {
                GameShell.build_menu_strings(GameShell.current_menu_id);
            } else {
                GameShell.menu_back();
            }
            GameShell.hud_overlay_active = true;
        }
        player_state[40] = slot;
        build_quickslot_name();
    }

    /**
     * {@code c.ae:()V} — {@code quickslot_use_input}: the quickslot USE overlay
     * handler — 95/85 closes; fire (65) closes and USES the active slot before
     * the nav; a digit pick closes and uses the newly navigated slot.
     */
    public static void quickslot_use_input() {
        int slot = player_state[40];
        if (is_action(95) || is_action(85)) {
            quickslot_use_open = false;
            reset_key_release_state();
        }
        if (is_action(65)) {
            quickslot_use_open = false;
            use_inventory_item(active_quickslot_category(), active_quickslot_index());
            reset_key_release_state();
        }
        player_state[40] = navigate_selection(slot);
        build_quickslot_name();
        if (quickslot_digit_pick) {
            quickslot_use_open = false;
            use_inventory_item(active_quickslot_category(), active_quickslot_index());
            reset_key_release_state();
        }
    }

    /**
     * {@code c.d:(I)I} — {@code navigate_selection}: the 2x4 quickslot-grid
     * navigation — 61/62 step within the row, 55/60 jump between rows, and the
     * digit actions 101..108 pick a slot directly, setting
     * {@code quickslot_digit_pick} (cleared on entry).
     */
    public static int navigate_selection(int slot) {
        quickslot_digit_pick = false;
        if (is_action(61) && (slot < 4 && slot > 0 || slot > 4)) {
            --slot;
        }
        if (is_action(62) && (slot < 3 || slot >= 4 && slot < 7)) {
            ++slot;
        }
        if (is_action(55) && slot >= 4) {
            slot -= 4;
        }
        if (is_action(60) && slot < 4) {
            slot += 4;
        }
        if (is_action(101)) {
            slot = 0;
            quickslot_digit_pick = true;
        }
        if (is_action(102)) {
            slot = 1;
            quickslot_digit_pick = true;
        }
        if (is_action(103)) {
            slot = 2;
            quickslot_digit_pick = true;
        }
        if (is_action(104)) {
            slot = 3;
            quickslot_digit_pick = true;
        }
        if (is_action(105)) {
            slot = 4;
            quickslot_digit_pick = true;
        }
        if (is_action(106)) {
            slot = 5;
            quickslot_digit_pick = true;
        }
        if (is_action(107)) {
            slot = 6;
            quickslot_digit_pick = true;
        }
        if (is_action(108)) {
            slot = 7;
            quickslot_digit_pick = true;
        }
        return slot;
    }

    /**
     * {@code c.d:()I} — {@code active_quickslot_category}: the active
     * quickslot's bound inventory category, or -1 when unbound.
     */
    public static int active_quickslot_category() {
        int slot = player_state[40];
        if ((player_state[39] & 1 << slot) == 0) {
            return -1;
        }
        return (short) (player_state[31 + slot] & 0xFFFF);
    }

    /**
     * {@code c.c:()I} — {@code active_quickslot_index}: the active quickslot's
     * bound inventory index, or -1 when unbound.
     */
    public static int active_quickslot_index() {
        int slot = player_state[40];
        if ((player_state[39] & 1 << slot) == 0) {
            return -1;
        }
        return (short) ((player_state[31 + slot] & 0xFFFF0000) >> 16);
    }

    /**
     * {@code c.af:()V} — {@code message_box_input}: the modal message-box arm.
     * Each soft key with a real action (not 106) dismisses the box and
     * dispatches its action; the armed quantity spinner handles the +/- step
     * (wrapping around [min, max]), the digit keys (accumulated then parsed
     * and clamped), and the clear. Always ends in the key-release reset.
     */
    public static void message_box_input() {
        if (is_action(80) && soft_key_left_action != 106) {
            in_message_box = false;
            pause_key_armed = false;
            GameShell.menu_action(soft_key_left_action);
        }
        if (is_action(85) && soft_key_right_action != 106) {
            in_message_box = false;
            pause_key_armed = false;
            GameShell.menu_action(soft_key_right_action);
        }
        if (pause_key_armed) {
            boolean typed = false;
            if (is_action(116)) {
                if (++spinner_value > spinner_max) {
                    spinner_value = spinner_min;
                }
                spinner_input_buffer = "";
            }
            if (is_action(117)) {
                if (--spinner_value < spinner_min) {
                    spinner_value = spinner_max;
                }
                spinner_input_buffer = "";
            }
            if (is_action(118)) {
                spinner_input_buffer = spinner_input_buffer + "0";
                typed = true;
            }
            if (is_action(101)) {
                spinner_input_buffer = spinner_input_buffer + "1";
                typed = true;
            }
            if (is_action(102)) {
                spinner_input_buffer = spinner_input_buffer + "2";
                typed = true;
            }
            if (is_action(103)) {
                spinner_input_buffer = spinner_input_buffer + "3";
                typed = true;
            }
            if (is_action(104)) {
                spinner_input_buffer = spinner_input_buffer + "4";
                typed = true;
            }
            if (is_action(115)) {
                spinner_input_buffer = spinner_input_buffer + "5";
                typed = true;
            }
            if (is_action(105)) {
                spinner_input_buffer = spinner_input_buffer + "6";
                typed = true;
            }
            if (is_action(106)) {
                spinner_input_buffer = spinner_input_buffer + "7";
                typed = true;
            }
            if (is_action(107)) {
                spinner_input_buffer = spinner_input_buffer + "8";
                typed = true;
            }
            if (is_action(108)) {
                spinner_input_buffer = spinner_input_buffer + "9";
                typed = true;
            }
            if (is_action(95)) {
                spinner_input_buffer = "";
                spinner_value = 0;
            }
            if (typed) {
                int parsed = 0;
                try {
                    parsed = Integer.parseInt(spinner_input_buffer);
                } catch (Exception exception) {
                }
                spinner_value = parsed;
                if (spinner_value < spinner_min) {
                    spinner_value = spinner_min;
                    spinner_input_buffer = "";
                } else if (spinner_value > spinner_max) {
                    spinner_value = spinner_max;
                    spinner_input_buffer = "";
                }
            }
        }
        reset_key_release_state();
    }

    /**
     * {@code c.U:()V} — {@code conversation_input}: the conversation arm. FIRE
     * or the soft key advances the line (after the grace deadline) or enters
     * the choice list; UP/DOWN scroll the reading text or navigate the choice
     * list (with the mid-window step tests, the wrap at either end, and the
     * scroll clamped to [region_h - content_height, 0]); LEFT leaves and RIGHT
     * enters the choice list. Ends in the key-release reset.
     */
    public static void conversation_input() {
        int walk;
        int next;
        boolean stepped;
        int line_bottom;
        int running_y;
        boolean overflows;
        byte line;
        if (is_action(80) || is_action(65)) {
            if (conversation_choice_mode || conversation_choices.isEmpty()) {
                if (conversation_advance_after < 0L
                        || System.currentTimeMillis() >= conversation_advance_after) {
                    conversation_advance();
                }
            } else {
                conversation_choice_mode = true;
            }
        }
        if (is_action(55)) {
            if (conversation_choice_mode) {
                line = (byte) (font_metrics[2] >> 16 & 0xFF);
                overflows = conversation_content_height > conversation_region_h;
                if (overflows) {
                    running_y = conversation_region_y + conversation_scroll_i;
                    line_bottom = 0;
                    stepped = false;
                    next = conversation_choice_index - 1;
                    if (next < 0) {
                        for (walk = 0; walk < conversation_choice_index; ++walk) {
                            running_y += ((String[]) conversation_choices.elementAt(walk)).length
                                            * line
                                    + 10;
                        }
                        if (running_y >= conversation_region_y) {
                            --conversation_choice_index;
                        }
                        stepped = true;
                    } else {
                        for (walk = 0; walk < conversation_choice_index; ++walk) {
                            running_y += ((String[]) conversation_choices.elementAt(walk)).length
                                            * line
                                    + 10;
                        }
                        conversation_choices.elementAt(conversation_choice_index);
                        if (running_y > conversation_region_h / 2) {
                            --conversation_choice_index;
                            stepped = true;
                        }
                    }
                    if ((conversation_scroll_i += line) > 0) {
                        conversation_scroll_i = 0;
                        if (!stepped) {
                            --conversation_choice_index;
                        }
                    }
                } else {
                    --conversation_choice_index;
                }
                if (conversation_choice_index < 0) {
                    conversation_choice_index = conversation_choices.size() - 1;
                    if (overflows) {
                        conversation_scroll_i = conversation_region_h - conversation_content_height;
                    }
                }
            } else {
                font_offset_table[29] =
                        (short) (font_offset_table[29] + (byte) (font_metrics[2] >> 16 & 0xFF));
            }
        }
        if (is_action(60)) {
            if (conversation_choice_mode) {
                line = (byte) (font_metrics[2] >> 16 & 0xFF);
                overflows = conversation_content_height > conversation_region_h;
                if (overflows) {
                    running_y = conversation_region_y + conversation_scroll_i;
                    stepped = false;
                    next = conversation_choice_index + 1;
                    if (next >= conversation_choices.size()) {
                        for (walk = 0; walk < conversation_choice_index; ++walk) {
                            running_y += ((String[]) conversation_choices.elementAt(walk)).length
                                            * line
                                    + 10;
                        }
                        line_bottom = running_y
                                + ((String[]) conversation_choices.elementAt(conversation_choice_index))
                                                .length
                                        * line
                                + 20
                                + sprite_meta[1695];
                        if (line_bottom <= conversation_region_y + conversation_region_h) {
                            ++conversation_choice_index;
                        }
                        stepped = true;
                    } else {
                        for (walk = 0; walk < next; ++walk) {
                            running_y += ((String[]) conversation_choices.elementAt(walk)).length
                                    * line;
                        }
                        conversation_choices.elementAt(next);
                        if (running_y < conversation_region_y + conversation_region_h / 2) {
                            ++conversation_choice_index;
                            stepped = true;
                        }
                    }
                    if ((conversation_scroll_i -= line)
                            < conversation_region_h - conversation_content_height) {
                        conversation_scroll_i = conversation_region_h - conversation_content_height;
                        if (!stepped) {
                            ++conversation_choice_index;
                        }
                    }
                } else {
                    ++conversation_choice_index;
                }
                if (conversation_choice_index >= conversation_choices.size()) {
                    conversation_choice_index = 0;
                    conversation_scroll_i = 0;
                }
            } else {
                font_offset_table[29] =
                        (short) (font_offset_table[29] - (byte) (font_metrics[2] >> 16 & 0xFF));
            }
        }
        if (conversation_choice_mode && is_action(61)) {
            conversation_choice_mode = false;
        }
        if (!conversation_choice_mode && is_action(62) && !conversation_choices.isEmpty()) {
            conversation_choice_mode = true;
        }
        reset_key_release_state();
    }

    /**
     * {@code c.c:(I[I)Z} — {@code add_inventory_item}: move the world item row
     * {@code item} into inventory category {@code category}. Clears the row's
     * 0x100000 consumed flag; gold (category 2, def 0) routes through
     * {@code add_gold}; a category-2 stackable merges into the matching def's
     * count; otherwise the first free slot (col 4 == -1) takes a full copy of
     * the live row (the unlink above already cleared its link bit) with cols
     * 2/1/0 reset. Every success unlinks a placed row, fires trigger 3 (the
     * master index) else trigger 11 (the def id), maintains the {@code
     * player_state[53]} potion counters (category-2 defs 1/2), re-binds any
     * unbound quickslot stored for this (category, def), voids the source
     * ({@code item[4] = -1}) and plays sound 10. A full inventory returns
     * false with the row untouched beyond the flag clear.
     */
    public static boolean add_inventory_item(int category, int[] item) {
        int[][] slots = inventory[category];
        item[3] = item[3] & ~0x100000;
        if (category == 2 && item[4] == 0) {
            // Gold.
            add_gold(item[6]);
            if ((item[3] & 2) != 0) {
                World.unlink_entity(item);
            }
            if (!dispatch_trigger(
                    3, category, (short) ((item[2] & 0xFFFF0000) >> 16), 0, 0, false)) {
                dispatch_trigger(11, category, item[4], 0, 0, false);
            }
            item[4] = -1;
            GameShell.request_sound(10);
            return true;
        }
        if (category == 2) {
            // The stack merge on a matching def.
            for (int slot = 0; slot < slots.length; ++slot) {
                if (slots[slot][4] != item[4]) continue;
                if (item[6] > 0) {
                    slots[slot][6] = slots[slot][6] + item[6];
                } else {
                    slots[slot][6] = slots[slot][6] + 1;
                }
                if ((item[3] & 2) != 0) {
                    World.unlink_entity(item);
                }
                if (!dispatch_trigger(
                        3, category, (short) ((item[2] & 0xFFFF0000) >> 16), 0, 0, false)) {
                    dispatch_trigger(11, category, item[4], 0, 0, false);
                }
                if (item[4] == 1) {
                    int total = (short) (player_state[53] & 0xFFFF) + item[6];
                    player_state[53] = player_state[53] & 0xFFFF0000;
                    player_state[53] = player_state[53] | (short) total & 0xFFFF;
                } else if (item[4] == 2) {
                    int total = (short) ((player_state[53] & 0xFFFF0000) >> 16) + item[6];
                    player_state[53] = player_state[53] & 0xFFFF;
                    player_state[53] = player_state[53] | (short) total << 16 & 0xFFFF0000;
                }
                item[4] = -1;
                GameShell.request_sound(10);
                return true;
            }
        }
        // The free-slot copy.
        for (int slot = 0; slot < slots.length; ++slot) {
            if (slots[slot][4] != -1) continue;
            if ((item[3] & 2) != 0) {
                World.unlink_entity(item);
            }
            for (int col = 0; col < slots[slot].length; ++col) {
                slots[slot][col] = item[col];
            }
            slots[slot][2] = -1;
            slots[slot][1] = -1;
            slots[slot][0] = -1;
            if (!dispatch_trigger(
                    3, category, (short) ((item[2] & 0xFFFF0000) >> 16), 0, 0, false)) {
                dispatch_trigger(11, category, item[4], 0, 0, false);
            }
            if (category == 2) {
                if (item[4] == 1) {
                    int total = (short) (player_state[53] & 0xFFFF) + item[6];
                    player_state[53] = player_state[53] & 0xFFFF0000;
                    player_state[53] = player_state[53] | (short) total & 0xFFFF;
                } else if (item[4] == 2) {
                    int total = (short) ((player_state[53] & 0xFFFF0000) >> 16) + item[6];
                    player_state[53] = player_state[53] & 0xFFFF;
                    player_state[53] = player_state[53] | (short) total << 16 & 0xFFFF0000;
                }
            }
            // The unbound-quickslot re-bind for this (category, def).
            for (int i = 0; i < 8; ++i) {
                short slot_cat = (short) (player_state[31 + i] & 0xFFFF);
                short slot_def = (short) ((player_state[31 + i] & 0xFFFF0000) >> 16);
                if ((player_state[39] & 1 << i) == 0
                        && slot_cat == category
                        && slot_def == item[4]) {
                    player_state[31 + i] = player_state[31 + i] & 0xFFFF;
                    player_state[31 + i] = player_state[31 + i] | (short) slot << 16 & 0xFFFF0000;
                    player_state[39] = player_state[39] | 1 << i;
                }
            }
            item[4] = -1;
            GameShell.request_sound(10);
            return true;
        }
        return false;
    }

    /**
     * {@code c.i:(I)Z} — {@code pick_up_object}: route the world entity into its
     * inventory category by its col-3 kind flag (0x40 -> 0, 0x80 -> 1,
     * 0x100 -> 2, 0x2000 -> 3, 0x200 -> 5, 0x400 -> 4); on success set the
     * entity's persistent per-level pickup bit (its col-2 HIGH master index) in
     * the matching level bitmask — unless no level is loaded
     * ({@code player_state[11] < 0}). A full inventory (or an un-flagged row)
     * shows the localized 241 message box and returns false.
     */
    public static boolean pick_up_object(int entity_index) {
        if ((World.entities[entity_index][3] & 0x40) != 0
                && add_inventory_item(0, World.entities[entity_index])) {
            short bit = (short) ((World.entities[entity_index][2] & 0xFFFF0000) >> 16);
            if (player_state[11] < 0) return true;
            level_bitmask_t[player_state[11]] = level_bitmask_t[player_state[11]] | 1 << bit;
            return true;
        }
        if ((World.entities[entity_index][3] & 0x80) != 0
                && add_inventory_item(1, World.entities[entity_index])) {
            short bit = (short) ((World.entities[entity_index][2] & 0xFFFF0000) >> 16);
            if (player_state[11] < 0) return true;
            level_bitmask_m[player_state[11]] = level_bitmask_m[player_state[11]] | 1 << bit;
            return true;
        }
        if ((World.entities[entity_index][3] & 0x100) != 0
                && add_inventory_item(2, World.entities[entity_index])) {
            short bit = (short) ((World.entities[entity_index][2] & 0xFFFF0000) >> 16);
            if (player_state[11] < 0) return true;
            level_bitmask_o[player_state[11]] = level_bitmask_o[player_state[11]] | 1 << bit;
            return true;
        }
        if ((World.entities[entity_index][3] & 0x2000) != 0
                && add_inventory_item(3, World.entities[entity_index])) {
            short bit = (short) ((World.entities[entity_index][2] & 0xFFFF0000) >> 16);
            if (player_state[11] < 0) return true;
            level_bitmask_j[player_state[11]] = level_bitmask_j[player_state[11]] | 1 << bit;
            return true;
        }
        if ((World.entities[entity_index][3] & 0x200) != 0
                && add_inventory_item(5, World.entities[entity_index])) {
            short bit = (short) ((World.entities[entity_index][2] & 0xFFFF0000) >> 16);
            if (player_state[11] < 0) return true;
            level_bitmask_k[player_state[11]] = level_bitmask_k[player_state[11]] | 1 << bit;
            return true;
        }
        if ((World.entities[entity_index][3] & 0x400) == 0
                || !add_inventory_item(4, World.entities[entity_index])) {
            show_message_box_localized(241, 230, 101, 106);
            return false;
        }
        short bit = (short) ((World.entities[entity_index][2] & 0xFFFF0000) >> 16);
        if (player_state[11] < 0) return true;
        level_bitmask_p[player_state[11]] = level_bitmask_p[player_state[11]] | 1 << bit;
        return true;
    }

    /**
     * {@code c.a:(Z)V} — {@code give_transfer}: TRANSFER the currently-selected inventory
     * item to the interaction target's container list ({@code container_contents}).
     * {@code paid == true} SELLS (pay the player 40% of the value, rounded up to even),
     * {@code false} GIVES. The count is 1 unless the item is a stackable ({@code 0x100}),
     * then the spinner value. {@code remove_item_slot} materializes the units as a world
     * entity (not placed at the player), {@code resolve_container_slot_base} resolves the
     * target's list base; a stackable whose def id already heads the list is merged (col 6
     * += count), else the entity is spliced to the FRONT of the list and the item count in
     * the slot's high half is incremented. Finally the current menu list is rebuilt.
     */
    public static void give_transfer(boolean paid) {
        int count = 1;
        if ((inventory[GameShell.inventory_category][GameShell.selected_item_ref][3] & 0x100)
                != 0) {
            count = spinner_value;
        }
        int n3 = remove_item_slot(
                GameShell.inventory_category, GameShell.selected_item_ref, count, false, false);
        int n4 = 0;
        if (paid) {
            n4 = World.resolve_container_slot_base(interaction_target_id, World.entities[n3]);
        } else {
            n4 = World.resolve_container_slot_base(interaction_target_id, null);
        }
        short n5 = (short) (container_contents[n4] & 0xFFFF);
        boolean splice = true;
        if ((World.entities[n3][3] & 0x100) != 0) {
            int n = n5;
            while (n != -1) {
                if (World.entities[n][4] == World.entities[n3][4]) {
                    int[] stack = World.entities[n];
                    stack[6] = stack[6] + count;
                    splice = false;
                    break;
                }
                n = (short) (World.entities[n][1] & 0xFFFF);
            }
        }
        if (splice) {
            container_contents[n4] = container_contents[n4] & 0xFFFF0000;
            container_contents[n4] = container_contents[n4] | (short) n3 & 0xFFFF;
            int[] linked = World.entities[n3];
            linked[1] = linked[1] & 0xFFFF0000;
            int[] linked2 = World.entities[n3];
            linked2[1] = linked2[1] | n5 & 0xFFFF;
            int total = (short) ((container_contents[n4] & 0xFFFF0000) >> 16) + 1;
            container_contents[n4] = container_contents[n4] & 0xFFFF;
            container_contents[n4] = container_contents[n4] | (short) total << 16 & 0xFFFF0000;
        }
        if (paid) {
            int value = World.entity_value(World.entities[n3]) * count;
            if (value % 2 != 0) {
                value = value + 1;
            }
            value = value * 40 / 100;
            add_gold(value);
        }
        GameShell.build_menu_strings(GameShell.current_menu_id);
    }

    /**
     * {@code c.a:(Z)Z} — {@code take_or_buy_container_item}: the container/shop
     * TAKE-or-BUY commit — NOT the same method as {@code c.a:(Z)V}
     * {@code give_transfer} (finding G-17). Walks the holder's
     * {@code container_contents} chain at {@code resolve_container_slot_base +
     * container_tab} to the {@code shop_row_B}-th row; a BUY debits the full
     * entity value (× {@code spinner_value} for a stackable, whose col 6 is
     * pre-stamped with the bought count) — a failed {@code add_gold} shows the
     * 240 box and restores the stackable count; the intake runs
     * {@code pick_up_object}, a bought-stack remainder re-stamps the shop row,
     * an emptied row unlinks from the chain (decrementing the slot count, and
     * an emptied area-less holder clears its col 8), and the list rebuilds via
     * {@code GameShell.build_dialogue_menu(21)}. Returns {@code buy ||} the tab
     * still holds items.
     */
    public static boolean take_or_buy_container_item(boolean buy) {
        int base = World.resolve_container_slot_base(interaction_target_id, null)
                + GameShell.container_tab;
        short walk = (short) (container_contents[base] & 0xFFFF);
        short prev = -1;
        int row = 0;
        short found = -1;
        while (walk != -1) {
            if (GameShell.shop_row_B == row) {
                found = (short) (World.entities[walk][2] & 0xFFFF);
                break;
            }
            ++row;
            prev = walk;
            walk = (short) (World.entities[walk][1] & 0xFFFF);
        }
        if (found >= 0) {
            int saved_count = 0;
            int saved_def = -1;
            boolean stackable = (World.entities[found][3] & 0x100) != 0;
            if (buy) {
                int price = World.entity_value(World.entities[found]);
                if (stackable) {
                    price *= spinner_value;
                    saved_count = World.entities[found][6];
                    saved_def = World.entities[found][4];
                    World.entities[found][6] = spinner_value;
                }
                if (!add_gold(-price)) {
                    show_message_box_localized(240, 230, 101, 106);
                    if (!stackable) {
                        return true;
                    }
                    World.entities[found][6] = saved_count;
                    return true;
                }
            }
            if (pick_up_object(found)) {
                if (buy && stackable) {
                    saved_count -= spinner_value;
                    if (saved_count > 0) {
                        World.entities[found][4] = saved_def;
                        World.entities[found][6] = saved_count;
                    }
                }
                if (saved_count == 0) {
                    short next = (short) (World.entities[walk][1] & 0xFFFF);
                    if (prev == -1) {
                        container_contents[base] = container_contents[base] & 0xFFFF0000;
                        container_contents[base] = container_contents[base] | next & 0xFFFF;
                    } else {
                        World.entities[prev][1] = World.entities[prev][1] & 0xFFFF0000;
                        World.entities[prev][1] = World.entities[prev][1] | next & 0xFFFF;
                    }
                    int count = (short) ((container_contents[base] & 0xFFFF0000) >> 16) - 1;
                    container_contents[base] = container_contents[base] & 0xFFFF;
                    container_contents[base] =
                            container_contents[base] | (short) count << 16 & 0xFFFF0000;
                    if (count == 0 && player_state[11] == -1) {
                        World.entities[interaction_target_id][8] = 0;
                    }
                }
                GameShell.build_dialogue_menu(21);
            }
        } else if (buy) {
            add_gold(0);
        }
        return buy || (short) ((container_contents[base] & 0xFFFF0000) >> 16) > 0;
    }

    /** {@code c.d:(II)V} — {@code use_inventory_item}. */
    public static void use_inventory_item(int category, int slot) {
        switch (category) {
            case 0:
                if (player_state[42] == slot) {
                    apply_equip_effect(category, player_state[42], false);
                    player_state[42] = -1;
                } else if (can_equip(category, slot, true)) {
                    if (player_state[42] != -1) {
                        apply_equip_effect(category, player_state[42], false);
                        player_state[42] = -1;
                    }
                    player_state[42] = slot;
                    player_state[45] = -1;
                    apply_equip_effect(category, player_state[42], true);
                }
                GameShell.request_sound(12);
                break;
            case 1:
                if (player_state[41] == slot) {
                    apply_equip_effect(category, player_state[41], false);
                    player_state[41] = -1;
                } else if (can_equip(category, slot, true)) {
                    if (player_state[41] != -1) {
                        apply_equip_effect(category, player_state[41], false);
                        player_state[41] = -1;
                    }
                    player_state[41] = slot;
                    apply_equip_effect(category, player_state[41], true);
                }
                GameShell.request_sound(11);
                break;
            case 2:
                apply_consumable_effect(inventory[category][slot]);
                if (inventory[category][slot][6] <= 1) {
                    int packed = (((short) category) & 0xFFFF)
                            | ((((short) slot) << 16) & 0xFFFF0000);
                    for (int quick = 0; quick < 8; quick++) {
                        if (packed == player_state[31 + quick]) {
                            player_state[39] = player_state[39] & ((1 << quick) ^ -1);
                            int binding = 31 + quick;
                            player_state[binding] = player_state[binding] & 0xFFFF;
                            int binding2 = 31 + quick;
                            player_state[binding2] = player_state[binding2]
                                    | ((((short) inventory[category][slot][4]) << 16)
                                            & 0xFFFF0000);
                        }
                    }
                    inventory[category][slot][4] = -1;
                } else {
                    inventory[category][slot][6] = inventory[category][slot][6] - 1;
                }
                break;
            case 3:
                int spellKind = def_h[inventory[category][slot][4]][10];
                if (spellKind == 1) {
                    if (player_state[44] != -1) {
                        apply_equip_effect(category, player_state[44], false);
                    }
                    if (player_state[44] != slot) {
                        player_state[44] = slot;
                        apply_equip_effect(category, player_state[44], true);
                    } else {
                        player_state[44] = -1;
                    }
                } else if (spellKind == 0) {
                    int packedSpells = player_state[43];
                    if (((short) (packedSpells & 0xFFFF)) == slot) {
                        apply_equip_effect(
                                category, (int) ((short) (packedSpells & 0xFFFF)), false);
                        player_state[43] = player_state[43] & 0xFFFF0000;
                        player_state[43] = player_state[43] | 0xFFFF;
                    } else if (((short) ((packedSpells & 0xFFFF0000) >> 16)) == slot) {
                        apply_equip_effect(
                                category,
                                (int) ((short) ((packedSpells & 0xFFFF0000) >> 16)),
                                false);
                        player_state[43] = player_state[43] & 0xFFFF;
                        player_state[43] = player_state[43] | 0xFFFF0000;
                    } else if (((short) (packedSpells & 0xFFFF)) == -1) {
                        player_state[43] = player_state[43] & 0xFFFF0000;
                        player_state[43] = player_state[43] | (((short) slot) & 0xFFFF);
                        apply_equip_effect(
                                category, (int) ((short) (player_state[43] & 0xFFFF)), true);
                    } else if (((short) ((packedSpells & 0xFFFF0000) >> 16)) == -1) {
                        player_state[43] = player_state[43] & 0xFFFF;
                        player_state[43] = player_state[43]
                                | ((((short) slot) << 16) & 0xFFFF0000);
                        apply_equip_effect(
                                category,
                                (int) ((short) ((player_state[43] & 0xFFFF0000) >> 16)),
                                true);
                    }
                }
                break;
            case 4:
                if (player_state[42] != -1) {
                    apply_equip_effect(0, player_state[42], false);
                    player_state[42] = -1;
                }
                if (player_state[45] != slot) {
                    player_state[45] = slot;
                } else {
                    player_state[45] = -1;
                }
                break;
            default:
                break;
        }
        boolean weaponDropped = false;
        boolean offhandDropped = false;
        while (true) {
            if (player_state[42] != -1 && !can_equip(0, player_state[42], false)) {
                apply_equip_effect(0, player_state[42], false);
                player_state[42] = -1;
                weaponDropped = true;
            } else if (player_state[41] != -1 && !can_equip(1, player_state[41], false)) {
                apply_equip_effect(0, player_state[41], false);
                player_state[41] = -1;
                offhandDropped = true;
            } else {
                break;
            }
        }
        if (weaponDropped || offhandDropped) {
            String body = weaponDropped ? "" + GameShell.localized_text(88) + "\n" : "";
            if (offhandDropped) {
                body = body + GameShell.localized_text(87);
            }
            show_message_box(body, GameShell.localized_text(230), 101, 106);
        }
    }

    /**
     * {@code c.a:(Ljava/lang/String;Ljava/lang/String;IIIII)V} —
     * {@code show_quantity_box}: open the value/quantity spinner prompt and locate its
     * price/count placeholder rows.
     */
    public static void show_quantity_box(
            String body, String header, int key1, int key2, int min, int max, int value) {
        show_message_box(body, header, key1, key2);
        pause_key_armed = true;
        spinner_min = min;
        spinner_max = max;
        spinner_value = spinner_min;
        spinner_input_buffer = "";
        spinner_base_value = value;
        for (int i = 0; i < message_box_body.length; ++i) {
            if (message_box_body[i].indexOf("@1") >= 0) {
                spinner_price_line = i;
                continue;
            }
            if (message_box_body[i].indexOf("@x") < 0) continue;
            spinner_count_line = i;
        }
    }

    /**
     * {@code c.z:()V} — {@code alloc_core_arrays}: the New-Game character reset (the
     * first half of {@code menu_action} case 1). Reallocate the player record
     * ({@code new int[55]}), the six-category inventory ({@code new int[6][15][]}, the
     * per-category slot widths 9/9/7/8/6/6), the progress bitmask ({@code new int[23]}),
     * and the quest/journal table ({@code new int[19][4]}), then null the eight per-level
     * bitmask tables so the next map load reallocates them fresh.
     */
    public static void alloc_core_arrays() {
        player_state = new int[55];
        inventory = new int[6][15][];
        for (int i = 0; i < 15; i++) {
            inventory[0][i] = new int[9];
            inventory[1][i] = new int[9];
            inventory[2][i] = new int[7];
            inventory[3][i] = new int[8];
            inventory[4][i] = new int[6];
            inventory[5][i] = new int[6];
        }
        progress_mask_D = new int[23];
        quest_table = new int[19][4];
        level_bitmask_n = null;
        level_bitmask_o = null;
        enemies_killed_mask = null;
        level_bitmask_k = null;
        level_bitmask_t = null;
        level_bitmask_m = null;
        level_bitmask_j = null;
        level_bitmask_p = null;
    }

    /**
     * {@code c.a:(Z)I} — {@code menu_header_height}: the larger of the sprite
     * metric 1629 and the font-2 glyph height, plus a header band when framed,
     * plus 6.
     */
    public static int menu_header_height(boolean framed) {
        int h = sprite_meta[1629];
        byte glyph = (byte) ((font_metrics[2] >> 16) & 255);
        if (glyph > h) {
            h = glyph;
        }
        if (framed) {
            h += glyph + 6;
        }
        return h + 6;
    }

    /** {@code c.a:(IIIII)V} — {@code set_scroll_region}: store a region's content rect (cols 6..9). */
    public static void set_scroll_region(int region, int x, int y, int w, int h) {
        scroll_region_table[region * 11 + 6] = (short) x;
        scroll_region_table[region * 11 + 7] = (short) y;
        scroll_region_table[region * 11 + 8] = (short) w;
        scroll_region_table[region * 11 + 9] = (short) h;
    }

    /**
     * {@code c.c:(IIIIII)V} — {@code set_scroll_region_bounds}: store a region's
     * outer rect + style (cols 0..4), then mark it active.
     */
    public static void set_scroll_region_bounds(int region, int x, int y, int w, int h, int flags) {
        scroll_region_table[region * 11 + 0] = (short) x;
        scroll_region_table[region * 11 + 1] = (short) y;
        scroll_region_table[region * 11 + 2] = (short) w;
        scroll_region_table[region * 11 + 3] = (short) h;
        scroll_region_table[region * 11 + 4] = (short) flags;
        set_scroll_active(region, true);
    }

    /** {@code c.c:(IZ)V} — {@code set_scroll_active}: set a region's active flag (col 5). */
    public static void set_scroll_active(int region, boolean active) {
        scroll_region_table[region * 11 + 5] = (short) (active ? 1 : 0);
    }

    /** {@code c.b:(II)V} — {@code set_scroll_region_pad}: set a region's col-10 scroll-limit/pad. */
    public static void set_scroll_region_pad(int region, int pad) {
        scroll_region_table[region * 11 + 10] = (short) pad;
    }

    /**
     * {@code c.l:()V} — {@code init_new_game_player}: the second half of the New-Game
     * reset. Fill the player record with -1, then stamp the starting-character values
     * (position, HP/stat packs, base speed, facing, gold, level, the -1 equipment slots,
     * and the start map {@code player_state[11] = 13}), and clear the six-category
     * inventory. The duplicate {@code player_state[27] = 0} is the original's (kept).
     */
    public static void init_new_game_player() {
        for (int i = 0; i < player_state.length; i++) {
            player_state[i] = -1;
        }
        player_state[4] = 2048;
        player_state[5] = 2048;
        player_state[12] = 3276850;
        player_state[13] = 1310740;
        player_state[16] = 1024;
        player_state[30] = 2;
        player_state[14] = 1310740;
        player_state[15] = 983055;
        player_state[27] = 0;
        player_state[28] = 0;
        player_state[27] = 0;
        player_state[17] = 0;
        player_state[19] = 0;
        player_state[20] = 327685;
        player_state[21] = 327685;
        player_state[22] = 327685;
        player_state[23] = 327685;
        player_state[24] = 0;
        player_state[25] = 327685;
        player_state[26] = 327685;
        player_state[46] = 50;
        player_state[40] = 0;
        player_state[47] = 0;
        player_state[48] = 0;
        player_state[49] = 0;
        player_state[50] = 0;
        player_state[51] = 0;
        player_state[53] = 0;
        player_state[54] = 1310770;
        player_state[41] = -1;
        player_state[42] = -1;
        player_state[43] = -1;
        player_state[44] = -1;
        player_state[45] = -1;
        player_state[18] = 1;
        player_state[11] = 13;
        player_state[39] = 0;
        for (int n = 0; n < inventory.length; n++) {
            for (int i = 0; i < inventory[n].length; i++) {
                for (int j = 0; j < inventory[n][i].length; j++) {
                    inventory[n][i][j] = -1;
                }
            }
        }
    }

    /**
     * {@code c.h:(I)V} — {@code open_lockpick}: open the lockpick minigame on a
     * door — count the inventory lockpicks (the category-2 stacks whose
     * {@code def_r} col-6 is 20); none shows the 239 box; else latch the start
     * count, the pattern length (door col-8 byte 3) and pattern bits (door
     * col-9 HIGH | the door index high), reset the progress, raise the modal,
     * and build the caption. (Nee the placeholder interact_target_h.)
     */
    public static void open_lockpick(int entity_index) {
        lockpick_count = 0;
        for (int slot = 0; slot < inventory[2].length; ++slot) {
            int def = inventory[2][slot][4];
            if (def >= 0 && def_r[def][6] == 20) {
                lockpick_count += inventory[2][slot][6];
            }
        }
        if (lockpick_count <= 0) {
            show_message_box_localized(239, 230, 101, 106);
            return;
        }
        lockpick_start_count = lockpick_count;
        lockpick_pattern_len = (byte) (World.entities[entity_index][8] >> 24 & 0xFF);
        lockpick_pattern = (short) ((World.entities[entity_index][9] & 0xFFFF0000) >> 16) & 0xFFFF
                | (short) entity_index << 16 & 0xFFFF0000;
        lockpick_progress = 0;
        lockpick_open = true;
        lockpick_caption = " x " + lockpick_count;
    }

    /**
     * {@code c.c:()Z} — {@code lockpick_break_roll}: whether the current pick
     * BREAKS on a wrong step — threshold {@code 100 - (short)(w[25] & 0xFFFF)};
     * breaks when it is non-negative and {@code random_below(100)} is at most it.
     */
    public static boolean lockpick_break_roll() {
        int threshold = 100 - (short) (player_state[25] & 0xFFFF);
        return threshold >= 0 && GameShell.random_below(100) <= threshold;
    }

    /**
     * {@code c.M:()V} — {@code commit_lockpick_use}: consume the used picks —
     * {@code take_item} on the first category-2 def-class-20 stack.
     */
    public static void commit_lockpick_use() {
        int used = lockpick_start_count - lockpick_count;
        for (int slot = 0; slot < inventory[2].length; ++slot) {
            int def = inventory[2][slot][4];
            if (def >= 0 && def_r[def][6] == 20) {
                take_item((short) def & 0xFFFF | 0x20000, used);
                return;
            }
        }
    }

    // -----------------------------------------------------------------------
    // The sprite atlas + the frame-draw family (`c.a` overloads).
    // -----------------------------------------------------------------------

    /** {@code c.S:()V} — initialize the packed sprite atlas. */
    public static void init_sprite_atlas() {
        for (int sprite = 0; sprite < 273; ++sprite) {
            sprite_meta[sprite * 11 + 4] = -1;
        }
        sprite_regions = new short[273][];
        sprite_frames = new Image[273][];
        sprite_load_flags = new int[273];
        image_read_buffer = null;
        last_loaded_sprite = -1;
        try {
            System.gc();
            sprite_index_stream = new DataInputStream(
                    GameShell.instance.getClass().getResourceAsStream("/i"));
            image_read_buffer = new byte[sprite_index_stream.readShort()];
            short page_count = sprite_index_stream.readShort();
            for (int page = 0; page < page_count; ++page) {
                short page_id = sprite_index_stream.readShort();
                for (int sprite = 0; sprite < 273; ++sprite) {
                    if (page_id == sprite_meta[sprite * 11 + 3]) {
                        sprite_meta[sprite * 11 + 9] =
                                (short) (sprite_meta[sprite * 11 + 9] | 4);
                    }
                }
            }
        } catch (Exception exception) {
            image_read_buffer = new byte[32767];
        }
        for (int sprite = 0; sprite < 273; ++sprite) {
            if ((sprite_meta[sprite * 11 + 9] & 2) != 0) {
                short model = sprite_meta[sprite * 11 + 4];
                for (int frame = 0;
                        frame < (model == -1
                                ? 1
                                : 1 + sprite_variants[model][1].length
                                        / sprite_variants[model][0].length);
                        ++frame) {
                    mark_sprite_request(sprite, frame);
                }
            }
        }
        load_flagged_sprites(true, 0, 75);
        try {
            if (sprite_index_stream != null) {
                sprite_index_stream.close();
            }
        } catch (Exception exception) {
            // Ignore a close failure, as retail does.
        }
        sprite_index_stream = null;
        System.gc();
    }

    /** {@code c.a:[[Ljavax/microedition/lcdui/Image;} — per-sprite decoded page images. */
    public static Image[][] sprite_frames;

    /** {@code c.c:[[S} — per-sprite frame regions: 7 shorts per frame (id, src x/y, w/h, off x/y). */
    public static short[][] sprite_regions;

    /** {@code c.b:[S} — the sprite meta table: 11 shorts per sprite (page id at +3). */
    public static short[] sprite_meta;

    /** {@code c.b:[[[I} — scaled sprite-variant descriptors; empty in this 2D build. */
    public static int[][][] sprite_variants = new int[0][][];

    /** {@code c.g:[B} — shared packed-PNG decode buffer. */
    public static byte[] image_read_buffer;

    /** {@code c.E:I} — byte length currently staged in {@link #image_read_buffer}. */
    public static int image_read_len;

    /** {@code c.U:I} — sprite id whose packed PNG is currently staged. */
    public static int last_loaded_sprite = -1;

    /**
     * {@code c.c:[S} — {@code marquee_direction}: the vertical-marquee direction
     * cursor {@code draw_text_lines} stamps (0/1/2); read nowhere (a write-only
     * owner).
     */
    public static short[] marquee_direction = new short[15];

    /** {@code c.f:[B} — {@code loose_png_bytes}: the loose {@code /NNN.png} fallback bytes. */
    public static byte[] loose_png_bytes;

    /** {@code c.b:[B} — {@code loose_off_bytes}: the loose {@code /NNN.off} fallback bytes. */
    public static byte[] loose_off_bytes;

    /**
     * {@code c.G:()V} — {@code unload_transient_sprites}: zero the load-request
     * bitmask, evict the frame/region caches of every sprite without the meta
     * keep bit (bit 2 at short offset 9), and drop the loose-resource scratches.
     */
    public static void unload_transient_sprites() {
        for (int i = 0; i < sprite_load_flags.length; ++i) {
            sprite_load_flags[i] = 0;
        }
        for (int i = 0; i < sprite_frames.length; ++i) {
            if ((sprite_meta[(i * 11) + 9] & 2) != 0) {
                continue;
            }
            sprite_frames[i] = null;
            sprite_regions[i] = null;
        }
        loose_png_bytes = null;
        loose_off_bytes = null;
    }

    /** {@code c.q:I} — the camera X (world pixels). */
    public static int camera_x;

    /** {@code c.c:I} — the camera Y (world pixels). */
    public static int camera_y;

    /** {@code c.F:I} — the camera-follow target X (world pixels). */
    public static int camera_target_x;

    /** {@code c.f:I} — the camera-follow target Y (world pixels). */
    public static int camera_target_y;

    /** {@code c.a:(IIIILjavax/microedition/lcdui/Graphics;)V} — {@code draw_sprite_frame}: the identity blit. */
    public static void draw_sprite_frame(int x, int y, int sprite, int frame, Graphics graphics) {
        draw_sprite_frame_transformed(x, y, sprite, 0, frame, 0, graphics);
    }

    /**
     * {@code c.b:(IIIILjavax/microedition/lcdui/Graphics;)V} — the default
     * world-space sprite blit (zero scale slot and identity transform).
     */
    public static void draw_sprite_frame_world_default(
            int x, int y, int sprite, int frame, Graphics graphics) {
        draw_sprite_frame_world(x, y, sprite, 0, frame, 0, graphics);
    }

    /**
     * {@code c.b:(IIIIIILjavax/microedition/lcdui/Graphics;)V} —
     * {@code draw_sprite_frame_world}: world-space blit, translated by the camera.
     */
    public static void draw_sprite_frame_world(
            int x, int y, int sprite, int i4, int frame, int transform, Graphics graphics) {
        int screen_x = x - camera_x;
        int screen_y = y - camera_y;
        draw_sprite_frame_transformed(screen_x, screen_y, sprite, i4, frame, transform, graphics);
    }

    /**
     * {@code c.a:(IIIIIILjavax/microedition/lcdui/Graphics;)V} —
     * {@code draw_sprite_frame_transformed}: the transform entry (no shear).
     */
    public static void draw_sprite_frame_transformed(
            int x, int y, int sprite, int i4, int frame, int transform, Graphics graphics) {
        draw_sprite_frame_impl(x, y, sprite, i4, frame, transform, 0, 0, graphics);
    }

    /**
     * {@code c.a:(IIIIIIILjavax/microedition/lcdui/Graphics;)V} — the SHEARED
     * entry (behavioral name, low): frame index scaled by 4, identity transform,
     * the direction vector as the shear.
     */
    public static void draw_sprite_frame_sheared(
            int x, int y, int sprite, int i4, int frame, int shear_x, int shear_y, Graphics graphics) {
        draw_sprite_frame_impl(x, y, sprite, i4, frame << 2, 0, shear_x, shear_y, graphics);
    }

    /**
     * {@code c.a:(IIIIIIIILjavax/microedition/lcdui/Graphics;)V} —
     * {@code draw_sprite_frame_impl}: the private draw. The guard ladder runs in
     * exact bytecode order (the {@code sprite_meta} page read happens BEFORE the
     * sprite bounds check — an out-of-range id is an uncaught AIOOBE, G-13).
     * Blits by clipping to the frame's destination rectangle and drawing the
     * whole atlas so only the frame's source shows, per the Nokia manipulation:
     * transform 2 takes the mirrored-destination block; 0/1/3 keep the common
     * destination with mirror manipulations; 4-7 transpose (the w/h swap); an
     * out-of-range transform falls through the switch with zero offsets and
     * manipulation 0 and STILL DRAWS (G-14). A non-zero shear vector selects a
     * facing-rotated frame and paints per-line 1px strips.
     */
    private static void draw_sprite_frame_impl(
            int x,
            int y,
            int sprite,
            int i4,
            int frame,
            int transform,
            int shear_x,
            int shear_y,
            Graphics graphics) {
        int stride = frame * 7;
        if (sprite_regions == null) {
            return;
        }
        if (sprite_meta == null) {
            return;
        }
        if (sprite_meta[sprite * 11 + 3] == -1) {
            return;
        }
        if (sprite < 0 || sprite >= sprite_regions.length) {
            return;
        }
        if (sprite_regions[sprite] == null) {
            return;
        }
        if (stride < 0 || stride >= sprite_regions[sprite].length) {
            return;
        }
        if (sprite_frames[sprite][0] == null) {
            return;
        }
        if (shear_x == 0 && shear_y == 0) {
            switch (transform) {
                case 2: {
                    DirectGraphics direct = graphics instanceof DirectGraphics
                            ? (DirectGraphics) graphics
                            : DirectUtils.getDirectGraphics(graphics);
                    int src_x = sprite_regions[sprite][stride + 1];
                    int src_y = sprite_regions[sprite][stride + 2];
                    int clip_x = graphics.getClipX();
                    int clip_y = graphics.getClipY();
                    int clip_w = graphics.getClipWidth();
                    int clip_h = graphics.getClipHeight();
                    int manip = 0;
                    int off_u = 0;
                    int off_v = 0;
                    int dest_x = x - sprite_regions[sprite][stride + 3]
                            - sprite_regions[sprite][stride + 5];
                    int dest_y = y + sprite_regions[sprite][stride + 6];
                    int img_w = sprite_frames[sprite][0].getWidth();
                    int img_h = sprite_frames[sprite][0].getHeight();
                    short w = sprite_regions[sprite][stride + 3];
                    short h = sprite_regions[sprite][stride + 4];
                    switch (transform) {
                        case 0: {
                            off_u = -src_x;
                            off_v = -src_y;
                            break;
                        }
                        case 5: {
                            off_u = -(img_h - src_y - h);
                            off_v = -src_x;
                            short t = w;
                            w = h;
                            h = t;
                            manip = 270;
                            break;
                        }
                        case 3: {
                            off_u = -(img_w - src_x - w);
                            off_v = -(img_h - src_y - h);
                            manip = 180;
                            break;
                        }
                        case 6: {
                            off_u = -src_y;
                            off_v = -(img_w - src_x - w);
                            short t = w;
                            w = h;
                            h = t;
                            manip = 90;
                            break;
                        }
                        case 2: {
                            off_u = -(img_w - src_x - w);
                            off_v = -src_y;
                            manip = 8192;
                            break;
                        }
                        case 7: {
                            off_u = -(img_h - src_y - h);
                            off_v = -(img_w - src_x - w);
                            short t = w;
                            w = h;
                            h = t;
                            manip = 16654;
                            break;
                        }
                        case 1: {
                            off_u = -src_x;
                            off_v = -(img_h - src_y - h);
                            manip = 8372;
                            break;
                        }
                        case 4: {
                            off_u = -src_y;
                            off_v = -src_x;
                            short t = w;
                            w = h;
                            h = t;
                            manip = 16474;
                        }
                    }
                    graphics.clipRect(dest_x, dest_y, w, h);
                    direct.drawImage(
                            sprite_frames[sprite][0],
                            x - sprite_regions[sprite][stride + 3]
                                    - sprite_regions[sprite][stride + 5]
                                    + off_u,
                            y + sprite_regions[sprite][stride + 6] + off_v,
                            20,
                            manip);
                    graphics.setClip(clip_x, clip_y, clip_w, clip_h);
                    return;
                }
            }
            DirectGraphics direct = graphics instanceof DirectGraphics
                    ? (DirectGraphics) graphics
                    : DirectUtils.getDirectGraphics(graphics);
            int src_x = sprite_regions[sprite][stride + 1];
            int src_y = sprite_regions[sprite][stride + 2];
            int clip_x = graphics.getClipX();
            int clip_y = graphics.getClipY();
            int clip_w = graphics.getClipWidth();
            int clip_h = graphics.getClipHeight();
            int manip = 0;
            int off_u = 0;
            int off_v = 0;
            int dest_x = x + sprite_regions[sprite][stride + 5];
            int dest_y = y + sprite_regions[sprite][stride + 6];
            int img_w = sprite_frames[sprite][0].getWidth();
            int img_h = sprite_frames[sprite][0].getHeight();
            short w = sprite_regions[sprite][stride + 3];
            short h = sprite_regions[sprite][stride + 4];
            switch (transform) {
                case 0: {
                    off_u = -src_x;
                    off_v = -src_y;
                    break;
                }
                case 5: {
                    off_u = -(img_h - src_y - h);
                    off_v = -src_x;
                    short t = w;
                    w = h;
                    h = t;
                    manip = 270;
                    break;
                }
                case 3: {
                    off_u = -(img_w - src_x - w);
                    off_v = -(img_h - src_y - h);
                    manip = 180;
                    break;
                }
                case 6: {
                    off_u = -src_y;
                    off_v = -(img_w - src_x - w);
                    short t = w;
                    w = h;
                    h = t;
                    manip = 90;
                    break;
                }
                case 2: {
                    off_u = -(img_w - src_x - w);
                    off_v = -src_y;
                    manip = 8192;
                    break;
                }
                case 7: {
                    off_u = -(img_h - src_y - h);
                    off_v = -(img_w - src_x - w);
                    short t = w;
                    w = h;
                    h = t;
                    manip = 16654;
                    break;
                }
                case 1: {
                    off_u = -src_x;
                    off_v = -(img_h - src_y - h);
                    manip = 8372;
                    break;
                }
                case 4: {
                    off_u = -src_y;
                    off_v = -src_x;
                    short t = w;
                    w = h;
                    h = t;
                    manip = 16474;
                }
            }
            graphics.clipRect(dest_x, dest_y, w, h);
            direct.drawImage(
                    sprite_frames[sprite][0],
                    x + sprite_regions[sprite][stride + 5] + off_u,
                    y + sprite_regions[sprite][stride + 6] + off_v,
                    20,
                    manip);
            graphics.setClip(clip_x, clip_y, clip_w, clip_h);
            return;
        }
        int frame_w = sprite_regions[sprite][stride + 3];
        int frame_h = sprite_regions[sprite][stride + 4];
        if ((stride += facing(shear_x, shear_y) * 7) < 0
                || stride >= sprite_regions[sprite].length) {
            return;
        }
        if (iabs(shear_x) > iabs(shear_y)) {
            int span = frame_w * shear_y / shear_x;
            for (int i = 0; i < frame_w; ++i) {
                int drift = i * shear_y / shear_x - (span >> 1);
                DirectGraphics direct = graphics instanceof DirectGraphics
                        ? (DirectGraphics) graphics
                        : DirectUtils.getDirectGraphics(graphics);
                int col_x = sprite_regions[sprite][stride + 1] + i;
                short col_y = sprite_regions[sprite][stride + 2];
                int clip_x = graphics.getClipX();
                int clip_y = graphics.getClipY();
                int clip_w = graphics.getClipWidth();
                int clip_h = graphics.getClipHeight();
                int off_u = 0;
                int off_v = 0;
                int dest_x = x + i - (frame_w >> 1);
                int dest_y = y + drift - (frame_h >> 1);
                sprite_frames[sprite][0].getWidth();
                sprite_frames[sprite][0].getHeight();
                short strip_h = sprite_regions[sprite][stride + 4];
                off_u = -col_x;
                off_v = -col_y;
                graphics.clipRect(dest_x, dest_y, 1, strip_h);
                direct.drawImage(
                        sprite_frames[sprite][0],
                        x + i - (frame_w >> 1) + off_u,
                        y + drift - (frame_h >> 1) + off_v,
                        20,
                        0);
                graphics.setClip(clip_x, clip_y, clip_w, clip_h);
            }
        } else {
            int span = frame_h * shear_x / shear_y;
            for (int i = 0; i < frame_h; ++i) {
                int drift = i * shear_x / shear_y - (span >> 1);
                DirectGraphics direct = graphics instanceof DirectGraphics
                        ? (DirectGraphics) graphics
                        : DirectUtils.getDirectGraphics(graphics);
                short row_x = sprite_regions[sprite][stride + 1];
                int row_y = sprite_regions[sprite][stride + 2] + i;
                int clip_x = graphics.getClipX();
                int clip_y = graphics.getClipY();
                int clip_w = graphics.getClipWidth();
                int clip_h = graphics.getClipHeight();
                int off_u = 0;
                int off_v = 0;
                int dest_x = x + drift - (frame_w >> 1);
                int dest_y = y + i - (frame_h >> 1);
                sprite_frames[sprite][0].getWidth();
                sprite_frames[sprite][0].getHeight();
                short strip_w = sprite_regions[sprite][stride + 3];
                off_u = -row_x;
                off_v = -row_y;
                graphics.clipRect(dest_x, dest_y, strip_w, 1);
                direct.drawImage(
                        sprite_frames[sprite][0],
                        x + drift - (frame_w >> 1) + off_u,
                        y + i - (frame_h >> 1) + off_v,
                        20,
                        0);
                graphics.setClip(clip_x, clip_y, clip_w, clip_h);
            }
        }
    }

    /** {@code c.a:(I)I} — {@code iabs}: {@code n > 0 ? n : -n}. */
    public static int iabs(int n) {
        return n > 0 ? n : -n;
    }

    /**
     * {@code c.b:(II)I} — {@code facing}: the four-way facing for a move delta —
     * the dominant axis picks 1 east / 3 west, else 0 north / 2 south.
     */
    public static int facing(int dx, int dy) {
        if (iabs(dx) >= iabs(dy)) {
            if (dx < 0) {
                return 3;
            }
            return 1;
        }
        if (dy < 0) {
            return 0;
        }
        return 2;
    }

    // -----------------------------------------------------------------------
    // Text drawing, the elevated-tile painter, and the staged sprite load.
    // -----------------------------------------------------------------------

    /** {@code c.f:[I} — per-font packed metrics (pen dx/dy in bytes 0/1, line height in byte 2). */
    public static int[] font_metrics;

    /** {@code c.a:[Ljavax/microedition/lcdui/Font;} — the device font per slot. */
    public static javax.microedition.lcdui.Font[] fonts;

    /** {@code c.a:Ljava/lang/Thread;} — {@code loop_thread}: the frame-loop thread (D6 in Rust). */
    public static Thread loop_thread;

    /** {@code c.F:[I} — the color palette read from the {@code /c} pack. */
    public static int[] color_palette;

    /** {@code c.am:I} — the current screen's header/banner sprite id. */
    public static int screen_header_sprite;

    /** {@code c.g:Ljava/lang/String;} — the boot/about splash text, word-wrapped
     * into scroll region 3 by the pause overlay. */
    public static String boot_about_text;

    /** {@code c.e:Ljava/lang/String;} — the localized version line painted over the boot progress bar. */
    public static String boot_version_text;

    /**
     * {@code c.n:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * paint_pause_overlay}: the full-screen pause/about wash — clip to the whole
     * screen, fill it with palette colour 3, set the ink to palette colour 0, then
     * activate scroll region 3 over the whole screen (flags 44) and draw the about
     * text centred + word-wrapped there in font 1. (The bytecode also stores a dead
     * {@code null} into an unused local; it has no effect and is elided.)
     */
    public static void paint_pause_overlay(Graphics graphics) {
        graphics.setClip(0, 0, screen_width, screen_height);
        graphics.setColor(color_palette[3]);
        graphics.fillRect(0, 0, screen_width, screen_height);
        graphics.setColor(color_palette[0]);
        set_scroll_region_bounds(3, 0, 0, screen_width, screen_height, 44);
        draw_text_line(boot_about_text, 3, 1, graphics);
    }

    /**
     * {@code c.a:(Ljavax/microedition/lcdui/Graphics;ZZZI)V} —
     * {@code paint_screen_chrome}: the shared framed-screen chrome, including the
     * character header's health bar, the gold/title/scroll panels, and the inventory
     * character-slot rectangle + mana bar.
     */
    public static void paint_screen_chrome(
            Graphics graphics,
            boolean show_gold,
            boolean scrollable,
            boolean mirror_border,
            int header_sprite) {
        graphics.setClip(0, 0, screen_width, screen_height);
        int rail_y = screen_height;
        graphics.setColor(color_palette[3]);
        graphics.fillRect(0, 0, screen_width, screen_height);
        draw_sprite_frame(0, rail_y, 146, 0, graphics);
        draw_sprite_frame_transformed(screen_width, rail_y, 146, 0, 0, 2, graphics);
        rail_y -= sprite_meta[1607];
        draw_sprite_frame(0, rail_y, 138, 0, graphics);
        int panel_x = sprite_meta[1518];
        draw_sprite_frame(panel_x, rail_y, header_sprite, 0, graphics);
        if (header_sprite == 126) {
            paint_health_bar(graphics);
        }
        panel_x += sprite_meta[1386];
        rail_y -= sprite_meta[1387];
        graphics.setColor(color_palette[8]);
        graphics.fillRect(panel_x, rail_y, screen_width - panel_x, screen_height - rail_y);
        graphics.setColor(color_palette[5]);
        graphics.drawLine(panel_x, rail_y, screen_width, rail_y);
        graphics.setColor(color_palette[6]);
        graphics.drawLine(panel_x, rail_y + 1, screen_width - 1, rail_y + 1);
        graphics.drawLine(screen_width - 1, rail_y + 1, screen_width - 1, screen_height - 1);
        graphics.setColor(color_palette[7]);
        graphics.drawLine(panel_x, screen_height - 1, screen_width - 2, screen_height - 1);
        graphics.drawLine(screen_width - 2, rail_y + 2, screen_width - 2, screen_height - 1);
        if (mirror_border) {
            draw_sprite_frame_transformed(
                    screen_width, screen_height, 146, 0, 0, 2, graphics);
        }
        int frame_bottom = screen_height - (sprite_meta[1607] + sprite_meta[1387]);
        graphics.setColor(color_palette[5]);
        graphics.drawRect(0, 0, screen_width - 2, frame_bottom - 2);
        graphics.setColor(color_palette[6]);
        graphics.drawRect(1, 1, screen_width - 2, frame_bottom - 2);
        int corner_w = sprite_meta[1617] / sprite_meta[1622];
        int corner_h = sprite_meta[1618] / sprite_meta[1623];
        draw_sprite_frame(0, 0, 147, 0, graphics);
        draw_sprite_frame(screen_width - corner_w, 0, 147, 1, graphics);
        draw_sprite_frame(0, frame_bottom - corner_h, 147, 2, graphics);
        draw_sprite_frame(screen_width - corner_w, frame_bottom - corner_h, 147, 3, graphics);
        int content_x = corner_w >> 1;
        int content_y = show_gold ? menu_header_height(false) : corner_h;
        int content_w = screen_width - 2 * content_x;
        int content_h = screen_height
                - (sprite_meta[1607] + sprite_meta[1387] + corner_h + content_y);
        if (!scrollable) {
            content_h -= 4;
        }
        graphics.setColor(color_palette[8]);
        graphics.fillRect(content_x, content_y, content_w, content_h);
        if (scrollable) {
            graphics.setColor(color_palette[3]);
            graphics.fillRect(
                    GameShell.menu_layout_x,
                    GameShell.menu_layout_y,
                    GameShell.menu_layout_w - 1,
                    GameShell.menu_layout_h);
        }
        graphics.setColor(color_palette[6]);
        graphics.drawRect(content_x, content_y, content_w, content_h);
        graphics.drawRect(content_x + 1, content_y + 1, content_w - 1, content_h - 1);
        graphics.setColor(color_palette[5]);
        graphics.drawRect(content_x, content_y, content_w - 1, content_h - 1);
        if (scrollable) {
            graphics.drawRect(
                    GameShell.menu_layout_x,
                    GameShell.menu_layout_y,
                    GameShell.menu_layout_w - 1,
                    GameShell.menu_layout_h);
        }
        javax.microedition.lcdui.Font font = fonts[2];
        byte line_h = (byte) (font_metrics[2] >> 16 & 0xFF);
        if (show_gold) {
            graphics.setFont(font);
            String gold = "" + player_state[46];
            int gold_x = ((screen_width - font.stringWidth(gold)) >> 1) - 4 - sprite_meta[1628];
            short icon_h = sprite_meta[1629];
            int icon_y = 4;
            int text_y = 3;
            if (icon_h > line_h) {
                text_y = 3 + ((icon_h - line_h) >> 1);
            } else {
                icon_y = 4 + ((line_h - icon_h) >> 1);
            }
            draw_sprite_frame(gold_x, icon_y, 148, 0, graphics);
            graphics.drawString(
                    gold,
                    gold_x + sprite_meta[1628] + 4 + (byte) (font_metrics[2] & 0xFF),
                    text_y + (byte) (font_metrics[2] >> 8 & 0xFF),
                    20);
        }
        int arrow_half_w = sprite_meta[1639] / sprite_meta[1644];
        short tab_w = sprite_meta[1640];
        int tab_y = ((GameShell.menu_layout_y - content_y - arrow_half_w) >> 1) + 1;
        if (scrollable) {
            int scrolled = GameShell.menu_scroll_baseline - GameShell.menu_layout_y;
            if (scrolled < 0) {
                draw_sprite_frame(
                        (screen_width >> 1) - arrow_half_w,
                        GameShell.menu_layout_y + GameShell.menu_layout_h + 2,
                        149,
                        0,
                        graphics);
            }
            if (scrolled > GameShell.menu_layout_h - GameShell.menu_total_height) {
                draw_sprite_frame(
                        screen_width >> 1,
                        GameShell.menu_layout_y + GameShell.menu_layout_h + 2,
                        149,
                        1,
                        graphics);
            }
            if (GameShell.screen_tabs_visible) {
                draw_sprite_frame(GameShell.menu_layout_x, content_y + tab_y, 160, 1, graphics);
                draw_sprite_frame(
                        GameShell.menu_layout_x + GameShell.menu_layout_w - tab_w,
                        content_y + tab_y,
                        160,
                        0,
                        graphics);
            }
            int region_x = GameShell.screen_tabs_visible
                    ? GameShell.menu_layout_x + arrow_half_w + 2
                    : GameShell.menu_layout_x + 2;
            set_scroll_region_bounds(
                    2, region_x, content_y + 1, screen_width - 2 * region_x, line_h + 6, 540);
            draw_text_line(GameShell.info_title, 2, 2, graphics);
        }
        if (header_sprite == 126
                && GameShell.hud_overlay_active
                && !in_conversation
                && (GameShell.current_menu_id == 19 || GameShell.current_menu_id == 20)) {
            graphics.setClip(0, 0, screen_width, screen_height);
            graphics.setColor(color_palette[5]);
            graphics.drawRect(
                    screen_width - sprite_regions[138][3] - sprite_regions[126][3] + 2 + 30 - 2,
                    screen_height - sprite_regions[146][4] - sprite_regions[139][4] + 2 - 1,
                    7,
                    34);
            paint_mana_bar(graphics, 30);
        }
    }

    /**
     * {@code c.b:(Ljavax/microedition/lcdui/Graphics;I)V} —
     * {@code paint_status_bars}: the two HUD frame panels, weapon icon, health, and mana.
     */
    public static void paint_status_bars(Graphics graphics, int arg) {
        int x;
        int y;
        boolean left = arg == 0 || arg == 1;
        boolean right = arg == 0 || arg == 2;
        graphics.setClip(0, 0, screen_width, screen_height);
        if (left) {
            x = 0;
            y = screen_height;
            draw_sprite_frame(0, y, 146, 0, graphics);
            draw_sprite_frame(0, y -= sprite_meta[1607], 138, 0, graphics);
            x = 0 + sprite_meta[1518];
            draw_sprite_frame(x, y, 126, 0, graphics);
            paint_health_bar(graphics);
        }
        draw_sprite_frame_transformed(screen_width, screen_height, 146, 0, 0, 2, graphics);
        if (right) {
            x = screen_width;
            y = screen_height - sprite_meta[1607];
            draw_sprite_frame_transformed(x, y, 138, 0, 0, 2, graphics);
            x -= sprite_meta[1518];
            int icon = 0;
            int weapon_kind = weapon_class(equipped_weapon());
            switch (weapon_kind) {
                case 0:
                case 1:
                    icon = 140;
                    break;
                case 2:
                    if ((short) (player_state[53] & 0xFFFF) == 0) {
                        icon = 143;
                        break;
                    }
                    if ((short) (player_state[53] & 0xFFFF) <= 10) {
                        icon = 142;
                        break;
                    }
                    icon = 141;
                    break;
                case 3:
                    if ((short) ((player_state[53] & 0xFFFF0000) >> 16) == 0) {
                        icon = 143;
                        break;
                    }
                    if ((short) ((player_state[53] & 0xFFFF0000) >> 16) <= 10) {
                        icon = 142;
                        break;
                    }
                    icon = 141;
                    break;
                default:
                    icon = 139;
            }
            if (player_state[45] != -1) {
                int[] descriptor = entity_descriptor(inventory[4][player_state[45]]);
                icon = descriptor[8] == 0 ? 145 : 144;
            }
            draw_sprite_frame(x, y, icon, 0, graphics);
            paint_mana_bar(graphics, 0);
        }
    }

    /** {@code c.f:[S} — the scroll-region table: 11 shorts per region (rect, flags, content box, pad). */
    public static short[] scroll_region_table = new short[165];

    /** {@code c.j:[I} — per-sprite load-request flags (bit 0 = requested; bits 1-15 = frames). */
    public static int[] sprite_load_flags;

    /** {@code c.a:Ljava/io/DataInputStream;} — the open {@code /i} sprite index, null when closed. */
    public static DataInputStream sprite_index_stream;

    /**
     * {@code c.a:(Ljava/lang/String;IIIILjavax/microedition/lcdui/Graphics;)V} —
     * {@code draw_string_clipped}. Draw one line at {@code (x, y)} in region
     * {@code region} with font {@code font}: apply the font's packed pen offset,
     * clip to the region rectangle (contracted against the content box when the
     * wrap flag 256 is set), then draw — plain, drop-shadowed (512), or fully
     * outlined (128).
     */
    public static void draw_string_clipped(
            String text, int x, int y, int region, int font, Graphics graphics) {
        int saved_color;
        boolean drop_shadow;
        x += (byte) (font_metrics[font] & 0xFF);
        y += (byte) (font_metrics[font] >> 8 & 0xFF);
        short flags = scroll_region_table[region * 11 + 4];
        int clip_x = scroll_region_table[region * 11 + 0];
        short clip_y = scroll_region_table[region * 11 + 1];
        int clip_w = scroll_region_table[region * 11 + 2];
        int clip_h = scroll_region_table[region * 11 + 3];
        boolean wrap = (flags & 0x100) == 256;
        boolean outline = (flags & 0x80) == 128;
        boolean shadow = drop_shadow = (flags & 0x200) == 512;
        if (wrap) {
            saved_color = scroll_region_table[region * 11 + 6];
            short content_y = scroll_region_table[region * 11 + 7];
            int content_right = saved_color + scroll_region_table[region * 11 + 8];
            int content_bottom = content_y + scroll_region_table[region * 11 + 9];
            int clip_right = clip_x + clip_w;
            int clip_bottom = clip_y + clip_h;
            if (clip_x < saved_color) {
                clip_x = saved_color;
            }
            if (clip_y < content_y) {
                clip_y = content_y;
            }
            if (clip_right > content_right) {
                clip_w = content_right - clip_x;
            }
            if (clip_bottom > content_bottom) {
                clip_h = content_bottom - clip_y;
            }
        }
        if (clip_w <= 0 || clip_h <= 0) {
            return;
        }
        graphics.setClip(clip_x, clip_y, clip_w, clip_h);
        if (outline) {
            saved_color = graphics.getColor();
            graphics.setColor(3);
            graphics.drawString(text, x + 2, y + 1, 20);
            graphics.drawString(text, x + 2, y, 20);
            graphics.drawString(text, x + 2, y - 1, 20);
            graphics.drawString(text, x + 1, y + 1, 20);
            graphics.drawString(text, x + 1, y - 1, 20);
            graphics.drawString(text, x, y + 1, 20);
            graphics.drawString(text, x, y, 20);
            graphics.drawString(text, x, y - 1, 20);
            graphics.setColor(saved_color);
            graphics.drawString(text, x + 1, y, 20);
            return;
        }
        if (shadow) {
            saved_color = graphics.getColor();
            graphics.setColor(3);
            graphics.drawString(text, x + 2, y + 1, 20);
            graphics.setColor(saved_color);
            graphics.drawString(text, x + 1, y, 20);
            return;
        }
        graphics.drawString(text, x + 1, y, 20);
    }

    /**
     * {@code c.a:(IIILjavax/microedition/lcdui/Graphics;)V} — {@code render_tile}.
     * Draw one raised tile cell of layer {@code layer} (0 = low word / 1 = high
     * word of the level origin) at grid {@code (col, row)}, camera-offset,
     * straight to the screen, in the cell's 4-bit orientation. The orientation
     * switch has NO returning default: nibbles 8..15 draw the page corner
     * (G-14); the page is checked before any coordinate math (G-13 family).
     */
    public static void render_tile(int col, int row, int layer, Graphics graphics) {
        short page_sprite;
        switch (layer) {
            case 0: {
                page_sprite = (short) (World.level_origin_id & 0xFFFF);
                break;
            }
            case 1: {
                page_sprite = (short) ((World.level_origin_id & 0xFFFF0000) >> 16);
                break;
            }
            default: {
                return;
            }
        }
        int page_col = 0;
        if (sprite_meta[page_sprite * 11 + 4] == 5) {
            page_col = World.animated_page_column_b;
        }
        if (sprite_frames[page_sprite][page_col] == null) {
            return;
        }
        int dest_x = col * World.tile_cell_width - camera_x;
        int dest_y = row * World.tile_cell_height - camera_y;
        byte cell = (byte) (World.tile_map[row][col] >> (layer << 4) & 0xFF);
        byte orient = (byte) (World.tile_map[row][col] >> 8 + (layer << 4) & 0xF);
        if (cell >= 0) {
            short atlas_cols = sprite_meta[page_sprite * 11 + 5];
            short atlas_rows = sprite_meta[page_sprite * 11 + 6];
            int src_x = cell % atlas_cols * World.tile_cell_width;
            int src_y = cell / atlas_cols % atlas_rows * World.tile_cell_height;
            DirectGraphics direct = graphics instanceof DirectGraphics
                    ? (DirectGraphics) graphics
                    : DirectUtils.getDirectGraphics(graphics);
            int u = src_x;
            int v = src_y;
            int clip_x = graphics.getClipX();
            int clip_y = graphics.getClipY();
            int clip_w = graphics.getClipWidth();
            int clip_h = graphics.getClipHeight();
            int manip = 0;
            int off_u = 0;
            int off_v = 0;
            int dx = dest_x;
            int dy = dest_y;
            int img_w = sprite_frames[page_sprite][page_col].getWidth();
            int img_h = sprite_frames[page_sprite][page_col].getHeight();
            int tw = World.tile_cell_width;
            int th = World.tile_cell_height;
            switch (orient) {
                case 0: {
                    off_u = -u;
                    off_v = -v;
                    break;
                }
                case 5: {
                    off_u = -(img_h - v - th);
                    off_v = -u;
                    int t = tw;
                    tw = th;
                    th = t;
                    manip = 270;
                    break;
                }
                case 3: {
                    off_u = -(img_w - u - tw);
                    off_v = -(img_h - v - th);
                    manip = 180;
                    break;
                }
                case 6: {
                    off_u = -v;
                    off_v = -(img_w - u - tw);
                    int t = tw;
                    tw = th;
                    th = t;
                    manip = 90;
                    break;
                }
                case 2: {
                    off_u = -(img_w - u - tw);
                    off_v = -v;
                    manip = 8192;
                    break;
                }
                case 7: {
                    off_u = -(img_h - v - th);
                    off_v = -(img_w - u - tw);
                    int t = tw;
                    tw = th;
                    th = t;
                    manip = 16654;
                    break;
                }
                case 1: {
                    off_u = -u;
                    off_v = -(img_h - v - th);
                    manip = 8372;
                    break;
                }
                case 4: {
                    off_u = -v;
                    off_v = -u;
                    int t = tw;
                    tw = th;
                    th = t;
                    manip = 16474;
                }
            }
            graphics.clipRect(dx, dy, tw, th);
            direct.drawImage(sprite_frames[page_sprite][page_col], dest_x + off_u, dest_y + off_v, 20, manip);
            graphics.setClip(clip_x, clip_y, clip_w, clip_h);
        }
    }

    /**
     * {@code c.a:(ZII)V} — {@code load_flagged_sprites}: the staged sprite load.
     * Compact the requested sprites to the front of the flag table (packing each
     * sprite id into the high 16 bits), insertion-sort the run by page id so the
     * pack streams in order, ensure the {@code /i} index is open, load every
     * flagged frame of every requested sprite (stepping the load bar across
     * {@code [from, to)} when {@code show_progress}), close the index, and clear
     * every flag.
     */
    public static void load_flagged_sprites(boolean show_progress, int from, int to) {
        int scratch;
        int page;
        int bit;
        int i;
        int count = 0;
        int done = 0;
        for (i = 0; i < 273; ++i) {
            if ((sprite_load_flags[i] & 1) == 0) continue;
            sprite_load_flags[i] = sprite_load_flags[i] & 0xFFFF;
            sprite_load_flags[i] = sprite_load_flags[i] | (short) i << 16 & 0xFFFF0000;
            sprite_load_flags[count++] = sprite_load_flags[i];
        }
        i = 1;
        while (true) {
            if (i == 0) {
                ++i;
                continue;
            }
            if (i >= count) break;
            page = sprite_meta[(short) ((sprite_load_flags[i] & 0xFFFF0000) >> 16) * 11 + 3];
            bit = sprite_meta[(short) ((sprite_load_flags[i - 1] & 0xFFFF0000) >> 16) * 11 + 3];
            if (page < bit) {
                scratch = sprite_load_flags[i];
                sprite_load_flags[i] = sprite_load_flags[i - 1];
                sprite_load_flags[i - 1] = scratch;
                --i;
                continue;
            }
            ++i;
        }
        ensure_sprite_index_open();
        for (page = 0; page < count; ++page) {
            bit = (sprite_load_flags[page] & 0xFFFF0000) >> 16;
            if (show_progress) {
                LevelLoadTask.PROGRESS_PERCENT = (to - from) * done / count + from;
            }
            for (scratch = 0; scratch < 15; ++scratch) {
                if ((sprite_load_flags[page] & 1 << 1 + scratch) == 0) continue;
                load_sprite_frame(bit, scratch);
            }
            ++done;
        }
        close_sprite_index();
        for (page = 0; page < 273; ++page) {
            sprite_load_flags[page] = 0;
        }
    }

    /** {@code c.h:()V} — ensure the {@code /i} index is open (behavioral name). */
    public static void ensure_sprite_index_open() {
        if (sprite_index_stream != null) {
            return;
        }
        reopen_sprite_index();
    }

    /** {@code c.N:()V} — close the {@code /i} index and null the handle (behavioral name). */
    public static void close_sprite_index() {
        try {
            sprite_index_stream.close();
            return;
        } catch (Exception exception) {
            return;
        } finally {
            sprite_index_stream = null;
        }
    }

    /**
     * {@code c.u:()V} — reposition the {@code /i} sprite index at the first
     * record (behavioral name). When a stream is already open and supports
     * {@code mark}, {@code reset} it and re-skip the
     * {@code [bufferSize][count][count ids]} directory header in place;
     * otherwise close it and re-open the {@code /i} resource, skipping the same
     * header. On any I/O failure the handle is closed and nulled so the next
     * consumer re-opens from scratch.
     */
    public static void reopen_sprite_index() {
        if (sprite_index_stream != null) {
            try {
                if (sprite_index_stream.markSupported()) {
                    sprite_index_stream.reset();
                    sprite_index_stream.readShort();
                    int count = sprite_index_stream.readShort();
                    for (int i = 0; i < count; ++i) {
                        sprite_index_stream.readShort();
                    }
                    return;
                }
                sprite_index_stream.close();
                sprite_index_stream = null;
            } catch (Exception exception) {
                // Fall through to the re-open path below.
            }
        }
        sprite_index_stream = null;
        java.io.InputStream in = GameShell.instance.getClass().getResourceAsStream("/i");
        if (in == null) {
            return;
        }
        try {
            sprite_index_stream = new DataInputStream(in);
            sprite_index_stream.readShort();
            int count = sprite_index_stream.readShort();
            for (int i = 0; i < count; ++i) {
                sprite_index_stream.readShort();
            }
            return;
        } catch (Exception exception) {
            try {
                sprite_index_stream.close();
            } catch (Exception exception2) {
                // Ignore a secondary failure while discarding the stream.
            }
            sprite_index_stream = null;
        }
    }

    /**
     * {@code c.c:(II)Z} — {@code load_sprite_frame}: demand-load one sprite page and
     * its seven-short frame-region records. A failed primary page latches meta flag 1,
     * then meta field 10 is tried as the alias; a successful alias shares its image,
     * regions, and metadata while preserving the target model id.
     */
    public static boolean load_sprite_frame(int sprite, int frame_bit) {
        boolean failed = false;
        if (sprite < 0 || sprite >= sprite_frames.length) {
            return false;
        }
        short page = sprite_meta[sprite * 11 + 3];
        short model = sprite_meta[sprite * 11 + 4];
        short model_slot = model;
        if (model < -1 || model_slot >= sprite_variants.length) {
            model_slot = -1;
        }
        int frame_count = model_slot == -1
                ? 1
                : 1 + sprite_variants[model_slot][1].length / sprite_variants[model_slot][0].length;
        if (0 >= frame_count) {
            return false;
        }
        if (sprite_frames[sprite] == null) {
            sprite_frames[sprite] = new Image[frame_count];
        }
        if (sprite_frames[sprite][0] != null) {
            return true;
        }
        if ((sprite_meta[sprite * 11 + 9] & 1) != 0) {
            return false;
        }
        System.gc();
        if (page == -1) {
            return false;
        }
        String prefix = page < 10 ? "/0" : "/";
        if (page < 100) {
            prefix = prefix + "0";
        }
        String path = prefix + "" + (int) page;
        DataInputStream off = null;
        try {
            if ((sprite_meta[sprite * 11 + 9] & 4) != 0
                    && (last_loaded_sprite == sprite || read_packed_sprite(sprite, page))) {
                sprite_frames[sprite][0] = Image.createImage(image_read_buffer, 0, image_read_len);
            }
            if (sprite_frames[sprite][0] == null) {
                throw new Exception();
            }
            System.gc();
            sprite_meta[sprite * 11 + 0] = (short) sprite_frames[sprite][0].getWidth();
            sprite_meta[sprite * 11 + 1] = (short) sprite_frames[sprite][0].getHeight();
            if (sprite_regions[sprite] != null) {
                return true;
            }
            java.io.InputStream resource =
                    GameShell.instance.getClass().getResourceAsStream(path + ".off");
            if (resource == null) {
                sprite_meta[sprite * 11 + 2] =
                        (short) (sprite_meta[sprite * 11 + 5] * sprite_meta[sprite * 11 + 6]);
                sprite_regions[sprite] = new short[sprite_meta[sprite * 11 + 2] * 7];
                int anchor_x = 0;
                int anchor_y = 0;
                switch (sprite_meta[sprite * 11 + 7]) {
                    case 1:
                        anchor_x = -sprite_meta[sprite * 11 + 0] / sprite_meta[sprite * 11 + 5];
                        break;
                    case 2:
                        anchor_x = -(sprite_meta[sprite * 11 + 0] / sprite_meta[sprite * 11 + 5] >> 1);
                        break;
                }
                switch (sprite_meta[sprite * 11 + 8]) {
                    case 1:
                        anchor_y = -sprite_meta[sprite * 11 + 1] / sprite_meta[sprite * 11 + 6];
                        break;
                    case 2:
                        anchor_y = -(sprite_meta[sprite * 11 + 1] / sprite_meta[sprite * 11 + 6] >> 1);
                        break;
                }
                int out = 0;
                for (int row = 0; row < sprite_meta[sprite * 11 + 6]; ++row) {
                    for (int col = 0; col < sprite_meta[sprite * 11 + 5]; ++col) {
                        sprite_regions[sprite][out + 0] = (short) sprite;
                        sprite_regions[sprite][out + 1] = (short)
                                (sprite_meta[sprite * 11 + 0] * col / sprite_meta[sprite * 11 + 5]);
                        sprite_regions[sprite][out + 2] = (short)
                                (sprite_meta[sprite * 11 + 1] * row / sprite_meta[sprite * 11 + 6]);
                        sprite_regions[sprite][out + 3] = (short)
                                (sprite_meta[sprite * 11 + 0] / sprite_meta[sprite * 11 + 5]);
                        sprite_regions[sprite][out + 4] = (short)
                                (sprite_meta[sprite * 11 + 1] / sprite_meta[sprite * 11 + 6]);
                        sprite_regions[sprite][out + 5] = (short) anchor_x;
                        sprite_regions[sprite][out + 6] = (short) anchor_y;
                        out += 7;
                    }
                }
            } else {
                off = new DataInputStream(resource);
                byte count = off.readByte();
                sprite_meta[sprite * 11 + 2] = count;
                sprite_regions[sprite] = new short[count * 7];
                for (int i = 0; i < count * 7; ++i) {
                    sprite_regions[sprite][i] = off.readByte();
                }
                off.close();
                off = null;
            }
            if (off != null) {
                off.close();
            }
        } catch (Exception exception) {
            sprite_frames[sprite][0] = null;
            sprite_regions[sprite] = null;
            failed = true;
            sprite_meta[sprite * 11 + 9] = (short) (sprite_meta[sprite * 11 + 9] | 1);
            if (off != null) {
                try {
                    off.close();
                } catch (Exception ignored) {
                    // Retail ignores close failure while entering the alias path.
                }
            }
        }
        if (!failed) {
            return true;
        }
        short alias = sprite_meta[sprite * 11 + 10];
        if (alias == -1 || !load_sprite_frame(alias, 0)) {
            return false;
        }
        sprite_frames[sprite][0] = sprite_frames[alias][0];
        sprite_regions[sprite] = sprite_regions[alias];
        short target_model = sprite_meta[sprite * 11 + 4];
        for (int i = 0; i < 11; ++i) {
            sprite_meta[sprite * 11 + i] = sprite_meta[alias * 11 + i];
        }
        sprite_meta[sprite * 11 + 10] = alias;
        sprite_meta[sprite * 11 + 4] = target_model;
        sprite_meta[sprite * 11 + 9] = (short) (sprite_meta[sprite * 11 + 9] & -2);
        return true;
    }

    /**
     * {@code c.n:(I)Z} — stage a packed or standalone {@code /NNN.png} and its
     * optional {@code .off} payload for the model/large-image loaders.
     */
    public static boolean load_png_asset(int asset) {
        DataInputStream stream = null;
        boolean loaded = false;
        loose_png_bytes = null;
        loose_off_bytes = null;
        System.gc();
        if (read_packed_sprite(-1, asset)) {
            return true;
        }
        String path = asset < 10 ? "/0" : "/";
        if (asset < 100) {
            path = path + "0";
        }
        path = path + "" + asset;
        try {
            java.io.InputStream resource =
                    GameShell.instance.getClass().getResourceAsStream(path + ".png");
            if (resource == null) {
                return false;
            }
            stream = new DataInputStream(resource);
            loose_png_bytes = new byte[stream.available()];
            stream.read(loose_png_bytes, 0, loose_png_bytes.length);
            loaded = true;
            stream.close();
            stream = null;
            resource = GameShell.instance.getClass().getResourceAsStream(path + ".off");
            if (resource == null) {
                return true;
            }
            stream = new DataInputStream(resource);
            stream.readByte();
            loose_off_bytes = new byte[stream.available()];
            stream.read(loose_off_bytes, 0, loose_off_bytes.length);
            stream.close();
            stream = null;
        } catch (Exception exception) {
            loose_png_bytes = null;
            loose_off_bytes = null;
            System.gc();
        } finally {
            if (stream != null) {
                try {
                    stream.close();
                } catch (Exception exception) {
                    // Retail ignores a close failure on the temporary resource.
                }
            }
        }
        System.gc();
        return loaded;
    }

    /** {@code c.b:(II)Z} — seek and read one page record from the packed {@code /i} atlas. */
    public static boolean read_packed_sprite(int sprite, int page) {
        boolean found = false;
        boolean opened_here = false;
        if (image_read_buffer == null) {
            return false;
        }
        loose_png_bytes = null;
        loose_off_bytes = null;
        try {
            boolean forward = true;
            if (sprite_index_stream == null) {
                reopen_sprite_index();
                opened_here = true;
                forward = false;
            }
            while (true) {
                short record_page = sprite_index_stream.readShort();
                image_read_len = sprite_index_stream.readShort();
                short off_len = sprite_index_stream.readShort();
                if (record_page > page && forward) {
                    reopen_sprite_index();
                    record_page = sprite_index_stream.readShort();
                    image_read_len = sprite_index_stream.readShort();
                    off_len = sprite_index_stream.readShort();
                }
                if (record_page < page) {
                    forward = false;
                }
                if (record_page > page || record_page == Short.MAX_VALUE) {
                    break;
                }
                if (record_page == page) {
                    if (sprite == -1) {
                        System.gc();
                        loose_png_bytes = new byte[image_read_len];
                        sprite_index_stream.read(
                                loose_png_bytes, 0, loose_png_bytes.length);
                        if (off_len != 0) {
                            sprite_index_stream.readByte();
                            loose_off_bytes = new byte[off_len - 1];
                            sprite_index_stream.read(
                                    loose_off_bytes, 0, loose_off_bytes.length);
                        }
                        found = true;
                        break;
                    }
                    last_loaded_sprite = sprite;
                    sprite_index_stream.read(
                            image_read_buffer, 0, image_read_len);
                    if (off_len != 0 && sprite_regions[sprite] == null) {
                        byte count = sprite_index_stream.readByte();
                        sprite_meta[(sprite * 11) + 2] = count;
                        System.gc();
                        sprite_regions[sprite] = new short[count * 7];
                        for (int i = 0; i < count * 7; ++i) {
                            sprite_regions[sprite][i] = sprite_index_stream.readByte();
                        }
                    } else {
                        sprite_index_stream.skip(off_len);
                    }
                    found = true;
                    break;
                }
                sprite_index_stream.skip(image_read_len + off_len);
            }
        } catch (Exception exception) {
            exception.printStackTrace();
        } finally {
            if (opened_here) {
                try {
                    sprite_index_stream.close();
                    sprite_index_stream = null;
                } catch (Exception exception) {
                    // Retail ignores a close failure on its locally-opened cursor.
                }
            }
        }
        return found;
    }

    // -----------------------------------------------------------------------
    // The depth-sorted world render.
    // -----------------------------------------------------------------------

    /** {@code c.e:[[I} — the {@code def_e} exit-class def table (behavioral name, mirrored). */
    public static int[][] def_e;

    /** {@code c.p:[[I} — the {@code def_p} def table (behavioral name, mirrored). */
    public static int[][] def_p;

    /** {@code c.h:[[I} — the {@code def_h} def table (behavioral name, mirrored). */
    public static int[][] def_h;

    /** {@code c.u:[[I} — the {@code def_u} marker def table (behavioral name, mirrored). */
    public static int[][] def_u;

    /** {@code c.w:[[I} — the {@code def_w} creature def table (behavioral name, mirrored). */
    public static int[][] def_w;

    /** {@code c.g:[[I} — the {@code def_g} def table (5 columns). */
    public static int[][] def_g;

    /** {@code c.t:I} — {@code def_g_count_type0}: the col-1 == 0 row tally. */
    public static int def_g_count_type0;

    /** {@code c.ab:I} — {@code def_g_count_type1}: the col-1 == 1 row tally. */
    public static int def_g_count_type1;

    /** {@code c.E:[I} — the shared 3-slot projection scratch (behavioral name, low). */
    public static int[] projection_scratch_e;

    /** {@code c.y:I} — the frame counter driving the shared marker animation. */
    public static int frame_counter;

    /** {@code c.b:Ljavax/microedition/lcdui/Image;} — the boot/intro slide image. */
    public static Image splash_image;

    /** {@code c.f:J} — the boot/intro slide-show frame timer. */
    public static long slide_timer_ms;

    /** {@code c.as:I} — the boot/intro slide counter. */
    public static int slide_index;

    /**
     * {@code c.h:(Ljavax/microedition/lcdui/Graphics;)V} — {@code render_splash}:
     * fill the screen from the slide palette (falling back to white for a bad
     * palette index), then center the current splash image when present.
     */
    public static void render_splash(Graphics graphics) {
        try {
            graphics.setColor(color_palette[(27 + slide_index) - 1]);
        } catch (Exception unused) {
            graphics.setColor(0xFFFFFF);
        }
        graphics.fillRect(0, 0, screen_width, screen_height);
        if (splash_image != null) {
            graphics.drawImage(splash_image, screen_width / 2, screen_height / 2, 3);
        }
    }

    /** {@code c.c:J} — the boot arm's menu-handoff deadline (-1: unarmed). */
    public static long boot_menu_at;

    /** {@code c.x:Z} — the intro arm's one-shot missing-slide fallback flag. */
    public static boolean slide_fallback_used;

    /** {@code c.k:Z} — the main loop's run flag. */
    public static boolean loop_running;

    /** {@code c.g:J} — the previous frame's end time (the 110 ms pacing). */
    public static long last_tick_ms;

    /**
     * {@code c.a:([IZLjavax/microedition/lcdui/Graphics;)V} — {@code render_entity}.
     * Draw one entity row: pick its def row + sprite anchor/frame/transform from
     * the flag-selected def table (0x40/0x80/0x100/0x2000/0x400/0x1000/0x200),
     * project it, lazily load the frame page, and blit world-space; the behind
     * pass ({@code behind}) draws only a creature's shadow sprite (-8 + 185).
     * The model path (0x10/0x20) and the 0x800/0x4000/0x40000 overlays follow.
     */
    public static void render_entity(int[] entity, boolean behind, Graphics graphics) {
        int[] descriptor = null;
        short anchor_x = 0;
        int anchor_y = 0;
        short frame = 0;
        int transform = 0;
        if ((entity[3] & 0x100000) != 0) {
            return;
        }
        if ((entity[3] & 0x40) != 0) {
            descriptor = def_e[entity[4]];
            anchor_x = (short) (entity[5] & 0xFFFF);
            anchor_y = (World.tile_cell_width >> 1) - (short) ((entity[5] & 0xFFFF0000) >> 16);
        } else if ((entity[3] & 0x80) != 0) {
            descriptor = def_p[entity[4]];
            anchor_x = (short) (entity[5] & 0xFFFF);
            anchor_y = (World.tile_cell_width >> 1) - (short) ((entity[5] & 0xFFFF0000) >> 16);
        } else if ((entity[3] & 0x100) != 0) {
            descriptor = def_r[entity[4]];
            anchor_x = (short) (entity[5] & 0xFFFF);
            anchor_y = (World.tile_cell_width >> 1) - (short) ((entity[5] & 0xFFFF0000) >> 16);
        } else if ((entity[3] & 0x2000) != 0) {
            descriptor = def_h[entity[4]];
            anchor_x = (short) (entity[5] & 0xFFFF);
            anchor_y = (World.tile_cell_width >> 1) - (short) ((entity[5] & 0xFFFF0000) >> 16);
        } else if ((entity[3] & 0x400) != 0) {
            descriptor = def_u[entity[4]];
            anchor_x = (short) (entity[5] & 0xFFFF);
            anchor_y = (World.tile_cell_width >> 1) - (short) ((entity[5] & 0xFFFF0000) >> 16);
            frame = (short) (frame_counter % sprite_meta[1223]);
        } else if ((entity[3] & 0x1000) != 0) {
            descriptor = def_w[entity[4]];
            transform = entity[7];
            if (!behind) {
                frame = (short) (entity[10] & 0xFFFF);
                anim_advance(entity);
            }
        } else if ((entity[3] & 0x200) != 0) {
            descriptor = def_c[entity[4]];
            anchor_x = (short) (entity[5] & 0xFFFF);
            anchor_y = (World.tile_cell_width >> 1) - (short) ((entity[5] & 0xFFFF0000) >> 16);
        }
        if (descriptor != null) {
            World.entity_project(entity, projection_scratch_e);
            int screen_x = projection_scratch_e[0] * World.tile_cell_width >> 12;
            int screen_y =
                    (projection_scratch_e[1] - projection_scratch_e[2]) * World.tile_cell_width >> 12;
            int sprite = descriptor[1] & 0xFFFF;
            short slot = (short) ((descriptor[1] & 0xFFFF0000) >> 16);
            if ((entity[3] & 0x80000) != 0) {
                sprite = 112;
            }
            if (sprite != -1) {
                if (behind) {
                    if ((entity[3] & 0x1000) != 0) {
                        sprite -= 8;
                        sprite += 185;
                    } else {
                        return;
                    }
                }
                if (!load_sprite_frame_default(sprite)) {
                    return;
                }
                draw_sprite_frame_world(
                        screen_x + anchor_x, screen_y + anchor_y, sprite, slot, frame, transform, graphics);
            } else {
                graphics.setColor(0xFF0000);
                graphics.drawString(
                        GameShell.localized_text(descriptor[0]), screen_x - camera_x, screen_y - camera_y, 20);
            }
        }
        if (!((entity[3] & 0x10) == 0 && (entity[3] & 0x20) == 0 || behind)) {
            render_model(entity, graphics);
        }
        if ((entity[3] & 0x800) != 0 && !behind) {
            paint_entity_blob(entity, graphics);
        }
        if ((entity[3] & 0x4000) != 0 && !behind) {
            paint_entity_effect(entity, graphics);
        }
        if ((entity[3] & 0x40000) != 0 && !behind) {
            paint_entity_overlay(entity, graphics);
        }
    }

    /**
     * {@code c.d:(Ljavax/microedition/lcdui/Graphics;)V} — {@code render_world}.
     * The depth-sorted world render: cull the viewport, blit the base tile
     * background, thread every visible entity onto the main or elevated depth
     * list (the z-link lives in column 1's high half), then draw the behind
     * pass, the main pass interleaved with each row's elevated-tile chains, and
     * the elevated list; the no-menu HUD tail follows.
     */
    public static void render_world(Graphics graphics) {
        if ((GameShell.hud_overlay_active && GameShell.current_menu_id > 17
                        || !GameShell.hud_overlay_active)
                && !in_conversation
                && GameShell.menu_flags == 0) {
            int n;
            int col;
            int row;
            int depth;
            int cursor;
            int view_left = camera_x / World.tile_cell_width;
            int view_top = camera_y / World.tile_cell_height;
            int view_right = screen_width / World.tile_cell_width + 2 + view_left;
            int view_bottom = screen_height / World.tile_cell_height + 2 + view_top;
            if (view_left < 0) {
                view_left = 0;
            }
            if (view_top < 0) {
                view_top = 0;
            }
            if (view_right > World.tile_grid_width) {
                view_right = World.tile_grid_width;
            }
            if (view_bottom > World.tile_grid_height) {
                view_bottom = World.tile_grid_height;
            }
            int wide_left = view_left - 6;
            int wide_top = view_top;
            int wide_right = view_right + 6;
            int wide_bottom = view_bottom + 7;
            if (wide_left < 0) {
                wide_left = 0;
            }
            if (wide_top < 0) {
                wide_top = 0;
            }
            if (wide_right > World.tile_grid_width) {
                wide_right = World.tile_grid_width;
            }
            if (wide_bottom > World.tile_grid_height) {
                wide_bottom = World.tile_grid_height;
            }
            graphics.setClip(0, 0, screen_width, screen_height);
            int main_head = -1;
            int raised_head = -1;
            int main_hint = -1;
            int raised_hint = -1;
            blit_tile_buffer(graphics);
            for (cursor = wide_top; cursor < wide_bottom; ++cursor) {
                depth = main_hint;
                row = raised_hint;
                for (col = wide_left; col < wide_right; ++col) {
                    n = World.entity_spatial_grid[cursor][col];
                    while (n != -1) {
                        World.entities[n][1] = World.entities[n][1] & 0xFFFF;
                        World.entities[n][1] = World.entities[n][1] | 0xFFFF0000;
                        boolean raised = false;
                        if ((World.entities[n][3] & 0x1000) != 0 && World.entities[n][6] != 0) {
                            if (zsort_try_insert(raised_head, n, row)) {
                                raised_head = n;
                            }
                            raised = true;
                            raised_hint = n;
                        }
                        if (!raised) {
                            if (zsort_try_insert(main_head, n, depth)) {
                                main_head = n;
                            }
                            main_hint = n;
                        }
                        n = (short) (World.entities[n][1] & 0xFFFF);
                    }
                }
            }
            cursor = main_head;
            while (cursor != -1) {
                render_entity(World.entities[cursor], true, graphics);
                cursor = (short) ((World.entities[cursor][1] & 0xFFFF0000) >> 16);
            }
            depth = Integer.MAX_VALUE;
            cursor = main_head;
            if (cursor != -1) {
                depth = World.entity_depth_key(World.entities[cursor]);
            }
            for (row = wide_top; row < wide_bottom; ++row) {
                while (cursor != -1 && depth <= (row + 1) * 4096) {
                    render_entity(World.entities[cursor], false, graphics);
                    short next = (short) ((World.entities[cursor][1] & 0xFFFF0000) >> 16);
                    cursor = next;
                    if (next == -1) {
                        depth = Integer.MAX_VALUE;
                        continue;
                    }
                    depth = World.entity_depth_key(World.entities[cursor]);
                }
                for (col = wide_left; col < wide_right; ++col) {
                    n = World.tile_map[row][col] >> 12 & 7;
                    while (n != 7) {
                        if (col >= view_left
                                && row - n >= view_top
                                && col < view_right
                                && row - n < view_bottom) {
                            render_tile(col, row - n, 1, graphics);
                        }
                        n = World.tile_map[row - n][col] >> 28 & 7;
                    }
                }
            }
            while (cursor != -1) {
                render_entity(World.entities[cursor], false, graphics);
                cursor = (short) ((World.entities[cursor][1] & 0xFFFF0000) >> 16);
            }
            cursor = raised_head;
            while (cursor != -1) {
                render_entity(World.entities[cursor], true, graphics);
                render_entity(World.entities[cursor], false, graphics);
                cursor = (short) ((World.entities[cursor][1] & 0xFFFF0000) >> 16);
            }
        }
        if (!GameShell.hud_overlay_active) {
            if (combat_target == -1) {
                hud_target_marker(graphics);
            }
            hud_target_reticle(graphics);
            paint_gameplay_hud(graphics);
            if (in_conversation) {
                paint_conversation(graphics);
            } else if (lockpick_open) {
                paint_lockpick_overlay(graphics);
            }
            if (in_message_box) {
                paint_message_box(graphics);
            }
        }
        graphics.setClip(0, 0, screen_width, screen_height);
    }

    /**
     * {@code c.q:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * render_overworld}: paint the overview tile buffer and player, then its
     * info plate and the no-menu quickslot/message overlays.
     */
    public static void render_overworld(Graphics graphics) {
        blit_tile_buffer(graphics);
        int[] point = new int[2];
        World.entity_point(player_state, point);
        int x = point[0] * World.tile_cell_width >> 12;
        int y = point[1] * World.tile_cell_width >> 12;
        if (load_sprite_frame_default(134)) {
            draw_sprite_frame_world(x, y, 134, 0, 0, 0, graphics);
        }
        paint_info_plate(graphics);
        if (!GameShell.hud_overlay_active) {
            if (quickslot_use_open || quickslot_assign_open) {
                paint_status_bars(graphics, 0);
                paint_quickslot_bar(graphics);
            }
            if (in_message_box) {
                paint_message_box(graphics);
            }
        }
        graphics.setClip(0, 0, screen_width, screen_height);
    }

    // Render callees — separate original bodies, pending recovery.

    /**
     * {@code c.g:([I)V} — {@code anim_advance}: step an entity's packed col-10
     * animation state. No-op unless the animation is armed ({@code 0x10000}). While
     * the start-up phase counter (bits 24-31) is below 2 it bumps that counter;
     * once playing it advances the frame index (bits 0-15) and, at the last frame,
     * either loops to 0 ({@code 0x20000} set) or clears the playing bit, then stamps
     * the redraw phase (bits 24-31 = 1).
     */
    public static void anim_advance(int[] entity) {
        int col10 = entity[10];
        if ((col10 & 0x10000) == 0) {
            return;
        }
        int n = (byte) ((col10 >> 24) & 0xFF);
        if (n >= 2) {
            int s = sprite_meta[def_w[entity[4]][1] * 11 + 5];
            int n2 = (short) (col10 & 0xFFFF) + 1;
            if (n2 >= s) {
                if ((entity[10] & 0x20000) != 0) {
                    entity[10] &= 0xFFFF0000;
                    entity[10] |= 0;
                } else {
                    entity[10] &= 0xFFFEFFFF;
                }
            } else {
                entity[10] &= 0xFFFF0000;
                entity[10] |= (short) n2 & 0xFFFF;
            }
            entity[10] &= 0xFFFFFF;
            entity[10] |= 0x1000000;
            return;
        }
        n++;
        entity[10] &= 0xFFFFFF;
        entity[10] |= (byte) n << 24 & 0xFF000000;
    }

    /**
     * {@code c.g:(II)V} — {@code mark_sprite_request}: set the load-request bits
     * in {@code sprite_load_flags} for sprite {@code sprite} — bit 0 requests the
     * sprite, bit {@code 1 + frame} the frame (only when {@code frame < 15}). The
     * {@code sprite >= 0 || sprite < 273} guard is the original's always-true
     * {@code ||} (a preserved defect that lets any sprite id through).
     */
    public static void mark_sprite_request(int sprite, int frame) {
        if (sprite >= 0 || sprite < 273) {
            sprite_load_flags[sprite] |= 1;
            if (frame < 15) {
                sprite_load_flags[sprite] |= 1 << (1 + frame);
            }
        }
    }

    /**
     * {@code c.l:(I)Z} — {@code load_sprite_frame_default}: load sprite {@code sprite}'s
     * default (frame 0) via {@link #load_sprite_frame}, returning its availability.
     */
    public static boolean load_sprite_frame_default(int sprite) {
        return load_sprite_frame(sprite, 0);
    }

    /**
     * {@code c.b:(III)Z} — {@code zsort_try_insert}: the z-sort insert with a
     * previous-node hint. If a hint {@code prev} is given and {@code node} sorts at or
     * after it, splice within the sublist from {@code prev} (returns false, the list
     * head unchanged); otherwise insert from the list head and return whether
     * {@code node} became the new head.
     */
    public static boolean zsort_try_insert(int head, int node, int hint) {
        if (hint != -1 && !zsort_link(hint, node)) {
            return false;
        }
        return zsort_link(head, node);
    }

    /**
     * {@code c.d:(II)Z} — {@code zsort_link}: link {@code node} into the depth list that
     * starts at {@code head}, ordered ascending by {@link World#entity_depth_key} (the
     * insert point is the first node whose key is greater). Returns whether {@code node}
     * became the new head. The next link is the high 16 bits of {@code entities[i][1]}
     * (a signed short; {@code 0xFFFF} reads back as the -1 end sentinel).
     */
    public static boolean zsort_link(int head, int node) {
        int after = -1;
        int cur = head;
        while (cur != -1
                && World.entity_depth_key(World.entities[node])
                        >= World.entity_depth_key(World.entities[cur])) {
            after = cur;
            cur = (short) ((World.entities[cur][1] & 0xFFFF0000) >> 16);
        }
        if (after == -1) {
            World.entities[node][1] = World.entities[node][1] & 0xFFFF;
            World.entities[node][1] = World.entities[node][1] | ((short) head << 16 & 0xFFFF0000);
            return true;
        }
        int next = (short) ((World.entities[after][1] & 0xFFFF0000) >> 16);
        World.entities[node][1] = World.entities[node][1] & 0xFFFF;
        World.entities[node][1] = World.entities[node][1] | ((short) next << 16 & 0xFFFF0000);
        World.entities[after][1] = World.entities[after][1] & 0xFFFF;
        World.entities[after][1] = World.entities[after][1] | ((short) node << 16 & 0xFFFF0000);
        return false;
    }

    /**
     * {@code c.p:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * blit_tile_buffer}: refresh the toroidal tile cache, then draw its four
     * wrapped placements while preserving the incoming clip around each blit.
     */
    public static void blit_tile_buffer(Graphics graphics) {
        scroll_tile_cache();
        int cache_x = ((-cache_col_origin) % cache_cols) * World.tile_cell_width;
        int cache_y = ((-cache_row_origin) % cache_rows) * World.tile_cell_height;
        int camera_dx = camera_x >= 0
                ? camera_x % World.tile_cell_width
                : World.tile_cell_width + (camera_x % World.tile_cell_width);
        int camera_dy = camera_y >= 0
                ? camera_y % World.tile_cell_height
                : World.tile_cell_height + (camera_y % World.tile_cell_height);

        DirectGraphics direct = graphics instanceof DirectGraphics
                ? (DirectGraphics) graphics
                : DirectUtils.getDirectGraphics(graphics);
        int clip_x = graphics.getClipX();
        int clip_y = graphics.getClipY();
        int clip_w = graphics.getClipWidth();
        int clip_h = graphics.getClipHeight();
        tile_buffer.getWidth();
        tile_buffer.getHeight();
        graphics.clipRect(
                cache_x - camera_dx,
                cache_y - camera_dy,
                tile_buffer.getWidth(),
                tile_buffer.getHeight());
        direct.drawImage(
                tile_buffer, (cache_x - camera_dx) + 0, (cache_y - camera_dy) + 0, 20, 0);
        graphics.setClip(clip_x, clip_y, clip_w, clip_h);

        direct = graphics instanceof DirectGraphics
                ? (DirectGraphics) graphics
                : DirectUtils.getDirectGraphics(graphics);
        clip_x = graphics.getClipX();
        clip_y = graphics.getClipY();
        clip_w = graphics.getClipWidth();
        clip_h = graphics.getClipHeight();
        tile_buffer.getWidth();
        tile_buffer.getHeight();
        graphics.clipRect(
                (cache_x - camera_dx) + (cache_cols * World.tile_cell_width),
                cache_y - camera_dy,
                tile_buffer.getWidth(),
                tile_buffer.getHeight());
        direct.drawImage(
                tile_buffer,
                (cache_x - camera_dx) + (cache_cols * World.tile_cell_width) + 0,
                (cache_y - camera_dy) + 0,
                20,
                0);
        graphics.setClip(clip_x, clip_y, clip_w, clip_h);

        direct = graphics instanceof DirectGraphics
                ? (DirectGraphics) graphics
                : DirectUtils.getDirectGraphics(graphics);
        clip_x = graphics.getClipX();
        clip_y = graphics.getClipY();
        clip_w = graphics.getClipWidth();
        clip_h = graphics.getClipHeight();
        int wrapped_x = cache_x - camera_dx;
        int wrapped_y = (cache_y - camera_dy) + (cache_rows * World.tile_cell_height);
        tile_buffer.getWidth();
        tile_buffer.getHeight();
        graphics.clipRect(wrapped_x, wrapped_y, tile_buffer.getWidth(), tile_buffer.getHeight());
        direct.drawImage(
                tile_buffer,
                (cache_x - camera_dx) + 0,
                (cache_y - camera_dy) + (cache_rows * World.tile_cell_height) + 0,
                20,
                0);
        graphics.setClip(clip_x, clip_y, clip_w, clip_h);

        direct = graphics instanceof DirectGraphics
                ? (DirectGraphics) graphics
                : DirectUtils.getDirectGraphics(graphics);
        clip_x = graphics.getClipX();
        clip_y = graphics.getClipY();
        clip_w = graphics.getClipWidth();
        clip_h = graphics.getClipHeight();
        wrapped_x = (cache_x - camera_dx) + (cache_cols * World.tile_cell_width);
        wrapped_y = (cache_y - camera_dy) + (cache_rows * World.tile_cell_height);
        tile_buffer.getWidth();
        tile_buffer.getHeight();
        graphics.clipRect(wrapped_x, wrapped_y, tile_buffer.getWidth(), tile_buffer.getHeight());
        direct.drawImage(
                tile_buffer,
                (cache_x - camera_dx) + (cache_cols * World.tile_cell_width) + 0,
                (cache_y - camera_dy) + (cache_rows * World.tile_cell_height) + 0,
                20,
                0);
        graphics.setClip(clip_x, clip_y, clip_w, clip_h);
    }

    /**
     * {@code c.o:(Ljavax/microedition/lcdui/Graphics;)V} —
     * {@code hud_target_marker}: sprite 137 over the currently probed entity.
     */
    public static void hud_target_marker(Graphics graphics) {
        if (pick_object_kind >= 0) {
            int[] entity = World.entities[interaction_target_id];
            int anchor = 0;
            int x = 0;
            int y = 0;
            if ((entity[3] & 4) != 0) {
                anchor = mascot_frame_anchor(entity, true)[1] - 5;
                x = (entity[4] * World.tile_cell_width >> 12) - camera_x;
                y = (entity[5] * World.tile_cell_width >> 12) - camera_y;
                draw_sprite_frame(x, y + anchor, 137, pick_object_style, graphics);
                return;
            }
            World.entity_project(entity, projection_scratch_e);
            x = projection_scratch_e[0] * World.tile_cell_width >> 12;
            y = (projection_scratch_e[1] - projection_scratch_e[2]) * World.tile_cell_width >> 12;
            short descriptor = (short) (entity_descriptor(entity)[1] & 0xFFFF);
            anchor = sprite_meta[descriptor * 11 + 1] + 5;
            if ((entity[3] & 0x1000) == 0) {
                anchor += (short) ((entity[5] & 0xFFFF0000) >> 16);
                x += (short) (entity[5] & 0xFFFF);
            }
            draw_sprite_frame_world(x, y - anchor, 137, 0, pick_object_style, 0, graphics);
        }
    }

    /**
     * {@code c.e:(Ljavax/microedition/lcdui/Graphics;)V} —
     * {@code hud_target_reticle}: four sprite-151 brackets around the locked target.
     */
    public static void hud_target_reticle(Graphics graphics) {
        if (combat_target == -1) {
            return;
        }
        int x = World.entities[combat_target][4] * World.tile_cell_width >> 12;
        int y = World.entities[combat_target][5] * World.tile_cell_width >> 12;
        int frame = 0;
        frame = has_combat_target ? 1 : 0;
        short[] bounds = mascot_frame_anchor(World.entities[combat_target], true);
        draw_sprite_frame_world(x + bounds[0], y + bounds[1], 151, 0, frame, 0, graphics);
        draw_sprite_frame_world(x + bounds[2], y + bounds[1], 151, 0, frame, 2, graphics);
        draw_sprite_frame_world(x + bounds[2], y + bounds[3], 151, 0, frame, 3, graphics);
        draw_sprite_frame_world(x + bounds[0], y + bounds[3], 151, 0, frame, 1, graphics);
    }

    /**
     * {@code c.c:(Ljavax/microedition/lcdui/Graphics;)V} — {@code paint_gameplay_hud}:
     * the gameplay HUD chrome. Paint the health/mana bar frame
     * ({@code paint_status_bars(graphics, 0)}); then, when a quickslot overlay is open,
     * the quickslot bar ({@code paint_quickslot_bar}), else — with no combat target
     * locked ({@code combat_target == -1}) — the interaction prompt
     * ({@code hud_interaction_prompt}); then the target plate
     * ({@code paint_target_plate}); finally clip to the whole screen and draw the two
     * bottom sprite-136 caps (frame 2 anchored at {@code sprite_meta[1606] >> 1}, frame
     * 1 mirrored at {@code screen_width - (sprite_meta[1606] >> 1)}). The caps draw
     * UNCONDITIONALLY — the bytecode carries no {@code load_sprite_frame_default(136)}
     * guard here (G-180).
     */
    public static void paint_gameplay_hud(Graphics graphics) {
        paint_status_bars(graphics, 0);
        if (quickslot_use_open || quickslot_assign_open) {
            paint_quickslot_bar(graphics);
        } else if (combat_target == -1) {
            hud_interaction_prompt(graphics);
        }
        paint_target_plate(graphics);
        graphics.setClip(0, 0, screen_width, screen_height);
        draw_sprite_frame(sprite_meta[1606] >> 1, screen_height, 136, 2, graphics);
        draw_sprite_frame(
                screen_width - (sprite_meta[1606] >> 1), screen_height, 136, 1, graphics);
    }

    /**
     * {@code c.j:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * hud_interaction_prompt}: the world-interaction tooltip in its bevelled box.
     */
    public static void hud_interaction_prompt(Graphics graphics) {
        if (pick_object_kind >= 0 && tooltip_text.length() > 0) {
            graphics.setClip(0, 0, screen_width, screen_height);
            Object unused = null;
            int x = sprite_meta[1518] + sprite_meta[1386] + 5;
            int h = (byte) (font_metrics[1] >> 16 & 0xFF) + 4 + 5 - 1;
            int y = screen_height - (sprite_meta[1387] + sprite_meta[1607] - 7);
            int w = screen_width - 2 * x - 1;
            int max_y = screen_height - (h + 5);
            if (y > max_y) {
                y = max_y;
            }
            graphics.setColor(color_palette[8]);
            graphics.fillRect(x, y, w, h);
            graphics.setColor(color_palette[5]);
            graphics.drawLine(x, y, x + w, y);
            graphics.drawLine(x, y, x, y + h);
            graphics.setColor(color_palette[6]);
            graphics.drawLine(x + 1, y + 1, x + w, y + 1);
            graphics.drawLine(x + 1, y + 1, x + 1, y + h - 1);
            graphics.drawLine(x + w + 1, y, x + w + 1, y + h + 1);
            graphics.drawLine(x, y + h + 1, x + w + 1, y + h + 1);
            graphics.setColor(color_palette[7]);
            graphics.drawLine(x + 1, y + h, x + w, y + h);
            graphics.drawLine(x + w, y + 1, x + w, y + h);
            graphics.setColor(color_palette[5]);
            draw_text_line(tooltip_text, 6, 1, graphics);
        }
    }

    /**
     * {@code c.m:(Ljavax/microedition/lcdui/Graphics;)V} — {@code paint_health_bar}:
     * a 5-px-wide red ({@code 0xFF0000}) bar at the bottom-left of the frame, its
     * height scaled from the player's HP ({@code player_state[12]}: low short =
     * current, high short = max) over a 32-px track. Guarded on the frame sprites
     * 146/139 being loaded (the track offset reads their region heights,
     * {@code sprite_regions[sprite][4]}). The bytecode's dead {@code i1 = 0} and its
     * pre-guard {@code i2 = screen_height} store are elided.
     */
    public static void paint_health_bar(Graphics graphics) {
        if (load_sprite_frame_default(146) && load_sprite_frame_default(139)) {
            int i2 = (screen_height - sprite_regions[146][4]) - sprite_regions[139][4];
            short s2 = (short) (player_state[12] & 0xFFFF);
            short s3 = (short) ((player_state[12] & 0xFFFF0000) >> 16);
            int i5;
            if (s3 == 0) {
                i5 = 32;
            } else {
                i5 = 32 * s2 / s3;
            }
            graphics.setColor(0xFF0000);
            graphics.fillRect(33, ((i2 + 2) + 32) - i5, 5, i5);
        }
    }

    /**
     * {@code c.a:(Ljavax/microedition/lcdui/Graphics;I)V} — {@code paint_mana_bar}:
     * a 5-px-wide blue ({@code 0x8080FF}) bar at the bottom-right of the frame, its
     * height scaled from the player's energy ({@code player_state[13]}: low short =
     * current, high short = max) over a 32-px track and shifted right by {@code i2}.
     * Guarded on the frame sprites 138/126/146/139 being loaded (its position reads
     * their region widths ({@code sprite_regions[sprite][3]}) and heights
     * ({@code sprite_regions[sprite][4]})).
     */
    public static void paint_mana_bar(Graphics graphics, int i2) {
        if (load_sprite_frame_default(138)
                && load_sprite_frame_default(126)
                && load_sprite_frame_default(146)
                && load_sprite_frame_default(139)) {
            int i3 = (screen_width - sprite_regions[138][3]) - sprite_regions[126][3];
            int i4 = (screen_height - sprite_regions[146][4]) - sprite_regions[139][4];
            short s2 = (short) (player_state[13] & 0xFFFF);
            short s3 = (short) ((player_state[13] & 0xFFFF0000) >> 16);
            int i5;
            if (s3 == 0) {
                i5 = 32;
            } else {
                i5 = 32 * s2 / s3;
            }
            graphics.setColor(0x8080FF);
            graphics.fillRect((i3 + 2) + i2, ((i4 + 2) + 32) - i5, 5, i5);
        }
    }

    /**
     * {@code c.t:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * paint_conversation_reading}: paint the current dialogue line. Set scroll region
     * 9's content rect to the dialogue window, draw the word-wrapped
     * {@code conversation_text} there (font 2), then the "more text" continuation
     * chevron (sprite 154, identity + its transform-2 mirror) below the block at
     * {@code y = conversation_region_y + font_height*rows + 10 + font_offset_table[29]}.
     */
    public static void paint_conversation_reading(Graphics graphics) {
        set_scroll_region(9, conversation_region_x, conversation_region_y,
                conversation_region_w, conversation_region_h);
        draw_text_lines(conversation_text, 9, 2, graphics);
        int i1 = conversation_region_y
                + (byte) ((font_metrics[2] >> 16) & 255) * conversation_text.length
                + 10
                + font_offset_table[29];
        graphics.setClip(conversation_region_x, conversation_region_y,
                conversation_region_w, conversation_region_h - 1);
        draw_sprite_frame(screen_width >> 1, i1, 154, 0, graphics);
        draw_sprite_frame_transformed(screen_width >> 1, i1, 154, 0, 0, 2, graphics);
    }

    /**
     * {@code c.a:(Ljavax/microedition/lcdui/Graphics;)V} — {@code paint_info_plate}:
     * the top location-banner plate (the {@code color_palette} 21/20 bevel, the 19
     * fill, the banner text in region 11, the 155/152 corner sprites), then — when an
     * interaction is offered ({@code hud_action_id >= 0}) and no quickslot modal is
     * open — the bottom action bar: the sprite-146 base, the 136/3 crest, the icon
     * rail (138 + the {@code quest_marker_icon} glyph), and the action-name plate via
     * {@code paint_conversation_header} with the {@code 315 + hud_action_id} text.
     */
    public static void paint_info_plate(Graphics graphics) {
        graphics.setClip(0, 0, screen_width, screen_height);
        graphics.setColor(color_palette[21]);
        graphics.drawRect(0, 0, screen_width - 1, hud_top_margin - 1);
        graphics.setColor(color_palette[20]);
        graphics.drawRect(1, 1, screen_width - 3, hud_top_margin - 3);
        graphics.setColor(color_palette[19]);
        graphics.fillRect(2, 2, screen_width - 4, hud_top_margin - 4);
        graphics.setColor(color_palette[18]);
        draw_text_line(location_banner, 11, 2, graphics);
        graphics.setClip(0, 0, screen_width, screen_height);
        if (load_sprite_frame_default(155) && load_sprite_frame_default(152)) {
            draw_sprite_frame(1, 1, 152, 0, graphics);
            draw_sprite_frame_transformed(screen_width - 1, 1, 152, 0, 0, 2, graphics);
            draw_sprite_frame_transformed(
                    0, hud_top_margin - sprite_meta[1673], 155, 0, 0, 0, graphics);
            draw_sprite_frame_transformed(
                    (screen_width - sprite_meta[1672]) - 1,
                    (hud_top_margin - sprite_meta[1673]) - 1,
                    152, 0, 0, 3, graphics);
        }
        if (hud_action_id < 0 || quickslot_assign_open || quickslot_use_open) {
            return;
        }
        load_sprite_frame_default(quest_marker_icon);
        draw_sprite_frame(0, screen_height, 146, 0, graphics);
        draw_sprite_frame(sprite_meta[1606] >> 1, screen_height, 136, 3, graphics);
        int rail_y = screen_height - sprite_meta[1607];
        if (quest_marker_icon >= 0) {
            draw_sprite_frame(0, rail_y, 138, 0, graphics);
            draw_sprite_frame(0 + sprite_meta[1518], rail_y, quest_marker_icon, 0, graphics);
        }
        paint_conversation_header(
                graphics, quest_marker_icon, GameShell.localized_text(315 + hud_action_id));
    }

    /**
     * {@code c.a:(Ljavax/microedition/lcdui/Graphics;ILjava/lang/String;)V} —
     * {@code paint_conversation_header}: the bottom name plate — the palette-8 fill
     * with the 6/5 bevel rects, the two 152 corner sprites (identity + the
     * transform-2 mirror), then {@code text} in scroll region 10 (font 2). Shared by
     * the conversation speaker bar and the info-plate action bar.
     */
    public static void paint_conversation_header(Graphics graphics, int portrait, String text) {
        byte by = (byte) ((font_metrics[2] >> 16) & 255);
        int x = (sprite_meta[1518] + sprite_meta[1386]) - 1;
        int w = (screen_width - x) - 1;
        int h = by + 5 + 5;
        int y = (screen_height - h) - (((sprite_meta[1387] + sprite_meta[1607]) - h) >> 1);
        graphics.setColor(color_palette[8]);
        graphics.fillRect(x, y, w, h);
        graphics.setColor(color_palette[6]);
        graphics.drawRect(x, y + 1, w - 1, h - 1);
        graphics.setColor(color_palette[5]);
        graphics.drawRect(x, y, w - 1, h - 1);
        draw_sprite_frame(x, y, 152, 0, graphics);
        draw_sprite_frame_transformed(screen_width - 1, y, 152, 0, 0, 2, graphics);
        set_scroll_region_bounds(10, x + 4, y + 4, w - 8, h - 8, 156);
        draw_text_line(text, 10, 2, graphics);
    }

    /**
     * {@code c.b:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * paint_lockpick_overlay} (nee the N-3 mislabel paint_quick_item_overlay):
     * the first-ever open (progress bit 2:1 set, 2:128 clear) shows the hint
     * conversation (name 174, line 463 by speaker 126, the world-talk path)
     * instead and latches 2:128; else the full-screen palette-3 wash, the
     * shackle caps (160) and body (161), the per-pin column (162 rails with
     * the passed-164 overlay and the current-168 marker), the passed pins'
     * tooth run (165 toward the pattern side), the pick tips (167) and shafts
     * (166, the passed pin's shaft shifted to its side), the top cap (163),
     * the pick-count chip (137 frame 6) with the " x N" caption in font 2, the
     * status bars, and the bottom-right cap (136).
     */
    public static void paint_lockpick_overlay(Graphics graphics) {
        if ((progress_mask_D[2] & 0x80) == 0 && (progress_mask_D[2] & 1) != 0) {
            conversation_name_id = 174;
            dialogue_from_world_e = true;
            start_conversation(126, 463, null);
            progress_mask_D[2] = progress_mask_D[2] | 0x80;
            return;
        }
        graphics.setClip(0, 0, screen_width, screen_height);
        graphics.setColor(color_palette[3]);
        graphics.fillRect(0, 0, screen_width, screen_height);
        int cx = screen_width >> 1;
        int pin_h = sprite_meta[1838] + 5;
        int stack_h = pin_h * lockpick_pattern_len
                + sprite_meta[1772]
                + sprite_meta[1794]
                + (sprite_meta[1805] >> 1);
        int base_y = stack_h
                + (screen_height - (stack_h + sprite_meta[1607] + sprite_meta[1387]) >> 1);
        int cap_dx = sprite_meta[1760] / sprite_meta[1765];
        draw_sprite_frame((screen_width >> 1) + 3 * cap_dx, base_y, 160, 0, graphics);
        draw_sprite_frame((screen_width >> 1) - 4 * cap_dx, base_y, 160, 1, graphics);
        graphics.setClip(10, 0, screen_width - 20, screen_width);
        draw_sprite_frame(cx, base_y, 161, 0, graphics);
        int y = base_y - sprite_meta[1772];
        int pin = 0;
        while (pin < lockpick_pattern_len) {
            boolean right = (lockpick_pattern & 1 << pin) != 0;
            int reach = lockpick_progress > pin
                    ? ((screen_width - sprite_meta[1782] >> 1) - sprite_meta[1837] - 10) >> 1
                    : (screen_width - sprite_meta[1782] >> 1) - sprite_meta[1837] - 10;
            int rail = 0;
            while (rail < pin_h) {
                draw_sprite_frame(screen_width >> 1, y - rail, 162, 0, graphics);
                if (lockpick_progress > pin) {
                    draw_sprite_frame(screen_width >> 1, y - rail, 164, 0, graphics);
                } else if (lockpick_progress == pin) {
                    draw_sprite_frame(screen_width >> 1, y, 168, 0, graphics);
                }
                rail += sprite_meta[1805];
            }
            int tip = sprite_meta[1782] >> 1;
            if (lockpick_progress > pin) {
                for (int tooth = 0; tooth < reach; tooth += sprite_meta[1815]) {
                    if (right) {
                        draw_sprite_frame((screen_width >> 1) + tip, y, 165, 0, graphics);
                    } else {
                        draw_sprite_frame_transformed(
                                (screen_width >> 1) - tip, y, 165, 0, 0, 2, graphics);
                    }
                    tip += sprite_meta[1815];
                }
            }
            int shift_l = 0;
            int shift_r = 0;
            if (lockpick_progress > pin) {
                if (right) {
                    shift_r = tip - (sprite_meta[1782] >> 1);
                } else {
                    shift_l = tip - (sprite_meta[1782] >> 1);
                }
            }
            draw_sprite_frame((screen_width >> 1) + tip - shift_l, y, 167, 0, graphics);
            draw_sprite_frame_transformed(
                    (screen_width >> 1) - tip + shift_r, y, 167, 0, 0, 2, graphics);
            int shaft = tip + sprite_meta[1837];
            int run = 0;
            while (run < reach) {
                if (lockpick_progress > pin) {
                    if (right) {
                        draw_sprite_frame_transformed(
                                (screen_width >> 1) - run - (sprite_meta[1782] >> 1)
                                        - sprite_meta[1837],
                                y,
                                166,
                                0,
                                0,
                                2,
                                graphics);
                    } else {
                        draw_sprite_frame(
                                (screen_width >> 1) + run + (sprite_meta[1782] >> 1)
                                        + sprite_meta[1837],
                                y,
                                166,
                                0,
                                graphics);
                    }
                }
                draw_sprite_frame((screen_width >> 1) + shaft, y, 166, 0, graphics);
                draw_sprite_frame_transformed(
                        (screen_width >> 1) - shaft, y, 166, 0, 0, 2, graphics);
                shaft += sprite_meta[1826];
                run += sprite_meta[1826];
            }
            y -= pin_h;
            ++pin;
        }
        draw_sprite_frame(screen_width >> 1, y - (sprite_meta[1805] >> 1), 163, 0, graphics);
        graphics.setClip(0, 0, screen_width, screen_height);
        short line_h = sprite_meta[1508];
        short chip_h = line_h;
        if (line_h < (byte) (font_metrics[2] >> 16 & 0xFF)) {
            chip_h = (byte) (font_metrics[2] >> 16 & 0xFF);
        }
        int text_y = screen_height - sprite_meta[1607] - (chip_h >> 1) - 5;
        int chip_x = screen_width
                - fonts[2].stringWidth(lockpick_caption)
                - (sprite_meta[1507] / sprite_meta[1512] >> 1)
                - 5;
        draw_sprite_frame(chip_x, text_y, 137, 6, graphics);
        graphics.setColor(color_palette[5]);
        graphics.setFont(fonts[2]);
        graphics.drawString(
                lockpick_caption,
                chip_x + (sprite_meta[1507] / sprite_meta[1512] >> 1) + (byte) (font_metrics[2] & 0xFF),
                text_y - (chip_h >> 1) + (byte) (font_metrics[2] >> 8 & 0xFF),
                20);
        paint_status_bars(graphics, 1);
        draw_sprite_frame(
                screen_width - (sprite_meta[1606] >> 1), screen_height, 136, 1, graphics);
    }

    /**
     * {@code c.d:([ILjavax/microedition/lcdui/Graphics;)V} — {@code
     * render_model}: paint the current model part's four layered attachments,
     * including channel-selected part/page variants and the horizontally
     * mirrored region arm. Retail catches every malformed-table exception and
     * leaves any earlier layers painted.
     */
    public static void render_model(int[] entity, Graphics graphics) {
        try {
            int stream = model_stream_index(entity);
            int part = p_field(entity);
            int slot = model_slot_index(entity);
            int frame = model_frame_index(entity);
            int state = model_state_index(entity);
            if ((entity[3] & 4) == 0
                    || slot == -1
                    || slot < 0
                    || slot >= model_part_streams.length
                    || model_part_streams[slot] == null) {
                return;
            }
            if (frame >= model_part_streams[slot].length || frame < 0) {
                frame = 0;
            }
            if (state >= model_part_attach[slot][frame].length || state < 0) {
                state = 0;
            }
            if (part < 0
                    || part >= 17
                    || stream * 5 < -model_part_streams[slot][frame][part].length
                    || stream * 5 >= model_part_streams[slot][frame][part].length) {
                return;
            }
            int stream_offset = 1 + stream * 5;
            for (int layer = 0; layer < 4; layer++) {
                byte attached_page = model_part_attach[slot][frame][state][part * 4 + layer];
                byte page = attached_page;
                if (attached_page != -1) {
                    short channel_b = model_frame_meta[slot][page * 6 + 2];
                    int animation = 0;
                    if (channel_b != -1) {
                        int selected_animation = model_channel_b(entity, (int) channel_b);
                        animation = selected_animation;
                        if (selected_animation == -1) {
                            animation = 0;
                        }
                    }
                    short animation_stride = model_frame_meta[slot][page * 6 + 3];
                    short channel_c = model_frame_meta[slot][page * 6 + 5];
                    if (channel_c != -1) {
                        int selected_blob = model_channel_c(entity, (int) channel_c);
                        int blob = selected_blob;
                        if (selected_blob == -1) {
                            blob = 0;
                        }
                        page = model_blob_table[slot][channel_c][blob];
                    }
                    short channel_a = model_frame_meta[slot][page * 6 + 1];
                    int variant = 0;
                    if (channel_a != -1) {
                        int selected_variant = model_channel_a(entity, (int) channel_a);
                        variant = selected_variant;
                        if (selected_variant == -1) {
                            variant = 0;
                        }
                    }
                    byte region_selector = model_part_streams[slot][frame][part][stream_offset + layer];
                    if (variant >= model_page_images[slot][page].length) {
                        variant = 0;
                    }
                    if (model_page_images[slot][page][variant] == null) {
                        set_model_channel_a(entity, channel_a, variant);
                    }
                    if (model_page_images[slot][page][variant] == null) {
                        return;
                    }
                    int world_x = entity[4] * World.tile_cell_width >> 12;
                    int world_y = entity[5] * World.tile_cell_width >> 12;
                    int screen_x = world_x - camera_x;
                    int screen_y = world_y - camera_y;
                    if (region_selector >= 0) {
                        int region_raw = region_selector * 7 + animation * animation_stride * 7;
                        int region = region_raw;
                        if (region_raw < 0 || region >= model_region_tables[slot][page].length) {
                            region = 0;
                        }
                        DirectGraphics direct = graphics instanceof DirectGraphics
                                ? (DirectGraphics) graphics
                                : DirectUtils.getDirectGraphics(graphics);
                        byte anchor_x = model_region_tables[slot][page][region + 1];
                        byte anchor_y = model_region_tables[slot][page][region + 2];
                        int clip_x = graphics.getClipX();
                        int clip_y = graphics.getClipY();
                        int clip_w = graphics.getClipWidth();
                        int clip_h = graphics.getClipHeight();
                        int draw_x = screen_x + model_region_tables[slot][page][region + 5];
                        int draw_y = screen_y + model_region_tables[slot][page][region + 6];
                        model_page_images[slot][page][variant].getWidth();
                        model_page_images[slot][page][variant].getHeight();
                        graphics.clipRect(
                                draw_x,
                                draw_y,
                                model_region_tables[slot][page][region + 3],
                                model_region_tables[slot][page][region + 4]);
                        direct.drawImage(
                                model_page_images[slot][page][variant],
                                screen_x + model_region_tables[slot][page][region + 5] + -anchor_x,
                                screen_y + model_region_tables[slot][page][region + 6] + -anchor_y,
                                20,
                                0);
                        graphics.setClip(clip_x, clip_y, clip_w, clip_h);
                    } else {
                        int region_raw = (-region_selector - 1) * 7 + animation * animation_stride * 7;
                        int region = region_raw;
                        if (region_raw < 0 || region >= model_region_tables[slot][page].length) {
                            region = 0;
                        }
                        DirectGraphics direct = graphics instanceof DirectGraphics
                                ? (DirectGraphics) graphics
                                : DirectUtils.getDirectGraphics(graphics);
                        byte source_x = model_region_tables[slot][page][region + 1];
                        byte source_y = model_region_tables[slot][page][region + 2];
                        int clip_x = graphics.getClipX();
                        int clip_y = graphics.getClipY();
                        int clip_w = graphics.getClipWidth();
                        int clip_h = graphics.getClipHeight();
                        int draw_x = screen_x
                                - model_region_tables[slot][page][region + 3]
                                - model_region_tables[slot][page][region + 5];
                        int draw_y = screen_y + model_region_tables[slot][page][region + 6];
                        int image_width = model_page_images[slot][page][variant].getWidth();
                        model_page_images[slot][page][variant].getHeight();
                        byte region_width = model_region_tables[slot][page][region + 3];
                        graphics.clipRect(
                                draw_x,
                                draw_y,
                                region_width,
                                model_region_tables[slot][page][region + 4]);
                        direct.drawImage(
                                model_page_images[slot][page][variant],
                                screen_x
                                        - model_region_tables[slot][page][region + 3]
                                        - model_region_tables[slot][page][region + 5]
                                        + -((image_width - source_x) - region_width),
                                screen_y + model_region_tables[slot][page][region + 6] + -source_y,
                                20,
                                8192);
                        graphics.setClip(clip_x, clip_y, clip_w, clip_h);
                    }
                }
            }
        } catch (Exception unused) {
        }
    }

    /**
     * {@code c.ab:()V} — {@code free_model_pages}: for each model slot whose
     * {@code model_slot_table} flag column has bit {@code 1} SET, keep it; otherwise
     * null the ten per-slot model arrays (geometry pages, images, anim/offset
     * companions), then {@code System.gc()}. The loop walks
     * {@code model_part_streams.length} slots and the resident test captures the
     * flag word into a scratch local before masking bit 0.
     */
    public static void free_model_pages() {
        int n;
        for (int i = 0; i < model_part_streams.length; i++) {
            if (((n = model_slot_table[i * 2 + 1]) & 1) != 0) {
                continue;
            }
            model_part_streams[i] = null;
            model_page_images[i] = null;
            model_region_tables[i] = null;
            model_part_attach[i] = null;
            model_image_bytes[i] = null;
            model_frame_meta[i] = null;
            model_int_matrices[i] = null;
            model_channel_bounds[i] = null;
            model_blob_table[i] = null;
            mascot_anchor_table[i] = null;
        }
        System.gc();
    }

    /** {@code c.c:([ILjavax/microedition/lcdui/Graphics;)V} — dispatch the 0x800 endpoint/height line overlay. */
    public static void paint_entity_blob(int[] entity, Graphics graphics) {
        switch ((short) (entity[14] & 0xFFFF)) {
            case 0:
                paint_entity_tapered_line(
                        entity[4], entity[5], entity[6], entity[7], entity[8], graphics);
                break;
            case 1:
                paint_entity_double_line(
                        entity[4], entity[5], entity[6], entity[7], entity[8], graphics);
                break;
        }
    }

    /** {@code c.a:(IIIIILjavax/microedition/lcdui/Graphics;)V} — the tapered style-0 line overlay. */
    public static void paint_entity_tapered_line(
            int x0, int y0, int x1, int y1, int packedHeight, Graphics graphics) {
        int sx0 = (x0 * World.tile_cell_width >> 12) - camera_x;
        int sy0 = (y0 * World.tile_cell_width >> 12) - camera_y;
        int sx1 = (x1 * World.tile_cell_width >> 12) - camera_x;
        int sy1 = (y1 * World.tile_cell_width >> 12) - camera_y;
        graphics.setColor(color_palette[1]);
        graphics.drawLine(sx0, sy0, sx1, sy1);
        sy0 -= (short) (packedHeight & 0xFFFF) * World.tile_cell_width >> 12;
        sy1 -= (short) ((packedHeight & 0xFFFF0000) >> 16) * World.tile_cell_width >> 12;
        graphics.setColor(color_palette[0]);
        graphics.drawLine(sx0, sy0, sx1, sy1);
        int x26 = (sx0 * 26 + sx1 * 6) / 32;
        int y26 = (sy0 * 26 + sy1 * 6) / 32;
        int x28 = (sx0 * 28 + sx1 * 4) / 32;
        int y28 = (sy0 * 28 + sy1 * 4) / 32;
        int x30 = (sx0 * 30 + sx1 * 2) / 32;
        int y30 = (sy0 * 30 + sy1 * 2) / 32;
        graphics.setColor(color_palette[2]);
        graphics.drawLine(
                (sx0 * 2 + sx1 * 30) / 32, (sy0 * 2 + sy1 * 30) / 32, sx1, sy1);
        graphics.setColor(color_palette[3]);
        graphics.drawLine(x26, y26, x28, y28);
        graphics.drawLine(x30, y30, sx0, sy0);
    }

    /** {@code c.b:(IIIIILjavax/microedition/lcdui/Graphics;)V} — the double style-1 line overlay. */
    public static void paint_entity_double_line(
            int x0, int y0, int x1, int y1, int packedHeight, Graphics graphics) {
        int sx0 = (x0 * World.tile_cell_width >> 12) - camera_x;
        int sy0 = (y0 * World.tile_cell_width >> 12) - camera_y;
        int sx1 = (x1 * World.tile_cell_width >> 12) - camera_x;
        int sy1 = (y1 * World.tile_cell_width >> 12) - camera_y;
        graphics.setColor(color_palette[8]);
        graphics.drawLine(sx0, sy0, sx1, sy1);
        sy0 -= (short) (packedHeight & 0xFFFF) * World.tile_cell_width >> 12;
        sy1 -= (short) ((packedHeight & 0xFFFF0000) >> 16) * World.tile_cell_width >> 12;
        graphics.setColor(color_palette[7]);
        graphics.drawLine(sx0, sy0, sx1, sy1);
        if (iabs(sx0 - sx1) > iabs(iabs(sy0 - sy1))) {
            graphics.drawLine(sx0, sy0 + 1, sx1, sy1 + 1);
        } else {
            graphics.drawLine(sx0 + 1, sy0, sx1 + 1, sy1);
        }
    }

    /** {@code c.e:([ILjavax/microedition/lcdui/Graphics;)V} — the flying-spell sprite overlay. */
    public static void paint_entity_effect(int[] entity, Graphics graphics) {
        int[] definition = def_u[(byte) (entity[6] & 0xFF)];
        short slot = (short) ((entity[2] & 0xFFFF0000) >> 16);
        boolean selected = false;
        int sprite = -1;
        int spriteFrame = -1;
        int height = -1;
        switch (definition[0]) {
            case 452:
                height = 4096;
                sprite = 173;
                spriteFrame = 0;
                selected = true;
            case 458:
                if (!selected) {
                    sprite = 180;
                    spriteFrame = 0;
                    height = 4096;
                    selected = true;
                }
            case 448:
                if (!selected) {
                    sprite = 181;
                    spriteFrame = 0;
                    height = 4096;
                }
                if ((byte) ((entity[6] >> 16) & 0xFF) == 2) {
                    if (spell_targets[slot] != null) {
                        World.entity_point(spell_targets[slot], spell_point_scratch);
                    } else {
                        spell_point_scratch[0] = entity[9];
                        spell_point_scratch[1] = entity[10];
                    }
                    int shearX = spell_point_scratch[0] - entity[4];
                    int shearY = spell_point_scratch[1] - entity[5];
                    int x = ((entity[4] * World.tile_cell_width) >> 12) - camera_x;
                    int y = (((entity[5] * World.tile_cell_width) >> 12) - camera_y)
                            - ((height * World.tile_cell_width) >> 12);
                    if (load_sprite_frame(sprite, spriteFrame)) {
                        draw_sprite_frame_sheared(
                                x, y, sprite, spriteFrame, 0, shearX, shearY, graphics);
                    }
                }
                return;
        }
    }

    /** {@code c.l:([ILjavax/microedition/lcdui/Graphics;)V} — dispatch a row from the eight-slot effect arena. */
    public static void paint_entity_overlay(int[] entity, Graphics graphics) {
        switch (entity[11]) {
            case 4: paint_flash_effect(entity, graphics); break;
            case 6: paint_burst_effect(entity, graphics); break;
            case 8: paint_glow_effect(entity, graphics); break;
            case 9: paint_heal_effect(entity, graphics); break;
            case 10: paint_falling_effect(entity, graphics); break;
            case 11: paint_rising_effect(entity, graphics); break;
            case 13: paint_levelup_effect(entity, graphics); break;
            case 14: paint_ring_effect(entity, graphics); break;
        }
    }

    /** {@code c.k:([ILjavax/microedition/lcdui/Graphics;)V} — kind-14 rotating ring. */
    public static void paint_ring_effect(int[] row, Graphics graphics) {
        int x = ((row[4] * World.tile_cell_width) >> 12) - camera_x;
        int y = (((row[5] * World.tile_cell_width) >> 12)
                - ((row[6] * World.tile_cell_width) >> 12)) - camera_y;
        int transform;
        switch ((frame_counter >> 1) & 3) {
            case 0: transform = 0; break;
            case 1: transform = 5; break;
            case 2: transform = 3; break;
            default: transform = 6; break;
        }
        if (load_sprite_frame_default(184)) {
            draw_sprite_frame_transformed(x, y, 184, 0, 0, transform, graphics);
        }
    }

    /** {@code c.j:([ILjavax/microedition/lcdui/Graphics;)V} — kind-4 sprite-182 flash. */
    public static void paint_flash_effect(int[] row, Graphics graphics) {
        int x = ((row[4] * World.tile_cell_width) >> 12) - camera_x;
        int y = (((row[5] * World.tile_cell_width) >> 12)
                - ((row[6] * World.tile_cell_width) >> 12)) - camera_y;
        int frame;
        if (!load_sprite_frame(182, 0) || (frame = 15 - row[10]) >= sprite_meta[2004]) {
            return;
        }
        draw_sprite_frame_transformed(x, y, 182, 0, frame, 0, graphics);
    }

    /** {@code c.g:([ILjavax/microedition/lcdui/Graphics;)V} — kind-6 sprite-174 burst. */
    public static void paint_burst_effect(int[] row, Graphics graphics) {
        int x = ((row[4] * World.tile_cell_width) >> 12) - camera_x;
        int y = (((row[5] * World.tile_cell_width) >> 12)
                - ((row[6] * World.tile_cell_width) >> 12)) - camera_y;
        int frame;
        if (!load_sprite_frame(174, 0) || (frame = 24 - row[10]) >= sprite_meta[1916]) {
            return;
        }
        draw_sprite_frame_transformed(x, y, 174, 0, frame, 0, graphics);
    }

    /** {@code c.b:([ILjavax/microedition/lcdui/Graphics;)V} — kind-8 sprite-183 glow. */
    public static void paint_glow_effect(int[] row, Graphics graphics) {
        int x = ((row[4] * World.tile_cell_width) >> 12) - camera_x;
        int y = (((row[5] * World.tile_cell_width) >> 12)
                - ((row[6] * World.tile_cell_width) >> 12)) - camera_y;
        int frame;
        if (!load_sprite_frame(183, 0) || (frame = 16 - row[10]) >= sprite_meta[2015]) {
            return;
        }
        draw_sprite_frame_transformed(x, y, 183, 0, frame, 0, graphics);
    }

    /** {@code c.h:([ILjavax/microedition/lcdui/Graphics;)V} — kind-9 teal particle column. */
    public static void paint_heal_effect(int[] row, Graphics graphics) {
        int x = ((row[4] * World.tile_cell_width) >> 12) - camera_x;
        int y = (((row[5] * World.tile_cell_width) >> 12)
                - ((row[6] * World.tile_cell_width) >> 12)) - camera_y;
        short slot = (short) ((row[2] & 0xFFFF0000) >> 16);
        for (int i = 0; i < 60; i += 6) {
            int weight = ((8192 - effect_particles[slot][i + 2]) - 0) * row[10];
            graphics.setColor(((((210 * weight) + (113 * (196608 - weight))) / 196608) << 16)
                    | ((((255 * weight) + (141 * (196608 - weight))) / 196608) << 8)
                    | (((253 * weight) + (140 * (196608 - weight))) / 196608));
            graphics.fillRect(
                    x + ((effect_particles[slot][i + 0] * World.tile_cell_width) >> 12),
                    (y + ((effect_particles[slot][i + 1] * World.tile_cell_width) >> 12))
                            - ((effect_particles[slot][i + 2] * World.tile_cell_width) >> 12),
                    1,
                    8);
        }
    }

    /** {@code c.a:([ILjavax/microedition/lcdui/Graphics;)V} — kind-10 falling sheared sprite. */
    public static void paint_falling_effect(int[] row, Graphics graphics) {
        int x = (((row[4] * World.tile_cell_width) >> 12)
                + (((row[6] * World.tile_cell_width) >> 12) >> 1)) - camera_x;
        int y = (((row[5] * World.tile_cell_width) >> 12)
                - ((row[6] * World.tile_cell_width) >> 12)) - camera_y;
        if (row[6] < 0) {
            return;
        }
        int nextX = x + (((-2048 * World.tile_cell_width) >> 12) >> 1);
        int nextY = y - ((-2048 * World.tile_cell_width) >> 12);
        if (load_sprite_frame_default(173)) {
            draw_sprite_frame_sheared(x, y, 173, 0, 0, nextX - x, nextY - y, graphics);
        }
    }

    /** {@code c.f:([ILjavax/microedition/lcdui/Graphics;)V} — kind-11 rising sprite. */
    public static void paint_rising_effect(int[] row, Graphics graphics) {
        int x = (((row[4] * World.tile_cell_width) >> 12)
                + ((row[7] * World.tile_cell_width) >> 12)) - camera_x;
        int y = (((row[5] * World.tile_cell_width) >> 12)
                - ((row[6] * World.tile_cell_width) >> 12)) - camera_y;
        if (load_sprite_frame_default(178)) {
            draw_sprite_frame(x, y, 178, 0, graphics);
        }
    }

    /** {@code c.i:([ILjavax/microedition/lcdui/Graphics;)V} — kind-13 yellow particle column. */
    public static void paint_levelup_effect(int[] row, Graphics graphics) {
        int x = ((row[4] * World.tile_cell_width) >> 12) - camera_x;
        int y = (((row[5] * World.tile_cell_width) >> 12)
                - ((row[6] * World.tile_cell_width) >> 12)) - camera_y;
        short slot = (short) ((row[2] & 0xFFFF0000) >> 16);
        for (int i = 0; i < 60; i += 6) {
            int weight = ((12288 - effect_particles[slot][i + 2]) - 0) * row[10];
            graphics.setColor(((((255 * weight) + (128 * (245760 - weight))) / 245760) << 16)
                    | ((((255 * weight) + (128 * (245760 - weight))) / 245760) << 8)
                    | (((0 * weight) + (0 * (245760 - weight))) / 245760));
            graphics.fillRect(
                    x + ((effect_particles[slot][i + 0] * World.tile_cell_width) >> 12),
                    (y + ((effect_particles[slot][i + 1] * World.tile_cell_width) >> 12))
                            - ((effect_particles[slot][i + 2] * World.tile_cell_width) >> 12),
                    1,
                    8);
        }
    }

    // -----------------------------------------------------------------------
    // FullCanvas / Runnable surface — NOT YET RECOVERED.
    // -----------------------------------------------------------------------

    /** {@code c.h:Ljava/lang/String;} — the message box's header line (behavioral name). */
    public static String message_box_header;

    /** {@code c.c:[Ljava/lang/String;} — the message box's word-wrapped body rows (behavioral name). */
    public static String[] message_box_body;

    /** {@code c.j:I} — {@code message_box_top}: the modal box panel's top y. */
    public static int message_box_top;

    /** {@code c.a:I} — {@code message_box_height}: the modal box panel's height. */
    public static int message_box_height;

    /** {@code c.T:I} — the body row carrying the {@code @1} price placeholder (-1 none). */
    public static int spinner_price_line = -1;

    /** {@code c.ay:I} — the body row carrying the {@code @x} count placeholder (-1 none). */
    public static int spinner_count_line = -1;

    /** {@code c.W:I} — the spinner's per-unit base value (the price multiplicand). */
    public static int spinner_base_value;

    /** {@code c.O:I} — the spinner's current quantity. */
    public static int spinner_value;

    /**
     * {@code c.paint:(Ljavax/microedition/lcdui/Graphics;)V} — the MIDlet canvas
     * paint: the world/state frame, then — under the HUD overlay and not paused —
     * the menu overlay with the conversation and message-box overlays on top.
     */
    protected final void paint(Graphics graphics) {
        render_frame(graphics);
        if (GameShell.hud_overlay_active) {
            GameShell.paint_menu(graphics);
            if (!paused) {
                if (in_conversation) {
                    paint_conversation(graphics);
                }
                if (in_message_box) {
                    paint_message_box(graphics);
                }
            }
        }
    }

    /**
     * {@code c.l:(Ljavax/microedition/lcdui/Graphics;)V} — {@code paint_message_box}.
     * Full-screen clip, the bevelled dialog frame, the header line (region 8,
     * font 2), then the body (region 7): a plain box draws it as-is; the
     * quantity-spinner box ({@code pause_key_armed}) substitutes the running
     * price ({@code spinner_base_value * spinner_value}) into the {@code @1}
     * row and the count into the {@code @x} row — mutating the rows in place,
     * drawing, and restoring them in reverse order.
     */
    public static void paint_message_box(Graphics graphics) {
        graphics.setClip(0, 0, screen_width, screen_height);
        paint_dialog_frame(graphics);
        draw_text_line(message_box_header, 8, 2, graphics);
        if (pause_key_armed) {
            String substituted;
            int span_end;
            int marker;
            String price_row = "";
            String count_row = "";
            if (spinner_price_line >= 0) {
                price_row = message_box_body[spinner_price_line];
                marker = price_row.indexOf("@1");
                span_end = price_row.lastIndexOf(64);
                if (span_end <= marker) {
                    span_end = marker + 1;
                }
                message_box_body[spinner_price_line] = substituted = price_row.substring(0, marker)
                        + spinner_base_value * spinner_value
                        + price_row.substring(span_end + 1);
            }
            if (spinner_count_line >= 0) {
                count_row = message_box_body[spinner_count_line];
                marker = count_row.indexOf("@x");
                span_end = count_row.lastIndexOf(64);
                if (span_end <= marker) {
                    span_end = marker + 1;
                }
                message_box_body[spinner_count_line] = substituted = count_row.substring(0, marker)
                        + spinner_value
                        + count_row.substring(span_end + 1);
            }
            draw_text_lines(message_box_body, 7, 2, graphics);
            if (spinner_count_line >= 0) {
                message_box_body[spinner_count_line] = count_row;
            }
            if (spinner_price_line >= 0) {
                message_box_body[spinner_price_line] = price_row;
                return;
            }
        } else {
            draw_text_lines(message_box_body, 7, 2, graphics);
        }
    }

    /**
     * {@code c.f:(Ljavax/microedition/lcdui/Graphics;)V} — {@code render_frame}:
     * the top-level pause/boot/splash/world paint dispatch.
     */
    public static void render_frame(Graphics graphics) {
        if (paused) {
            paint_pause_overlay(graphics);
            return;
        }
        graphics.setClip(0, 0, screen_width, screen_height);
        graphics.setColor(0);
        graphics.fillRect(0, 0, screen_width, screen_height);
        switch (game_state) {
            case 2:
                render_splash(graphics);
                return;
            case 1:
            case 3:
                if (load_task == null) {
                    if (game_state == 1) {
                        render_splash(graphics);
                    }
                    return;
                }
                int center_x = screen_width >> 1;
                byte line_h = (byte) ((font_metrics[1] >> 16) & 255);
                int progress = LevelLoadTask.PROGRESS_PERCENT;
                if (progress > 100) {
                    progress = 100;
                }
                graphics.setFont(fonts[1]);
                graphics.setClip(0, 0, screen_width, screen_height);
                try {
                    if (splash_image != null) {
                        graphics.setColor(color_palette[27]);
                    } else {
                        graphics.setColor(color_palette[8]);
                    }
                } catch (Exception unused) {
                    graphics.setColor(0xFFFFFF);
                }
                graphics.fillRect(0, 0, screen_width, screen_height);
                int text_y;
                if (splash_image != null) {
                    graphics.drawImage(splash_image, screen_width / 2, screen_height / 2, 3);
                    graphics.setColor(color_palette[3]);
                    text_y = (screen_height - line_h) - 20;
                } else {
                    graphics.setColor(color_palette[5]);
                    text_y = screen_height >> 1;
                }
                try {
                    graphics.drawString(
                            boot_version_text,
                            center_x + (byte) (font_metrics[1] & 255),
                            (text_y - line_h) + (byte) ((font_metrics[1] >> 8) & 255),
                            17);
                } catch (Exception unused) {
                }
                int bar_y = text_y + 5;
                graphics.drawRect(
                        center_x - ((screen_width >> 1) / 2), bar_y, screen_width >> 1, 10);
                graphics.fillRect(
                        (center_x + 2) - ((screen_width >> 1) / 2),
                        bar_y + 2,
                        (((screen_width >> 1) - 3) * progress) / 100,
                        7);
                return;
            case 6:
                synchronized (load_task.load_lock) {
                    if (player_state[11] != 0) {
                        render_world(graphics);
                    } else {
                        render_overworld(graphics);
                    }
                }
                return;
            default:
                return;
        }
    }

    /**
     * {@code c.s:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * paint_conversation_choices}: paint every wrapped choice block in scroll region
     * 10, with sprite 153 as its bullet and palette 13 behind the selected block;
     * finish with the mirrored sprite-154 continuation ornament.
     */
    public static void paint_conversation_choices(Graphics graphics) {
        set_scroll_region(10, conversation_region_x, conversation_region_y,
                conversation_region_w, conversation_region_h);
        int y = conversation_scroll_i;
        byte line_h = (byte) ((font_metrics[2] >> 16) & 255);
        int text_x = sprite_meta[1683] + 16;
        int bullet_y = ((line_h - sprite_meta[1684]) >> 1) + 5;
        for (int i = 0; i < conversation_choices.size(); i++) {
            set_scroll_region_bounds(10,
                    conversation_region_x + text_x,
                    conversation_region_y + y + 5,
                    conversation_region_w - text_x,
                    (conversation_region_h - y) + 5,
                    305);
            String[] rows = (String[]) conversation_choices.elementAt(i);
            graphics.setClip(conversation_region_x, conversation_region_y,
                    conversation_region_w, conversation_region_h - 1);
            if (i == conversation_choice_index) {
                graphics.setColor(color_palette[13]);
                graphics.fillRect(conversation_region_x, conversation_region_y + y,
                        conversation_region_w, line_h * rows.length + 10);
                graphics.setColor(color_palette[5]);
            }
            draw_sprite_frame(conversation_region_x + 8,
                    conversation_region_y + y + bullet_y, 153, 0, graphics);
            y += line_h * rows.length + 10;
            draw_text_lines(rows, 10, 2, graphics);
        }
        graphics.setClip(conversation_region_x, conversation_region_y,
                conversation_region_w, conversation_region_h - 1);
        draw_sprite_frame(screen_width >> 1,
                conversation_region_y + y + 5, 154, 0, graphics);
        draw_sprite_frame_transformed(screen_width >> 1,
                conversation_region_y + y + 5, 154, 0, 0, 2, graphics);
    }

    /**
     * {@code c.u:(Ljavax/microedition/lcdui/Graphics;)V} — {@code
     * paint_conversation}: paint the shared speaker/choice chrome, the active
     * reading or choice body, its bottom name bar, and the up/down scroll arrows.
     */
    public static void paint_conversation(Graphics graphics) {
        graphics.setClip(0, 0, screen_width, screen_height);
        boolean can_scroll_down = false;
        boolean can_scroll_up = false;
        if (conversation_choice_mode) {
            paint_screen_chrome(graphics, false, false, false, 126);
        } else {
            paint_screen_chrome(graphics, false, false, false, conversation_speaker);
        }
        graphics.setClip(conversation_region_x, conversation_region_y,
                conversation_region_w, conversation_region_h - 1);
        graphics.setColor(color_palette[5]);
        int arrow_half_w = sprite_meta[1639] / sprite_meta[1644];
        short tab_w = sprite_meta[1640];
        int arrow_y = conversation_region_y + conversation_region_h + 3;
        if (conversation_choice_mode) {
            paint_conversation_choices(graphics);
            if (conversation_scroll_i > conversation_region_h - conversation_content_height) {
                can_scroll_down = true;
            }
            if (conversation_scroll_i < 0) {
                can_scroll_up = true;
            }
            graphics.setClip(0, 0, screen_width, screen_height);
            draw_sprite_frame(conversation_region_x, arrow_y, 160, 1, graphics);
            draw_sprite_frame(sprite_meta[1606] >> 1, screen_height, 136, 3, graphics);
            paint_conversation_header(graphics, 126, GameShell.localized_text(174));
        } else {
            paint_conversation_reading(graphics);
            int text_h = conversation_text.length
                    * (byte) ((font_metrics[2] >> 16) & 255)
                    + scroll_region_table[109];
            short scroll = font_offset_table[29];
            if (scroll > conversation_region_h - text_h) {
                can_scroll_down = true;
            }
            if (scroll < 0) {
                can_scroll_up = true;
            }
            graphics.setClip(0, 0, screen_width, screen_height);
            if (!conversation_choices.isEmpty()) {
                draw_sprite_frame((conversation_region_x + conversation_region_w) - tab_w,
                        arrow_y, 160, 0, graphics);
            }
            draw_sprite_frame(sprite_meta[1606] >> 1, screen_height, 136, 3, graphics);
            paint_conversation_header(graphics, conversation_speaker,
                    GameShell.localized_text(conversation_name_id));
        }
        graphics.setClip(0, 0, screen_width, screen_height);
        int chevron_y = arrow_y + ((arrow_half_w - tab_w) >> 1);
        if (can_scroll_up) {
            draw_sprite_frame((screen_width >> 1) - arrow_half_w,
                    chevron_y, 149, 0, graphics);
        }
        if (can_scroll_down) {
            draw_sprite_frame(screen_width >> 1, chevron_y, 149, 1, graphics);
        }
    }

    /**
     * {@code c.g:(Ljavax/microedition/lcdui/Graphics;)V} — {@code paint_dialog_frame}:
     * the modal box panel. Paint the palette-6 backing, the palette-3 body + footer
     * fills, the palette-8 header strip and the palette-5 bevel rects; the two 152
     * corner sprites (identity + transform-2 mirror); when a numeric spinner is armed
     * ({@code pause_key_armed}) the 149 up/down chevrons; and the 135 soft-key sprites
     * for each live soft key ({@code != 106}). {@code i1 = sprite_meta[1486] + 5} is
     * the footer band height and {@code i2 = (byte)((font_metrics[2] >> 16) & 255) + 3}
     * the header band height.
     */
    public static void paint_dialog_frame(Graphics graphics) {
        int i1 = sprite_meta[1486] + 5;
        int i2 = (byte) ((font_metrics[2] >> 16) & 255) + 3;
        graphics.setColor(color_palette[6]);
        graphics.fillRect(0, message_box_top, screen_width, message_box_height);
        graphics.setColor(color_palette[3]);
        graphics.fillRect(3, (message_box_top + i2) + 2, screen_width - 6,
                (message_box_height - (i1 + i2)) - 2);
        graphics.fillRect(3, ((message_box_top + message_box_height) + 2) - i1,
                screen_width - 6, i1 - 5);
        graphics.setColor(color_palette[8]);
        graphics.fillRect(3, message_box_top + 3, screen_width - 6, i2 - 3);
        graphics.setColor(color_palette[5]);
        graphics.drawRect(1, message_box_top + 1, screen_width - 3, message_box_height - 3);
        graphics.drawRect(1, message_box_top + i2, screen_width - 3,
                message_box_height - (i1 + i2));
        draw_sprite_frame(1, message_box_top + 1, 152, 0, graphics);
        draw_sprite_frame_transformed(
                screen_width - 1, message_box_top + 1, 152, 0, 0, 2, graphics);
        if (pause_key_armed) {
            int i3 = sprite_meta[1639] / sprite_meta[1644];
            int cy = ((message_box_top + message_box_height) - i1) + 4;
            draw_sprite_frame((screen_width >> 1) - i3, cy, 149, 0, graphics);
            draw_sprite_frame(screen_width >> 1, cy, 149, 1, graphics);
        }
        int i4 = sprite_meta[1485] / sprite_meta[1490];
        if (soft_key_left_action != 106) {
            draw_sprite_frame(4 + (i4 >> 1),
                    (message_box_top + message_box_height) - 3, 135, 0, graphics);
        }
        if (soft_key_right_action != 106) {
            draw_sprite_frame((screen_width - 2) - (i4 >> 1),
                    (message_box_top + message_box_height) - 3, 135, 1, graphics);
        }
    }

    /** {@code c.a:(Ljava/lang/String;IILjavax/microedition/lcdui/Graphics;)V} — {@code draw_text_line}. */
    public static void draw_text_line(String text, int region, int font, Graphics graphics) {
        String[] rows = null;
        if (scroll_region_table[region * 11 + 5] == 1) {
            short flags = scroll_region_table[region * 11 + 4];
            boolean wrap = (flags & 0x20) == 32;
            if (wrap) {
                rows = GameShell.word_wrap(
                        text, fonts[font], scroll_region_table[region * 11 + 2], 0);
            } else {
                rows = new String[1];
                rows[0] = text;
            }
            draw_text_lines(rows, region, font, graphics);
        }
    }

    /** {@code c.a:([Ljava/lang/String;IILjavax/microedition/lcdui/Graphics;)V} — {@code draw_text_lines}. */
    public static void draw_text_lines(String[] rows, int region, int font, Graphics graphics) {
        if (scroll_region_table[region * 11 + 5] == 1) {
            short flags = scroll_region_table[region * 11 + 4];
            short x = scroll_region_table[region * 11];
            int y = scroll_region_table[region * 11 + 1];
            short width = scroll_region_table[region * 11 + 2];
            short height = scroll_region_table[region * 11 + 3];
            javax.microedition.lcdui.Font selected = fonts[font];
            byte lineHeight = (byte) ((font_metrics[font] >> 16) & 0xFF);
            if ((flags & 8) == 8) {
                y += (height - lineHeight) / 2;
            }
            int textHeight = rows.length * lineHeight + scroll_region_table[region * 11 + 10];
            int firstWidth = selected.stringWidth(rows[0]);
            boolean left = (flags & 1) == 1;
            boolean right = (flags & 2) == 2;
            boolean center = (flags & 4) == 4;
            boolean scroll = (flags & 16) == 16;
            boolean vertical = (flags & 64) == 64;
            int drawX = 0;
            boolean horizontalStep = font_offset_table[region * 3] != 0;
            short stepX = font_offset_table[region * 3];
            short stepY = font_offset_table[region * 3 + 1];
            boolean scrolling = false;
            int repeatOffset = -1;
            if (vertical) {
                if (scroll) {
                    if (firstWidth > width) {
                        scrolling = true;
                    } else if (stepY == 0) {
                        font_offset_table[region * 3 + 2] = 0;
                    }
                    if (textHeight > height) {
                        scrolling = true;
                    } else if (stepX == 0) {
                        font_offset_table[region * 3 + 2] = 0;
                    }
                }
            } else if (scroll) {
                int span = firstWidth - width + 20;
                short current = font_offset_table[region * 3 + 2];
                int absolute = current;
                if (current < 0) {
                    absolute = -absolute;
                }
                if (firstWidth > width) {
                    scrolling = true;
                    if (absolute >= span) {
                        repeatOffset = firstWidth + 20;
                    }
                } else if (stepY == 0) {
                    font_offset_table[region * 3 + 2] = 0;
                }
                if (textHeight > height) {
                    scrolling = true;
                    if (textHeight <= absolute) {
                        font_offset_table[region * 3 + 2] = height;
                    }
                } else if (stepX == 0) {
                    font_offset_table[region * 3 + 2] = 0;
                }
            }
            if (vertical && scrolling) {
                short current = font_offset_table[region * 3 + 2];
                int lower = height - textHeight;
                marquee_direction[region] = 0;
                if (current < lower) {
                    font_offset_table[region * 3 + 2] = (short) lower;
                    marquee_direction[region] = 1;
                }
                if (current > 0) {
                    font_offset_table[region * 3 + 2] = 0;
                    marquee_direction[region] = 2;
                }
            }
            graphics.setFont(selected);
            for (int row = 0; row < rows.length; ++row) {
                int rowWidth = selected.stringWidth(rows[row]);
                if (left) {
                    drawX = x;
                } else if (right) {
                    drawX = x + (width - rowWidth);
                } else if (center) {
                    int centered = x + ((width - rowWidth) >> 1);
                    drawX = centered;
                    if (centered < scroll_region_table[region * 11]) {
                        drawX = scroll_region_table[region * 11];
                    }
                }
                int drawY = y;
                if (horizontalStep) {
                    short currentStep = font_offset_table[region * 3];
                    stepX = currentStep;
                    if (currentStep != 0) {
                        drawX += font_offset_table[region * 3 + 2];
                        if (rowWidth > width
                                && drawX + repeatOffset <= scroll_region_table[region * 11]
                                && repeatOffset != -1) {
                            font_offset_table[region * 3 + 2] = 0;
                        }
                    }
                } else {
                    short currentStep = font_offset_table[region * 3 + 1];
                    stepY = currentStep;
                    if (currentStep != 0) {
                        drawY += font_offset_table[region * 3 + 2];
                    }
                }
                draw_string_clipped(
                        rows[row], drawX, drawY + row * lineHeight, region, font, graphics);
                if (repeatOffset > 0) {
                    draw_string_clipped(
                            rows[row],
                            drawX + repeatOffset,
                            drawY + row * lineHeight,
                            region,
                            font,
                            graphics);
                }
            }
            if (scrolling) {
                selected.stringWidth(rows[0]);
                if (vertical) {
                    return;
                }
                if (stepX != 0) {
                    short[] offsets = font_offset_table;
                    int index = region * 3 + 2;
                    offsets[index] = (short) (offsets[index] + stepX);
                } else {
                    short[] offsets = font_offset_table;
                    int index = region * 3 + 2;
                    offsets[index] = (short) (offsets[index] + stepY);
                }
            }
        }
    }

    /** {@code c.i:(I)V} — {@code boot_engine}: locale/text bootstrap and optional engine build. */
    public final void boot_engine(int op) {
        Runtime.getRuntime();
        long unused0 = 0L;
        long unused1 = 0L;
        long unused2 = 0L;
        GameShell.load_language_descriptor();
        GameShell.language_table_wanted[4] = true;
        String locale = null;
        locale = System.getProperty("microedition.locale");
        if (locale != null) {
            locale = locale.toUpperCase();
        }
        GameShell.select_language(locale);
        boot_version_text = GameShell.localized_text(396);
        boot_about_text = GameShell.localized_text(407);
        boot_about_text = boot_about_text + "\n" + GameShell.localized_text(408);
        boot_about_text = boot_about_text + " " + GameShell.localized_text(298);
        GameShell.load_promo_url();
        load_save_times();
        switch (op) {
            case 1:
                init_sprite_atlas();
                alloc_model_slots();
                GameShell.init_audio();
                load_sprite_frame_default(159);
        }
    }

    /** {@code c.g:(I)V} — {@code set_state} (instance): set the state id, run the enter dispatch. */
    public final void set_state(int state) {
        game_state = state;
        this.enter_state();
    }

    /**
     * {@code c.g:()V} — {@code enter_state}: the state-enter dispatch — 1
     * loads the master data, 5 builds the main menu and warms the loading
     * sprite, 2 resets the intro/menu surface and starts the menu music;
     * every other state (3, 4, 6, ...) enters silently.
     */
    public final void enter_state() {
        switch (game_state) {
            case 1: {
                load_master_data();
                return;
            }
            case 5: {
                GameShell.set_menu_state(0);
                load_sprite_frame_default(159);
                return;
            }
            case 2: {
                splash_image = null;
                GameShell.hud_overlay_active = false;
                GameShell.menu_flags = 0;
                GameShell.menu_selected_index = -1;
                reset_key_release_state();
                GameShell.request_sound(0);
            }
        }
    }

    /**
     * {@code c.ag:()V} — {@code update_by_state}: the run-loop update step.
     * State 1 plays the two boot slides then spawns the deferred-op-1 load
     * thread and, once it reports 100%, hands off to the main menu (state 5,
     * menu 17) after a one-second grace; state 2 steps the intro slide-show
     * with the sprite-159 fallback then ends at the main menu; state 4 exits
     * the app; state 6 — under the load lock — runs the world frame: scripts,
     * the NPC sim (outside a modal), the player move tick, and the
     * camera/projectile/particle/spell updates.
     */
    public final void update_by_state() {
        switch (game_state) {
            case 1: {
                if ((System.currentTimeMillis() >= slide_timer_ms + 3000L || slide_timer_ms == 0L)
                        && slide_index < 2) {
                    slide_timer_ms = System.currentTimeMillis();
                    try {
                        splash_image = Image.createImage("/s0" + slide_index + "." + "png");
                    } catch (Exception exception) {
                    }
                    if (++slide_index == 2) {
                        slide_timer_ms = 0L;
                        load_task = new LevelLoadTask();
                        load_task.configure_deferred_op(GameShell.canvas, 1);
                        new Thread(load_task).start();
                        boot_menu_at = -1L;
                    }
                }
                if (load_task == null || LevelLoadTask.PROGRESS_PERCENT < 100) {
                    break;
                }
                if (boot_menu_at < 0L) {
                    boot_menu_at = System.currentTimeMillis() + 1000L;
                }
                if (boot_menu_at >= System.currentTimeMillis()) {
                    break;
                }
                this.set_state(5);
                GameShell.hud_overlay_active = true;
                GameShell.set_menu_state(17);
                return;
            }
            case 2: {
                if (System.currentTimeMillis() < slide_timer_ms + 3000L && slide_timer_ms != 0L) {
                    break;
                }
                slide_timer_ms = System.currentTimeMillis();
                try {
                    splash_image = slide_index < 10
                            ? Image.createImage("/s0" + slide_index + "." + "png")
                            : Image.createImage("/s" + slide_index + "." + "png");
                    ++slide_index;
                    return;
                } catch (Exception exception) {
                    if (!slide_fallback_used) {
                        load_sprite_frame_default(159);
                        splash_image = sprite_frames[159][0];
                        slide_fallback_used = true;
                        ++slide_index;
                    } else {
                        splash_image = null;
                        this.set_state(5);
                        GameShell.set_menu_state(0);
                        GameShell.hud_overlay_active = true;
                    }
                    return;
                }
            }
            case 4: {
                GameShell.instance.destroyApp(false);
                return;
            }
            case 6: {
                Object lock = load_task.load_lock;
                synchronized (lock) {
                    if (!GameShell.hud_overlay_active || GameShell.current_menu_id > 17) {
                        run_scripts();
                        if (!in_message_box && !in_conversation) {
                            update_npcs();
                        }
                        player_move_tick();
                        update_camera();
                        update_projectiles();
                        update_particles();
                        update_spells();
                    }
                    return;
                }
            }
        }
    }

    /**
     * {@code c.L:()V} — {@code run_scripts}: with a trigger table loaded, walk
     * the four active script slots top-down and run every armed one.
     */
    public static void run_scripts() {
        if (triggers != null && triggers.length > 0) {
            int slot = 4;
            while (--slot >= 0) {
                int[] regs = active_scripts[slot];
                if (regs[0] == 0) {
                    continue;
                }
                run_script_action(regs, slot);
            }
        }
    }

    /**
     * {@code c.a:(I)V} (jadx {@code m82a}) — {@code spawn_death_loot}: turn the dying
     * creature {@code index} into a lootable corpse. Reserve the next
     * {@code container_contents} slot (seed head -1, count 0; advance the
     * {@code World.tally_c} cursor), then prepend the creature's carried gear onto
     * that slot's item chain: its two weapon slots (cols 14/15, category-0 picks
     * gated by the {@code def_e} affix flag / the pick's own 0x20000 flag / a coin
     * flip), its third equip slot (col 16, category-1/{@code def_p}), its two
     * equipped-item references (cols 17/18, whose low half selects the
     * {@code placement_objects}/{@code placement_category_2}/{@code placement_items}
     * table by type 2/3/5), a carried object (col 19, {@code placement_objects}), and
     * its gold (col 28, a fresh {@code placement_objects} row whose col-4 tier follows
     * the equipped weapon's class). Finally stamp the slot into the corpse's own col-17
     * low half and the collected count into the slot's high half — the pointer
     * {@code pick_object_at_tile} later reads to open the corpse.
     */
    public static void spawn_death_loot(int index) {
        // Locals 1 and 2 are set to 0 and never read (faithful to the bytecode's dead stores).
        int unused1 = 0;
        int unused2 = 0;
        int slot = World.tally_c;
        int count = 0;
        container_contents[slot] = container_contents[slot] & 0xFFFF0000;
        container_contents[slot] = container_contents[slot] | 0xFFFF;
        container_contents[slot] = container_contents[slot] & 0xFFFF;
        container_contents[slot] = container_contents[slot] | 0;
        World.tally_c = World.tally_c + 1;

        int equip0 = npc_entities[index][14];
        if (equip0 >= 0) {
            if ((def_e[placement_category_0[equip0][4]][3] & 1) != 0
                    || (placement_category_0[equip0][3] & 0x20000) != 0
                    || GameShell.random_below(100) >= 50) {
                short def0 = (short) (placement_category_0[equip0][2] & 0xFFFF);
                short head = (short) (container_contents[slot] & 0xFFFF);
                int[] linked = World.entities[def0];
                linked[1] = linked[1] & 0xFFFF0000;
                int[] linked2 = World.entities[def0];
                linked2[1] = linked2[1] | head & 0xFFFF;
                container_contents[slot] = container_contents[slot] & 0xFFFF0000;
                container_contents[slot] = container_contents[slot] | def0 & 0xFFFF;
                ++count;
            }
        }

        int equip1 = npc_entities[index][15];
        if (equip1 >= 0) {
            if ((def_e[placement_category_0[equip1][4]][3] & 1) != 0
                    || (placement_category_0[equip1][3] & 0x20000) != 0
                    || GameShell.random_below(100) >= 50) {
                short def1 = (short) (placement_category_0[equip1][2] & 0xFFFF);
                short head = (short) (container_contents[slot] & 0xFFFF);
                int[] linked = World.entities[def1];
                linked[1] = linked[1] & 0xFFFF0000;
                int[] linked2 = World.entities[def1];
                linked2[1] = linked2[1] | head & 0xFFFF;
                container_contents[slot] = container_contents[slot] & 0xFFFF0000;
                container_contents[slot] = container_contents[slot] | def1 & 0xFFFF;
                ++count;
            }
        }

        int equip2 = npc_entities[index][16];
        if (equip2 >= 0) {
            if ((def_p[placement_category_1[equip2][4]][3] & 1) != 0
                    || (placement_category_1[equip2][3] & 0x20000) != 0
                    || GameShell.random_below(100) >= 50) {
                short def2 = (short) (placement_category_1[equip2][2] & 0xFFFF);
                short head = (short) (container_contents[slot] & 0xFFFF);
                int[] linked = World.entities[def2];
                linked[1] = linked[1] & 0xFFFF0000;
                int[] linked2 = World.entities[def2];
                linked2[1] = linked2[1] | head & 0xFFFF;
                container_contents[slot] = container_contents[slot] & 0xFFFF0000;
                container_contents[slot] = container_contents[slot] | def2 & 0xFFFF;
                ++count;
            }
        }

        for (int j = 0; j < 2; ++j) {
            short type = (short) (npc_entities[index][17 + j] & 0xFFFF);
            short ref = (short) ((npc_entities[index][17 + j] & 0xFFFF0000) >> 16);
            if (type < 0 || ref < 0) {
                continue;
            }
            int def3 = -1;
            if (type == 2) {
                def3 = (short) (placement_objects[ref][2] & 0xFFFF);
            } else if (type == 3) {
                def3 = (short) (placement_category_2[ref][2] & 0xFFFF);
            } else if (type == 5) {
                def3 = (short) (placement_items[ref][2] & 0xFFFF);
            }
            if (def3 < 0) {
                continue;
            }
            short head = (short) (container_contents[slot] & 0xFFFF);
            int[] linked = World.entities[def3];
            linked[1] = linked[1] & 0xFFFF0000;
            int[] linked2 = World.entities[def3];
            linked2[1] = linked2[1] | head & 0xFFFF;
            container_contents[slot] = container_contents[slot] & 0xFFFF0000;
            container_contents[slot] = container_contents[slot] | (short) def3 & 0xFFFF;
            ++count;
        }

        if (npc_entities[index][19] > 0) {
            short def4 = (short) (placement_objects[npc_entities[index][19]][2] & 0xFFFF);
            short head = (short) (container_contents[slot] & 0xFFFF);
            int[] linked = World.entities[def4];
            linked[1] = linked[1] & 0xFFFF0000;
            int[] linked2 = World.entities[def4];
            linked2[1] = linked2[1] | head & 0xFFFF;
            container_contents[slot] = container_contents[slot] & 0xFFFF0000;
            container_contents[slot] = container_contents[slot] | def4 & 0xFFFF;
            ++count;
        }

        if (npc_entities[index][28] > 0) {
            int row = free_instance_row(placement_objects);
            placement_objects[row][6] = npc_entities[index][28];
            for (int k = 0; k < 2; ++k) {
                if (npc_entities[index][14 + k] >= 0) {
                    int cls = weapon_class(placement_category_0[npc_entities[index][14 + k]]);
                    if (cls == 2) {
                        placement_objects[row][4] = 1;
                        break;
                    } else if (cls == 3) {
                        placement_objects[row][4] = 2;
                        break;
                    }
                }
            }
            short def5 = (short) (placement_objects[row][2] & 0xFFFF);
            short head = (short) (container_contents[slot] & 0xFFFF);
            int[] linked = World.entities[def5];
            linked[1] = linked[1] & 0xFFFF0000;
            int[] linked2 = World.entities[def5];
            linked2[1] = linked2[1] | head & 0xFFFF;
            container_contents[slot] = container_contents[slot] & 0xFFFF0000;
            container_contents[slot] = container_contents[slot] | def5 & 0xFFFF;
            ++count;
        }

        int[] corpse = npc_entities[index];
        corpse[17] = corpse[17] & 0xFFFF0000;
        int[] corpse2 = npc_entities[index];
        corpse2[17] = corpse2[17] | (short) slot & 0xFFFF;
        container_contents[slot] = container_contents[slot] & 0xFFFF;
        container_contents[slot] = container_contents[slot] | (short) count << 16 & 0xFFFF0000;
    }

    /**
     * {@code c.c:(I)Z} — {@code handle_entity_death}: true while the entity is
     * dead (HP low short &lt;= 0). The death pose and a non-looping anim step
     * run every call; the once-only commit marks the corpse passive/hidden,
     * re-stamps the occupancy, sets the persistent per-level kill bit, spawns
     * the loot, plays the def's death sound, restarts the region music and
     * fires trigger 15 when the last counted enemy fell, and fires the type-4
     * per-entity death trigger — the ending-arming wire.
     */
    public static boolean handle_entity_death(int index) {
        if ((short) (npc_entities[index][12] & 0xFFFF) > 0) {
            return false;
        }
        set_anim(npc_entities[index], 16);
        advance_model_anim(npc_entities[index], false);
        if ((npc_entities[index][13] & 2) == 0) {
            int[] mark = npc_entities[index];
            mark[13] = mark[13] | 2;
            int[] hide = npc_entities[index];
            hide[3] = hide[3] | 0x8000;
            register_in_occupancy_grid(npc_entities[index], true);
            if (player_state[11] >= 0) {
                int map = player_state[11];
                enemies_killed_mask[map] = enemies_killed_mask[map] | 1 << index;
            }
            spawn_death_loot(index);
            GameShell.request_sound(npc_defs[npc_entities[index][11]][28]);
            if (!entity_def_type_is_hostile(index) && --active_enemy_count <= 0) {
                GameShell.stop_all_sounds();
                GameShell.request_sound(region_music_track);
                dispatch_trigger(15, 0, 0, 0, 0, false);
            }
            dispatch_trigger(4, index, 0, 0, 0, false);
        }
        return true;
    }

    /**
     * {@code c.a:(I[I)Z} — {@code can_target}: is the AI link from creature
     * {@code index} to {@code target} still engageable. The player target
     * ({@code col3 & 0x10}) holds while this creature is not fleeing and the
     * player is alive; a creature target ({@code col3 & 0x20}) holds unless it
     * is dead ({@code col13 & 2}) or hidden ({@code col3 & 0x10000}), and then
     * only if at least one side is not fleeing. Anything else: no.
     */
    public static boolean can_target(int index, int[] target) {
        if ((target[3] & 0x10) != 0) {
            return (npc_entities[index][13] & 0x80) == 0 && (short) (player_state[12] & 0xFFFF) > 0;
        }
        if ((target[3] & 0x20) != 0) {
            if ((target[13] & 2) != 0 || (target[3] & 0x10000) != 0) {
                return false;
            }
            return (npc_entities[index][13] & 0x80) == 0 || (target[13] & 0x80) == 0;
        }
        return false;
    }

    /**
     * {@code c.a:(IIZ)I} — {@code attack_decision}: commit the swing. Stores the
     * target id in col 20's HIGH half, then tries each worn slot (col 14 main hand
     * — a commit clears {@code col13 & 0x2000} — then col 15 off hand — sets it):
     * the slot rearms col 29 from its weapon's range and commits when the caller's
     * scratch distance is within that range squared; a ranged class (2/3)
     * additionally needs a clear shot to the target, ammo (col 28), and
     * {@code !in_reach}, spending one ammo. The commit picks the weapon attack
     * pose and returns the weapon class. Unarmed (both slots -1): col 29 back to
     * {@code def[29]}, return 5. Otherwise -1 (no swing).
     */
    public static int attack_decision(int index, int target, boolean in_reach) {
        int kind;
        boolean commit;
        int reach;
        int slot;
        int[] armed = npc_entities[index];
        armed[20] = armed[20] & 0xFFFF;
        int[] armed2 = npc_entities[index];
        armed2[20] = armed2[20] | (short) target << 16 & 0xFFFF0000;
        long dist = dist_sq(dist_scratch_v, dist_scratch_y);
        if (npc_entities[index][14] >= 0) {
            slot = npc_entities[index][14];
            npc_entities[index][29] = reach = weapon_range(placement_category_0[slot]);
            if (dist <= (long) (reach * reach)) {
                commit = true;
                kind = weapon_class(placement_category_0[slot]);
                if (kind == 2 || kind == 3) {
                    if (!World.has_clear_shot(npc_entities[index], World.entities[target])
                            || npc_entities[index][28] <= 0
                            || in_reach) {
                        commit = false;
                    } else {
                        int[] ammo = npc_entities[index];
                        ammo[28] = ammo[28] - 1;
                    }
                }
                if (commit) {
                    weapon_anim_select(index, entity_descriptor(placement_category_0[slot]));
                    int[] hand = npc_entities[index];
                    hand[13] = hand[13] & 0xFFFFDFFF;
                    return kind;
                }
            }
        }
        if (npc_entities[index][15] >= 0) {
            slot = npc_entities[index][15];
            npc_entities[index][29] = reach = weapon_range(placement_category_0[slot]);
            if (dist <= (long) (reach * reach)) {
                commit = true;
                kind = weapon_class(placement_category_0[slot]);
                if (kind == 2 || kind == 3) {
                    if (!World.has_clear_shot(npc_entities[index], World.entities[target])
                            || npc_entities[index][28] <= 0
                            || in_reach) {
                        commit = false;
                    } else {
                        int[] ammo2 = npc_entities[index];
                        ammo2[28] = ammo2[28] - 1;
                    }
                }
                if (commit) {
                    weapon_anim_select(index, entity_descriptor(placement_category_0[slot]));
                    int[] hand2 = npc_entities[index];
                    hand2[13] = hand2[13] | 0x2000;
                    return kind;
                }
            }
        }
        if (npc_entities[index][14] == -1 && npc_entities[index][15] == -1) {
            npc_entities[index][29] = npc_defs[npc_entities[index][11]][29];
            return 5;
        }
        return -1;
    }

    /**
     * {@code c.b:(I[I)V} — {@code weapon_anim_select}: pick creature {@code index}'s
     * attack pose from the model anim-state map by the weapon def's class (col 15).
     */
    public static void weapon_anim_select(int index, int[] weapon_def) {
        if (weapon_def == null) {
            return;
        }
        int slot = model_slot_index(npc_entities[index]);
        byte frame = model_anim_state_map[slot][0];
        int state = 0;
        switch (weapon_def[15]) {
            case 0:
                frame = model_anim_state_map[slot][1];
                break;
            case 1:
                int stateCount = 0;
                if (model_anim_state_map[slot][2] < model_part_attach[slot].length) {
                    stateCount = model_part_attach[slot][model_anim_state_map[slot][2]].length;
                }
                if (weapon_def[16] > stateCount) {
                    frame = model_anim_state_map[slot][1];
                    break;
                }
                frame = model_anim_state_map[slot][2];
                break;
            case 2:
                frame = model_anim_state_map[slot][3];
                break;
            case 3:
                frame = model_anim_state_map[slot][4];
        }
        state = weapon_def[16];
        if (frame >= model_frame_count(npc_entities[index])) {
            frame = 0;
        }
        set_model_frame(npc_entities[index], frame);
        if (state >= model_state_count(npc_entities[index])) {
            state = 0;
        }
        set_model_state(npc_entities[index], state);
    }

    /**
     * {@code c.m:(I)Z} — {@code apply_melee_attack}: the per-tick melee/contact
     * application for creature {@code index}. A no-op returning {@code false}
     * unless the creature holds the attacking flag ({@code col13 & 0x10}, armed
     * by {@code attack_decision}). When the attack animation reaches its end
     * ({@link #advance_model_anim} returns {@code true} this tick) the hit lands:
     * resolve the weapon slot (off-hand {@code col15} when {@code col13 & 0x2000}
     * is set, else main-hand {@code col14}) to a {@code placement_category_0} row,
     * run {@link #compute_and_apply_damage} against the linked target
     * ({@code World.entities[col20 low short]}), store its cooldown in
     * {@code col21}, clear the attacking flag, and return {@code false}. Returns
     * {@code true} only when the animation has NOT ended (the caller keeps
     * stepping it).
     */
    public static boolean apply_melee_attack(int index) {
        if ((npc_entities[index][13] & 16) == 0) {
            return false;
        }
        if (advance_model_anim(npc_entities[index], true)) {
            int[] weapon = null;
            int slot = 0;
            if ((npc_entities[index][13] & 8192) == 0) {
                slot = npc_entities[index][14];
            } else {
                slot = npc_entities[index][15];
            }
            if (slot >= 0) {
                weapon = placement_category_0[slot];
            }
            short target = (short) (npc_entities[index][20] & 65535);
            npc_entities[index][21] =
                compute_and_apply_damage(npc_entities[index], World.entities[target], weapon);
            npc_entities[index][13] &= -17;
            return false;
        }
        return true;
    }

    /**
     * {@code c.b:(I)V} — {@code commit_patrol_path}: clear creature {@code index}'s
     * footprint stamps from every waypoint of its {@code creature_aux} path (the
     * owner byte must match), restoring the cells passable. A null path is a no-op.
     */
    public static void commit_patrol_path(int index) {
        if (creature_aux[index] != null) {
            int[] descriptor = entity_descriptor(npc_entities[index]);
            int fw = (short) (descriptor[3] & 0xFFFF) - (short) (descriptor[2] & 0xFFFF) >> 11;
            int fh =
                    (short) ((descriptor[3] & 0xFFFF0000) >> 16)
                                    - (short) ((descriptor[2] & 0xFFFF0000) >> 16)
                            >> 11;
            for (int i = 0; i < creature_aux[index].length; ++i) {
                int wy;
                int wx = (short) (creature_aux[index][i] & 0xFFFF);
                for (int j = wy = (short) ((creature_aux[index][i] & 0xFFFF0000) >> 16);
                        j <= wy + fh;
                        ++j) {
                    for (int k = wx; k <= wx + fw; ++k) {
                        if ((byte)
                                        (tile_render[j * World.tile_grid_width * 2 * 3 + k * 3 + 2] >> 16
                                                & 0xFF)
                                != index) {
                            continue;
                        }
                        int c1 = j * World.tile_grid_width * 2 * 3 + k * 3 + 2;
                        tile_render[c1] = tile_render[c1] & 0xFFFF;
                        int c2 = j * World.tile_grid_width * 2 * 3 + k * 3 + 2;
                        tile_render[c2] = tile_render[c2] | 0xFFFF0000;
                    }
                }
            }
        }
    }

    /**
     * {@code c.e:(III)V} — {@code mark_node}: set the A* node state ({@code S[+1]}
     * high short) at {@code (x, y)}; out-of-grid coordinates are a no-op.
     */
    public static void mark_node(int x, int y, int state) {
        if (x < 0 || y < 0 || y >= World.tile_grid_height * 2 || x >= World.tile_grid_width * 2) {
            return;
        }
        int c1 = y * World.tile_grid_width * 2 * 3 + x * 3 + 1;
        tile_render[c1] = tile_render[c1] & 0xFFFF;
        int c2 = y * World.tile_grid_width * 2 * 3 + x * 3 + 1;
        tile_render[c2] = tile_render[c2] | (short) state << 16 & 0xFFFF0000;
    }

    /**
     * {@code c.a:(IIIIIIII)V} — {@code write_node}: write an A* node at
     * {@code (x, y)} — {@code S[+0]} = f | g&lt;&lt;16, {@code S[+1]} = h | state&lt;&lt;16 —
     * and its parent via {@code World.write_node_parent}; out-of-grid is a no-op.
     */
    public static void write_node(int x, int y, int f, int g, int h, int state, int px, int py) {
        if (x < 0 || y < 0 || y >= World.tile_grid_height * 2 || x >= World.tile_grid_width * 2) {
            return;
        }
        int c1 = y * World.tile_grid_width * 2 * 3 + x * 3 + 0;
        tile_render[c1] = tile_render[c1] & 0xFFFF0000;
        int c2 = y * World.tile_grid_width * 2 * 3 + x * 3 + 0;
        tile_render[c2] = tile_render[c2] | (short) f & 0xFFFF;
        int c3 = y * World.tile_grid_width * 2 * 3 + x * 3 + 0;
        tile_render[c3] = tile_render[c3] & 0xFFFF;
        int c4 = y * World.tile_grid_width * 2 * 3 + x * 3 + 0;
        tile_render[c4] = tile_render[c4] | (short) g << 16 & 0xFFFF0000;
        int c5 = y * World.tile_grid_width * 2 * 3 + x * 3 + 1;
        tile_render[c5] = tile_render[c5] & 0xFFFF0000;
        int c6 = y * World.tile_grid_width * 2 * 3 + x * 3 + 1;
        tile_render[c6] = tile_render[c6] | (short) h & 0xFFFF;
        int c7 = y * World.tile_grid_width * 2 * 3 + x * 3 + 1;
        tile_render[c7] = tile_render[c7] & 0xFFFF;
        int c8 = y * World.tile_grid_width * 2 * 3 + x * 3 + 1;
        tile_render[c8] = tile_render[c8] | (short) state << 16 & 0xFFFF0000;
        World.write_node_parent(x, y, px, py);
    }

    /**
     * {@code c.b:(IZ)V} — {@code acquire_target}: scan for a combat target within
     * the def's aggro radius ({@code def[11] * 4096}): the player first (for a
     * non-counted creature that is not fleeing), then — with {@code scan_pack} —
     * the hostile/pack-flagged creatures of another faction, or (a counted or
     * fleeing creature) any non-counted creature. Stores the winner's combat tile
     * in col 22 and its entity id in col 20's low half ({@code 0xFFFF} = none);
     * when the link CHANGED (vs col 20's high half) it rearms the weapon attack
     * range (col 29 from the worn col-14 item) and the col-26 anim timer.
     */
    public static void acquire_target(int index, boolean scan_pack) {
        int[] def = npc_defs[npc_entities[index][11]];
        long range = def[11] * 4096;
        short found = -1;
        dist_scratch_v[0] = npc_entities[index][4];
        dist_scratch_v[1] = npc_entities[index][5];
        if ((npc_entities[index][13] & 0x80) == 0 && !entity_def_type_is_hostile(index)) {
            dist_scratch_y[0] = player_state[4];
            dist_scratch_y[1] = player_state[5];
            long d = dist_sq(dist_scratch_v, dist_scratch_y);
            if (d <= range * range && (short) (player_state[12] & 0xFFFF) > 0) {
                npc_entities[index][22] = entity_combat_tile(player_state);
                found = (short) (player_state[2] & 0xFFFF);
            }
        }
        if (scan_pack && (npc_entities[index][13] & 0x80) == 0) {
            for (int i = 0; i < npc_entities.length; ++i) {
                if (i == index
                        || (npc_defs[npc_entities[i][11]][13] & 8) == 0
                                && !entity_def_type_is_hostile(i)
                        || (short) (npc_defs[npc_entities[i][11]][1] & 0xFFFF)
                                        == (short) (def[1] & 0xFFFF)
                                && (npc_entities[index][13] & 0x80) == 0) {
                    continue;
                }
                dist_scratch_y[0] = npc_entities[i][4];
                dist_scratch_y[1] = npc_entities[i][5];
                long d = dist_sq(dist_scratch_v, dist_scratch_y);
                if (d > range * range || !can_target(index, npc_entities[i])) {
                    continue;
                }
                npc_entities[index][22] = entity_combat_tile(npc_entities[i]);
                found = (short) (npc_entities[i][2] & 0xFFFF);
                break;
            }
        } else if (entity_def_type_is_hostile(index) || (npc_entities[index][13] & 0x80) != 0) {
            for (int i = 0; i < npc_entities.length; ++i) {
                if (i == index || entity_def_type_is_hostile(i)) {
                    continue;
                }
                dist_scratch_y[0] = npc_entities[i][4];
                dist_scratch_y[1] = npc_entities[i][5];
                long d = dist_sq(dist_scratch_v, dist_scratch_y);
                if (d > range * range || !can_target(index, npc_entities[i])) {
                    continue;
                }
                npc_entities[index][22] = entity_combat_tile(npc_entities[i]);
                found = (short) (npc_entities[i][2] & 0xFFFF);
                break;
            }
        }
        if (found >= 0) {
            int[] unsettle = npc_entities[index];
            unsettle[13] = unsettle[13] & 0xFFFFFDFF;
            int[] link = npc_entities[index];
            link[20] = link[20] & 0xFFFF0000;
            int[] link2 = npc_entities[index];
            link2[20] = link2[20] | (short) found & 0xFFFF;
        } else {
            int[] none = npc_entities[index];
            none[20] = none[20] & 0xFFFF0000;
            int[] none2 = npc_entities[index];
            none2[20] = none2[20] | 0xFFFF;
            int[] unflag = npc_entities[index];
            unflag[13] = unflag[13] & 0xFFFF7FFF;
        }
        if (found != (short) ((npc_entities[index][20] & 0xFFFF0000) >> 16)) {
            int slot = npc_entities[index][14];
            if (slot >= 0) {
                npc_entities[index][29] = weapon_range(placement_category_0[slot]);
            }
            npc_entities[index][26] = 0x150000;
            int[] rearm = npc_entities[index];
            rearm[13] = rearm[13] & 0xFFFF7FFF;
        }
    }

    /** {@code c.a:(IIIIZZ)Z} — test a double-resolution occupancy cell and optional footprint. */
    public static boolean can_occupy_tile(int index, int kind, int x, int y, boolean strict, boolean diagonal) {
        if (x < 0
                || y < 0
                || y >= World.tile_grid_height * 2
                || x >= World.tile_grid_width * 2
                || (tile_render[(y * World.tile_grid_width * 2 * 3) + (x * 3) + 2]
                                & 0xC000)
                        == 0x8000
                || (tile_render[(y * World.tile_grid_width * 2 * 3) + (x * 3) + 2]
                                & 0xC000)
                        == 0x4000) {
            return false;
        }
        if (strict) {
            World.entity_point(npc_entities[index], World.scratch_q);
            int[] descriptor = entity_descriptor(npc_entities[index]);
            int max_x =
                    x
                            + (((short) (descriptor[3] & 0xFFFF)
                                            - (short) (descriptor[2] & 0xFFFF))
                                    >> 11);
            int max_y =
                    y
                            + (((short) ((descriptor[3] & 0xFFFF0000) >> 16)
                                            - (short) ((descriptor[2] & 0xFFFF0000) >> 16))
                                    >> 11);
            for (int cell_x = x; cell_x <= max_x; ++cell_x) {
                for (int cell_y = y; cell_y <= max_y; ++cell_y) {
                    if (!can_occupy_tile(index, kind, cell_x, cell_y, false, diagonal)) {
                        return false;
                    }
                }
            }
        }
        if (!diagonal
                || (short)
                                ((tile_render[
                                                        (y * World.tile_grid_width * 2 * 3)
                                                                + (x * 3)
                                                                + 2]
                                                & 0xFFFF0000)
                                        >> 16)
                        < 0) {
            return true;
        }
        byte resident =
                (byte)
                        ((tile_render[
                                                        (y * World.tile_grid_width * 2 * 3)
                                                                + (x * 3)
                                                                + 2]
                                                >> 16)
                                        & 0xFF);
        int priority =
                (byte)
                                ((tile_render[
                                                                (y * World.tile_grid_width * 2 * 3)
                                                                        + (x * 3)
                                                                        + 2]
                                                        >> 24)
                                                & 0xFF)
                        - npc_entities[resident][24];
        return resident == index || priority < 0 || priority < kind || priority > kind;
    }

    /**
     * {@code c.a:([I[I)J} — {@code dist_sq}: the squared distance between two
     * fixed-point points; the deltas subtract as int (wrapping) before widening.
     */
    public static long dist_sq(int[] a, int[] b) {
        long dx = a[0] - b[0];
        long dy = a[1] - b[1];
        return dx * dx + dy * dy;
    }

    /**
     * {@code c.e:(I)V} — {@code move_toward_target}: move creature {@code index}
     * toward its target — the col-22 waypoint centre, or (a {@code col13 & 0x40}
     * patrol follower) the col-24 waypoint of its {@code creature_aux} path offset
     * back by the descriptor anchor. A non-follower whose straight line is clipped
     * (los mask 4128) diverts to {@code pathfind_divert}. NEAR (within one def-speed
     * step): {@code move_entity} straight there; a follower then clears its
     * footprint stamps, steps col 24, and either walks out the path (drop the flag,
     * commit, the col0-args trigger 14) or probes the next waypoint, re-pathing when
     * blocked; a plain mover clears col 22 and fires the scripted-order (0x10000)
     * arrival trigger. FAR: one normalized step — unlink, advance, re-gate the tile,
     * link, latch the facing, walk-animate; a blocked step reverts, unstamps the
     * occupancy, re-links, idles, and diverts to the re-path.
     */
    public static void move_toward_target(int index) {
        int t;
        int tx = ((short) (npc_entities[index][22] & 0xFFFF) << 11) + 2048;
        int ty = ((short) ((npc_entities[index][22] & 0xFFFF0000) >> 16) << 11) + 2048;
        int[] descriptor = entity_descriptor(npc_entities[index]);
        if ((npc_entities[index][13] & 0x40) != 0) {
            t = npc_entities[index][24];
            tx = (short) (creature_aux[index][t] & 0xFFFF) << 11;
            ty = (short) ((creature_aux[index][t] & 0xFFFF0000) >> 16) << 11;
            tx -= (short) (descriptor[2] & 0xFFFF);
            ty -= (short) ((descriptor[2] & 0xFFFF0000) >> 16);
        }
        t = npc_entities[index][4];
        int sy = npc_entities[index][5];
        int dx = tx;
        int dy = ty;
        if ((npc_entities[index][13] & 0x40) == 0
                && World.los_clear_default(t, sy, dx, dy, 4128, los_scratch_e) != -2) {
            pathfind_divert(index);
            return;
        }
        int speed = descriptor[9];
        dist_scratch_v[0] = t;
        dist_scratch_v[1] = sy;
        dist_scratch_y[0] = dx - t;
        dist_scratch_y[1] = dy - sy;
        dist_scratch_q[0] = dx;
        dist_scratch_q[1] = dy;
        if (dist_sq(dist_scratch_v, dist_scratch_q) <= (long) (speed * speed)) {
            World.move_entity(npc_entities[index], dx, dy, 0);
            if ((npc_entities[index][13] & 0x40) != 0) {
                int fx = (short) (npc_entities[index][0] & 0xFFFF) * 2;
                int fy = (short) ((npc_entities[index][0] & 0xFFFF0000) >> 16) * 2;
                int fx2 = fx + ((short) (descriptor[3] & 0xFFFF) - (short) (descriptor[2] & 0xFFFF) >> 11);
                int fy2 = fy
                        + ((short) ((descriptor[3] & 0xFFFF0000) >> 16)
                                        - (short) ((descriptor[2] & 0xFFFF0000) >> 16)
                                >> 11);
                for (int i = fy; i <= fy2; ++i) {
                    for (int j = fx; j <= fx2; ++j) {
                        if (!in_range(0, World.tile_grid_height * 2, i)
                                || !in_range(0, World.tile_grid_width * 2, j)
                                || (byte) (tile_render[i * World.tile_grid_width * 2 * 3 + j * 3 + 2] >> 16
                                                & 0xFF)
                                        != index) {
                            continue;
                        }
                        int c1 = i * World.tile_grid_width * 2 * 3 + j * 3 + 2;
                        tile_render[c1] = tile_render[c1] & 0xFFFF;
                        int c2 = i * World.tile_grid_width * 2 * 3 + j * 3 + 2;
                        tile_render[c2] = tile_render[c2] | 0xFFFF0000;
                    }
                }
                int[] step = npc_entities[index];
                step[24] = step[24] + 1;
                if (npc_entities[index][24] >= creature_aux[index].length) {
                    npc_entities[index][22] = -1;
                    int[] done = npc_entities[index];
                    done[13] = done[13] & 0xFFFFFFBF;
                    commit_patrol_path(index);
                    if ((npc_entities[index][13] & 0x10000) == 0) {
                        return;
                    }
                    int[] fired = npc_entities[index];
                    fired[13] = fired[13] & 0xFFFEFFFF;
                    int[] fired2 = npc_entities[index];
                    fired2[13] = fired2[13] & 0xFFFDFFFF;
                    dispatch_trigger(
                            14,
                            index,
                            (short) (npc_entities[index][0] & 0xFFFF),
                            (short) ((npc_entities[index][0] & 0xFFFF0000) >> 16),
                            0,
                            false);
                    return;
                }
                fx = (short) (creature_aux[index][npc_entities[index][24]] & 0xFFFF);
                fy = (short) ((creature_aux[index][npc_entities[index][24]] & 0xFFFF0000) >> 16);
                register_in_occupancy_grid(npc_entities[index], true);
                if (!can_occupy_tile(index, 1, fx, fy, true, false)) {
                    npc_entities[index][22] = creature_aux[index][creature_aux[index].length - 1];
                    pathfind_divert(index);
                }
                register_in_occupancy_grid(npc_entities[index], false);
                return;
            }
            npc_entities[index][22] = -1;
            if ((npc_entities[index][13] & 0x10000) == 0) {
                return;
            }
            int[] arrived = npc_entities[index];
            arrived[13] = arrived[13] & 0xFFFEFFFF;
            int[] arrived2 = npc_entities[index];
            arrived2[13] = arrived2[13] & 0xFFFDFFFF;
            dispatch_trigger(
                    14,
                    index,
                    (short) (npc_entities[index][0] & 0xFFFF),
                    (short) ((npc_entities[index][0] & 0xFFFF0000) >> 16),
                    0,
                    false);
            return;
        }
        if ((npc_entities[index][3] & 2) != 0) {
            World.unlink_entity(npc_entities[index]);
        }
        normalize_step(dist_scratch_y, speed, dist_scratch_q);
        int[] moved = npc_entities[index];
        moved[4] = moved[4] + dist_scratch_q[0];
        int[] moved2 = npc_entities[index];
        moved2[5] = moved2[5] + dist_scratch_q[1];
        int tile = entity_combat_tile(npc_entities[index]);
        short cx = (short) (tile & 0xFFFF);
        short cy = (short) ((tile & 0xFFFF0000) >> 16);
        npc_entities[index][0] =
                (short) (npc_entities[index][4] >> 12) & 0xFFFF
                        | (short) (npc_entities[index][5] >> 12) << 16 & 0xFFFF0000;
        if ((npc_entities[index][13] & 0x40) == 0 && !can_occupy_tile(index, 0, cx, cy, true, false)) {
            int[] revert = npc_entities[index];
            revert[4] = revert[4] - dist_scratch_q[0];
            int[] revert2 = npc_entities[index];
            revert2[5] = revert2[5] - dist_scratch_q[1];
            npc_entities[index][0] =
                    (short) (npc_entities[index][4] >> 12) & 0xFFFF
                            | (short) (npc_entities[index][5] >> 12) << 16 & 0xFFFF0000;
            register_in_occupancy_grid(npc_entities[index], false);
            World.link_entity(npc_entities[index]);
            set_anim(npc_entities[index], 0 + (short) (npc_entities[index][27] & 0xFFFF));
            pathfind_divert(index);
            return;
        }
        World.link_entity(npc_entities[index]);
        int face = facing(dist_scratch_y[0], dist_scratch_y[1]);
        if ((short) ((npc_entities[index][27] & 0xFFFF0000) >> 16) == face) {
            int[] latch = npc_entities[index];
            latch[27] = latch[27] & 0xFFFF0000;
            int[] latch2 = npc_entities[index];
            latch2[27] = latch2[27] | (short) face & 0xFFFF;
        }
        int[] latch3 = npc_entities[index];
        latch3[27] = latch3[27] & 0xFFFF;
        int[] latch4 = npc_entities[index];
        latch4[27] = latch4[27] | (short) face << 16 & 0xFFFF0000;
        face = (short) (npc_entities[index][27] & 0xFFFF);
        set_anim(npc_entities[index], 4 + face);
    }

    /** {@code c.a:(III)Z} — {@code in_range}: {@code lo <= v < hi}. */
    public static boolean in_range(int lo, int hi, int v) {
        return v >= lo && v < hi;
    }

    /**
     * {@code c.r:([I)I} — {@code vec_magnitude}: the overflow-guarded vector
     * length via {@code msqrt} (a long square-sum; on int overflow pre-scale
     * {@code >> 8}, re-scale the root {@code << 4}); vectors longer than 2
     * forward to the 3-D companion.
     */
    public static int vec_magnitude(int[] v) {
        if (v.length > 2) {
            return vec_magnitude_3d(v);
        }
        long jx = v[0];
        long jy = v[1];
        long sum = jx * jx + jy * jy;
        int i = (int) sum;
        boolean scaled = false;
        if (sum != i) {
            i = (int) ((sum + 128) >> 8);
            scaled = true;
        }
        int root = msqrt(i);
        if (scaled) {
            root <<= 4;
        }
        return root;
    }

    /**
     * {@code c.t:([I)I} — {@code vec_magnitude_3d}: the 3-D companion (G-33 — the
     * ledger's old {@code entity_tile_y} was a consumerless misname): the
     * three-square sum with {@code >> 10} pre-scale / {@code << 5} re-scale;
     * length <= 2 forwards back to {@code vec_magnitude}.
     */
    public static int vec_magnitude_3d(int[] v) {
        if (v.length <= 2) {
            return vec_magnitude(v);
        }
        long jx = v[0];
        long jy = v[1];
        long jz = v[2];
        long sum = jx * jx + jy * jy + jz * jz;
        int i = (int) sum;
        boolean scaled = false;
        if (sum != i) {
            i = (int) ((sum + 512) >> 10);
            scaled = true;
        }
        int root = msqrt(i);
        if (scaled) {
            root <<= 5;
        }
        return root;
    }

    /**
     * {@code c.a:([I[I)V} — {@code normalize_vec}: the unit vector of {@code v}
     * scaled by 256 into {@code out}, or all zeros for a zero magnitude.
     */
    public static void normalize_vec(int[] v, int[] out) {
        int mag = vec_magnitude(v);
        if (mag != 0) {
            for (int i = 0; i < v.length; i++) {
                out[i] = (v[i] << 8) / mag;
            }
            return;
        }
        for (int i = 0; i < v.length; i++) {
            out[i] = 0;
        }
    }

    /** {@code c.a:([II[I)V} — {@code normalize_step}: {@code normalize_vec(delta) * speed >> 8} into {@code out}. */
    public static void normalize_step(int[] delta, int speed, int[] out) {
        normalize_vec(delta, out);
        for (int i = 0; i < out.length; i++) {
            out[i] = out[i] * speed >> 8;
        }
    }

    /**
     * {@code c.f:(I)Z} — {@code flee_reposition}: when a linked creature's target
     * tile is blocked, scan the tiles within its attack range (col 29) around the
     * target's combat tile for the NEAREST occupiable one and store it as the new
     * col-22 waypoint. Returns whether one was found.
     */
    public static boolean flee_reposition(int index) {
        short link = (short) (npc_entities[index][20] & 0xFFFF);
        int range = npc_entities[index][29];
        int radius = range >> 11;
        range *= range;
        int best = -1;
        long best_dist = -1L;
        if (link >= 0) {
            int self = entity_combat_tile(npc_entities[index]);
            int goal = entity_combat_tile(World.entities[link]);
            dist_scratch_v[0] = (short) (self & 0xFFFF) << 11;
            dist_scratch_v[1] = (short) ((self & 0xFFFF0000) >> 16) << 11;
            int fw = 0;
            int fh = 0;
            if ((World.entities[link][3] & 0x10) != 0) {
                fw = 1;
                fh = 1;
            } else {
                int[] descriptor = entity_descriptor(World.entities[link]);
                fw = (short) (descriptor[3] & 0xFFFF) - (short) (descriptor[2] & 0xFFFF) >> 11;
                fh =
                        (short) ((descriptor[3] & 0xFFFF0000) >> 16)
                                        - (short) ((descriptor[2] & 0xFFFF0000) >> 16)
                                >> 11;
            }
            dist_scratch_q[0] = (short) (goal & 0xFFFF) << 11;
            dist_scratch_q[1] = (short) ((goal & 0xFFFF0000) >> 16) << 11;
            for (int i = -radius; i <= radius + fw; ++i) {
                for (int j = -radius; j <= radius + fh; ++j) {
                    if (j == 0 && i == 0) {
                        continue;
                    }
                    int cx = (short) (goal & 0xFFFF) + i;
                    int cy = (short) ((goal & 0xFFFF0000) >> 16) + j;
                    dist_scratch_y[0] = cx << 11;
                    dist_scratch_y[1] = cy << 11;
                    long from_self = dist_sq(dist_scratch_y, dist_scratch_v);
                    long from_goal = dist_sq(dist_scratch_y, dist_scratch_q);
                    if (from_goal > (long) range
                            || !can_occupy_tile(index, 1, cx, cy, true, false)
                            || from_self >= best_dist && best_dist != -1L) {
                        continue;
                    }
                    best = (short) cx & 0xFFFF | (short) cy << 16 & 0xFFFF0000;
                    best_dist = from_self;
                }
            }
        }
        if (best >= 0) {
            npc_entities[index][22] = best;
            return true;
        }
        return false;
    }

    /**
     * {@code c.g:(I)Z} — {@code pathfind_divert}: the Manhattan-heuristic A* re-path
     * a blocked straight-line move diverts to. Clears the per-node state, stamps the
     * mover (and, when its link is the player, the player), validates or repositions
     * the target tile, then expands 8-neighbours ({@code write_node}) closing the
     * min-f open node each pass (250 passes max). On success it back-traces the
     * parent chain into a fresh {@code creature_aux} waypoint row, stamps each
     * waypoint's footprint owner/index bytes, and turns the creature into a
     * {@code col13 & 0x40} patrol follower. Every give-up arm fires the scripted-order
     * (0x10000) trigger 14 with the HALVED double-res target tile.
     */
    public static boolean pathfind_divert(int index) {
        int t2;
        int t;
        int x;
        int y;
        for (y = 0; y < World.tile_grid_height * 2; ++y) {
            for (x = 0; x < World.tile_grid_width * 2; ++x) {
                int c1 = y * World.tile_grid_width * 2 * 3 + x * 3 + 1;
                tile_render[c1] = tile_render[c1] & 0xFFFF;
                int c2 = y * World.tile_grid_width * 2 * 3 + x * 3 + 1;
                tile_render[c2] = tile_render[c2] | 0;
            }
        }
        register_in_occupancy_grid(npc_entities[index], true);
        if ((short) (npc_entities[index][20] & 0xFFFF) == 0) {
            register_in_occupancy_grid(player_state, true);
        }
        y = entity_combat_tile(npc_entities[index]);
        x = (short) (y & 0xFFFF);
        int sy = (y & 0xFFFF0000) >> 16;
        short tx = (short) (npc_entities[index][22] & 0xFFFF);
        int ty = (npc_entities[index][22] & 0xFFFF0000) >> 16;
        if (!can_occupy_tile(index, 1, tx, ty, true, false)) {
            if ((short) (npc_entities[index][20] & 0xFFFF) >= 0) {
                if (!flee_reposition(index)) {
                    register_in_occupancy_grid(npc_entities[index], false);
                    register_in_occupancy_grid(player_state, false);
                    npc_entities[index][22] = -1;
                    npc_entities[index][20] = -1;
                    return false;
                }
                tx = (short) (npc_entities[index][22] & 0xFFFF);
                ty = (short) ((npc_entities[index][22] & 0xFFFF0000) >> 16);
            } else {
                if ((npc_entities[index][13] & 0x10000) != 0) {
                    int[] halt = npc_entities[index];
                    halt[13] = halt[13] & 0xFFFEFFFF;
                    int[] halt2 = npc_entities[index];
                    halt2[13] = halt2[13] & 0xFFFDFFFF;
                    dispatch_trigger(14, index, tx / 2, ty / 2, 0, false);
                }
                npc_entities[index][22] = -1;
                return false;
            }
        }
        short gcost = 0;
        int h = (Math.abs(tx - x) + Math.abs(ty - sy)) * 10;
        int f = 0 + h;
        int nx = 0;
        int ny = 0;
        int minx = World.tile_grid_width;
        int miny = World.tile_grid_height;
        int maxx = -1;
        int maxy = -1;
        boolean found = false;
        write_node(x, sy, f, 0, h, 2, -1, -1);
        if (x == tx && sy == ty) {
            if ((npc_entities[index][13] & 0x10000) != 0) {
                int[] there = npc_entities[index];
                there[13] = there[13] & 0xFFFEFFFF;
                int[] there2 = npc_entities[index];
                there2[13] = there2[13] & 0xFFFDFFFF;
                dispatch_trigger(14, index, tx / 2, ty / 2, 0, false);
            }
            npc_entities[index][22] = -1;
            return false;
        }
        int passes = 0;
        while (!found) {
            int t3;
            for (t = -1; t < 2; ++t) {
                for (t2 = -1; t2 < 2; ++t2) {
                    t3 = gcost / 6 + 1;
                    nx = x + t;
                    ny = sy + t2;
                    if (!can_occupy_tile(index, t3, nx, ny, true, true)
                            || (short)
                                            ((tile_render[ny * World.tile_grid_width * 2 * 3 + nx * 3 + 1]
                                                            & 0xFFFF0000)
                                                    >> 16)
                                    == 2) {
                        continue;
                    }
                    gcost =
                            t != 0 && t2 != 0
                                    ? (short)
                                            ((short)
                                                            ((tile_render[
                                                                            sy * World.tile_grid_width * 2 * 3
                                                                                    + x * 3
                                                                                    + 0]
                                                                            & 0xFFFF0000)
                                                                    >> 16)
                                                    + 7)
                                    : (short)
                                            ((short)
                                                            ((tile_render[
                                                                            sy * World.tile_grid_width * 2 * 3
                                                                                    + x * 3
                                                                                    + 0]
                                                                            & 0xFFFF0000)
                                                                    >> 16)
                                                    + 5);
                    if ((short)
                                            ((tile_render[ny * World.tile_grid_width * 2 * 3 + nx * 3 + 1]
                                                            & 0xFFFF0000)
                                                    >> 16)
                                    == 1
                            && gcost
                                    > (short)
                                            ((tile_render[ny * World.tile_grid_width * 2 * 3 + nx * 3 + 0]
                                                            & 0xFFFF0000)
                                                    >> 16)) {
                        continue;
                    }
                    h = (Math.abs(tx - nx) + Math.abs(ty - ny)) * 10;
                    f = gcost + h;
                    if (nx < minx) {
                        minx = nx;
                    } else if (nx > maxx) {
                        maxx = nx;
                    }
                    if (ny < miny) {
                        miny = ny;
                    } else if (ny > maxy) {
                        maxy = ny;
                    }
                    write_node(nx, ny, f, gcost, h, 1, x, sy);
                }
            }
            t = -1;
            for (t2 = minx; t2 <= maxx; ++t2) {
                for (t3 = miny; t3 <= maxy; ++t3) {
                    if ((short)
                                            ((tile_render[t3 * World.tile_grid_width * 2 * 3 + t2 * 3 + 1]
                                                            & 0xFFFF0000)
                                                    >> 16)
                                    != 1
                            || t <= (int)
                                            (tile_render[t3 * World.tile_grid_width * 2 * 3 + t2 * 3 + 0]
                                                    & 0xFFFF)
                                    && t >= 0) {
                        continue;
                    }
                    t = (short) (tile_render[t3 * World.tile_grid_width * 2 * 3 + t2 * 3 + 0] & 0xFFFF);
                    x = t2;
                    sy = t3;
                }
            }
            if (t == -1 || passes > 250) {
                int[] settle = npc_entities[index];
                settle[13] = settle[13] & 0xFFFFFEFF;
                int[] settle2 = npc_entities[index];
                settle2[13] = settle2[13] | 0x200;
                npc_entities[index][30] = 20;
                register_in_occupancy_grid(npc_entities[index], false);
                register_in_occupancy_grid(player_state, false);
                if ((npc_entities[index][13] & 0x10000) != 0) {
                    int[] gone = npc_entities[index];
                    gone[13] = gone[13] & 0xFFFEFFFF;
                    int[] gone2 = npc_entities[index];
                    gone2[13] = gone2[13] & 0xFFFDFFFF;
                    dispatch_trigger(14, index, tx / 2, ty / 2, 0, false);
                }
                return false;
            }
            mark_node(x, sy, 2);
            if (x == tx && sy == ty) {
                found = true;
            }
            ++passes;
        }
        t = 0;
        t2 = 0;
        while (t < 0x7F007F) {
            t = World.node_parent(x, sy);
            x = (short) (t & 0xFFFF);
            sy = (short) ((t & 0xFFFF0000) >> 16);
            ++t2;
        }
        commit_patrol_path(index);
        if (creature_aux[index] == null || creature_aux[index].length != t2 - 1) {
            if (t2 > 1) {
                creature_aux[index] = new int[t2 - 1];
            } else {
                register_in_occupancy_grid(npc_entities[index], false);
                register_in_occupancy_grid(player_state, false);
                if ((npc_entities[index][13] & 0x10000) != 0) {
                    int[] close = npc_entities[index];
                    close[13] = close[13] & 0xFFFEFFFF;
                    int[] close2 = npc_entities[index];
                    close2[13] = close2[13] & 0xFFFDFFFF;
                    dispatch_trigger(14, index, tx / 2, ty / 2, 0, false);
                }
                npc_entities[index][22] = -1;
                return false;
            }
        }
        x = tx;
        sy = ty;
        int[] descriptor = entity_descriptor(npc_entities[index]);
        int fw = (short) (descriptor[3] & 0xFFFF) - (short) (descriptor[2] & 0xFFFF) >> 11;
        int fh =
                (short) ((descriptor[3] & 0xFFFF0000) >> 16)
                                - (short) ((descriptor[2] & 0xFFFF0000) >> 16)
                        >> 11;
        while (t2 > 1) {
            creature_aux[index][t2 - 2] = (short) x & 0xFFFF | (short) sy << 16 & 0xFFFF0000;
            for (int i = sy; i <= sy + fh; ++i) {
                for (int j = x; j <= x + fw; ++j) {
                    int c1 = i * World.tile_grid_width * 2 * 3 + j * 3 + 2;
                    tile_render[c1] = tile_render[c1] & 0xFF00FFFF;
                    int c2 = i * World.tile_grid_width * 2 * 3 + j * 3 + 2;
                    tile_render[c2] = tile_render[c2] | (byte) index << 16 & 0xFF0000;
                    int c3 = i * World.tile_grid_width * 2 * 3 + j * 3 + 2;
                    tile_render[c3] = tile_render[c3] & 0xFFFFFF;
                    int c4 = i * World.tile_grid_width * 2 * 3 + j * 3 + 2;
                    tile_render[c4] = tile_render[c4] | (byte) (t2 - 2) << 24 & 0xFF000000;
                }
            }
            t = World.node_parent(x, sy);
            x = (short) (t & 0xFFFF);
            sy = (short) ((t & 0xFFFF0000) >> 16);
            --t2;
        }
        npc_entities[index][24] = 0;
        int[] follow = npc_entities[index];
        follow[13] = follow[13] | 0x40;
        if (npc_entities[index][22] == -1) {
            npc_entities[index][22] = creature_aux[index][0];
        }
        register_in_occupancy_grid(npc_entities[index], false);
        return true;
    }

    /**
     * {@code c.h:(III)V} — {@code spawn_heal_effect} (kind 9): the 24-frame
     * ten-particle teal column following entity {@code ref}.
     */
    public static void spawn_heal_effect(int x, int y, int ref) {
        int[] row = table_o[effect_cursor];
        row[3] = row[3] & ~0x10000;
        table_o[effect_cursor][4] = x;
        table_o[effect_cursor][5] = y;
        table_o[effect_cursor][6] = 0;
        table_o[effect_cursor][7] = 0;
        table_o[effect_cursor][8] = 0;
        table_o[effect_cursor][9] = 0;
        table_o[effect_cursor][10] = 24;
        table_o[effect_cursor][11] = 9;
        table_o[effect_cursor][12] = ref;
        for (int i = 0; i < 60; i += 6) {
            effect_particles[effect_cursor][i + 0] = (short) (GameShell.random_below(4096) - 2048);
            effect_particles[effect_cursor][i + 1] = (short) (GameShell.random_below(4096) - 2048);
            effect_particles[effect_cursor][i + 2] = (short) (GameShell.random_below(8192) + 0);
            effect_particles[effect_cursor][i + 3] = 0;
            effect_particles[effect_cursor][i + 4] = 0;
            effect_particles[effect_cursor][i + 5] = 0;
        }
        World.place_entity(table_o[effect_cursor], x >> 12, y >> 12);
        ++effect_cursor;
        effect_cursor %= 8;
    }

    /** {@code c.r:[I} — {@code effect_color_scratch_r}: the flash spawner's never-read triple (dead stores). */
    public static int[] effect_color_scratch_r = new int[3];

    /** {@code c.U:[I} — {@code effect_color_scratch_u}: the burst spawner's never-read triple (dead stores). */
    public static int[] effect_color_scratch_u = new int[3];

    /**
     * {@code c.b:(IIIIII)V} — {@code spawn_flash_effect} (kind 4; the aging
     * sprite-182 flash): a 15-frame burst at a random phase; the direction
     * triple dead-stores into the never-read scratch.
     */
    public static void spawn_flash_effect(int x, int y, int z, int dx, int dy, int dz) {
        int[] row = table_o[effect_cursor];
        row[3] = row[3] & ~0x10000;
        table_o[effect_cursor][4] = x;
        table_o[effect_cursor][5] = y;
        table_o[effect_cursor][6] = z;
        table_o[effect_cursor][7] = 0;
        table_o[effect_cursor][8] = 0;
        table_o[effect_cursor][9] = 0;
        table_o[effect_cursor][10] = 15;
        table_o[effect_cursor][11] = 4;
        table_o[effect_cursor][12] = GameShell.random_nonnegative();
        effect_color_scratch_r[0] = dx;
        effect_color_scratch_r[1] = dy;
        effect_color_scratch_r[2] = dz;
        World.place_entity(table_o[effect_cursor], x >> 12, y >> 12);
        ++effect_cursor;
        effect_cursor %= 8;
    }

    /**
     * {@code c.a:(IIIIII)V} — {@code spawn_burst_effect} (kind 6; the aging
     * sprite-174 burst): a 24-frame burst; the direction triple dead-stores.
     */
    public static void spawn_burst_effect(int x, int y, int z, int dx, int dy, int dz) {
        int[] row = table_o[effect_cursor];
        row[3] = row[3] & ~0x10000;
        table_o[effect_cursor][4] = x;
        table_o[effect_cursor][5] = y;
        table_o[effect_cursor][6] = z;
        table_o[effect_cursor][7] = 0;
        table_o[effect_cursor][8] = 0;
        table_o[effect_cursor][9] = 0;
        table_o[effect_cursor][10] = 24;
        table_o[effect_cursor][11] = 6;
        table_o[effect_cursor][12] = 0;
        effect_color_scratch_u[0] = dx;
        effect_color_scratch_u[1] = dy;
        effect_color_scratch_u[2] = dz;
        World.place_entity(table_o[effect_cursor], x >> 12, y >> 12);
        ++effect_cursor;
        effect_cursor %= 8;
    }

    /** {@code c.a:(IIII)V} — {@code spawn_glow_effect} (kind 8; the sprite-183 glow following {@code ref}). */
    public static void spawn_glow_effect(int x, int y, int z, int ref) {
        int[] row = table_o[effect_cursor];
        row[3] = row[3] & ~0x10000;
        table_o[effect_cursor][4] = x;
        table_o[effect_cursor][5] = y;
        table_o[effect_cursor][6] = z;
        table_o[effect_cursor][7] = 0;
        table_o[effect_cursor][8] = 0;
        table_o[effect_cursor][9] = 0;
        table_o[effect_cursor][10] = 16;
        table_o[effect_cursor][11] = 8;
        table_o[effect_cursor][12] = ref;
        World.place_entity(table_o[effect_cursor], x >> 12, y >> 12);
        ++effect_cursor;
        effect_cursor %= 8;
    }

    /**
     * {@code c.e:(II)V} — {@code spawn_falling_effect} (kind 10): a 40-frame
     * faller seeded within ±4096 of {@code (x, y)} at height 16384 — but placed
     * into the grid at the UNSHIFTED {@code (x, y)} tile (the retail split).
     */
    public static void spawn_falling_effect(int x, int y) {
        int[] row = table_o[effect_cursor];
        row[3] = row[3] & ~0x10000;
        table_o[effect_cursor][4] = x + GameShell.random_below(8192) - 4096;
        table_o[effect_cursor][5] = y + GameShell.random_below(8192) - 4096;
        table_o[effect_cursor][6] = 16384;
        table_o[effect_cursor][7] = 0;
        table_o[effect_cursor][8] = 0;
        table_o[effect_cursor][9] = 0;
        table_o[effect_cursor][10] = 40;
        table_o[effect_cursor][11] = 10;
        table_o[effect_cursor][12] = 0;
        World.place_entity(table_o[effect_cursor], x >> 12, y >> 12);
        ++effect_cursor;
        effect_cursor %= 8;
    }

    /**
     * {@code c.d:(III)V} — {@code spawn_rising_effect} (kind 11; the wobbling
     * sprite-178 riser): the height starts at 8192, or a MODEL target's Mascot
     * frame anchor.
     */
    public static void spawn_rising_effect(int x, int y, int ref) {
        int h = 8192;
        if (ref != -1 && (World.entities[ref][3] & 4) != 0) {
            h = -((mascot_frame_anchor(World.entities[ref], true)[1] << 12)
                    / World.tile_cell_width);
        }
        int[] row = table_o[effect_cursor];
        row[3] = row[3] & ~0x10000;
        table_o[effect_cursor][4] = x;
        table_o[effect_cursor][5] = y;
        table_o[effect_cursor][6] = h;
        table_o[effect_cursor][7] = 0;
        table_o[effect_cursor][8] = 512;
        table_o[effect_cursor][9] = 0;
        table_o[effect_cursor][10] = 20;
        table_o[effect_cursor][11] = 11;
        table_o[effect_cursor][12] = ref;
        World.place_entity(table_o[effect_cursor], x >> 12, y >> 12);
        ++effect_cursor;
        effect_cursor %= 8;
    }

    /** {@code c.a:(III)V} — {@code spawn_ring_effect} (kind 14): a 20-frame ring following {@code ref}. */
    public static void spawn_ring_effect(int x, int y, int ref) {
        int[] row = table_o[effect_cursor];
        row[3] = row[3] & ~0x10000;
        table_o[effect_cursor][4] = x;
        table_o[effect_cursor][5] = y;
        table_o[effect_cursor][6] = 0;
        table_o[effect_cursor][7] = 0;
        table_o[effect_cursor][8] = 0;
        table_o[effect_cursor][9] = 0;
        table_o[effect_cursor][10] = 20;
        table_o[effect_cursor][11] = 14;
        table_o[effect_cursor][12] = ref;
        World.place_entity(table_o[effect_cursor], x >> 12, y >> 12);
        step_ring_effect(table_o[effect_cursor]);
        ++effect_cursor;
        effect_cursor %= 8;
    }

    /**
     * {@code c.w:()V} — {@code update_npcs}: the per-frame NPC-AI switch. For
     * every active, live creature: advance the swing cooldown and the packed
     * col-26 target-anim timer; run the flee (0x80) expiry that also unlinks
     * the mutual target; run the timed-flee (0x200) countdown; skip the
     * scripted-idle (col-13 bit 8); the def-0x200 panic self-heal drinks a
     * carried type-2 potion on the low-HP RNG gates; the LINKED arm validates
     * the target, computes both centres, resolves the weapon-derived reach,
     * and either starts a swing (facing, attack pose, the pack alarm, the
     * patrol commit), keeps closing in (the 12+facing lunge pose within
     * range), gives up (unlink + the 21-frame amnesty), re-aims the waypoint,
     * or leashes back to the spawn tile by the def-flag-scaled radius; the
     * un-linked arm acquires a target and idles/wanders (the 20..50-frame
     * jittered random step over can_occupy_tile); a committed pursuer
     * periodically re-evaluates the path and steps toward its waypoint; and
     * every arm ends with the model animation advance.
     */
    public static void update_npcs() {
        for (int i = 0; i < npc_entities.length; ++i) {
            long dist;
            int t4;
            int t3;
            int t2;
            int t1;
            boolean pack_flag;
            int[] entity = npc_entities[i];
            int[] def = npc_defs[entity[11]];
            int flags13 = npc_entities[i][13];
            if ((npc_entities[i][3] & 0x10000) != 0 || handle_entity_death(i)) {
                continue;
            }
            boolean hostile_type = entity_def_type_is_hostile(i);
            boolean fleeing = (flags13 & 0x80) != 0;
            boolean scripted_idle = (flags13 & 8) != 0;
            boolean linked = (short) (npc_entities[i][20] & 0xFFFF) >= 0;
            boolean pursuing = npc_entities[i][22] >= 0 || (flags13 & 0x40) != 0;
            boolean unused = false;
            boolean passive_kind = ((def[13] & 1) != 0 || (def[13] & 2) != 0 || (def[13] & 4) != 0)
                    && def[27] == 0;
            boolean wounded = (short) ((npc_entities[i][12] & 0xFFFF0000) >> 16) > 0
                    && (short) (npc_entities[i][12] & 0xFFFF) * 100
                                    / (short) ((npc_entities[i][12] & 0xFFFF0000) >> 16)
                            < 50;
            boolean critical = (short) ((npc_entities[i][12] & 0xFFFF0000) >> 16) > 0
                    && (short) (npc_entities[i][12] & 0xFFFF) * 100
                                    / (short) ((npc_entities[i][12] & 0xFFFF0000) >> 16)
                            < 20;
            boolean panicked = false;
            boolean pack = pack_flag = (def[13] & 0x80) != 0;
            if (npc_entities[i][21] >= 0) {
                int[] cool = npc_entities[i];
                cool[21] = cool[21] - 1;
            }
            int anim_hi = (npc_entities[i][26] & 0xFFFF0000) >> 16;
            int anim_lo = npc_entities[i][26] & 0xFFFF;
            if (anim_hi >= 0 && linked) {
                if (--anim_hi < 0) {
                    anim_hi = 20;
                    ++anim_lo;
                }
                npc_entities[i][26] = (short) anim_lo & 0xFFFF | (short) anim_hi << 16 & 0xFFFF0000;
            }
            if (fleeing) {
                if (npc_entities[i][25] <= 0) {
                    int[] unflee = npc_entities[i];
                    unflee[13] = unflee[13] & 0xFFFFFF7F;
                    t4 = npc_entities[i][20] & 0xFFFF;
                    if (t4 >= 0) {
                        World.entities[t4][20] = -1;
                        World.entities[t4][22] = -1;
                        npc_entities[i][20] = -1;
                        npc_entities[i][22] = -1;
                        continue;
                    }
                }
                int[] tick = npc_entities[i];
                tick[25] = tick[25] - 1;
            }
            if ((flags13 & 0x200) != 0 && (world_flag_n || npc_entities[i][30] > 0)) {
                int[] tick2 = npc_entities[i];
                tick2[30] = tick2[30] - 1;
                if (world_flag_n || npc_entities[i][30] <= 0) {
                    int[] unflee2 = npc_entities[i];
                    unflee2[13] = unflee2[13] & 0xFFFFFDFF;
                    npc_entities[i][20] = -1;
                    npc_entities[i][22] = -1;
                    npc_entities[i][30] = 0;
                    continue;
                }
            }
            if (scripted_idle) {
                continue;
            }
            if ((def[13] & 0x200) != 0) {
                if (critical && GameShell.random_below(100) < 60) {
                    panicked = true;
                } else if (wounded && GameShell.random_below(100) < 25) {
                    panicked = true;
                }
                if (panicked) {
                    panicked = false;
                    for (t4 = 0; t4 < 2; ++t4) {
                        t3 = (npc_entities[i][17 + t4] & 0xFFFF0000) >> 16;
                        short kind = (short) (npc_entities[i][17 + t4] & 0xFFFF);
                        t2 = kind;
                        if (kind != 2 || t3 < 0) {
                            continue;
                        }
                        t1 = 0;
                        int[] potion = entity_descriptor(placement_objects[t3]);
                        if (potion[6] != 0 || potion[3] <= 0) {
                            continue;
                        }
                        apply_stat_delta(potion[6], potion[3], true, false, npc_entities[i]);
                        npc_entities[i][17 + t4] = -1;
                        panicked = true;
                        set_target_plate(combat_target);
                        spawn_heal_effect(
                                npc_entities[i][4],
                                npc_entities[i][5],
                                (short) (npc_entities[i][2] & 0xFFFF));
                        npc_entities[i][21] = 20;
                        break;
                    }
                    if (panicked) {
                        continue;
                    }
                }
            }
            if (linked) {
                t4 = entity[20] & 0xFFFF;
                int[] target = World.entities[t4];
                if (can_target(i, target)) {
                    int facing_dy;
                    int facing_dx;
                    int decided;
                    int reach_kind;
                    t2 = entity_combat_tile(entity);
                    t1 = entity_combat_tile(World.entities[t4]);
                    dist_scratch_v[0] = (short) (t2 & 0xFFFF) << 11;
                    dist_scratch_v[1] = (short) ((t2 & 0xFFFF0000) >> 16) << 11;
                    dist_scratch_y[0] = (short) (t1 & 0xFFFF) << 11;
                    dist_scratch_y[1] = (short) ((t1 & 0xFFFF0000) >> 16) << 11;
                    int reach = def[29];
                    int reach_sq = def[29] * def[29];
                    if (entity[14] >= 0) {
                        reach = weapon_range(placement_category_0[entity[14]]);
                        reach_kind = weapon_class(placement_category_0[entity[14]]);
                        if (reach_kind == 0 || reach_kind == 1) {
                            reach_sq = reach * reach;
                        }
                    }
                    if (entity[15] >= 0) {
                        reach_kind = weapon_range(placement_category_0[entity[15]]);
                        int off_kind = weapon_class(placement_category_0[entity[15]]);
                        if (off_kind == 0 || off_kind == 1) {
                            reach_sq = reach_kind * reach_kind;
                        }
                        if (reach_kind > reach) {
                            reach = reach_kind;
                        }
                    }
                    boolean in_reach = (dist = dist_sq(dist_scratch_v, dist_scratch_y)) <= (long) reach_sq;
                    boolean gave_up = false;
                    if ((def[13] & 1) != 0 || (def[13] & 2) != 0) {
                        anim_lo = 10;
                    }
                    if (in_reach || dist <= (long) (reach * reach) && anim_lo > 3) {
                        npc_entities[i][26] = 10;
                        if (apply_melee_attack(i)) {
                            continue;
                        }
                        if (npc_entities[i][21] < 0) {
                            decided = attack_decision(i, t4, in_reach);
                            if (decided != -1) {
                                int dx2 = World.entities[t4][4] - npc_entities[i][4];
                                facing_dy = World.entities[t4][5] - npc_entities[i][5];
                                facing_dx = facing(dx2, facing_dy);
                                npc_entities[i][27] =
                                        (short) facing_dx & 0xFFFF | (short) facing_dx << 16 & 0xFFFF0000;
                                set_anim(npc_entities[i], 8 + facing_dx);
                                int[] swing = npc_entities[i];
                                swing[13] = swing[13] | 0x10;
                                if (pack) {
                                    aggro_pack(i, true);
                                }
                                commit_patrol_path(i);
                                int[] clear = npc_entities[i];
                                clear[13] = clear[13] & 0xFFFFFFBF;
                                npc_entities[i][22] = -1;
                                continue;
                            }
                        } else {
                            set_anim(npc_entities[i], 0 + (short) (npc_entities[i][27] & 0xFFFF));
                            pursuing = false;
                            gave_up = true;
                        }
                    }
                    if (!gave_up) {
                        decided = def[11] * 4096;
                        if (World.reachable_within(npc_entities[i], World.entities[t4], decided)) {
                            if (!((def[13] & 1) != 0
                                    || (def[13] & 2) != 0
                                    || (npc_entities[i][13] & 0x80) != 0
                                    || hostile_type
                                    || (short) (npc_entities[i][20] & 0xFFFF)
                                                    == (short) ((npc_entities[i][20] & 0xFFFF0000) >> 16)
                                            && npc_entities[i][20] != -1
                                    || (short) (npc_entities[i][26] & 0xFFFF) >= 3)) {
                                if (pack) {
                                    aggro_pack(i, false);
                                }
                                if ((short) ((npc_entities[i][26] & 0xFFFF0000) >> 16) == 20) {
                                    int dx3 = World.entities[t4][4] - npc_entities[i][4];
                                    facing_dy = World.entities[t4][5] - npc_entities[i][5];
                                    facing_dx = facing(dx3, facing_dy);
                                    npc_entities[i][27] =
                                            (short) facing_dx & 0xFFFF
                                                    | (short) facing_dx << 16 & 0xFFFF0000;
                                    set_anim(npc_entities[i], 12 + (short) (npc_entities[i][27] & 0xFFFF));
                                }
                                if (!advance_model_anim(npc_entities[i], true)) {
                                    continue;
                                }
                                set_anim(npc_entities[i], 0 + (short) (npc_entities[i][27] & 0xFFFF));
                                continue;
                            }
                            if (!pursuing) {
                                npc_entities[i][22] = entity_combat_tile(World.entities[t4]);
                                pursuing = true;
                            }
                        } else if ((def[13] & 1) == 0
                                && (def[13] & 2) == 0
                                && (short) (npc_entities[i][26] & 0xFFFF) <= 3) {
                            if ((npc_entities[i][13] & 0x8000) == 0) {
                                int[] drop = npc_entities[i];
                                drop[20] = drop[20] & 0xFFFF0000;
                                int[] drop2 = npc_entities[i];
                                drop2[20] = drop2[20] | 0xFFFF;
                                npc_entities[i][22] = npc_entities[i][23];
                                npc_entities[i][26] = 0x150000;
                            }
                        } else if (npc_entities[i][22] == -1) {
                            npc_entities[i][22] = entity_combat_tile(World.entities[t4]);
                            int[] clear2 = npc_entities[i];
                            clear2[13] = clear2[13] & 0xFFFFFFBF;
                            int[] clear3 = npc_entities[i];
                            clear3[13] = clear3[13] & 0xFFFFFDFF;
                        } else {
                            dist_scratch_v[0] = npc_entities[i][4];
                            dist_scratch_v[1] = npc_entities[i][5];
                            long leash = decided;
                            if ((def[13] & 1) == 0 && (npc_entities[i][13] & 0x8000) == 0) {
                                if ((def[13] & 2) != 0) {
                                    leash *= 4L;
                                } else if ((def[13] & 4) != 0) {
                                    leash *= 3L;
                                } else if ((def[13] & 8) != 0) {
                                    leash *= 2L;
                                }
                                dist_scratch_y[0] = ((short) (npc_entities[i][23] & 0xFFFF) << 11) + 2048;
                                dist_scratch_y[1] =
                                        ((short) ((npc_entities[i][23] & 0xFFFF0000) >> 16) << 11) + 2048;
                                if (dist_sq(dist_scratch_v, dist_scratch_y) > leash * leash
                                        || (npc_entities[i][13] & 0x4000) != 0) {
                                    if ((npc_entities[i][13] & 0x40) != 0) {
                                        int[] clear4 = npc_entities[i];
                                        clear4[13] = clear4[13] & 0xFFFFFFBF;
                                        commit_patrol_path(i);
                                    }
                                    int[] mark = npc_entities[i];
                                    mark[13] = mark[13] | 0x4000;
                                    if (entity_combat_tile(npc_entities[i]) != npc_entities[i][23]) {
                                        npc_entities[i][22] = npc_entities[i][23];
                                        pursuing = true;
                                    }
                                    int[] retag = npc_entities[i];
                                    retag[20] = retag[20] & 0xFFFF0000;
                                    int[] retag2 = npc_entities[i];
                                    retag2[20] = retag2[20] | 0xFFFF;
                                    int[] retag3 = npc_entities[i];
                                    retag3[20] = retag3[20] & 0xFFFF;
                                    int[] retag4 = npc_entities[i];
                                    retag4[20] = retag4[20] | (short) t4 << 16 & 0xFFFF0000;
                                }
                            }
                        }
                    }
                } else if ((npc_defs[npc_entities[i][11]][13] & 8) == 0) {
                    if ((npc_entities[i][13] & 0x20000) == 0) {
                        acquire_target(i, passive_kind);
                    }
                } else {
                    int[] untag = npc_entities[i];
                    untag[20] = untag[20] & 0xFFFF0000;
                    int[] untag2 = npc_entities[i];
                    untag2[20] = untag2[20] | 0xFFFF;
                }
            }
            if (pursuing && (npc_entities[i][13] & 0x200) == 0) {
                if ((npc_entities[i][13] & 0x4000) == 0 && frame_counter % npc_entities.length == i) {
                    t4 = npc_entities[i][29];
                    t3 = entity[20] & 0xFFFF;
                    if (t3 >= 0) {
                        dist_scratch_v[0] = ((short) (npc_entities[i][0] & 0xFFFF) << 12) + 2048;
                        dist_scratch_v[1] = ((short) ((npc_entities[i][0] & 0xFFFF0000) >> 16) << 12) + 2048;
                        dist_scratch_y[0] = ((short) (World.entities[t3][0] & 0xFFFF) << 12) + 2048;
                        dist_scratch_y[1] =
                                ((short) ((World.entities[t3][0] & 0xFFFF0000) >> 16) << 12) + 2048;
                        long to_target = dist_sq(dist_scratch_v, dist_scratch_y);
                        dist_scratch_y[0] = ((short) (npc_entities[i][22] & 0xFFFF) / 2 << 12) + 2048;
                        dist_scratch_y[1] =
                                ((short) ((npc_entities[i][22] & 0xFFFF0000) >> 16) / 2 << 12) + 2048;
                        long to_waypoint = dist_sq(dist_scratch_v, dist_scratch_y);
                        dist_scratch_v[0] = ((short) (World.entities[t3][0] & 0xFFFF) << 12) + 2048;
                        dist_scratch_v[1] =
                                ((short) ((World.entities[t3][0] & 0xFFFF0000) >> 16) << 12) + 2048;
                        dist = dist_sq(dist_scratch_v, dist_scratch_y) - (long) (t4 * t4);
                        if (to_target < to_waypoint + dist && dist > (long) (t4 * t4)
                                || entity_combat_tile(npc_entities[i]) == npc_entities[i][22]) {
                            npc_entities[i][22] = entity_combat_tile(World.entities[t3]);
                            int[] repath = npc_entities[i];
                            repath[13] = repath[13] & 0xFFFFFFBF;
                            int[] repath2 = npc_entities[i];
                            repath2[13] = repath2[13] & 0xFFFFFDFF;
                            commit_patrol_path(i);
                            pursuing = true;
                        }
                    }
                }
                move_toward_target(i);
            }
            if (!linked) {
                if ((npc_defs[npc_entities[i][11]][13] & 8) == 0
                        && (npc_entities[i][13] & 0x20000) == 0) {
                    acquire_target(i, passive_kind);
                }
                if (!pursuing && (short) (npc_entities[i][20] & 0xFFFF) == -1) {
                    set_anim(npc_entities[i], 0 + (short) (npc_entities[i][27] & 0xFFFF));
                    int[] unmark = npc_entities[i];
                    unmark[13] = unmark[13] & 0xFFFFBFFF;
                    if (def[27] == 0 || def[27] == 9) {
                        int[] jitter = npc_entities[i];
                        jitter[31] = jitter[31] - 1;
                        if (npc_entities[i][31] <= 0) {
                            int wy;
                            npc_entities[i][31] = GameShell.random_in_range(20, 50);
                            t4 = entity_combat_tile(npc_entities[i]);
                            t3 = (short) (t4 & 0xFFFF) + GameShell.random_in_range(-5, 5);
                            if (can_occupy_tile(
                                    i,
                                    0,
                                    t3,
                                    wy = (short) ((t4 & 0xFFFF0000) >> 16) + GameShell.random_in_range(-5, 5),
                                    true,
                                    false)) {
                                npc_entities[i][22] =
                                        (short) t3 & 0xFFFF | (short) wy << 16 & 0xFFFF0000;
                            }
                        }
                    }
                }
            }
            advance_model_anim(npc_entities[i], true);
        }
        world_flag_n = false;
    }

    /**
     * {@code c.Z:()V} — {@code player_move_tick}: the per-frame player step.
     * The death branch (HP low short &lt;= 0) plays the death pose, fires the
     * type-17 triggers once (sound 30, vibra, the dead flags, the table-v and
     * script-slot sweeps, the menu close), then offers the continue/load box
     * keyed on the save slots and their timestamps. A live player regens every
     * 20th frame, levels up past the XP threshold, steps a playing melee swing
     * (landing the hit on the locked target when it completes), consumes the
     * movement intents through the collision mover (speed ramps on a clear
     * move, halves when blocked; a tile crossing scans the enter/leave/region
     * triggers and may start an overworld encounter), maintains the auto
     * combat target, starts a new swing or cast on fire, selects the walk/idle
     * animation, and re-probes the interaction target — clearing every intent
     * flag at the end.
     */
    public static void player_move_tick() {
        int dx;
        int threshold;
        boolean moved = false;
        boolean swinging = false;
        if (player_state[11] == 0) {
            move_intent_walk = false;
        }
        if ((short) (player_state[12] & 0xFFFF) <= 0) {
            int row;
            set_anim(player_state, 16);
            if ((player_state[3] & 0x800000) == 0) {
                dispatch_trigger(17, 0, 0, 0, 0, true);
                GameShell.request_sound(30);
                if (GameShell.test_context(3)) {
                    try {
                        com.nokia.mid.ui.DeviceControl.startVibra(50, 1000L);
                    } catch (Exception exception) {
                        Exception saved = exception;
                        exception.printStackTrace();
                    }
                }
                player_state[3] = player_state[3] | 0x800000;
                player_state[3] = player_state[3] | 0x8000;
                register_in_occupancy_grid(player_state, true);
                combat_target = -1;
                interaction_target_id = -1;
                pick_object_kind = -1;
                pick_object_style = -1;
                quickslot_use_open = false;
                quickslot_assign_open = false;
                sim_frozen = false;
                for (row = 0; row < table_v.length; ++row) {
                    if ((byte) (table_v[row][6] >> 16 & 0xFF) != 0) {
                        continue;
                    }
                    table_v[row][6] = -1;
                }
                for (row = 0; row < active_scripts.length; ++row) {
                    active_scripts[row][0] = 0;
                }
                if (GameShell.hud_overlay_active) {
                    GameShell.menu_action(11);
                }
                set_target_plate(combat_target);
            }
            if (advance_model_anim(player_state, false) && move_intent_walk) {
                if (GameShell.save_slot_openable(2) || GameShell.save_slot_openable(3)) {
                    row = 30;
                    int body_id = 312;
                    if (save_time_slot3 >= 0L && save_time_slot2 >= 0L) {
                        if (save_time_slot3 > save_time_slot2) {
                            row = 39;
                            body_id = 313;
                        }
                    } else if (save_time_slot3 >= 0L) {
                        row = 39;
                        body_id = 313;
                    }
                    show_message_box_localized(body_id, 382, row, 34);
                } else {
                    show_message_box_localized(390, 382, 1, 34);
                }
            }
            move_intent_up = false;
            move_intent_down = false;
            move_intent_left = false;
            move_intent_right = false;
            move_intent_walk = false;
            move_intent_action = false;
            return;
        }
        if (frame_counter % 20 == 0 && !sim_frozen) {
            threshold = (short) ((player_state[13] & 0xFFFF0000) >> 16) * 3 / 100;
            if (threshold == 0) {
                threshold = 1;
            }
            apply_stat_delta(1, threshold, true, false, player_state);
        }
        if ((threshold = level_xp_threshold(player_state[18])) >= 0 && threshold <= player_state[17]) {
            player_state[18] = player_state[18] + 1;
            GameShell.request_sound(7);
            spawn_levelup_effect(player_state[4], player_state[5], (short) (player_state[2] & 0xFFFF));
            apply_stat_delta(24, 10, true, false, player_state);
            apply_stat_delta(2, 10, true, false, player_state);
        }
        if (p_field(player_state) == 8
                || p_field(player_state) == 9
                || p_field(player_state) == 10
                || p_field(player_state) == 11) {
            if (!advance_model_anim(player_state, true)) {
                swinging = true;
            } else if (player_state[45] == -1) {
                int[] weapon = equipped_weapon();
                attack_cooldown = melee_lock_target != -1 && melee_in_progress
                        ? compute_and_apply_damage(player_state, npc_entities[melee_lock_target], weapon)
                        : 10;
                melee_lock_target = -1;
                melee_in_progress = false;
                set_target_plate(combat_target);
            }
        }
        if (!swinging && !sim_frozen) {
            int step = 0;
            step = !(!move_intent_up && !move_intent_down || !move_intent_left && !move_intent_right)
                    ? msqrt(player_state[52] * player_state[52] >> 1)
                    : player_state[52];
            dx = player_state[4];
            int dy = player_state[5];
            boolean unused = false;
            if (move_intent_up) {
                dy -= step;
                player_state[30] = 0;
                moved = true;
            }
            if (move_intent_down) {
                dy += step;
                player_state[30] = 2;
                moved = true;
            }
            if (move_intent_left) {
                dx -= step;
                player_state[30] = 3;
                moved = true;
            }
            if (move_intent_right) {
                dx += step;
                player_state[30] = 1;
                moved = true;
            }
            if (moved) {
                if (--walk_anim_counter <= 0) {
                    walk_anim_counter = 4;
                }
                int old_tile = player_state[0];
                int blocked = World.move_entity(player_state, dx, dy, 4128);
                if (blocked == -2) {
                    player_state[52] = player_state[52] + (player_state[16] >> 3);
                    if (player_state[52] > player_state[16]) {
                        player_state[52] = player_state[16];
                    }
                } else {
                    player_state[52] = player_state[16] >> 1;
                }
                if (player_state[0] != old_tile) {
                    boolean entered = dispatch_trigger(
                            8,
                            (short) (player_state[0] & 0xFFFF),
                            (short) ((player_state[0] & 0xFFFF0000) >> 16),
                            (short) (old_tile & 0xFFFF),
                            (short) ((old_tile & 0xFFFF0000) >> 16),
                            false);
                    boolean left = dispatch_trigger(
                            13,
                            (short) (player_state[0] & 0xFFFF),
                            (short) ((player_state[0] & 0xFFFF0000) >> 16),
                            (short) (old_tile & 0xFFFF),
                            (short) ((old_tile & 0xFFFF0000) >> 16),
                            false);
                    boolean region = player_state[11] == 0
                            && dispatch_trigger(
                                    18,
                                    (short) (player_state[0] & 0xFFFF),
                                    (short) ((player_state[0] & 0xFFFF0000) >> 16),
                                    0,
                                    0,
                                    false);
                    if (!region) {
                        hud_action_id = -1;
                    }
                    if (!entered && !left && !region && overworld_random_encounter()) {
                        return;
                    }
                }
            } else {
                player_state[52] = player_state[16] >> 1;
            }
        }
        if (auto_target_enabled()) {
            int weapon_kind;
            int acquired;
            if (move_intent_action) {
                acquire_action_target();
                set_target_plate(combat_target);
            }
            if (!validate_combat_target(combat_target)) {
                combat_target = -1;
                set_target_plate(combat_target);
            }
            has_combat_target = target_attackable(combat_target);
            if ((combat_target == -1 && !auto_target_suppressed
                            || !has_combat_target && move_intent_walk)
                    && (acquired = acquire_combat_target()) != -1) {
                if (move_intent_walk) {
                    auto_target_suppressed = false;
                }
                combat_target = acquired;
                set_target_plate(combat_target);
                has_combat_target = true;
            }
            if ((weapon_kind = weapon_class(equipped_weapon())) == 3
                    && (short) ((player_state[53] & 0xFFFF0000) >> 16) <= 0) {
                has_combat_target = false;
            } else if (weapon_kind == 2 && (short) (player_state[53] & 0xFFFF) <= 0) {
                has_combat_target = false;
            }
        } else {
            combat_target = -1;
            has_combat_target = false;
            set_target_plate(combat_target);
        }
        --attack_cooldown;
        if (player_state[45] == -1) {
            sim_frozen = false;
        }
        if (move_intent_walk && attack_cooldown < 0) {
            if (player_state[45] >= 0) {
                cast_spell(player_state[45]);
                set_anim(player_state, 12 + player_state[30]);
            } else if (combat_target != -1) {
                if (has_combat_target) {
                    int tx = npc_entities[combat_target][4] - player_state[4];
                    dx = npc_entities[combat_target][5] - player_state[5];
                    player_state[30] = facing(tx, dx);
                    set_anim(player_state, 8 + player_state[30]);
                    melee_lock_target = combat_target;
                    melee_in_progress = has_combat_target;
                    attack_cooldown = Integer.MAX_VALUE;
                }
            } else {
                set_anim(player_state, 8 + player_state[30]);
                melee_lock_target = -1;
                melee_in_progress = false;
                attack_cooldown = Integer.MAX_VALUE;
            }
            swinging = true;
        }
        if (!swinging) {
            if (!sim_frozen) {
                if (moved) {
                    set_anim(player_state, 4 + player_state[30]);
                } else {
                    set_anim(player_state, 0 + player_state[30]);
                }
            }
            advance_model_anim(player_state, true);
        }
        update_player_pose();
        probe_interaction(
                (short) (player_state[0] & 0xFFFF),
                (short) ((player_state[0] & 0xFFFF0000) >> 16));
        move_intent_up = false;
        move_intent_down = false;
        move_intent_left = false;
        move_intent_right = false;
        move_intent_walk = false;
        move_intent_action = false;
    }

    // -----------------------------------------------------------------------
    // The composed-character model tables (the parallel .mdl section arrays)
    // and the packed per-entity model state accessors (cols 6..10).
    // -----------------------------------------------------------------------

    /** {@code c.d:[S} — {@code model_slot_table}: per slot, the /0NN.mdl file id and flags (bit 1 = resident). */
    public static short[] model_slot_table = {100, 1, 101, 0, 102, 0, 103, 0, 104, 0, 105, 0, 106, 0, 107, 0};

    /** {@code c.a:[[B} — {@code model_anim_state_map}: per-model weapon/state to frame mapping. */
    public static byte[][] model_anim_state_map = {
        {0, 1, 1, 3, 3, 2, 0},
        {0, 0, 0, 0, 0, 0, 0},
        {0, 0, 0, 1, 1, 0, 0},
        {0, 0, 0, 0, 0, 0, 0},
        {0, 0, 0, 0, 0, 0, 0},
        {0, 0, 0, 0, 0, 0, 0},
        {0, 0, 0, 1, 1, 0, 0},
        {0, 0, 0, 1, 1, 0, 0}
    };

    /** {@code c.b:[[[[B} — {@code model_part_streams}: mdl section 1, [slot][frame][part] run bytes. */
    public static byte[][][][] model_part_streams;

    /** {@code c.a:[[[[B} — {@code model_part_attach}: mdl section 2, [slot][frame][state] 68 attach bytes. */
    public static byte[][][][] model_part_attach;

    /** {@code c.a:[[S} — {@code model_frame_meta}: mdl section 3, [slot] flat sprite_count*6 shorts. */
    public static short[][] model_frame_meta;

    /** {@code c.b:[[[B} — {@code model_blob_table}: mdl section 4, [slot][index] blob bytes. */
    public static byte[][][] model_blob_table;

    /** {@code c.a:[[[[I} — {@code model_int_matrices}: mdl section 5, [slot][matrix][row][col]. */
    public static int[][][][] model_int_matrices;

    /** {@code c.c:[[B} — {@code model_channel_bounds}: mdl section 6, [slot] trailing bound bytes. */
    public static byte[][] model_channel_bounds;

    /** {@code c.c:[[[B} — {@code model_region_tables}: mdl section 7, [slot][sprite] 7-byte region records. */
    public static byte[][][] model_region_tables;

    /** {@code c.a:[[[Ljavax/microedition/lcdui/Image;} — {@code model_page_images}: the decoded page variants. */
    public static Image[][][] model_page_images;

    /** {@code c.a:[[[B} — {@code model_image_bytes}: the raw page bytes kept beside the images (the share probe). */
    public static byte[][][] model_image_bytes;

    /**
     * {@code c.e:(II)Z} — {@code share_model_page}: reuse an already-decoded
     * single-image page with the same file id and the unscaled variant marker.
     */
    private static boolean share_model_page(int slot, int page) {
        short fileId = model_frame_meta[slot][page * 6];
        short variant = model_frame_meta[slot][page * 6 + 1];
        for (int otherSlot = 0; otherSlot < 8; ++otherSlot) {
            if (otherSlot != slot && model_part_streams[otherSlot] != null) {
                for (int otherPage = 0; otherPage < model_page_images[otherSlot].length; ++otherPage) {
                    if (fileId == model_frame_meta[otherSlot][otherPage * 6]
                            && model_frame_meta[otherSlot][otherPage * 6 + 1] == -1
                            && variant == -1) {
                        model_page_images[slot][page] = new Image[1];
                        model_page_images[slot][page][0] = model_page_images[otherSlot][otherPage][0];
                        model_image_bytes[slot][page] = model_image_bytes[otherSlot][otherPage];
                        return true;
                    }
                }
            }
        }
        return false;
    }

    /** {@code c.q:([I)I} — {@code model_slot_index}: col-7 high when on-model and within the slot table, else -1. */
    public static int model_slot_index(int[] entity) {
        short slot;
        if ((entity[3] & 0x4) != 0
                && (slot = (short) ((entity[7] & 0xFFFF0000) >> 16)) >= 0
                && slot < model_part_streams.length) {
            return (short) ((entity[7] & 0xFFFF0000) >> 16);
        }
        return -1;
    }

    /** {@code c.c:([I)I} — {@code model_frame_count}: number of frames in the entity's model slot. */
    public static int model_frame_count(int[] entity) {
        if ((entity[3] & 0x4) == 0) {
            return -1;
        }
        int slot = model_slot_index(entity);
        if (slot == -1) {
            return -1;
        }
        return model_part_streams[slot].length;
    }

    /** {@code c.u:([I)I} — {@code model_stream_index}: col-7 low, -1 off-model. */
    public static int model_stream_index(int[] entity) {
        if ((entity[3] & 0x4) == 0) {
            return -1;
        }
        return (short) (entity[7] & 0xFFFF);
    }

    /** {@code c.e:([I)I} — {@code model_frame_index}: col-8 low, -1 off-model. */
    public static int model_frame_index(int[] entity) {
        if ((entity[3] & 0x4) == 0) {
            return -1;
        }
        return (short) (entity[8] & 0xFFFF);
    }

    /** {@code c.d:([I)I} — {@code model_state_count}: state count for the entity's selected frame. */
    public static int model_state_count(int[] entity) {
        int slot = model_slot_index(entity);
        if (slot == -1) {
            return -1;
        }
        int frame = model_frame_index(entity);
        if (frame < 0 || frame >= model_part_attach[slot].length) {
            return -1;
        }
        return model_part_attach[slot][frame].length;
    }

    /** {@code c.s:([I)I} — {@code model_state_index}: col-8 high, -1 off-model. */
    public static int model_state_index(int[] entity) {
        if ((entity[3] & 0x4) == 0) {
            return -1;
        }
        return (short) ((entity[8] & 0xFFFF0000) >> 16);
    }

    /** {@code c.g:([I)I} — {@code model_anim_time}: col-6 high, -1 off-model. */
    public static int model_anim_time(int[] entity) {
        if ((entity[3] & 0x4) == 0) {
            return -1;
        }
        return (short) ((entity[6] & 0xFFFF0000) >> 16);
    }

    /** {@code c.a:([II)V} — {@code set_model_anim_time}: write col-6 high. */
    public static void set_model_anim_time(int[] entity, int value) {
        entity[6] = entity[6] & 0xFFFF;
        entity[6] = entity[6] | (short) value << 16 & 0xFFFF0000;
    }

    /** {@code c.b:([II)V} — {@code set_model_part}: write col-6 low. */
    public static void set_model_part(int[] entity, int value) {
        entity[6] = entity[6] & 0xFFFF0000;
        entity[6] = entity[6] | (short) value & 0xFFFF;
    }

    /** {@code c.c:([II)V} — {@code set_model_stream_index}: write col-7 low. */
    public static void set_model_stream_index(int[] entity, int value) {
        entity[7] = entity[7] & 0xFFFF0000;
        entity[7] = entity[7] | (short) value & 0xFFFF;
    }

    /** {@code c.e:([II)V} — {@code set_model_frame}: write col-8 low and reset state/time/stream. */
    public static void set_model_frame(int[] entity, int value) {
        if ((entity[3] & 0x4) == 0) {
            return;
        }
        entity[8] = entity[8] & 0xFFFF0000;
        entity[8] = entity[8] | (short) value & 0xFFFF;
        set_model_state(entity, 0);
        set_model_anim_time(entity, 0);
        set_model_stream_index(entity, 0);
    }

    /** {@code c.i:([II)V} — {@code set_model_state}: write col-8 high; a no-op off-model. */
    public static void set_model_state(int[] entity, int value) {
        if ((entity[3] & 0x4) == 0) {
            return;
        }
        entity[8] = entity[8] & 0xFFFF;
        entity[8] = entity[8] | (short) value << 16 & 0xFFFF0000;
    }

    /** {@code c.d:([II)I} — {@code model_channel_get}: channel byte 0..7 packed 4-per-int in cols 9/10, else 0. */
    public static int model_channel_get(int[] entity, int channel) {
        if (channel < 0 || channel >= 8) {
            return 0;
        }
        return entity[9 + (channel >> 2)] >> ((channel & 3) << 3) & 255;
    }

    /** {@code c.c:([III)V} — {@code model_channel_set}: write channel byte 0..7; out of range is a no-op. */
    public static void model_channel_set(int[] entity, int channel, int value) {
        if (channel < 0 || channel >= 8) {
            return;
        }
        int word = channel >> 2;
        int lane = channel & 3;
        entity[9 + word] = entity[9 + word] & (255 << (lane << 3) ^ -1);
        entity[9 + word] = entity[9 + word] | (value & 255) << (lane << 3);
    }

    /** {@code c.h:([I)I} — {@code model_channel_a_count}: the int-matrix count, -1 off-model. */
    public static int model_channel_a_count(int[] entity) {
        int slot = model_slot_index(entity);
        if (slot == -1) {
            return -1;
        }
        return model_int_matrices[slot].length;
    }

    /** {@code c.e:([II)I} — {@code model_channel_a_bound}: matrix {@code i}'s row count, -1 out of range. */
    public static int model_channel_a_bound(int[] entity, int i) {
        int slot = model_slot_index(entity);
        if (slot != -1 && i >= 0 && i < model_int_matrices[slot].length) {
            return model_int_matrices[slot][i].length;
        }
        return -1;
    }

    /** {@code c.c:([II)I} — {@code model_channel_a}: the bounded group-A channel value (the always-true disjunction is retail). */
    public static int model_channel_a(int[] entity, int i) {
        int value;
        if (model_slot_index(entity) == -1) {
            return -1;
        }
        int count = model_channel_a_count(entity);
        if ((i >= 0 || i < count)
                && (value = model_channel_get(entity, i)) >= 0
                && value < model_channel_a_bound(entity, i)) {
            return value;
        }
        return -1;
    }

    /** {@code c.j:([I)I} — {@code model_channel_b_count}: the trailing-byte count, -1 off-model. */
    public static int model_channel_b_count(int[] entity) {
        int slot = model_slot_index(entity);
        if (slot == -1) {
            return -1;
        }
        return model_channel_bounds[slot].length;
    }

    /** {@code c.f:([II)I} — {@code model_channel_b_bound}: trailing byte {@code i}, signed; -1 out of range. */
    public static int model_channel_b_bound(int[] entity, int i) {
        int slot = model_slot_index(entity);
        if (slot != -1 && i >= 0 && i < model_channel_bounds[slot].length) {
            return model_channel_bounds[slot][i];
        }
        return -1;
    }

    /** {@code c.b:([II)I} — {@code model_channel_b}: the bounded group-B value at offset a_count + i. */
    public static int model_channel_b(int[] entity, int i) {
        int value;
        if (model_slot_index(entity) == -1) {
            return -1;
        }
        int count = model_channel_b_count(entity);
        if ((i >= 0 || i < count)
                && (value = model_channel_get(entity, model_channel_a_count(entity) + i)) >= 0
                && value < model_channel_b_bound(entity, i)) {
            return value;
        }
        return -1;
    }

    /** {@code c.a:([I)I} — {@code model_channel_c_count}: the blob count, -1 off-model. */
    public static int model_channel_c_count(int[] entity) {
        int slot = model_slot_index(entity);
        if (slot == -1) {
            return -1;
        }
        return model_blob_table[slot].length;
    }

    /** {@code c.a:([II)I} — {@code model_channel_c_bound}: blob {@code i}'s length, -1 out of range. */
    public static int model_channel_c_bound(int[] entity, int i) {
        int slot = model_slot_index(entity);
        if (slot != -1 && i >= 0 && i < model_blob_table[slot].length) {
            return model_blob_table[slot][i].length;
        }
        return -1;
    }

    /** {@code c.g:([II)I} — {@code model_channel_c}: the bounded group-C value at offset a_count + b_count + i. */
    public static int model_channel_c(int[] entity, int i) {
        int value;
        if (model_slot_index(entity) == -1) {
            return -1;
        }
        int count = model_channel_c_count(entity);
        if ((i >= 0 || i < count)
                && (value =
                                model_channel_get(
                                        entity,
                                        model_channel_a_count(entity)
                                                + model_channel_b_count(entity)
                                                + i))
                        >= 0
                && value < model_channel_c_bound(entity, i)) {
            return value;
        }
        return -1;
    }

    /** {@code c.b:([III)V} — {@code set_model_channel_a}: bounded group-A write (the retail always-true disjunction; the value is unchecked). */
    public static void set_model_channel_a(int[] entity, int channel, int value) {
        if (model_slot_index(entity) == -1) {
            return;
        }
        int count = model_channel_a_count(entity);
        if (channel >= 0 || channel < count) {
            model_channel_set(entity, channel, value);
        }
    }

    /** {@code c.d:([III)V} — {@code set_model_channel_b}: fully-bounded group-B write at offset a_count + channel. */
    public static void set_model_channel_b(int[] entity, int channel, int value) {
        if (model_slot_index(entity) == -1) {
            return;
        }
        int count = model_channel_b_count(entity);
        if (channel < 0 || channel >= count) {
            return;
        }
        int bound = model_channel_b_bound(entity, channel);
        if (value < 0 || value >= bound) {
            return;
        }
        model_channel_set(entity, model_channel_a_count(entity) + channel, value);
    }

    /** {@code c.a:([III)V} — {@code set_model_channel_c}: fully-bounded group-C write at offset a_count + b_count + channel. */
    public static void set_model_channel_c(int[] entity, int channel, int value) {
        if (model_slot_index(entity) == -1) {
            return;
        }
        int count = model_channel_c_count(entity);
        if (channel < 0 || channel >= count) {
            return;
        }
        int bound = model_channel_c_bound(entity, channel);
        if (value < 0 || value >= bound) {
            return;
        }
        model_channel_set(entity, model_channel_a_count(entity) + model_channel_b_count(entity) + channel, value);
    }

    /** {@code c.a:[[[[[S} — {@code mascot_anchor_table}: the derived per-frame anchor/bbox runs (f191a). */
    public static short[][][][][] mascot_anchor_table;

    /** {@code c.s:()V} — {@code alloc_model_slots}: (re)allocate the ten parallel 8-slot model tables. */
    public static void alloc_model_slots() {
        model_part_streams = new byte[8][][][];
        model_page_images = new Image[8][][];
        model_region_tables = new byte[8][][];
        model_part_attach = new byte[8][][][];
        model_image_bytes = new byte[8][][];
        model_frame_meta = new short[8][];
        model_int_matrices = new int[8][][][];
        model_channel_bounds = new byte[8][];
        model_blob_table = new byte[8][][];
        mascot_anchor_table = new short[8][][][][];
    }

    /**
     * {@code c.d:([II)V} — {@code set_model}: bind the entity to model slot
     * {@code slot} (lazy-loading the .mdl on first use) and stamp col-7 high; a
     * no-op off-model or out of the 8-slot range.
     */
    public static void set_model(int[] entity, int slot) {
        if ((entity[3] & 0x4) != 0 && slot >= 0 && slot < 8) {
            if (model_part_streams[slot] == null) {
                load_model(slot);
            }
            entity[7] = entity[7] & 0xFFFF;
            entity[7] = entity[7] | (short) slot << 16 & 0xFFFF0000;
        }
    }

    /** {@code c.c:(I)V} — {@code load_model}: decode /0NN.mdl into the slot's parallel tables. */
    public static void load_model(int slot) {
        if (model_part_streams[slot] != null) {
            return;
        }
        short file_id = model_slot_table[slot * 2 + 0];
        System.gc();
        DataInputStream stream = null;
        String path = file_id < 10 ? "/0" : "/";
        if (file_id < 100) {
            path = path + "0";
        }
        path = path + "" + (int) file_id + ".mdl";
        try {
            stream = new DataInputStream(
                    GameShell.instance.getClass().getResourceAsStream(path));
            stream.readInt();
            byte magic0 = stream.readByte();
            byte magic1 = stream.readByte();
            byte magic2 = stream.readByte();
            if (magic0 != 4 || magic1 != 17 || magic2 != 7) {
                model_part_streams[slot] = null;
                return;
            }

            int frame_count = stream.readByte();
            model_part_streams[slot] = new byte[frame_count][17][];
            for (int frame = 0; frame < frame_count; ++frame) {
                for (int part = 0; part < 17; ++part) {
                    model_part_streams[slot][frame][part] = new byte[stream.readByte() * 5];
                    stream.read(
                            model_part_streams[slot][frame][part],
                            0,
                            model_part_streams[slot][frame][part].length);
                }
            }

            model_part_attach[slot] = new byte[model_part_streams[slot].length][][];
            for (int frame = 0; frame < model_part_attach[slot].length; ++frame) {
                int states = stream.readByte();
                model_part_attach[slot][frame] = new byte[states][68];
                for (int state = 0; state < states; ++state) {
                    for (int part = 0; part < 17; ++part) {
                        for (int layer = 0; layer < 4; ++layer) {
                            model_part_attach[slot][frame][state][part * 4 + layer] =
                                    stream.readByte();
                        }
                    }
                }
            }

            int sprite_count = stream.readByte();
            model_frame_meta[slot] = new short[sprite_count * 6];
            for (int sprite = 0; sprite < sprite_count; ++sprite) {
                for (int field = 0; field < 6; ++field) {
                    model_frame_meta[slot][sprite * 6 + field] = stream.readShort();
                    model_frame_meta[slot][sprite * 6 + 1] = -1;
                }
            }

            int blob_count = stream.readInt();
            model_blob_table[slot] = new byte[blob_count][];
            for (int blob = 0; blob < blob_count; ++blob) {
                model_blob_table[slot][blob] = new byte[stream.readByte()];
                stream.read(
                        model_blob_table[slot][blob],
                        0,
                        model_blob_table[slot][blob].length);
            }

            int matrix_count = stream.readByte();
            model_int_matrices[slot] = new int[matrix_count][][];
            for (int matrix = 0; matrix < matrix_count; ++matrix) {
                int rows = stream.readByte();
                int columns = stream.readByte();
                model_int_matrices[slot][matrix] = new int[rows][columns];
                for (int row = 0; row < rows; ++row) {
                    for (int column = 0; column < columns; ++column) {
                        model_int_matrices[slot][matrix][row][column] = stream.readInt();
                    }
                }
            }

            int bound_count = stream.readByte();
            model_channel_bounds[slot] = new byte[bound_count];
            for (int bound = 0; bound < bound_count; ++bound) {
                model_channel_bounds[slot][bound] = stream.readByte();
            }

            model_page_images[slot] = new Image[sprite_count][];
            model_image_bytes[slot] = new byte[sprite_count][];
            model_region_tables[slot] = new byte[sprite_count][];
            stream.readInt();
            ensure_sprite_index_open();
            for (int image = 0; image < sprite_count; ++image) {
                stream.readInt();
                int image_length = stream.readInt();
                int region_length = stream.readInt();
                byte[] image_bytes = null;
                if (share_model_page(slot, image)) {
                    stream.skip(image_length);
                    model_region_tables[slot][image] = new byte[region_length];
                    stream.read(
                            model_region_tables[slot][image],
                            0,
                            model_region_tables[slot][image].length);
                    continue;
                }
                short variant = model_frame_meta[slot][image * 6 + 1];
                if (variant == -1) {
                    if (image_length == 0) {
                        int asset = model_frame_meta[slot][image * 6 + 0];
                        if (!load_png_asset(asset) || loose_off_bytes != null) {
                            model_part_streams[slot] = null;
                            throw new Exception("");
                        }
                        image_bytes = loose_png_bytes;
                        image_length = loose_png_bytes.length;
                    } else {
                        image_bytes = new byte[image_length];
                        stream.read(image_bytes, 0, image_bytes.length);
                    }
                } else {
                    stream.skip(image_length);
                }
                model_region_tables[slot][image] = new byte[region_length];
                stream.read(
                        model_region_tables[slot][image],
                        0,
                        model_region_tables[slot][image].length);
                if (variant == -1) {
                    model_page_images[slot][image] = new Image[1];
                    model_page_images[slot][image][0] =
                            Image.createImage(image_bytes, 0, image_length);
                    model_image_bytes[slot][image] = null;
                } else {
                    model_page_images[slot][image] =
                            new Image[model_int_matrices[slot][variant].length];
                }
                System.gc();
            }

            close_sprite_index();
            for (int image = 0; image < sprite_count; ++image) {
                if (model_page_images[slot][image][0] != null) {
                    int width = model_page_images[slot][image][0].getWidth();
                    int height = model_page_images[slot][image][0].getHeight();
                    for (int region = 0;
                            region < model_region_tables[slot][image].length;
                            region += 7) {
                        if (model_region_tables[slot][image][region + 1] < 0
                                || model_region_tables[slot][image][region + 1] >= width) {
                            model_region_tables[slot][image][region + 1] = 0;
                        }
                        if (model_region_tables[slot][image][region + 2] < 0
                                || model_region_tables[slot][image][region + 2] >= height) {
                            model_region_tables[slot][image][region + 2] = 0;
                        }
                        if (model_region_tables[slot][image][region + 1]
                                        + model_region_tables[slot][image][region + 3]
                                > width) {
                            model_region_tables[slot][image][region + 3] = 1;
                        }
                        if (model_region_tables[slot][image][region + 2]
                                        + model_region_tables[slot][image][region + 4]
                                > height) {
                            model_region_tables[slot][image][region + 4] = 1;
                        }
                    }
                }
            }

            mascot_anchor_table[slot] =
                    new short[model_part_attach[slot].length][][][];
            for (int frame = 0; frame < model_part_attach[slot].length; ++frame) {
                mascot_anchor_table[slot][frame] =
                        new short[model_part_attach[slot][frame].length][][];
                for (int state = 0;
                        state < model_part_attach[slot][frame].length;
                        ++state) {
                    mascot_anchor_table[slot][frame][state] = new short[17][];
                    for (int part = 0; part < 17; ++part) {
                        int runs = model_part_streams[slot][frame][part].length / 5;
                        mascot_anchor_table[slot][frame][state][part] =
                                new short[runs * 4];
                        for (int run = 0; run < runs; ++run) {
                            short min_x = Short.MAX_VALUE;
                            short max_x = Short.MIN_VALUE;
                            short min_y = Short.MAX_VALUE;
                            short max_y = Short.MIN_VALUE;
                            for (int layer = 0; layer < 4; ++layer) {
                                byte sprite =
                                        model_part_attach[slot][frame][state][part * 4 + layer];
                                int region =
                                        model_part_streams[slot][frame][part]
                                                [5 * run + layer + 1];
                                if (sprite != -1) {
                                    boolean mirrored = false;
                                    if (region < 0) {
                                        region = region * -1 - 1;
                                        mirrored = true;
                                    }
                                    short x = model_region_tables[slot][sprite][region * 7 + 5];
                                    short y = model_region_tables[slot][sprite][region * 7 + 6];
                                    short w = model_region_tables[slot][sprite][region * 7 + 3];
                                    short h = model_region_tables[slot][sprite][region * 7 + 4];
                                    if (mirrored) {
                                        x = (short) ((short) (x * -1) - w);
                                    }
                                    if (min_x > x) {
                                        min_x = x;
                                    }
                                    if (max_x < x + w) {
                                        max_x = (short) (x + w);
                                    }
                                    if (min_y > y) {
                                        min_y = y;
                                    }
                                    if (max_y < y + h) {
                                        max_y = (short) (y + h);
                                    }
                                }
                            }
                            mascot_anchor_table[slot][frame][state][part][run * 4 + 0] = min_x;
                            mascot_anchor_table[slot][frame][state][part][run * 4 + 2] = max_x;
                            mascot_anchor_table[slot][frame][state][part][run * 4 + 1] = min_y;
                            mascot_anchor_table[slot][frame][state][part][run * 4 + 3] = max_y;
                        }
                    }
                }
            }

            for (int other = 0; other < 8; ++other) {
                if (other != slot
                        && model_slot_table[other * 2 + 0] == model_slot_table[slot * 2 + 0]) {
                    model_part_streams[other] = model_part_streams[slot];
                    model_page_images[other] = model_page_images[slot];
                    model_region_tables[other] = model_region_tables[slot];
                    model_part_attach[other] = model_part_attach[slot];
                    model_image_bytes[other] = model_image_bytes[slot];
                    model_frame_meta[other] = model_frame_meta[slot];
                    model_int_matrices[other] = model_int_matrices[slot];
                    model_channel_bounds[other] = model_channel_bounds[slot];
                    model_blob_table[other] = model_blob_table[slot];
                    mascot_anchor_table[other] = mascot_anchor_table[slot];
                }
            }
        } catch (Exception exception) {
            exception.printStackTrace();
            model_part_streams[slot] = null;
        } finally {
            if (stream != null) {
                try {
                    stream.close();
                } catch (Exception exception) {
                    // Retail ignores a close failure on the temporary mdl stream.
                }
            }
        }
    }

    /**
     * {@code c.f:([II)V} — {@code set_anim}: switch a model character to part
     * {@code part} — reset the anim time and stream index, then set the part; a
     * no-op off-model or when already on it.
     */
    public static void set_anim(int[] entity, int part) {
        if ((entity[3] & 0x4) == 0 || p_field(entity) == part) {
            return;
        }
        set_model_anim_time(entity, 0);
        set_model_stream_index(entity, 0);
        set_model_part(entity, part);
    }

    /**
     * {@code c.a:([IZ)Z} — {@code advance_model_anim}: bump the model anim time
     * and walk the current part's 5-byte frame stream until the accumulated
     * durations pass it, re-stamping the stream-entry index; true when the
     * stream ended this tick ({@code loop} wraps the counters); true immediately
     * off-model / out of slots / unloaded / part out of 0..16.
     */
    public static boolean advance_model_anim(int[] entity, boolean loop) {
        boolean ended = false;
        int time = model_anim_time(entity);
        int part = p_field(entity);
        int slot = model_slot_index(entity);
        if (slot < 0 || slot >= 8 || model_part_streams[slot] == null || part < 0 || part >= 17) {
            return true;
        }
        int frame_raw = model_frame_index(entity);
        int frame = frame_raw;
        if (frame_raw == -1 || frame >= model_part_streams[slot].length) {
            frame = 0;
        }
        int new_time = time + 1;
        int stream_entry = 0;
        int cursor = 0;
        int accumulated = model_part_streams[slot][frame][part][0];
        while (accumulated < new_time) {
            cursor += 5;
            if (cursor >= model_part_streams[slot][frame][part].length) {
                if (loop) {
                    new_time = 1;
                    stream_entry = 0;
                }
                ended = true;
                break;
            }
            accumulated += model_part_streams[slot][frame][part][cursor];
            stream_entry++;
        }
        set_model_anim_time(entity, new_time);
        set_model_stream_index(entity, stream_entry);
        return ended;
    }

    /**
     * {@code c.p:([I)I} — {@code p_field}: the entity's world-object state id
     * (col-6 low half) when it carries the 0x4 def-linked flag and the id is in
     * 0..17, else -1.
     */
    public static int p_field(int[] entity) {
        if ((entity[3] & 0x4) != 0) {
            short id = (short) (entity[6] & 0xFFFF);
            if (id >= 0 && id <= 17) {
                return id;
            }
        }
        return -1;
    }

    /** {@code c.f:(I)I} — {@code level_xp_threshold}: {@code level*level*60}, -1 past 30. */
    public static int level_xp_threshold(int level) {
        if (level >= 30) {
            return -1;
        }
        return level * level * 60;
    }

    /**
     * {@code c.B:[I} — {@code magnitude_lut}: the 256-entry square-root seed table
     * {@code msqrt} windows into ({@code B[i] = round(sqrt(i) * 16)} at build).
     */
    public static int[] magnitude_lut;

    /**
     * {@code c.g:(I)I} — {@code msqrt}: the integer square root via the 256-entry
     * {@code magnitude_lut}, with one or two Newton refinements for larger inputs
     * (each band picks a LUT window and shift; -1 for negative input).
     */
    public static int msqrt(int n) {
        if (n < 65536) {
            if (n < 256) {
                if (n >= 0) {
                    return magnitude_lut[n] >> 4;
                }
                return -1;
            }
            int est;
            if (n >= 4096) {
                est = n >= 16384 ? magnitude_lut[n >> 8] + 1 : (magnitude_lut[n >> 6] >> 1) + 1;
            } else {
                est = n >= 1024 ? (magnitude_lut[n >> 4] >> 2) + 1 : (magnitude_lut[n >> 2] >> 3) + 1;
            }
            return est * est > n ? est - 1 : est;
        }
        if (n < 16777216) {
            int seed;
            if (n >= 1048576) {
                seed = n >= 4194304 ? magnitude_lut[n >> 16] << 4 : magnitude_lut[n >> 14] << 3;
            } else {
                seed = n >= 262144 ? magnitude_lut[n >> 12] << 2 : magnitude_lut[n >> 10] << 1;
            }
            int est = seed + 1 + n / seed >> 1;
            return est * est > n ? est - 1 : est;
        }
        int seed;
        if (n >= 268435456) {
            seed = n >= 1073741824 ? magnitude_lut[n >> 24] << 8 : magnitude_lut[n >> 22] << 7;
        } else {
            seed = n >= 67108864 ? magnitude_lut[n >> 20] << 6 : magnitude_lut[n >> 18] << 5;
        }
        int est = seed + 1 + n / seed >> 1;
        int est2 = est + 1 + n / est >> 1;
        return est2 * est2 > n ? est2 - 1 : est2;
    }

    /**
     * {@code c.a:()[I} — {@code equipped_weapon}: the player's equipped weapon slot
     * ({@code inventory[0][player_state[42]]}), or null when none is wielded or the
     * slot was vacated (col 4 == -1).
     */
    public static int[] equipped_weapon() {
        int slot = player_state[42];
        if (slot == -1 || inventory[0][slot][4] == -1) {
            return null;
        }
        return inventory[0][slot];
    }

    /** {@code c.l:([I)I} — {@code weapon_class}: {@code def_e} col 15; 5 (fists) unarmed. */
    public static int weapon_class(int[] weapon) {
        if (weapon == null) {
            return 5;
        }
        int def = weapon[4];
        return def_e[def][15];
    }

    /** {@code c.v:([I)I} — {@code weapon_speed}: {@code def_e} col 12; 100 unarmed. */
    public static int weapon_speed(int[] weapon) {
        if (weapon == null) {
            return 100;
        }
        int def = weapon[4];
        return def_e[def][12];
    }

    /** {@code c.o:([I)I} — {@code weapon_crit_bonus}: {@code def_e} col 14; 0 unarmed. */
    public static int weapon_crit_bonus(int[] weapon) {
        if (weapon == null) {
            return 0;
        }
        int def = weapon[4];
        return def_e[def][14];
    }

    /** {@code c.n:([I)I} — {@code weapon_damage}: {@code def_e} col 11; 2 unarmed. */
    public static int weapon_damage(int[] weapon) {
        if (weapon == null) {
            return 2;
        }
        int def = weapon[4];
        return def_e[def][11];
    }

    /** {@code c.k:([I)I} — {@code weapon_range}: {@code def_e} col 13; 1024 unarmed. */
    public static int weapon_range(int[] weapon) {
        if (weapon == null) {
            return 1024;
        }
        int def = weapon[4];
        return def_e[def][13];
    }

    /** {@code c.f:([I)I} — {@code attacker_attack_stat1}: player {@code w[14]} low, creature def col 7. */
    public static int attacker_attack_stat1(int[] attacker) {
        if ((attacker[3] & 0x10) != 0) {
            return (short) (player_state[14] & 0xFFFF);
        }
        if ((attacker[3] & 0x20) != 0) {
            int def = attacker[11];
            return npc_defs[def][7];
        }
        return 0;
    }

    /** {@code c.m:([I)I} — {@code attacker_attack_stat2}: player {@code w[15]} low, creature def col 8. */
    public static int attacker_attack_stat2(int[] attacker) {
        if ((attacker[3] & 0x10) != 0) {
            return (short) (player_state[15] & 0xFFFF);
        }
        if ((attacker[3] & 0x20) != 0) {
            int def = attacker[11];
            return npc_defs[def][8];
        }
        return 0;
    }

    /** {@code c.i:([I)I} — {@code attacker_attack_stat3}: player {@code w[26]} low, creature 0. */
    public static int attacker_attack_stat3(int[] attacker) {
        if ((attacker[3] & 0x10) != 0) {
            return (short) (player_state[26] & 0xFFFF);
        }
        if ((attacker[3] & 0x20) != 0) {
            return 0;
        }
        return 0;
    }

    /**
     * {@code c.a:(I[I)I} — {@code offense_by_type}: the attacker's offence for
     * damage type {@code type} — player {@code w[20..24] + w[51]} (10 + bonus
     * unarmed type 5), creature def cols 17..20 (0 for type 4, 10 for 5).
     */
    public static int offense_by_type(int type, int[] attacker) {
        if ((attacker[3] & 0x10) != 0) {
            switch (type) {
                case 0: {
                    return (short) (player_state[20] & 0xFFFF) + player_state[51];
                }
                case 1: {
                    return (short) (player_state[21] & 0xFFFF) + player_state[51];
                }
                case 2: {
                    return (short) (player_state[22] & 0xFFFF) + player_state[51];
                }
                case 3: {
                    return (short) (player_state[23] & 0xFFFF) + player_state[51];
                }
                case 4: {
                    return (short) (player_state[24] & 0xFFFF) + player_state[51];
                }
                case 5: {
                    return 10 + player_state[51];
                }
            }
        }
        if ((attacker[3] & 0x20) != 0) {
            int def = attacker[11];
            switch (type) {
                case 0: {
                    return npc_defs[def][17];
                }
                case 1: {
                    return npc_defs[def][18];
                }
                case 2: {
                    return npc_defs[def][19];
                }
                case 3: {
                    return npc_defs[def][20];
                }
                case 4: {
                    return 0;
                }
                case 5: {
                    return 10;
                }
            }
        }
        return 0;
    }

    /**
     * {@code c.b:(I[I)I} — {@code armor_by_type}: the target's armour for
     * damage type {@code type} — player {@code w[27..29]}; creature def cols
     * 14..16 plus the worn-equipment bonus ({@code def_p} cols 11..13 through
     * the col-16 placement row) when equipped.
     */
    public static int armor_by_type(int type, int[] target) {
        if ((target[3] & 0x10) != 0) {
            switch (type) {
                case 0:
                case 1:
                case 5: {
                    return player_state[27];
                }
                case 2:
                case 3: {
                    return player_state[28];
                }
                case 4: {
                    return player_state[29];
                }
            }
        }
        if ((target[3] & 0x20) != 0) {
            int def = target[11];
            int bonus = 0;
            switch (type) {
                case 0:
                case 1:
                case 5: {
                    if (target[16] != -1) {
                        bonus = def_p[placement_category_1[target[16]][4]][11];
                    }
                    return npc_defs[def][14] + bonus;
                }
                case 2:
                case 3: {
                    if (target[16] != -1) {
                        bonus = def_p[placement_category_1[target[16]][4]][12];
                    }
                    return npc_defs[def][15] + bonus;
                }
                case 4: {
                    if (target[16] != -1) {
                        bonus = def_p[placement_category_1[target[16]][4]][13];
                    }
                    return npc_defs[def][16] + bonus;
                }
            }
        }
        return 0;
    }

    /** {@code c.b:(III)I} — {@code compute_attack_cooldown}: {@code 5000 / max(1, 3·speed + s1 + s2)}. */
    public static int compute_attack_cooldown(int stat1, int stat2, int speed) {
        int divisor = (speed << 1) + speed + stat1 + stat2;
        if (divisor < 1) {
            divisor = 1;
        }
        int frames = 5000 / divisor;
        return frames;
    }

    /** {@code c.a:(III)I} — {@code damage_min}: {@code (s1 + s2 + 2·wd) · (100 - 20) / 200}. */
    public static int damage_min(int stat1, int stat2, int wdamage) {
        int base = stat1 + stat2 + (wdamage << 1);
        int bias = -20 * base;
        base *= 100;
        base += bias;
        return base /= 200;
    }

    /** {@code c.c:(III)I} — {@code damage_max}: the same curve with a ZERO bias term (kept). */
    public static int damage_max(int stat1, int stat2, int wdamage) {
        int base = stat1 + stat2 + (wdamage << 1);
        int bias = 0 * base;
        base *= 100;
        base += bias;
        return base /= 200;
    }

    /** {@code c.a:(IIII)I} — {@code crit_chance}: {@code (30·cb + 2·s1 + 2·s2 + 3·s3) / 30}. */
    public static int crit_chance(int cbonus, int stat1, int stat2, int stat3) {
        int pct = cbonus * 30 + stat1 * 2 + stat2 * 2 + stat3 * 3;
        return pct /= 30;
    }

    /** {@code c.a:(IIII)Z} — {@code crit_roll}: the crit chance beats a d100. */
    public static boolean crit_roll(int cbonus, int stat1, int stat2, int stat3) {
        return crit_chance(cbonus, stat1, stat2, stat3) > GameShell.random_below(100);
    }

    /** {@code c.c:(II)I} — {@code hit_chance}: {@code (200 + 2·s1 + s2) >> 2}. */
    public static int hit_chance(int stat1, int stat2) {
        return 200 + (stat1 << 1) + stat2 >> 2;
    }

    /** {@code c.a:(II)Z} — {@code hit_roll}: the hit chance beats a d100. */
    public static boolean hit_roll(int stat1, int stat2) {
        return hit_chance(stat1, stat2) > GameShell.random_below(100);
    }

    /**
     * {@code c.a:([I[I[I)I} — {@code compute_and_apply_damage}: the attack
     * resolution. The weapon profile comes from the null (unarmed) constants
     * or the weapon def; the returned cooldown derives from the attacker's
     * speed stat (the player's reduced by w[47], floored at 10). In range, the
     * roll lands: ranged classes 2/3 launch a projectile carrying the
     * poison/fire effect mods; a melee hit plays the hit/miss sounds, points a
     * free-linked creature target back at its attacker (aggroing its pack when
     * flagged), applies the HP damage, and spawns the on-hit status particles
     * for an effect-carrying weapon.
     */
    public static int compute_and_apply_damage(int[] attacker, int[] target, int[] weapon) {
        int range = 0;
        int crit_bonus = 0;
        int wdamage = 0;
        int wspeed = 0;
        int wclass = 0;
        int damage = 0;
        int[] descriptor = null;
        if (weapon == null) {
            range = (attacker[3] & 0x20) != 0 ? npc_defs[attacker[11]][29] : 1024;
            wdamage = 2;
            crit_bonus = 0;
            wspeed = 100;
            wclass = 5;
        } else {
            descriptor = entity_descriptor(weapon);
            range = weapon_range(weapon);
            wdamage = weapon_damage(weapon);
            crit_bonus = weapon_crit_bonus(weapon);
            wspeed = weapon_speed(weapon);
            wclass = weapon_class(weapon);
        }
        int cooldown = compute_attack_cooldown(attacker_attack_stat2(attacker), -1, wspeed);
        if ((attacker[3] & 0x10) != 0 && (cooldown -= player_state[47]) < 10) {
            cooldown = 10;
        }
        if (World.reachable_within(attacker, target, range)) {
            damage = offense_by_type(wclass, attacker);
            int armor = armor_by_type(wclass, target);
            boolean player_swing = (attacker[3] & 0x10) != 0;
            int hit = roll_melee_damage(
                    attacker_attack_stat1(attacker),
                    attacker_attack_stat2(attacker),
                    damage,
                    attacker_attack_stat3(attacker),
                    armor,
                    crit_bonus,
                    wdamage,
                    player_swing);
            if (wclass == 2 || wclass == 3) {
                int effects = 0;
                if (weapon_effect_sum(weapon, descriptor, 8) != 0) {
                    effects = 2;
                }
                if (weapon_effect_sum(weapon, descriptor, 7) != 0) {
                    effects ^= 1;
                }
                switch (wclass) {
                    case 2: {
                        launch_projectile(attacker, target, weapon_range(weapon), 0, hit, effects);
                        break;
                    }
                    case 3: {
                        launch_projectile(attacker, target, weapon_range(weapon), 1, hit, effects);
                    }
                }
            } else {
                if ((attacker[3] & 0x10) != 0) {
                    if (hit > 0) {
                        GameShell.request_sound(18);
                    } else {
                        GameShell.request_sound(19);
                    }
                } else if ((target[3] & 0x10) != 0 && hit > 0) {
                    GameShell.request_sound(22);
                }
                if ((target[3] & 0x20) != 0
                        && ((short) (target[20] & 0xFFFF) == -1
                                || (short) (target[26] & 0xFFFF) < 3)) {
                    short self_id = (short) (attacker[2] & 0xFFFF);
                    target[20] = target[20] & 0xFFFF0000;
                    target[20] = target[20] | (short) self_id & 0xFFFF;
                    target[22] = entity_combat_tile(attacker);
                    target[26] = 10;
                    if ((npc_defs[target[11]][13] & 0x80) != 0) {
                        aggro_pack((short) ((target[2] & 0xFFFF0000) >> 16), true);
                    }
                }
                apply_hp_damage(hit, target, attacker);
                if (hit > 0) {
                    if (weapon_effect_sum(weapon, descriptor, 8) != 0) {
                        spawn_flash_effect(
                                target[4], World.entity_depth_key(target) + 1, 4096, 0, 0, 512);
                    }
                    if (weapon_effect_sum(weapon, descriptor, 7) != 0) {
                        spawn_burst_effect(
                                target[4], World.entity_depth_key(target) + 1, 4096, 0, 0, 2048);
                    }
                }
            }
        }
        return cooldown;
    }

    /**
     * {@code c.a:(IIIIIIIZ)I} — {@code roll_melee_damage}: the hit roll gates
     * everything; on a hit the base draws uniformly between the min/max
     * curves, the player swing adds the flat w[48..50] bonuses, the target
     * armour subtracts, a player crit doubles (floored at 10, with the vibra
     * buzz), and the result floors at 1.
     */
    public static int roll_melee_damage(
            int stat1, int stat2, int offense, int stat3, int armor, int cbonus, int wdamage, boolean player_swing) {
        if (!hit_roll(offense, stat2)) {
            return 0;
        }
        int lo = damage_min(stat1, wdamage, stat2);
        int hi = damage_max(stat1, wdamage, stat2);
        int hit = GameShell.random_in_range(lo, hi);
        if (player_swing) {
            hit += player_state[48];
            hit += player_state[49];
            hit += player_state[50];
        }
        hit -= armor;
        if (player_swing && crit_roll(stat3 + cbonus, stat1, stat2, offense)) {
            if ((hit <<= 1) < 10) {
                hit = 10;
            }
            if (GameShell.test_context(3)) {
                try {
                    com.nokia.mid.ui.DeviceControl.startVibra(50, 500L);
                } catch (Exception exception) {
                    Exception saved = exception;
                    exception.printStackTrace();
                }
            }
        }
        if (hit < 1) {
            hit = 1;
        }
        return hit;
    }

    /**
     * {@code c.a:(I[I[I)Z} — {@code apply_hp_damage}: subtract {@code damage}
     * from the target's packed low-short HP (the player guarded by god mode;
     * a creature also clears its col-13 bit 8 and refreshes the target link),
     * returning whether the target just died — a player kill of a creature
     * credits stat 25 with the target def's col-12 XP.
     */
    public static boolean apply_hp_damage(int damage, int[] target, int[] attacker) {
        int before;
        int after;
        boolean died = false;
        boolean unused = false;
        boolean unused2 = false;
        if ((target[3] & 0x10) != 0) {
            before = after = (int) (target[12] & 0xFFFF);
            if (!god_mode) {
                target[12] = target[12] & 0xFFFF0000;
                target[12] = target[12] | (short) (after -= damage) & 0xFFFF;
            }
            if (before > 0 && after <= 0) {
                died = true;
            }
        }
        if ((target[3] & 0x20) != 0) {
            before = after = (int) (target[12] & 0xFFFF);
            target[12] = target[12] & 0xFFFF0000;
            target[12] = target[12] | (short) (after -= damage) & 0xFFFF;
            if (before > 0 && after <= 0) {
                died = true;
            }
            target[13] = target[13] & 0xFFFFFFF7;
            set_target_plate(combat_target);
        }
        if (attacker != null && died && (attacker[3] & 0x10) != 0 && (target[3] & 0x20) != 0) {
            int[] target_def = entity_descriptor(target);
            apply_stat_delta(25, target_def[12], true, false, player_state);
        }
        return died;
    }

    /**
     * {@code c.a:()Z} — {@code auto_target_enabled}: the auto-target gate —
     * true with no equipped spell, a voided spell slot, or a spell whose def
     * col-6 is non-zero (an offensive spell keeps targeting; only a col-6-zero
     * utility spell disables it).
     */
    public static boolean auto_target_enabled() {
        return player_state[45] == -1
                || inventory[4][player_state[45]][4] == -1
                || def_u[inventory[4][player_state[45]][4]][6] != 0;
    }

    /**
     * {@code c.Q:()V} — {@code acquire_action_target}: the action-key manual
     * target CYCLE — probe from the slot after the current target, take the
     * first valid one (clearing the suppression); wrapping past the end
     * SUPPRESSES auto-targeting and leaves no target.
     */
    public static void acquire_action_target() {
        if (npc_entities.length == 0) {
            combat_target = -1;
            return;
        }
        int probe = combat_target == -1 ? 0 : combat_target + 1;
        combat_target = -1;
        for (int i = 0; i < npc_entities.length; ++i) {
            if (probe == npc_entities.length) {
                auto_target_suppressed = true;
                return;
            }
            if (validate_combat_target(probe)) {
                combat_target = probe;
                auto_target_suppressed = false;
                return;
            }
            ++probe;
        }
    }

    /**
     * {@code c.b:()I} — {@code acquire_combat_target}: the nearest valid,
     * attackable creature by squared screen-scaled distance, else -1.
     */
    public static int acquire_combat_target() {
        int best = -1;
        int best_d = -1;
        for (int i = 0; i < npc_entities.length; ++i) {
            if (validate_combat_target(i) && target_attackable(i)) {
                int dx = (npc_entities[i][4] - player_state[4]) * World.tile_cell_width >> 12;
                int dy = (npc_entities[i][5] - player_state[5]) * World.tile_cell_width >> 12;
                int d = dx * dx + dy * dy;
                if (d < best_d || best_d == -1) {
                    best_d = d;
                    best = i;
                }
            }
        }
        return best;
    }

    /**
     * {@code c.b:(I)Z} — {@code validate_combat_target}: a live target link —
     * in range of the table, def-linked (col 11), not dead/gone (col-13 bit 2),
     * not hidden (col-3 0x10000), not a def-class-6..9 creature
     * ({@code entity_def_type_is_hostile} — the auto-target never locks those
     * classes), and ON SCREEN (the camera-relative scaled position within the
     * viewport).
     */
    public static boolean validate_combat_target(int target) {
        if (target < 0
                || target >= npc_entities.length
                || npc_entities[target][11] == -1
                || (npc_entities[target][13] & 2) != 0
                || (npc_entities[target][3] & 0x10000) != 0
                || entity_def_type_is_hostile(target)) {
            return false;
        }
        int sx = (npc_entities[target][4] * World.tile_cell_width >> 12) - camera_x;
        int sy = (npc_entities[target][5] * World.tile_cell_width >> 12) - camera_y;
        return sx >= 0 && sx <= screen_width && sy >= 0 && sy <= screen_height;
    }

    /**
     * {@code c.p:(I)Z} — {@code target_attackable}: the target is within the
     * weapon's reach (an equipped offensive spell overrides the reach with
     * {@code def col-7 * 4096 / 10}) and there is a clear shot (the LOS walk).
     * The upper guard is {@code target > length} — the retail off-by-one; an
     * index equal to the length would throw exactly as the Java does.
     */
    public static boolean target_attackable(int target) {
        if (target < 0 || target > npc_entities.length) {
            return false;
        }
        int reach = weapon_range(equipped_weapon());
        if (player_state[45] != -1 && inventory[4][player_state[45]][4] != -1) {
            int[] spell = def_u[inventory[4][player_state[45]][4]];
            if (spell[6] > 0) {
                reach = spell[7] * 4096 / 10;
            }
        }
        return World.reachable_within(player_state, npc_entities[target], reach)
                && World.has_clear_shot(player_state, npc_entities[target]);
    }

    /** {@code c.a:()I} — {@code find_free_spell_slot}: the first inactive table_v slot, else -1. */
    public static int find_free_spell_slot() {
        for (int i = 0; i < table_v.length; ++i) {
            if (table_v[i][6] == -1) {
                return i;
            }
        }
        return -1;
    }

    /**
     * {@code c.j:(I)V} — {@code cast_spell}: a mid-cast fire CANCELS (the sim
     * unfreezes, the key edges reset); else a free slot arms the cast — the
     * mana gate, the target resolve (self / the locked creature / the
     * facing-offset point), the col-6 pack [def | 1 | 0 | 2], the silent-cast
     * sound, the frame meter, the caster position, and the sim freeze.
     */
    public static void cast_spell(int spell) {
        if (sim_frozen) {
            sim_frozen = false;
            reset_key_release_state();
            clear_action_state();
            return;
        }
        int slot = find_free_spell_slot();
        if (slot >= 0) {
            int def = inventory[4][spell][4];
            int[] row = def_u[def];
            if (row[4] * (short) ((player_state[13] & 0xFFFF0000) >> 16) / 100
                    > (short) (player_state[13] & 0xFFFF)) {
                return;
            }
            if ((short) ((row[6] & 0xFFFF0000) >> 16) <= 0) {
                if ((short) (row[6] & 0xFFFF) != 0) {
                    if (combat_target < 0) {
                        spell_targets[slot] = null;
                        int reach = row[7] * 4096 / 10;
                        switch (player_state[30]) {
                            case 0: {
                                table_v[slot][9] = player_state[4];
                                table_v[slot][10] = player_state[5] - reach;
                                break;
                            }
                            case 1: {
                                table_v[slot][9] = player_state[4] + reach;
                                table_v[slot][10] = player_state[5];
                                break;
                            }
                            case 2: {
                                table_v[slot][9] = player_state[4];
                                table_v[slot][10] = player_state[5] + reach;
                                break;
                            }
                            case 3: {
                                table_v[slot][9] = player_state[4] - reach;
                                table_v[slot][10] = player_state[5];
                                break;
                            }
                        }
                    } else {
                        spell_targets[slot] = npc_entities[combat_target];
                    }
                } else {
                    spell_targets[slot] = player_state;
                }
            } else {
                spell_targets[slot] = null;
            }
            table_v[slot][6] = table_v[slot][6] & -256;
            table_v[slot][6] = table_v[slot][6] | (byte) def & 0xFF;
            table_v[slot][6] = table_v[slot][6] & -65281;
            table_v[slot][6] = table_v[slot][6] | 0x100;
            table_v[slot][6] = table_v[slot][6] & -16711681;
            table_v[slot][6] = table_v[slot][6] | 0;
            table_v[slot][6] = table_v[slot][6] & 0xFFFFFF;
            table_v[slot][6] = table_v[slot][6] | 0x2000000;
            if (row[5] == -1 && !sim_frozen) {
                GameShell.request_sound(row[9]);
            }
            table_v[slot][7] = 0;
            table_v[slot][8] = 655360;
            table_v[slot][4] = player_state[4];
            table_v[slot][5] = player_state[5];
            sim_frozen = true;
            reset_key_release_state();
            clear_action_state();
        }
    }

    /**
     * {@code c.g:(III)V} — {@code spawn_levelup_effect} (kind 13): the heal
     * spawner's twin with the 12288 height range.
     */
    public static void spawn_levelup_effect(int x, int y, int ref) {
        int[] row = table_o[effect_cursor];
        row[3] = row[3] & ~0x10000;
        table_o[effect_cursor][4] = x;
        table_o[effect_cursor][5] = y;
        table_o[effect_cursor][6] = 0;
        table_o[effect_cursor][7] = 0;
        table_o[effect_cursor][8] = 0;
        table_o[effect_cursor][9] = 0;
        table_o[effect_cursor][10] = 20;
        table_o[effect_cursor][11] = 13;
        table_o[effect_cursor][12] = ref;
        for (int i = 0; i < 60; i += 6) {
            effect_particles[effect_cursor][i + 0] = (short) (GameShell.random_below(4096) - 2048);
            effect_particles[effect_cursor][i + 1] = (short) (GameShell.random_below(4096) - 2048);
            effect_particles[effect_cursor][i + 2] = (short) (GameShell.random_below(12288) + 0);
            effect_particles[effect_cursor][i + 3] = 0;
            effect_particles[effect_cursor][i + 4] = 0;
            effect_particles[effect_cursor][i + 5] = 0;
        }
        World.place_entity(table_o[effect_cursor], x >> 12, y >> 12);
        ++effect_cursor;
        effect_cursor %= 8;
    }

    /** {@code c.a:[B} — {@code mascot_part_remap}: the {@code full}-mode part remap ({@code -1} keeps the part). */
    public static byte[] mascot_part_remap = {4, 5, 6, 7, -1, -1, -1, -1, 4, 5, 6, 7, 4, 5, 6, 7, 4};

    /** {@code c.a:[S} — {@code mascot_anchor_scratch}: the shared anchor out scratch (f198a). */
    public static short[] mascot_anchor_scratch = new short[4];

    /**
     * {@code c.a:([IZ)[S} — {@code mascot_frame_anchor} (jadx {@code m96a}): the
     * entity's current Mascot frame box {@code [minX, minY, maxX, maxY]} into the
     * shared scratch from the derived anchor table; null for a non-model row
     * (scratch zeroed) or an unloaded slot; {@code full} remaps the part and
     * pins the run index to 0; out-of-range frame/state clamp to 0.
     */
    public static short[] mascot_frame_anchor(int[] entity, boolean full) {
        if ((entity[3] & 0x4) == 0) {
            mascot_anchor_scratch[0] = 0;
            mascot_anchor_scratch[1] = 0;
            mascot_anchor_scratch[2] = 0;
            mascot_anchor_scratch[3] = 0;
            return null;
        }
        int slot = model_slot_index(entity);
        if (slot == -1 || model_page_images[slot] == null) {
            return null;
        }
        int frame = model_frame_index(entity);
        int state = model_state_index(entity);
        int part = p_field(entity);
        int run = model_stream_index(entity);
        if (full) {
            if (mascot_part_remap[part] != -1) {
                part = mascot_part_remap[part];
            }
            run = 0;
        }
        if (frame < 0 || frame >= mascot_anchor_table[slot].length) {
            frame = 0;
        }
        if (state < 0 || state >= mascot_anchor_table[slot][frame].length) {
            state = 0;
        }
        for (int i = 0; i < 4; i++) {
            mascot_anchor_scratch[i] = mascot_anchor_table[slot][frame][state][part][run * 4 + i];
        }
        return mascot_anchor_scratch;
    }

    /** {@code c.X:()V} — select the player's model frame/state for the equipped weapon. */
    public static void update_player_pose() {
        byte frame = 0;
        int state = 0;
        int clazz = weapon_class(equipped_weapon());
        int slot = player_state[42];
        switch (clazz) {
            case 0: {
                frame = model_anim_state_map[0][1];
                state = entity_descriptor(inventory[0][slot])[16];
                break;
            }
            case 1: {
                state = entity_descriptor(inventory[0][slot])[16];
                int model = model_slot_index(player_state);
                int state_count = 0;
                if (model_anim_state_map[0][2] < model_part_attach[model].length) {
                    state_count = model_part_attach[model][model_anim_state_map[0][2]].length;
                }
                if (state > state_count) {
                    frame = model_anim_state_map[0][1];
                    break;
                }
                frame = model_anim_state_map[0][2];
                break;
            }
            case 2: {
                frame = model_anim_state_map[0][3];
                state = entity_descriptor(inventory[0][slot])[16];
                break;
            }
            case 3: {
                frame = model_anim_state_map[0][4];
                state = entity_descriptor(inventory[0][slot])[16];
                break;
            }
            case 4: {
                frame = model_anim_state_map[0][5];
                break;
            }
            default: {
                frame = model_anim_state_map[0][0];
            }
        }
        if (player_state[45] != -1) {
            frame = model_anim_state_map[0][5];
            state = 0;
        }
        if (frame < 0 || frame >= model_frame_count(player_state)) {
            frame = 0;
        }
        if (state < 0 || state >= model_state_count(player_state)) {
            state = 0;
        }
        if (model_frame_index(player_state) != frame) {
            set_model_frame(player_state, frame);
        }
        if (model_state_index(player_state) != state) {
            set_model_state(player_state, state);
        }
    }

    /** {@code c.T:[I} — {@code terrain_flavor1_t}: FLAVOR-1 overworld terrains (with {@code terrain_flavor1_l}). */
    public static int[] terrain_flavor1_t = {2, 3, 4};

    /** {@code c.C:[I} — {@code terrain_flavor2_c}: the FLAVOR-2 overworld terrain. */
    public static int[] terrain_flavor2_c = {5};

    /** {@code c.l:[I} — {@code terrain_flavor1_l}: FLAVOR-1 overworld terrains. */
    public static int[] terrain_flavor1_l = {6, 7};

    /** {@code c.o:[I} — {@code encounter_class1_terrain}: terrains offering a CLASS-1 encounter. */
    public static int[] encounter_class1_terrain = {0, 1, 31, 32, 33};

    /** {@code c.I:[I} — {@code encounter_class2_terrain}: terrains a coin flip upgrades to CLASS 2. */
    public static int[] encounter_class2_terrain = {34, 35};

    /** {@code c.A:[I} — {@code encounter_safe_terrain}: terrains whose 5x5 window suppresses encounters. */
    public static int[] encounter_safe_terrain = {9, 10, 13, 14, 17, 18, 22, 23, 24, 25, 26, 28, 29, 30};

    /**
     * {@code c.e:()Z} — {@code overworld_random_encounter}: on the overworld
     * origin {@code (1, 2)}, a 1-in-10 roll offers a wilderness encounter unless
     * a SAFE terrain sits in the 5x5 window; the standing terrain classifies the
     * encounter class/flavor, the walk direction maps to the RETURN facing,
     * {@code World.roll_wilderness_party()} builds the party, and the party
     * message opens through {@code show_message_box} wired to the travel-confirm
     * pair 102/101 with the dialog context set.
     */
    public static boolean overworld_random_encounter() {
        if (player_state[11] != 0
                || (short) (World.level_origin_id & 0xFFFF) != 1
                || (short) ((World.level_origin_id & 0xFFFF0000) >> 16) != 2
                || GameShell.random_below(10) != 0) {
            return false;
        }
        short tx = (short) (player_state[0] & 0xFFFF);
        short ty = (short) ((player_state[0] & 0xFFFF0000) >> 16);
        int terrain = ((short) ((World.tile_map[ty][tx] & 0xFFFF0000) >> 16)) & 0xFF;
        for (int dx = -2; dx <= 2; ++dx) {
            for (int dy = -2; dy <= 2; ++dy) {
                if (tx + dx >= 0
                        && tx + dx < World.tile_grid_width
                        && ty + dy >= 0
                        && ty + dy < World.tile_grid_height) {
                    int near = ((short) ((World.tile_map[ty + dy][tx + dx] & 0xFFFF0000) >> 16)) & 0xFF;
                    for (int i = 0; i < encounter_safe_terrain.length; ++i) {
                        if (near == encounter_safe_terrain[i]) {
                            return false;
                        }
                    }
                }
            }
        }
        int clazz = 0;
        int flavor = 0;
        int back = 4;
        for (int i = 0; i < encounter_class1_terrain.length; ++i) {
            if (terrain == encounter_class1_terrain[i]) {
                clazz = 1;
            }
        }
        if (GameShell.random_below(2) == 0) {
            for (int i = 0; i < encounter_class2_terrain.length; ++i) {
                if (terrain == encounter_class2_terrain[i]) {
                    clazz = 2;
                }
            }
        }
        for (int i = 0; i < terrain_flavor2_c.length; ++i) {
            if (terrain == terrain_flavor2_c[i]) {
                flavor = 2;
            }
        }
        for (int i = 0; i < terrain_flavor1_t.length; ++i) {
            if (terrain == terrain_flavor1_t[i]) {
                flavor = 1;
            }
        }
        for (int i = 0; i < terrain_flavor1_l.length; ++i) {
            if (terrain == terrain_flavor1_l[i]) {
                flavor = 1;
            }
        }
        switch (player_state[30]) {
            case 0: {
                back = 2;
                break;
            }
            case 1: {
                back = 3;
                break;
            }
            case 2: {
                back = 0;
                break;
            }
            case 3: {
                back = 1;
            }
        }
        World.roll_wilderness_party();
        String message = GameShell.localized_text(432);
        for (int k = 0; k < World.party_kind_count; ++k) {
            String name = "";
            switch (World.party_kinds[k]) {
                case 0: {
                    name = GameShell.localized_text(175);
                    break;
                }
                case 1: {
                    name = GameShell.localized_text(176);
                    break;
                }
                case 2: {
                    name = GameShell.localized_text(177);
                    break;
                }
                case 3: {
                    name = GameShell.localized_text(178);
                    break;
                }
                case 4: {
                    name = GameShell.localized_text(180);
                    break;
                }
                case 5: {
                    name = GameShell.localized_text(179);
                }
            }
            message = message + " " + name + " ";
            if (k + 1 < World.party_kind_count) {
                message = message + GameShell.localized_text(433);
            }
        }
        String body = message + GameShell.localized_text(434);
        set_dialog_context(clazz, flavor, back);
        show_message_box(body, GameShell.localized_text(314), 102, 101);
        return true;
    }

    /** {@code c.k:()V} — {@code update_camera}. */
    public static void update_camera() {
        boolean follow_player = true;
        if (combat_target != -1) {
            int dx = player_state[4] - npc_entities[combat_target][4];
            int dy = player_state[5] - npc_entities[combat_target][5];
            if (iabs(dx) * 4 / 3 < (screen_width << 12) / World.tile_cell_width
                    && iabs(dy) * 4 / 3 < (screen_height << 12) / World.tile_cell_width) {
                follow_player = false;
                int midpoint_x = player_state[4] + npc_entities[combat_target][4] >> 1;
                int midpoint_y = player_state[5] + npc_entities[combat_target][5] >> 1;
                camera_target_x = (midpoint_x * World.tile_cell_width >> 12) - (screen_width >> 1);
                camera_target_y = (midpoint_y * World.tile_cell_width >> 12) - (screen_height >> 1);
            }
        }
        if (follow_player) {
            camera_target_x = (player_state[4] * World.tile_cell_width >> 12) - (screen_width >> 1);
            camera_target_y = (player_state[5] * World.tile_cell_width >> 12) - (screen_height >> 1);
            switch (player_state[30]) {
                case 0:
                    camera_target_y -= 1 * World.tile_cell_height;
                    break;
                case 1:
                    camera_target_x += 1 * World.tile_cell_width;
                    break;
                case 2:
                    camera_target_y += 1 * World.tile_cell_height;
                    break;
                case 3:
                    camera_target_x -= 1 * World.tile_cell_width;
                    break;
            }
        }
        camera_x = camera_x * 100 + camera_target_x * 28 >> 7;
        camera_y = camera_y * 100 + camera_target_y * 28 >> 7;
        if (player_state[11] != 0) {
            if (camera_x < -(0 * World.tile_cell_height)) {
                camera_x = -(0 * World.tile_cell_height);
            }
            if (camera_y < -(3 * World.tile_cell_height)) {
                camera_y = -(3 * World.tile_cell_height);
            }
            if (camera_x > (World.tile_grid_width + 0) * World.tile_cell_width - screen_width) {
                camera_x = (World.tile_grid_width + 0) * World.tile_cell_width - screen_width;
            }
            if (camera_y > (World.tile_grid_height + 3) * World.tile_cell_height - screen_height) {
                camera_y = (World.tile_grid_height + 3) * World.tile_cell_height - screen_height;
            }
            if ((World.tile_grid_width + 0) * World.tile_cell_width < screen_width) {
                camera_x = (World.tile_grid_width * World.tile_cell_width >> 1) - (screen_width >> 1);
            }
            if ((World.tile_grid_height + 6) * World.tile_cell_height < screen_height) {
                camera_y = (World.tile_grid_height * World.tile_cell_height >> 1) - (screen_height >> 1);
                return;
            }
        } else {
            if (camera_x < -(0 * World.tile_cell_height)) {
                camera_x = -(0 * World.tile_cell_height);
            }
            if (camera_y < -(0 * World.tile_cell_height) - hud_top_margin) {
                camera_y = -(0 * World.tile_cell_height) - hud_top_margin;
            }
            if (camera_x > (World.tile_grid_width + 0) * World.tile_cell_width - screen_width) {
                camera_x = (World.tile_grid_width + 0) * World.tile_cell_width - screen_width;
            }
            if (camera_y > (World.tile_grid_height + 5) * World.tile_cell_height - screen_height) {
                camera_y = (World.tile_grid_height + 5) * World.tile_cell_height - screen_height;
            }
            if ((World.tile_grid_width + 0) * World.tile_cell_width < screen_width) {
                camera_x = (World.tile_grid_width * World.tile_cell_width >> 1) - (screen_width >> 1);
            }
            if ((World.tile_grid_height + 5) * World.tile_cell_height < screen_height) {
                camera_y = (World.tile_grid_height * World.tile_cell_height >> 1) - (screen_height >> 1);
            }
        }
    }

    /** {@code c.x:()V} — {@code update_projectiles}. NOT YET RECOVERED. */
    public static void update_projectiles() {
        for (int i = 0; i < table_j.length; ++i) {
            if ((table_j[i][3] & 0x10000) != 0) {
                continue;
            }
            short kind = (short) (table_j[i][14] & 0xFFFF);
            int[] target = World.entities[(short) ((table_j[i][11] & 0xFFFF0000) >> 16)];
            short total = (short) ((table_j[i][13] & 0xFFFF0000) >> 16);
            int remaining = ((short) (table_j[i][13] & 0xFFFF)) - 1;
            if (remaining == 0) {
                projectile_impact(table_j[i], (short) ((table_j[i][11] & 0xFFFF0000) >> 16));
                continue;
            }
            int[] tick = table_j[i];
            tick[13] = tick[13] & 0xFFFF0000;
            int[] tick2 = table_j[i];
            tick2[13] = tick2[13] | ((short) remaining) & 0xFFFF;
            int dx = table_j[i][9] - target[4];
            int dy = table_j[i][10] - target[5];
            int dist = msqrt(dx * dx + dy * dy);
            if (dist == 0) {
                int[] spent = table_j[i];
                spent[3] = spent[3] | 0x10000;
                World.unlink_entity(table_j[i]);
                continue;
            }
            int fromX = table_j[i][6];
            int fromY = table_j[i][7];
            table_j[i][6] = dx * remaining / total + target[4];
            table_j[i][7] = dy * remaining / total + target[5];
            int blocked = World.los_clear(
                    fromX, fromY, table_j[i][6], table_j[i][7], 4144, projectile_los_scratch, true);
            if (blocked == -2 || blocked == (short) (table_j[i][11] & 0xFFFF)) {
                table_j[i][4] = table_j[i][6] + dx * projectile_kinds[kind * 7 + 4] / dist;
                table_j[i][5] = table_j[i][7] + dy * projectile_kinds[kind * 7 + 4] / dist;
                short arc = (short) ((table_j[i][8] & 0xFFFF0000) >> 16);
                table_j[i][8] = arc & 0xFFFF
                        | ((short) (arc + projectile_kinds[kind * 7 + 6] * (remaining - (total >> 1))))
                                << 16 & 0xFFFF0000;
                World.unlink_entity(table_j[i]);
                table_j[i][0] = ((short) (table_j[i][4] >> 12)) & 0xFFFF
                        | ((short) (table_j[i][5] >> 12)) << 16 & 0xFFFF0000;
                World.link_entity(table_j[i]);
            } else if (blocked == -1) {
                projectile_impact(table_j[i], -1);
            } else {
                projectile_impact(table_j[i], blocked);
            }
        }
    }

    /**
     * {@code c.i:()V} — {@code update_particles}: tick every live effect row —
     * the dwell decrement, the per-kind step while alive, the spent flag + the
     * (-1,-1) unplace on expiry.
     */
    public static void update_particles() {
        for (int row = 0; row < table_o.length; ++row) {
            if ((table_o[row][3] & 0x10000) != 0) {
                continue;
            }
            table_o[row][10] = table_o[row][10] - 1;
            if (table_o[row][10] > 0) {
                switch (table_o[row][11]) {
                    case 8: {
                        step_glow_effect(table_o[row]);
                        break;
                    }
                    case 9: {
                        step_heal_effect(table_o[row]);
                        break;
                    }
                    case 10: {
                        step_falling_effect(table_o[row]);
                        break;
                    }
                    case 11: {
                        step_rising_effect(table_o[row]);
                        break;
                    }
                    case 13: {
                        step_levelup_effect(table_o[row]);
                        break;
                    }
                    case 14: {
                        step_ring_effect(table_o[row]);
                        break;
                    }
                }
                continue;
            }
            table_o[row][3] = table_o[row][3] | 0x10000;
            World.place_entity(table_o[row], -1, -1);
        }
    }

    /** {@code c.f:([I)V} — {@code step_glow_effect} (kind 8): the entity follow. */
    public static void step_glow_effect(int[] row) {
        if (row[12] != -1) {
            World.entity_point(World.entities[row[12]], effect_follow_scratch_v);
            effect_follow_scratch_v[1] = World.entity_depth_key(World.entities[row[12]]) + 1;
            row[4] = effect_follow_scratch_v[0];
            row[5] = effect_follow_scratch_v[1] + 1;
        }
    }

    /**
     * {@code c.i:([I)V} — {@code step_heal_effect} (kind 9): every particle's
     * height rises 256, wrapping past 8192 to a fresh {@code random_below(256)};
     * then the entity follow.
     */
    public static void step_heal_effect(int[] row) {
        short slot = (short) ((row[2] & 0xFFFF0000) >> 16);
        for (int i = 0; i < 60; i += 6) {
            short[] p = effect_particles[slot];
            p[i + 2] = (short) (p[i + 2] + 256);
            if (effect_particles[slot][i + 2] > 8192) {
                effect_particles[slot][i + 2] = (short) (0 + GameShell.random_below(256));
            }
        }
        if (row[12] != -1) {
            World.entity_point(World.entities[row[12]], effect_follow_scratch_a);
            effect_follow_scratch_a[1] = World.entity_depth_key(World.entities[row[12]]) + 1;
            row[4] = effect_follow_scratch_a[0];
            row[5] = effect_follow_scratch_a[1] + 1;
        }
    }

    /**
     * {@code c.c:([I)V} — {@code step_falling_effect} (kind 10): fall 2048 while
     * the height is non-negative; crossing zero spawns the directed burst.
     */
    public static void step_falling_effect(int[] row) {
        if (row[6] < 0) {
            return;
        }
        int x = row[4] + (row[6] >> 1);
        int y = row[5];
        int z = row[6];
        row[6] = row[6] - 2048;
        if (row[6] < 0) {
            spawn_burst_effect(x, y, z, row[4] - x, row[5] - y, row[6] - z);
        }
    }

    /**
     * {@code c.b:([I)V} — {@code step_rising_effect} (kind 11): rise 512 with the
     * col-7/8 wobble whose acceleration flips around zero.
     */
    public static void step_rising_effect(int[] row) {
        row[6] = row[6] + 512;
        row[7] = row[7] + row[8];
        if (row[7] < 0) {
            row[8] = row[8] + 128;
        } else {
            row[8] = row[8] - 128;
        }
    }

    /**
     * {@code c.h:([I)V} — {@code step_levelup_effect} (kind 13): the heal
     * stepper's twin with the 1024 rise and the 12288 wrap.
     */
    public static void step_levelup_effect(int[] row) {
        short slot = (short) ((row[2] & 0xFFFF0000) >> 16);
        for (int i = 0; i < 60; i += 6) {
            short[] p = effect_particles[slot];
            p[i + 2] = (short) (p[i + 2] + 1024);
            if (effect_particles[slot][i + 2] > 12288) {
                effect_particles[slot][i + 2] = (short) (0 + GameShell.random_below(256));
            }
        }
        if (row[12] != -1) {
            World.entity_point(World.entities[row[12]], effect_follow_scratch_u);
            effect_follow_scratch_u[1] = World.entity_depth_key(World.entities[row[12]]) + 1;
            row[4] = effect_follow_scratch_u[0];
            row[5] = effect_follow_scratch_u[1] + 1;
        }
    }

    /**
     * {@code c.a:([I)V} — {@code step_ring_effect} (kind 14): the entity follow,
     * then the height — 8192, or a MODEL target's Mascot frame anchor.
     */
    public static void step_ring_effect(int[] row) {
        if (row[12] != -1) {
            World.entity_point(World.entities[row[12]], effect_follow_scratch_i);
            effect_follow_scratch_i[1] = World.entity_depth_key(World.entities[row[12]]) + 1;
            row[4] = effect_follow_scratch_i[0];
            row[5] = effect_follow_scratch_i[1] + 1;
            int h = 8192;
            if ((World.entities[row[12]][3] & 4) != 0) {
                h = -((mascot_frame_anchor(World.entities[row[12]], true)[1] << 12)
                        / World.tile_cell_width);
            }
            row[6] = h;
        }
    }

    /**
     * {@code c.p:()V} — {@code update_spells}: the four-phase spell machine per
     * active slot — 0 CASTS (the range gate with the mana refund, the timer
     * with the 12+facing pose, the commit: the AoE burst-point seed, the
     * flyer's 8+facing release into phase 2, the instant/charge applies),
     * 3 CHANNELS (the 10-step meter with the repeated apply), 2 FLIES the
     * bolt, 4 EXPIRES through the frame advance.
     */
    public static void update_spells() {
        for (int i = 0; i < table_v.length; ++i) {
            if (table_v[i][6] == -1) {
                continue;
            }
            int[] row = def_u[(byte) (table_v[i][6] & 0xFF)];
            int mana = row[4] * (short) ((player_state[13] & 0xFFFF0000) >> 16) / 100;
            if (mana < 1) {
                mana = 1;
            }
            if ((byte) ((table_v[i][6] >> 16) & 0xFF) == 0) {
                if ((short) (row[6] & 0xFFFF) == 0
                        || combat_target < 0
                        || World.reachable_within(
                                player_state, npc_entities[combat_target], row[7] * 4096 / 10)) {
                    byte charge = (byte) ((table_v[i][6] >> 8) & 0xFF);
                    int duration = row[5];
                    byte timer = (byte) ((table_v[i][6] >> 24) & 0xFF);
                    if (timer >= 0 && sim_frozen) {
                        if (combat_target != -1) {
                            player_state[30] = facing(
                                    npc_entities[combat_target][4] - player_state[4],
                                    npc_entities[combat_target][5] - player_state[5]);
                            set_anim(player_state, 12 + player_state[30]);
                        }
                        int next = timer - 1;
                        table_v[i][6] = table_v[i][6] & 0xFFFFFF;
                        table_v[i][6] = table_v[i][6] | (byte) next << 24 & 0xFF000000;
                    } else if ((short) (player_state[13] & 0xFFFF) - mana < 0 || !sim_frozen) {
                        if ((short) ((row[6] & 0xFFFF0000) >> 16) > 0) {
                            if ((short) (row[6] & 0xFFFF) == 0) {
                                table_v[i][0] = (short) (player_state[0] & 0xFFFF) & 0xFFFF
                                        | (short) ((player_state[0] & 0xFFFF0000) >> 16) << 16
                                                & 0xFFFF0000;
                                table_v[i][4] = player_state[4];
                                table_v[i][5] = player_state[5];
                                table_v[i][9] = player_state[4];
                                table_v[i][10] = player_state[5];
                            } else if (combat_target < 0 || spell_targets[i] != null) {
                                table_v[i][4] = player_state[4];
                                table_v[i][5] = player_state[5];
                                table_v[i][9] = player_state[4];
                                table_v[i][10] = player_state[5];
                            } else {
                                table_v[i][0] = (short) (npc_entities[combat_target][0] & 0xFFFF)
                                                & 0xFFFF
                                        | (short) ((npc_entities[combat_target][0] & 0xFFFF0000)
                                                        >> 16)
                                                << 16 & 0xFFFF0000;
                                table_v[i][4] = npc_entities[combat_target][4];
                                table_v[i][5] = npc_entities[combat_target][5];
                                table_v[i][9] = npc_entities[combat_target][4];
                                table_v[i][10] = npc_entities[combat_target][5];
                            }
                        }
                        if (duration != -1) {
                            apply_stat_delta(1, -mana, true, false, player_state);
                            set_anim(player_state, 8 + player_state[30]);
                            table_v[i][6] = table_v[i][6] & -16711681;
                            table_v[i][6] = table_v[i][6] | 0x20000;
                            GameShell.request_sound(row[9]);
                            World.place_entity(
                                    table_v[i],
                                    (short) (player_state[0] & 0xFFFF),
                                    (short) ((player_state[0] & 0xFFFF0000) >> 16));
                        } else {
                            table_v[i][6] = -1;
                            set_anim(player_state, 0 + player_state[30]);
                        }
                        sim_frozen = false;
                        attack_cooldown = 10;
                    } else if (duration != -1) {
                        apply_stat_delta(1, -mana, true, false, player_state);
                        table_v[i][6] = table_v[i][6] & -65281;
                        table_v[i][6] = table_v[i][6] | (byte) (charge + 1) << 8 & 0xFF00;
                        table_v[i][6] = table_v[i][6] & 0xFFFFFF;
                        table_v[i][6] = table_v[i][6] | 0x2000000;
                    } else if (apply_spell_effect(i, charge, spell_targets[i])) {
                        charge = 0;
                        apply_stat_delta(1, -mana, true, false, player_state);
                        table_v[i][6] = table_v[i][6] & -65281;
                        table_v[i][6] = table_v[i][6] | (byte) (charge + 1) << 8 & 0xFF00;
                        table_v[i][6] = table_v[i][6] & 0xFFFFFF;
                        table_v[i][6] = table_v[i][6] | 0x2000000;
                    } else {
                        apply_stat_delta(1, -mana, true, false, player_state);
                        attack_cooldown = 10;
                        table_v[i][6] = -1;
                        sim_frozen = false;
                    }
                } else {
                    apply_stat_delta(
                            1,
                            mana * ((byte) ((table_v[i][6] >> 8) & 0xFF) - 1),
                            true,
                            false,
                            player_state);
                    table_v[i][6] = -1;
                    sim_frozen = false;
                }
            } else if ((byte) ((table_v[i][6] >> 16) & 0xFF) == 3) {
                byte charge = (byte) ((table_v[i][6] >> 8) & 0xFF);
                int duration = row[5];
                int total = row[3] > 0 ? duration * (charge >> 1) : duration * charge;
                if (total <= 0) {
                    table_v[i][6] = table_v[i][6] & -16711681;
                    table_v[i][6] = table_v[i][6] | 0x40000;
                } else {
                    byte timer = (byte) ((table_v[i][6] >> 24) & 0xFF);
                    if (timer < 0) {
                        table_v[i][6] = table_v[i][6] & 0xFFFFFF;
                        table_v[i][6] = table_v[i][6] | 0xA000000;
                        apply_spell_effect(i, charge, spell_targets[i]);
                        table_v[i][7] = table_v[i][7] + 10;
                        if (table_v[i][7] >= total * mana) {
                            if (row[8] == 3) {
                                apply_spell_effect(i, charge, spell_targets[i]);
                            }
                            table_v[i][6] = table_v[i][6] & -16711681;
                            table_v[i][6] = table_v[i][6] | 0x40000;
                        }
                    } else {
                        int next = timer - 1;
                        table_v[i][6] = table_v[i][6] & 0xFFFFFF;
                        table_v[i][6] = table_v[i][6] | (byte) next << 24 & 0xFF000000;
                    }
                    advance_spell_frame(i, true);
                }
            } else if ((byte) ((table_v[i][6] >> 16) & 0xFF) == 2) {
                if (!fly_spell_bolt(i)) {
                    table_v[i][6] = table_v[i][6] & -16711681;
                    table_v[i][6] = table_v[i][6] | 0x30000;
                    table_v[i][6] = table_v[i][6] & 0xFFFFFF;
                    table_v[i][6] = table_v[i][6] | 0xA000000;
                    apply_spell_effect(i, (byte) ((table_v[i][6] >> 8) & 0xFF), spell_targets[i]);
                }
            } else if ((byte) ((table_v[i][6] >> 16) & 0xFF) == 4 && !advance_spell_frame(i, false)) {
                table_v[i][6] = -1;
                World.place_entity(table_v[i], -1, -1);
            }
        }
    }

    /**
     * {@code c.a:(IZ)Z} — {@code advance_spell_frame}: step the col-8 frame
     * counter toward its cap; at the cap, wrap when looping else report false.
     */
    public static boolean advance_spell_frame(int i, boolean loop) {
        int next = (short) (table_v[i][8] & 0xFFFF) + 1;
        if (next >= (short) ((table_v[i][8] & 0xFFFF0000) >> 16)) {
            if (!loop) {
                return false;
            }
            next = 0;
        }
        table_v[i][8] = table_v[i][8] & 0xFFFF0000;
        table_v[i][8] = table_v[i][8] | (short) next & 0xFFFF;
        return true;
    }

    /**
     * {@code c.a:(II[I)Z} — {@code apply_spell_effect}: the spell's per-target
     * application — the visual spawn, then the def_u col-8 kind switch (0 heal /
     * 1 direct damage with the retaliation link / 2 the DoT arm / 3 the sleep
     * meter) over the target-mode gates; a radius spell recurses over the AoE
     * box scan (the self arm first for classes 0/2).
     */
    public static boolean apply_spell_effect(int i, int charge, int[] target) {
        int[] row = def_u[(byte) (table_v[i][6] & 0xFF)];
        int duration = row[5];
        int radius = (short) ((row[6] & 0xFFFF0000) >> 16) * 4096;
        short cls = (short) (row[6] & 0xFFFF);
        int mana = row[4] * (short) ((player_state[13] & 0xFFFF0000) >> 16) / 100;
        if (mana < 1) {
            mana = 1;
        }
        if (target != null) {
            spawn_spell_visual(i, target);
        }
        if ((short) ((row[6] & 0xFFFF0000) >> 16) > 0 && target == null) {
            if (cls == 0 || cls == 2) {
                apply_spell_effect(i, charge, player_state);
            }
            spell_aoe_scratch[0] = table_v[i][9] - radius;
            spell_aoe_scratch[2] = table_v[i][9] + radius;
            spell_aoe_scratch[1] = table_v[i][10] - radius;
            spell_aoe_scratch[3] = table_v[i][10] + radius;
            int walk = World.scan_entities(spell_aoe_scratch, 32);
            while (walk != -1) {
                if ((World.entities[walk][13] & 2) == 0 && (World.entities[walk][3] & 0x10000) == 0) {
                    apply_spell_effect(i, charge, World.entities[walk]);
                }
                walk = (short) ((World.entities[walk][1] & 0xFFFF0000) >> 16);
            }
            return true;
        }
        if (target == null) {
            return false;
        }
        boolean self = (target[3] & 0x10) != 0 && (cls == 0 || cls == 2);
        boolean creature = (target[3] & 0x20) != 0
                && (cls == 2
                        || cls == 1
                                        && !entity_def_type_is_hostile(
                                                (short) ((target[2] & 0xFFFF0000) >> 16))
                        || cls == 4
                                        && (entity_def_type_is_hostile(
                                                        (short) ((target[2] & 0xFFFF0000) >> 16))
                                                || (target[13] & 0x80) != 0)
                        || cls == 3
                                && !entity_def_type_is_hostile(
                                        (short) ((target[2] & 0xFFFF0000) >> 16))
                                && (target[13] & 0x80) == 0);
        switch (row[8]) {
            case 0: {
                if (self) {
                    if (duration < 0
                            && (short) (player_state[12] & 0xFFFF)
                                    == (short) ((player_state[12] & 0xFFFF0000) >> 16)) {
                        return false;
                    }
                    apply_stat_delta(0, row[3] * charge * mana, true, false, player_state);
                    return true;
                }
                if (!creature) {
                    return true;
                }
                if (duration < 0
                        && (short) (target[12] & 0xFFFF)
                                == (short) ((target[12] & 0xFFFF0000) >> 16)) {
                    return false;
                }
                apply_stat_delta(0, row[3] * charge * mana, true, false, target);
                set_target_plate(combat_target);
                return true;
            }
            case 1: {
                int base = row[3] * mana;
                int hit = (duration >= 0 ? base * (charge >> 1) : base * charge)
                        - armor_by_type(4, target);
                if (hit <= 0) {
                    hit = 1;
                }
                if (self) {
                    if (duration < 0 && (short) (player_state[12] & 0xFFFF) <= 0) {
                        return false;
                    }
                    apply_stat_delta(0, -hit, true, false, player_state);
                }
                if (!creature) {
                    return true;
                }
                if ((short) (target[20] & 0xFFFF) == -1 || (short) (target[26] & 0xFFFF) < 3) {
                    short self_id = (short) (player_state[2] & 0xFFFF);
                    target[20] = target[20] & 0xFFFF0000;
                    target[20] = target[20] | self_id & 0xFFFF;
                    target[22] = entity_combat_tile(player_state);
                    target[26] = 10;
                    if ((npc_defs[target[11]][13] & 0x80) != 0) {
                        aggro_pack((short) ((target[2] & 0xFFFF0000) >> 16), true);
                    }
                }
                apply_hp_damage(hit, target, player_state);
                set_target_plate(combat_target);
                return true;
            }
            case 2: {
                if (creature && table_v[i][7] == 0 && npc_defs[target[11]][27] != 4) {
                    target[13] = target[13] | 0x80;
                    target[20] = -1;
                    target[22] = entity_combat_tile(target);
                    target[25] = duration * charge * mana * (100 - armor_by_type(4, target)) / 100;
                }
                if (target[25] > 0) {
                    return true;
                }
                table_v[i][6] = table_v[i][6] & -16711681;
                table_v[i][6] = table_v[i][6] | 0x40000;
                return true;
            }
            case 3: {
                if (!creature) {
                    return true;
                }
                if (table_v[i][7] >= duration * charge * mana * (100 - armor_by_type(4, target)) / 100) {
                    target[13] = target[13] & -9;
                    set_anim(target, 0 + (short) (target[27] & 0xFFFF));
                    table_v[i][6] = table_v[i][6] & -16711681;
                    table_v[i][6] = table_v[i][6] | 0x40000;
                    return true;
                }
                if (table_v[i][7] != 0 || npc_defs[target[11]][27] == 4) {
                    return true;
                }
                target[13] = target[13] | 8;
                set_anim(target, 16);
                short self_id = (short) (player_state[2] & 0xFFFF);
                target[20] = target[20] & 0xFFFF0000;
                target[20] = target[20] | self_id & 0xFFFF;
                if ((npc_defs[target[11]][13] & 0x80) == 0) {
                    return true;
                }
                aggro_pack((short) ((target[2] & 0xFFFF0000) >> 16), true);
                return true;
            }
            default: {
                return true;
            }
        }
    }

    /** {@code c.H:[I} — {@code spell_aoe_scratch}: the AoE box (D6 scratch). */
    public static int[] spell_aoe_scratch = new int[4];

    /** {@code c.N:[I} — {@code spell_bolt_scratch}: the bolt's LOS landing point (D6 scratch). */
    public static int[] spell_bolt_scratch = new int[2];

    /**
     * {@code c.h:(I)Z} — {@code fly_spell_bolt}: step the bolt 2048 toward its
     * target point through the 4128-masked LOS walk; within 2048 it lands
     * (false); off-map drops the target; a 0x20 blocker becomes the locked
     * target.
     */
    public static boolean fly_spell_bolt(int i) {
        int tx;
        int ty;
        int x = table_v[i][4];
        int y = table_v[i][5];
        if (spell_targets[i] != null) {
            tx = spell_targets[i][4];
            ty = spell_targets[i][5];
        } else {
            tx = table_v[i][9];
            ty = table_v[i][10];
        }
        dist_scratch_y[0] = tx - x;
        dist_scratch_y[1] = ty - y;
        if (vec_magnitude(dist_scratch_y) <= 2048) {
            return false;
        }
        normalize_step(dist_scratch_y, 2048, dist_scratch_q);
        int hit = World.los_clear(
                x, y, x + dist_scratch_q[0], y + dist_scratch_q[1], 4128, spell_bolt_scratch, true);
        table_v[i][4] = spell_bolt_scratch[0];
        table_v[i][5] = spell_bolt_scratch[1];
        int cx = spell_bolt_scratch[0] >> 12;
        if (spell_bolt_scratch[0] < 0) {
            --cx;
        }
        int cy = spell_bolt_scratch[1] >> 12;
        if (spell_bolt_scratch[1] < 0) {
            --cy;
        }
        World.place_entity(table_v[i], cx, cy);
        if (cx < 0 || cx >= World.tile_grid_width || cy < 0 || cy >= World.tile_grid_height) {
            hit = -1;
        }
        if (hit == -2) {
            spell_travel_visual(table_v[i]);
            return true;
        }
        if (hit == -1) {
            spell_targets[i] = null;
            return false;
        }
        if ((World.entities[hit][3] & 0x20) != 0) {
            spell_targets[i] = World.entities[hit];
            return false;
        }
        spell_targets[i] = null;
        return false;
    }

    /** {@code c.k:[I} — {@code spell_point_scratch}: the resolve point (D6 scratch). */
    public static int[] spell_point_scratch = new int[2];

    /** {@code c.x:[I} — {@code spell_direction_scratch}: the direction out (D6 scratch). */
    public static int[] spell_direction_scratch = new int[2];

    /** {@code c.P:[I} — {@code spell_travel_scratch}: the travel-visual direction (D6 scratch). */
    public static int[] spell_travel_scratch = new int[2];

    /** {@code c.b:[I} — {@code spell_dir_delta_scratch}: the direction delta (D6 scratch). */
    public static int[] spell_dir_delta_scratch = new int[2];

    /** {@code c.d:[I} — {@code spell_dir_point_scratch}: the direction target point (D6 scratch). */
    public static int[] spell_dir_point_scratch = new int[2];

    /**
     * {@code c.a:(I[I[I)V} — {@code resolve_spell_point}: the target's point
     * (+ the depth key + 1 as y) or the slot's stored burst point.
     */
    public static void resolve_spell_point(int i, int[] target, int[] out) {
        if (target != null) {
            World.entity_point(target, out);
            out[1] = World.entity_depth_key(target) + 1;
        } else {
            out[0] = table_v[i][9];
            out[1] = table_v[i][10];
        }
    }

    /**
     * {@code c.c:(I[I)V} — {@code spell_direction}: the 2048-normalized
     * direction from the slot's position toward its target.
     */
    public static void spell_direction(int i, int[] out) {
        if (spell_targets[i] != null) {
            World.entity_point(spell_targets[i], spell_dir_point_scratch);
        } else {
            spell_dir_point_scratch[0] = table_v[i][9];
            spell_dir_point_scratch[1] = table_v[i][10];
        }
        spell_dir_delta_scratch[0] = spell_dir_point_scratch[0] - table_v[i][4];
        spell_dir_delta_scratch[1] = spell_dir_point_scratch[1] - table_v[i][5];
        int mag = vec_magnitude(spell_dir_delta_scratch);
        out[0] = spell_dir_delta_scratch[0] * 2048 / (mag + 1);
        out[1] = spell_dir_delta_scratch[1] * 2048 / (mag + 1);
    }

    /**
     * {@code c.a:(I[I)V} — {@code spawn_spell_visual}: the def_u col-0 name-id
     * switch (448..460) into the eight effect spawners at the resolved point.
     */
    public static void spawn_spell_visual(int i, int[] target) {
        int[] row = def_u[(byte) (table_v[i][6] & 0xFF)];
        resolve_spell_point(i, target, spell_point_scratch);
        short ref = -1;
        if (target != null) {
            ref = (short) (target[2] & 0xFFFF);
        }
        switch (row[0]) {
            case 448: {
                spawn_glow_effect(spell_point_scratch[0], spell_point_scratch[1], 4096, ref);
                break;
            }
            case 450: {
                spawn_ring_effect(spell_point_scratch[0], spell_point_scratch[1], ref);
                break;
            }
            case 452: {
                spell_direction(i, spell_direction_scratch);
                spawn_burst_effect(
                        table_v[i][4],
                        table_v[i][5],
                        4096,
                        spell_direction_scratch[0],
                        spell_direction_scratch[1],
                        0);
                break;
            }
            case 454: {
                spawn_falling_effect(spell_point_scratch[0], spell_point_scratch[1]);
                break;
            }
            case 456: {
                spawn_heal_effect(spell_point_scratch[0], spell_point_scratch[1], ref);
                break;
            }
            case 458: {
                spell_direction(i, spell_direction_scratch);
                spawn_flash_effect(
                        table_v[i][4],
                        table_v[i][5],
                        4096,
                        spell_direction_scratch[0],
                        spell_direction_scratch[1],
                        0);
                break;
            }
            case 460: {
                spawn_rising_effect(spell_point_scratch[0], spell_point_scratch[1], ref);
                break;
            }
        }
    }

    /**
     * {@code c.e:([I)V} — {@code spell_travel_visual}: the flying bolt's
     * per-step direction refresh for the directed visuals (448/452/458).
     */
    public static void spell_travel_visual(int[] slot_row) {
        int[] row = def_u[(byte) (slot_row[6] & 0xFF)];
        short slot = (short) ((slot_row[2] & 0xFFFF0000) >> 16);
        switch (row[0]) {
            case 448: {
                spell_direction(slot, spell_travel_scratch);
                break;
            }
            case 452: {
                spell_direction(slot, spell_travel_scratch);
                break;
            }
            case 458: {
                spell_direction(slot, spell_travel_scratch);
                break;
            }
        }
    }

    /**
     * {@code c.b:([I)I} — {@code entity_combat_tile}: the packed {@code lo|hi<<16}
     * double-resolution ({@code >> 11}) combat/target tile. The player
     * ({@code entity[3] & 16}) uses a fixed sprite anchor {@code (-1024, -2048)}; every
     * other entity reads the offset from its descriptor ({@code entity_descriptor[2]},
     * packed {@code lo|hi}). The (c-class) double-res twin of {@link World#combat_position}.
     */
    public static int entity_combat_tile(int[] entity) {
        int off_x = 0;
        int off_y = 0;
        if ((entity[3] & 16) != 0) {
            off_x = -1024;
            off_y = -2048;
        } else {
            int[] descriptor = entity_descriptor(entity);
            off_x = (short) (descriptor[2] & 0xFFFF);
            off_y = (short) ((descriptor[2] & 0xFFFF0000) >> 16);
        }
        int fx = entity[4] + off_x;
        int fy = entity[5] + off_y;
        return (short) (fx >> 11) & 0xFFFF | (short) (fy >> 11) << 16 & 0xFFFF0000;
    }

    /**
     * {@code c.a:([I[II)I} — {@code weapon_effect_sum}: sum the combined
     * weapon-stat rows' HIGH magnitudes whose LOW stat id equals {@code effect};
     * a null weapon or descriptor sums 0.
     */
    public static int weapon_effect_sum(int[] weapon, int[] descriptor, int effect) {
        int sum = 0;
        if (weapon == null || descriptor == null) {
            return 0;
        }
        int[] rows = weapon_stat_rows(weapon, descriptor);
        for (int i = 0; i < rows.length; ++i) {
            short id = (short) (rows[i] & 0xFFFF);
            short magnitude = (short) ((rows[i] & 0xFFFF0000) >> 16);
            if (id == effect) {
                sum += magnitude;
            }
        }
        return sum;
    }

    /** {@code c.R:[I} — {@code weapon_stat_scratch}: the shared 7-int stat scratch (D6). */
    public static int[] weapon_stat_scratch = new int[7];

    /**
     * {@code c.a:([I[I)[I} — {@code weapon_stat_rows}: fill the shared scratch —
     * rows 0/1 from the two affix slots ({@code def_g[hi][3]} low = the stat id,
     * the affix low half high = the magnitude), rows 2..6 the descriptor cols
     * 5..9 — and return it.
     */
    public static int[] weapon_stat_rows(int[] weapon, int[] descriptor) {
        for (int i = 0; i < weapon_stat_scratch.length; ++i) {
            weapon_stat_scratch[i] = -1;
        }
        for (int i = 0; i < 2; ++i) {
            if (weapon[6 + i] != -1) {
                weapon_stat_scratch[i] = (short) def_g[(short) ((weapon[6 + i] & 0xFFFF0000) >> 16)][3]
                                & 0xFFFF
                        | (short) (weapon[6 + i] & 0xFFFF) << 16 & 0xFFFF0000;
            }
        }
        for (int i = 0; i < 5; ++i) {
            weapon_stat_scratch[2 + i] = descriptor[5 + i];
        }
        return weapon_stat_scratch;
    }

    /**
     * {@code c.a:(IZ)V} — {@code aggro_pack}: alert the pack around creature
     * {@code index}. The alert box is the creature's position ± twice its def
     * col-11 radius (world units) per side; every live, non-friendly creature in
     * it whose story def-type is not hostile-suppressed and whose def id OR
     * faction matches joins in. With {@code alarm} the CALLER's re-eval timer
     * resets (col 26 = 10, re-stamped per member); without it the member's attack
     * range (col 29) is TEMPORARILY overridden — consumed by the
     * {@code flee_reposition} retarget through the one aliased row — and restored
     * after. A member whose target differs gets the alerted flag (0x8000), the
     * caller's target id, and a {@code flee_reposition} toward it.
     */
    public static void aggro_pack(int index, boolean alarm) {
        int[] desc = entity_descriptor(npc_entities[index]);
        int x = npc_entities[index][4];
        int y = npc_entities[index][5];
        int range = desc[11] * 4096;
        short target = (short) (npc_entities[index][20] & 0xFFFF);
        range <<= 1;
        World.scratch_a[0] = x - range;
        World.scratch_a[2] = x + range;
        World.scratch_a[1] = y - range;
        World.scratch_a[3] = y + range;
        int override = (range >> 1) - 2048;
        int member = World.scan_entities(World.scratch_a, 32);
        while (member != -1) {
            if ((World.entities[member][3] & 0x10000) == 0
                    && (World.entities[member][13] & 2) == 0) {
                int[] member_desc = entity_descriptor(World.entities[member]);
                if (!entity_def_type_is_hostile(
                                (short) ((World.entities[member][2] & 0xFFFF0000) >> 16))
                        && (World.entities[member][11] == npc_entities[index][11]
                                || member_desc[1] == desc[1])) {
                    int saved = World.entities[member][29];
                    if (alarm) {
                        npc_entities[index][26] = 10;
                    } else {
                        World.entities[member][29] = override;
                    }
                    if ((short) (World.entities[member][20] & 0xFFFF) != target) {
                        int[] alerted = World.entities[member];
                        alerted[13] = alerted[13] | 0x8000;
                        int[] retarget = World.entities[member];
                        retarget[20] = retarget[20] & 0xFFFF0000;
                        int[] retarget2 = World.entities[member];
                        retarget2[20] = retarget2[20] | (target & 0xFFFF);
                        flee_reposition((short) ((World.entities[member][2] & 0xFFFF0000) >> 16));
                    }
                    World.entities[member][29] = saved;
                }
            }
            member = (short) ((World.entities[member][1] & 0xFFFF0000) >> 16);
        }
    }

    /**
     * {@code c.W:[I} — {@code projectile_kinds}: two 7-col projectile-kind rows
     * (0 = the crossbow bolt, 1 = the arrow) — four renderer colors, the col-4
     * arrowhead lead, the col-5 launch arc height, the col-6 arc curvature.
     */
    public static int[] projectile_kinds = {
        9133598, 0, 11908783, 4474695, 2048, 4096, 256,
        9133598, 0, 4474695, 11908783, 1024, 4096, 128
    };

    /** {@code c.G:[I} — {@code impact_snap_scratch}: the bbox_center out vector of the impact snap. */
    private static int[] impact_snap_scratch = new int[2];

    /** {@code c.g:[I} — {@code projectile_los_scratch}: the per-tick raycast out vector. */
    private static int[] projectile_los_scratch = new int[2];

    /**
     * {@code c.a:([I[IIIII)V} — {@code launch_projectile}: arm the shooter's own
     * {@code table_j} row ({@code j[attacker[2] low]} — every potential shooter
     * owns the row at its running index) toward {@code target}: position/origin,
     * the shooter|target id pack, the damage HIGH, the flight-tick pair
     * (10·sqrt(dist²)/(range+1) + 1, clamped to 10 past a ±32767 axis), the
     * kind's arc height, the kind|effects pack, the spent clear + the grid link;
     * then a PLAYER shooter spends one round from the matching {@code w[53]}
     * ammo half by its equipped weapon's class (2 bolts LOW / 3 arrows HIGH).
     */
    public static void launch_projectile(
            int[] attacker, int[] target, int range, int kind, int damage, int effects) {
        short slot = (short) (attacker[2] & 0xFFFF);
        table_j[slot][0] = attacker[0];
        table_j[slot][4] = attacker[4];
        table_j[slot][5] = attacker[5];
        table_j[slot][6] = attacker[4];
        table_j[slot][7] = attacker[5];
        table_j[slot][9] = attacker[4];
        table_j[slot][10] = attacker[5];
        table_j[slot][11] = ((short) (attacker[2] & 0xFFFF)) & 0xFFFF
                | ((short) (target[2] & 0xFFFF)) << 16 & 0xFFFF0000;
        table_j[slot][12] = 0 | ((short) damage) << 16 & 0xFFFF0000;
        int dx = attacker[4] - target[4];
        int dy = attacker[5] - target[5];
        int ticks = dx > 32767 || dx < -32768 || dy > 32767 || dy < -32768
                ? 10
                : 10 * msqrt(dx * dx + dy * dy) / (range + 1) + 1;
        table_j[slot][13] = ((short) ticks) & 0xFFFF | ((short) ticks) << 16 & 0xFFFF0000;
        table_j[slot][8] = ((short) projectile_kinds[kind * 7 + 5]) & 0xFFFF
                | ((short) projectile_kinds[kind * 7 + 5]) << 16 & 0xFFFF0000;
        table_j[slot][14] = ((short) kind) & 0xFFFF | ((short) effects) << 16 & 0xFFFF0000;
        int[] live = table_j[slot];
        live[3] = live[3] & 0xFFFEFFFF;
        World.link_entity(table_j[slot]);
        if ((attacker[3] & 0x10) != 0) {
            int cls = weapon_class(equipped_weapon());
            if (cls == 2) {
                int bolts = ((short) (player_state[53] & 0xFFFF)) - 1;
                int[] pool = player_state;
                pool[53] = pool[53] & 0xFFFF0000;
                int[] pool2 = player_state;
                pool2[53] = pool2[53] | ((short) bolts) & 0xFFFF;
                return;
            }
            if (cls == 3) {
                int arrows = ((short) ((player_state[53] & 0xFFFF0000) >> 16)) - 1;
                int[] pool = player_state;
                pool[53] = pool[53] & 0xFFFF;
                int[] pool2 = player_state;
                pool2[53] = pool2[53] | ((short) arrows) << 16 & 0xFFFF0000;
            }
        }
    }

    /**
     * {@code c.h:([II)V} — {@code projectile_impact}: resolve a finished
     * {@code table_j} row against {@code hit} (an entity running index, or -1 for
     * a wall/expiry miss): the 21/20/22 sounds, the hit creature's aggro-back
     * (with the def-0x80 {@code aggro_pack} alarm), the bbox-center snap, the
     * damage through {@code apply_hp_damage} (shooter credited), the player
     * shooter's target-plate refresh, the arrow-stick residue on [8], the spent
     * flag, and the grid unlink.
     */
    private static void projectile_impact(int[] row, int hit) {
        int[] shooter = World.entities[(short) (row[11] & 0xFFFF)];
        int[] snapped = null;
        if (hit == -1) {
            GameShell.request_sound(21);
        } else {
            if ((shooter[3] & 0x10) != 0) {
                if ((short) ((row[12] & 0xFFFF0000) >> 16) > 0) {
                    GameShell.request_sound(20);
                } else {
                    GameShell.request_sound(21);
                }
            } else if ((World.entities[hit][3] & 0x10) != 0
                    && (short) ((row[12] & 0xFFFF0000) >> 16) > 0) {
                GameShell.request_sound(22);
            }
            if ((World.entities[hit][3] & 0x20) != 0
                    && ((short) (World.entities[hit][20] & 0xFFFF) == -1
                            || (short) (World.entities[hit][26] & 0xFFFF) < 3)) {
                short shooter_id = (short) (shooter[2] & 0xFFFF);
                int[] back = World.entities[hit];
                back[20] = back[20] & 0xFFFF0000;
                int[] back2 = World.entities[hit];
                back2[20] = back2[20] | shooter_id & 0xFFFF;
                World.entities[hit][22] = entity_combat_tile(shooter);
                World.entities[hit][26] = 10;
                if ((npc_defs[World.entities[hit][11]][13] & 0x80) != 0) {
                    aggro_pack((short) ((World.entities[hit][2] & 0xFFFF0000) >> 16), true);
                }
            }
        }
        if (hit != -1
                && ((World.entities[hit][3] & 0x10) != 0
                        || (World.entities[hit][3] & 0x20) != 0)) {
            int[] target = World.entities[hit];
            snapped = target;
            World.bbox_center(target, impact_snap_scratch);
            int dx = row[4] - row[6];
            int dy = row[5] - row[7];
            row[6] = impact_snap_scratch[0];
            row[7] = impact_snap_scratch[1];
            row[4] = row[6] + dx;
            row[5] = row[7] + dy;
        }
        boolean landed = false;
        if (snapped != null) {
            landed = apply_hp_damage((short) ((row[12] & 0xFFFF0000) >> 16), snapped, shooter);
        }
        if ((shooter[3] & 0x10) != 0) {
            set_target_plate(combat_target);
        }
        int residue = ((short) (row[8] & 0xFFFF)) - ((short) ((row[8] & 0xFFFF0000) >> 16));
        if (landed || (short) ((row[12] & 0xFFFF0000) >> 16) == 0) {
            row[8] = ((short) residue) & 0xFFFF | 0;
        }
        row[3] = row[3] | 0x10000;
        World.unlink_entity(row);
    }




    /**
     * {@code c.f:(II)Z} — {@code tile_walkable}: in bounds, the walkable bit
     * (0x8000) set, and not the void tile (low byte 255).
     */
    public static boolean tile_walkable(int x, int y) {
        return x >= 0
                && y >= 0
                && y < World.tile_map.length
                && x < World.tile_map[y].length
                && (World.tile_map[y][x] & 0x8000) != 0
                && (World.tile_map[y][x] & 255) != 255;
    }

    /**
     * {@code c.b:()Z} — {@code load_master_data}: load the {@code /a} master-data
     * pack — the sprite-metadata shorts ({@link #sprite_meta}), the menu-layout
     * table ({@link GameShell#menus}), then the magnitude lookup table
     * ({@link #magnitude_lut}). Each table is a {@code [count][count values]}
     * block. Returns {@code true} on failure: every exception is swallowed and
     * the tables keep whatever was read so far (a missing {@code /a} resource
     * makes the first {@code readShort} fail immediately).
     */
    public static boolean load_master_data() {
        System.gc();
        DataInputStream in = null;
        boolean failed = false;
        try {
            in = new DataInputStream(
                    GameShell.instance.getClass().getResourceAsStream("/a"));
            sprite_meta = new short[in.readShort()];
            for (int i = 0; i < sprite_meta.length; ++i) {
                sprite_meta[i] = in.readShort();
            }
            GameShell.menus = new short[in.readShort()][];
            for (int i = 0; i < GameShell.menus.length; ++i) {
                GameShell.menus[i] = new short[in.readShort()];
                for (int j = 0; j < GameShell.menus[i].length; ++j) {
                    GameShell.menus[i][j] = in.readShort();
                }
            }
            magnitude_lut = new int[in.readShort()];
            for (int i = 0; i < magnitude_lut.length; ++i) {
                magnitude_lut[i] = in.readShort();
            }
            in.close();
            in = null;
        } catch (Exception exception) {
            failed = true;
        } finally {
            if (in != null) {
                try {
                    in.close();
                } catch (Exception ignored) {
                }
            }
        }
        System.gc();
        return failed;
    }

    /**
     * {@code c.run:()V} — {@code main_loop}: the frame thread. Each frame runs
     * the input controller, the state update (when not paused), the deferred
     * sound flush, and the owed paint, then paces to 110 ms wrapping the frame
     * counter. When the loop flag drops, the exit sweep releases every stuck
     * pressed action edge.
     */
    public void run() {
        while (loop_running) {
            process_input_actions();
            if (!paused) {
                this.update_by_state();
            }
            if (GameShell.audio_defer_mode) {
                GameShell.flush_deferred_sound();
            }
            this.repaint();
            this.serviceRepaints();
            long elapsed = System.currentTimeMillis() - last_tick_ms;
            if (++frame_counter == 100000) {
                frame_counter = 0;
            }
            if (elapsed < 110L) {
                try {
                    Thread.sleep(110L - elapsed);
                } catch (Exception exception) {
                }
            }
            last_tick_ms = System.currentTimeMillis();
        }
        for (int i = 0; i < action_row_count_al; ++i) {
            byte[] map_row = action_key_map[i];
            byte button = map_row[0];
            int index = action_row_index(button);
            if (action_state[index] != 5) {
                continue;
            }
            action_state[index] = 10;
        }
    }
}
