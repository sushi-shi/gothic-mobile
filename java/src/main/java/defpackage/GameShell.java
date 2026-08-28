package defpackage;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import javax.microedition.lcdui.Command;
import javax.microedition.lcdui.CommandListener;
import javax.microedition.lcdui.Displayable;
import javax.microedition.media.Player;
import javax.microedition.media.PlayerListener;
import javax.microedition.midlet.MIDlet;
import javax.microedition.rms.RecordStore;
import javax.microedition.rms.RecordStoreNotFoundException;

/**
 * The application shell — obfuscated class {@code HG} of the
 * {@code handygames_en_v10} baseline.
 *
 * <p>Far more than a MIDlet shell: the original class also owns the {@code .lng}
 * localization tables, the RMS save/load layer, the MMAPI sound engine, and the
 * HUD/menu/dialogue presentation. This canonical source is recovered
 * incrementally from the baseline bytecode (the authority) with the
 * jadx/CFR decompiles as drafting aids; every member name comes from the
 * reviewed ledger {@code java/reconstruction/symbols.toml} and is written
 * verbatim (snake_case) so ledger, Java, and Rust share one name per member.
 *
 * <p>Recovered so far: the RMS record layer and the campaign-save
 * serialization primitives. Members marked {@code NOT YET RECOVERED} exist in
 * the original; only their bodies are still pending review.
 */
public final class GameShell extends MIDlet implements CommandListener, PlayerListener {

    // -----------------------------------------------------------------------
    // Save/load buffers — obf `HG.a` x4 (distinguished only by descriptor).
    // -----------------------------------------------------------------------

    /** {@code HG.a:Ljava/io/ByteArrayOutputStream;} — backing buffer a save serializes into. */
    public static ByteArrayOutputStream save_buffer;

    /** {@code HG.a:Ljava/io/DataOutputStream;} — big-endian writer over {@link #save_buffer}. */
    public static DataOutputStream save_out;

    /** {@code HG.a:Ljava/io/ByteArrayInputStream;} — backing buffer a load deserializes from. */
    public static ByteArrayInputStream load_buffer;

    /** {@code HG.a:Ljava/io/DataInputStream;} — big-endian reader over {@link #load_buffer}. */
    public static DataInputStream load_in;

    /**
     * {@code HG.i:I} — RMS status of the last record operation:
     * {@code 0} ok, {@code -1} failed, {@code -2} store full / not found.
     */
    public static int rms_status;

    // -----------------------------------------------------------------------
    // Shell surface the trigger byte-script interpreter dispatches into.
    // -----------------------------------------------------------------------

    /** {@code HG.a:Lc;} — the game canvas the shell constructs and drives. */
    public static GameCanvas canvas;

    /** {@code HG.a:Ljava/util/Vector;} — the info-overlay line buffer. */
    public static java.util.Vector info_lines;

    /** {@code HG.l:Z} — whether the HUD overlay is active. */
    public static boolean hud_overlay_active;

    /** {@code HG.v:I} — the menu flags word. */
    public static int menu_flags;

    /** {@code HG.j:I} — the selected menu index (-1 none). */
    public static int menu_selected_index;

    /**
     * {@code HG.G:I} — a 0..3 sub-slot index ({@code a.a()I} seeds it, {@code a.g()V}
     * cycles it modulo 4) consumed by menu state 21. Behavioral name, low confidence.
     */
    public static int menu_slot_G;

    /** {@code HG.a:(I)Ljava/lang/String;} — {@code localized_text} by text id. */
    public static String localized_text(int text_id) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.a:(I)Ljava/lang/String;");
    }

    /** {@code HG.b:(I)I} — {@code sound_state} of sound {@code id}. */
    public static int sound_state(int id) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.b:(I)I");
    }

    /** {@code HG.k:()V} — {@code stop_all_sounds}. */
    public static void stop_all_sounds() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.k:()V");
    }

    /** {@code HG.m:(I)V} — {@code request_sound}: enqueue/play sound {@code id}. */
    public static void request_sound(int id) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.m:(I)V");
    }

    /** {@code HG.g:(I)V} — {@code set_menu_state}. */
    public static void set_menu_state(int state) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.g:(I)V");
    }

    // -----------------------------------------------------------------------
    // RMS record layer — one record store per save slot, named "RECSTR" + slot,
    // holding exactly one record: the whole campaign payload.
    // -----------------------------------------------------------------------

    /**
     * {@code HG.c:(I)Z} — {@code save_slot_openable}. True when the slot's
     * record store opens (i.e. the slot exists). The open failure is caught and
     * reported as {@code false}; a close failure is swallowed.
     */
    public static boolean save_slot_openable(int slot) {
        RecordStore store = null;
        boolean added = false; // dead local — present in the original bytecode
        try {
            store = RecordStore.openRecordStore("RECSTR" + slot, false);
        } catch (Exception exception) {
            return false;
        }
        if (store != null) {
            try {
                store.closeRecordStore();
            } catch (Exception exception) {
            }
        }
        return true;
    }

    /**
     * {@code HG.d:(I)V} — {@code delete_save_slot}. Delete the slot's single
     * record (when present) and then the record store itself. A missing slot or
     * any RMS failure is silently ignored.
     */
    public static void delete_save_slot(int slot) {
        if (!save_slot_openable(slot)) {
            return;
        }
        try {
            RecordStore store = RecordStore.openRecordStore("RECSTR" + slot, false);
            if (store.getNumRecords() == 1) {
                store.deleteRecord(1);
            }
            store.closeRecordStore();
            RecordStore.deleteRecordStore("RECSTR" + slot);
        } catch (Exception exception) {
        }
    }

    /**
     * {@code HG.a:(I)[B} — {@code read_save_record}. Read the slot's single
     * record, setting {@link #rms_status} to 0 on success and -1 on any
     * failure (returning null). A close failure after a successful read is
     * swallowed and the bytes are still returned.
     */
    public static byte[] read_save_record(int slot) {
        byte[] record = null;
        rms_status = -1;
        RecordStore store = null;
        try {
            store = RecordStore.openRecordStore("RECSTR" + slot, false);
            record = store.getRecord(1);
            rms_status = 0;
        } catch (Exception exception) {
            record = null;
            rms_status = -1;
        }
        if (store != null) {
            try {
                store.closeRecordStore();
            } catch (Exception exception) {
            }
        }
        return record;
    }

    /**
     * {@code HG.a:(I[B)I} — {@code write_save_record}. Write the slot's single
     * record, creating the store (and a one-byte placeholder record) when the
     * store is empty. When the store reports less free space than twice the
     * payload the write is refused with status -2 — and when the placeholder
     * had just been added, the whole slot is deleted again on close so a
     * refused first write leaves no truncated slot behind.
     */
    public static int write_save_record(int slot, byte[] payload) {
        rms_status = 0;
        RecordStore store = null;
        boolean added_placeholder = false;
        try {
            store = RecordStore.openRecordStore("RECSTR" + slot, true);
            if (store.getNumRecords() < 1) {
                store.addRecord(payload, 0, 1);
                added_placeholder = true;
            }
            if (store.getSizeAvailable() < payload.length * 2) {
                rms_status = -2;
            } else {
                store.setRecord(1, payload, 0, payload.length);
                added_placeholder = false;
            }
        } catch (RecordStoreNotFoundException exception) {
            rms_status = -2;
        } catch (Exception exception) {
            rms_status = -1;
        }
        if (store != null) {
            try {
                store.closeRecordStore();
                if (added_placeholder) {
                    delete_save_slot(slot);
                }
            } catch (Exception exception) {
            }
        }
        return rms_status;
    }

    // -----------------------------------------------------------------------
    // Save/load buffer lifecycle and the int[] wire primitive.
    // -----------------------------------------------------------------------

    /**
     * {@code HG.m:()V} — {@code begin_save_buffer}. Reset (or lazily create)
     * {@link #save_buffer} and ensure {@link #save_out} wraps it. The writer is
     * only created when null, so it keeps pointing at the same backing buffer.
     */
    public static void begin_save_buffer() {
        if (save_buffer == null) {
            save_buffer = new ByteArrayOutputStream();
        } else {
            save_buffer.reset();
        }
        if (save_out == null) {
            save_out = new DataOutputStream(save_buffer);
        }
    }

    /**
     * {@code HG.e:(I)V} — {@code flush_save_buffer}. Commit the serialized
     * bytes to the slot's record — but only when the buffer exists and is
     * non-empty. The {@link #write_save_record} status is discarded here.
     */
    public static void flush_save_buffer(int slot) {
        byte[] payload;
        int length;
        if (save_buffer != null && (length = (payload = save_buffer.toByteArray()).length) > 0) {
            write_save_record(slot, payload);
        }
    }

    /**
     * {@code HG.h:(I)V} — {@code begin_load_buffer}. Reset the save buffer
     * (via {@link #begin_save_buffer}), then read the slot's record and wrap it
     * in {@link #load_buffer}/{@link #load_in}. A missing/unreadable record
     * leaves the load streams untouched.
     */
    public static void begin_load_buffer(int slot) {
        begin_save_buffer();
        byte[] record = read_save_record(slot);
        if (record != null) {
            load_buffer = new ByteArrayInputStream(record);
            load_in = new DataInputStream(load_buffer);
        }
    }

    /**
     * {@code HG.b:()[I} — {@code read_int_array}. The save-wire array
     * primitive: a signed big-endian short length, then that many ints. A
     * negative length throws {@code NegativeArraySizeException} into the
     * caller's catch; a short stream throws {@code EOFException}.
     */
    public static int[] read_int_array() throws IOException {
        short length = load_in.readShort();
        int[] values = new int[length];
        for (int i = 0; i < values.length; ++i) {
            values[i] = load_in.readInt();
        }
        return values;
    }

    /**
     * {@code HG.a:([I)V} — {@code write_int_array}. Mirror of
     * {@link #read_int_array}: short length, then every element as an int. A
     * null array throws {@code NullPointerException} into the caller's catch.
     */
    public static void write_int_array(int[] values) throws IOException {
        save_out.writeShort(values.length);
        for (int i = 0; i < values.length; ++i) {
            save_out.writeInt(values[i]);
        }
    }

    // -----------------------------------------------------------------------
    // MIDlet lifecycle and listener surface — NOT YET RECOVERED.
    // -----------------------------------------------------------------------

    /** {@code HG.startApp:()V} — NOT YET RECOVERED. */
    public void startApp() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.startApp:()V");
    }

    /** {@code HG.pauseApp:()V} — NOT YET RECOVERED. */
    public void pauseApp() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.pauseApp:()V");
    }

    /** {@code HG.destroyApp:(Z)V} — NOT YET RECOVERED. */
    public void destroyApp(boolean unconditional) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.destroyApp:(Z)V");
    }

    /** {@code HG.commandAction:(...)V} — NOT YET RECOVERED. */
    public void commandAction(Command command, Displayable displayable) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.commandAction");
    }

    /** {@code HG.playerUpdate:(...)V} — NOT YET RECOVERED. */
    public void playerUpdate(Player player, String event, Object eventData) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: HG.playerUpdate");
    }
}
