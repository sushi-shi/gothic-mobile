package defpackage;

import com.nokia.mid.ui.FullCanvas;
import javax.microedition.lcdui.Graphics;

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

    /** {@code c.d:J} — the autosave (slot 3) timestamp. */
    public static long save_time_slot3;

    /** {@code c.a:J} — the manual-save timestamp. */
    public static long save_time_slot2;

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

    // -----------------------------------------------------------------------
    // FullCanvas / Runnable surface — NOT YET RECOVERED.
    // -----------------------------------------------------------------------

    /** {@code c.paint:(Ljavax/microedition/lcdui/Graphics;)V} — NOT YET RECOVERED. */
    protected void paint(Graphics graphics) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: c.paint");
    }

    /** {@code c.run:()V} — NOT YET RECOVERED. */
    public void run() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: c.run:()V");
    }
}
