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

    // -----------------------------------------------------------------------
    // Localization — the `.lng` string-table system.
    // -----------------------------------------------------------------------

    /** {@code HG.a:LHG;} — the MIDlet singleton (resource loading goes through it). */
    public static GameShell instance;

    /**
     * {@code HG.d:[Ljava/lang/String;} — {@code LANGUAGE_TABLE_NAMES}: the five
     * table names composed into {@code "/<lang>.<NAME>.lng"} resource paths.
     */
    public static String[] LANGUAGE_TABLE_NAMES = {
        "MAIN", "DIALOGUE_INITRIA", "DIALOGUE_KHORINIS", "DIALOGUE_MISC", "QUESTS"
    };

    /**
     * {@code HG.c:[B} — {@code LANGUAGE_TABLE_LOAD_POLICY}: 1 = always resident,
     * 2 = load only when wanted, 4 = lazy-reload inside {@link #localized_text}.
     */
    public static byte[] LANGUAGE_TABLE_LOAD_POLICY = {1, 2, 2, 2, 2};

    /** {@code HG.a:[Z} — per-table wanted flag {@link #refresh_language_tables} consults. */
    public static boolean[] language_table_wanted = new boolean[LANGUAGE_TABLE_NAMES.length];

    /** {@code HG.b:[[Ljava/lang/String;} — the decoded string tables, by table index. */
    public static String[][] language_strings = new String[LANGUAGE_TABLE_NAMES.length][];

    /** {@code HG.d:[B} — the raw {@code .lng} bytes while a table decodes; null after. */
    public static byte[] lng_decode_buffer;

    /** {@code HG.a:B} — the {@code /ldf} language mode (0 none / 1 fixed / 2 pass / 3 map). */
    public static byte language_mode = 0;

    /** {@code HG.a:Ljava/lang/String;} (String) — the {@code /ldf} default language code. */
    public static String default_language_code = "";

    /** {@code HG.a:[[Ljava/lang/String;} — the mode-3 locale→code map from {@code /ldf}. */
    public static String[][] language_code_map = null;

    /** {@code HG.c:Ljava/lang/String;} — the active language code the paths use. */
    public static String current_language_code = "";

    /** {@code HG.a:[[S} — the menu tables ({@code c} fills them). */
    public static short[][] menus;

    /**
     * {@code HG.b:()I} — {@code load_language_descriptor}. Read {@code /ldf}:
     * a skipped byte, the {@link #language_mode}, the length-prefixed
     * {@link #default_language_code}, and — mode 3 only — the length-prefixed
     * locale→code map. Every failure (missing resource, a short read's negative
     * length, a close failure) returns -1.
     *
     * <p>Bytecode note: the mode-3 map count IS {@code (byte)} cast
     * ({@code i2b} at offset 80) — CFR prints a bare {@code int} read there,
     * which would accept 128..255; the original does not.
     */
    public static int load_language_descriptor() {
        java.io.InputStream in = null;
        try {
            in = instance.getClass().getResourceAsStream("/ldf");
        } catch (Exception exception) {
            return -1;
        }
        if (in == null) {
            return -1;
        }
        try {
            in.read();
            language_mode = (byte) in.read();
            byte name_length = (byte) in.read();
            byte[] name = new byte[name_length];
            in.read(name);
            default_language_code = new String(name);
            if (language_mode == 3) {
                byte count = (byte) in.read();
                language_code_map = new String[count][2];
                for (int i = 0; i < count; ++i) {
                    byte locale_length = (byte) in.read();
                    byte[] locale = new byte[locale_length];
                    in.read(locale);
                    language_code_map[i][0] = new String(locale);
                    byte code_length = (byte) in.read();
                    byte[] code = new byte[code_length];
                    in.read(code);
                    language_code_map[i][1] = new String(code);
                }
            }
            in.close();
        } catch (Exception exception) {
            try {
                in.close();
            } catch (Exception close_failure) {
                return -1;
            }
            return -1;
        }
        return 0;
    }

    /**
     * {@code HG.a:(Ljava/lang/String;)I} — {@code select_language}. Set
     * {@link #current_language_code} per the mode (fixed / passed through /
     * mapped through the {@code /ldf} table), then refresh the tables. Mode 0
     * returns -1 without refreshing. A mode-3 call with a null map (a malformed
     * {@code /ldf}) throws the NPE to the caller, exactly as retail does.
     */
    public static int select_language(String requested) {
        int result = 0;
        switch (language_mode) {
            case 0: {
                result = -1;
                break;
            }
            case 1: {
                current_language_code = default_language_code;
                break;
            }
            case 2: {
                current_language_code = requested;
                break;
            }
            case 3: {
                boolean searching = true;
                for (int i = 0; i < language_code_map.length && searching; ++i) {
                    if (language_code_map[i][0].compareTo(requested) != 0) continue;
                    current_language_code = language_code_map[i][1];
                    searching = false;
                }
                break;
            }
        }
        if (result != -1) {
            result = refresh_language_tables();
        }
        return result;
    }

    /**
     * {@code HG.a:()I} — {@code refresh_language_tables}. For every absent table
     * whose policy demands it (1 = always; wanted and not policy-0), load it —
     * a -1 load fails the whole refresh. Every loaded table that is neither
     * policy-1 nor wanted is dropped.
     */
    public static int refresh_language_tables() {
        int result = 0;
        for (int i = 0; i < LANGUAGE_TABLE_NAMES.length; ++i) {
            if (language_strings[i] == null) {
                // load when policy == 1, or (policy != 0 && wanted); -1 fails all.
                if (LANGUAGE_TABLE_LOAD_POLICY[i] != 1
                                && (LANGUAGE_TABLE_LOAD_POLICY[i] == 0
                                        || !language_table_wanted[i])
                        || load_language_table(i) != -1) continue;
                result = -1;
                break;
            }
            if (LANGUAGE_TABLE_LOAD_POLICY[i] == 1 || language_table_wanted[i]) continue;
            language_strings[i] = null;
        }
        return result;
    }

    /**
     * {@code HG.a:(I)I} — {@code load_language_table}. Open
     * {@code "/<lang>.<TABLE>.lng"}, read the little-endian size header and the
     * body, PUBLISH {@code language_strings[table] = new String[count]} and then
     * decode every string in place — so a mid-loop decode throw leaves the
     * decoded prefix behind for the outer catch (which returns 0; see crosswalk
     * finding G-8). The explicit missing/short-read paths return -1; the decode
     * buffer is nulled on every exit.
     */
    public static int load_language_table(int table) {
        java.io.InputStream in = null;
        try {
            if (current_language_code == null) {
                current_language_code = default_language_code;
            }
            String path =
                    "/" + current_language_code + "." + LANGUAGE_TABLE_NAMES[table] + "." + "lng";
            in = instance.getClass().getResourceAsStream(path);
            if (in == null) {
                // The original "closes" the null stream: the NPE lands in this
                // swallow-catch, then the -1 path proceeds.
                try {
                    in.close();
                } catch (Exception exception) {
                }
                lng_decode_buffer = null;
                return -1;
            }
            byte[] header = new byte[2];
            in.read(header, 0, 2);
            int size = (((header[1] & 0xFF) << 8) | (header[0] & 0xFF)) - 2;
            if (size < 0) {
                try {
                    in.close();
                } catch (Exception exception) {
                }
                lng_decode_buffer = null;
                return -1;
            }
            byte[] body = new byte[size];
            if (in.read(body, 0, size) != size) {
                language_strings[table] = new String[0];
                try {
                    in.close();
                } catch (Exception exception) {
                }
                lng_decode_buffer = null;
                return -1;
            }
            int count = ((body[2] & 0xFF) << 8) | (body[1] & 0xFF);
            lng_decode_buffer = body;
            language_strings[table] = new String[count];
            for (int i = 0; i < count; ++i) {
                language_strings[table][i] = decode_lng_string(i);
            }
            try {
                in.close();
            } catch (Exception exception) {
            }
            lng_decode_buffer = null;
        } catch (Exception exception) {
            try {
                in.close();
            } catch (Exception close_failure) {
            }
            lng_decode_buffer = null;
        }
        return 0;
    }

    /**
     * {@code HG.c:(I)Ljava/lang/String;} — {@code decode_lng_string}. Decode one
     * string out of {@link #lng_decode_buffer}: the per-string range comes from
     * the little-endian offset table, the encoding from byte 0 (0 = device
     * default charset, 1 = UTF-16LE, 2 = length-framed modified UTF-8), and
     * every {@code '\r'} becomes {@code '\n'}. Mode 0 returns the sentinel
     * {@code "null_3"}; a range past the buffer returns {@code ""}; a corrupt
     * range throws to the caller (whose catch keeps the partial table, G-8).
     */
    public static String decode_lng_string(int index) {
        String decoded = "";
        boolean unused = false; // dead local — present in the original bytecode
        if (language_mode == 0) {
            return "null_3";
        }
        ++index;
        if ((index *= 2) < 0 || index >= lng_decode_buffer.length) {
            return "";
        }
        int end = (lng_decode_buffer[index + 4] & 0xFF) << 8 | lng_decode_buffer[index + 3] & 0xFF;
        int start = (lng_decode_buffer[index + 2] & 0xFF) << 8 | lng_decode_buffer[index + 1] & 0xFF;
        if (start >= lng_decode_buffer.length) {
            return "";
        }
        byte[] raw = new byte[end - start];
        System.arraycopy(lng_decode_buffer, start, raw, 0, raw.length);
        switch (lng_decode_buffer[0]) {
            case 0: {
                decoded = new String(raw, 0, raw.length).replace('\r', '\n');
                break;
            }
            case 1: {
                StringBuffer chars = new StringBuffer(raw.length / 2);
                for (int i = 0; i < raw.length - 1; i += 2) {
                    chars.append((char) ((raw[i + 1] & 0xFF) << 8 | raw[i] & 0xFF));
                }
                decoded = chars.toString().replace('\r', '\n');
                break;
            }
            case 2: {
                byte[] framed = new byte[raw.length + 2];
                framed[0] = (byte) (raw.length >>> 8);
                framed[1] = (byte) raw.length;
                System.arraycopy(raw, 0, framed, 2, raw.length);
                try {
                    decoded = new DataInputStream(new ByteArrayInputStream(framed))
                            .readUTF()
                            .replace('\r', '\n');
                } catch (Exception exception) {
                }
            }
        }
        return decoded;
    }

    /**
     * {@code HG.a:(I)Ljava/lang/String;} — {@code localized_text}. A packed id:
     * low 16 bits the string index, bits 16-23 the table. A policy-4 table that
     * is not resident is lazily loaded and the lookup retried once; a null slot
     * or an out-of-range index yields {@code ""}.
     */
    public static String localized_text(int packed_id) {
        String text = "";
        int index = packed_id & 0xFFFF;
        int table = (packed_id & 0xFF0000) >> 16;
        if (language_strings != null && table >= 0 && table < language_strings.length) {
            if (language_strings[table] == null) {
                if (LANGUAGE_TABLE_LOAD_POLICY[table] == 4) {
                    load_language_table(table);
                    if (language_strings[table] != null) {
                        text = localized_text(packed_id);
                    }
                }
            } else if (index >= 0
                    && index < language_strings[table].length
                    && language_strings[table][index] != null) {
                text = language_strings[table][index];
            }
        }
        return text;
    }

    /**
     * {@code HG.a:(SS)Ljava/lang/String;} — {@code localized_text_by_parts}.
     * Resolve menu entry {@code menus[table][row*4]} to a packed text id (the
     * dialogue table 25 ORs in bit 18) and look it up; a negative entry yields
     * {@code ""}.
     */
    public static String localized_text_by_parts(short table, short row) {
        String text = "";
        short[] entries = menus[table];
        int packed = entries[(row << 2) + 0];
        if (packed >= 0) {
            if (table == 25) {
                packed |= 0x40000;
            }
            text = localized_text(packed);
        }
        return text;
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
