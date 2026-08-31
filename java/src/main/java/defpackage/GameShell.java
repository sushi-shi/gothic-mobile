package defpackage;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import javax.microedition.lcdui.Command;
import javax.microedition.lcdui.CommandListener;
import javax.microedition.lcdui.Displayable;
import javax.microedition.media.Manager;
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
    public static boolean hud_overlay_active = true;

    /** {@code HG.v:I} — the menu flags word. */
    public static int menu_flags;

    /** {@code HG.j:I} — the selected menu index (-1 none). */
    public static int menu_selected_index;

    /**
     * {@code HG.G:I} — a 0..3 sub-slot index ({@code a.a()I} seeds it, {@code a.g()V}
     * cycles it modulo 4) consumed by menu state 21. Behavioral name, low confidence.
     */
    public static int container_tab;

    // -----------------------------------------------------------------------
    // Localization — the `.lng` string-table system.
    // -----------------------------------------------------------------------

    /** {@code HG.a:LHG;} — the MIDlet singleton (resource loading goes through it). */
    public static GameShell instance;

    /**
     * {@code HG.<init>:()V} — the MIDlet constructor: the singleton back-reference
     * and (once) the canvas construction, the palette and device fonts, the font
     * metrics, the display hookup, the frame-loop thread, the context register,
     * and the boot menu state.
     */
    public GameShell() {
        instance = this;
        if (canvas == null) {
            canvas = new GameCanvas(this);
            GameCanvas.color_palette = load_palette();
            GameCanvas.fonts = load_fonts();
            build_font_metrics();
            javax.microedition.lcdui.Display.getDisplay(this).setCurrent(canvas);
            GameCanvas.loop_thread = new Thread(canvas);
            GameCanvas.loop_thread.start();
            load_context_register();
            canvas.set_state(1);
        }
    }

    /**
     * {@code HG.a:()[I} — {@code load_palette}: the color palette from the
     * {@code c} resource ({@code color_table_count} ints); null on any failure.
     */
    public static int[] load_palette() {
        int[] colors = null;
        try {
            java.io.DataInputStream dis = new java.io.DataInputStream(open_resource_stream("c"));
            color_table_count = dis.readInt();
            colors = new int[color_table_count];
            for (int i = 0; i < color_table_count; i++) {
                colors[i] = dis.readInt();
            }
        } catch (Exception ignored) {
        }
        return colors;
    }

    /**
     * {@code HG.a:(Ljava/lang/String;)Ljava/io/DataInputStream;} —
     * {@code open_resource_stream}: the resource as a DataInputStream; a missing
     * resource throws the explicit NullPointerException.
     */
    public static java.io.DataInputStream open_resource_stream(String path) {
        java.io.DataInputStream dis = null;
        try {
            java.io.InputStream in = instance.getClass().getResourceAsStream(path);
            if (in != null) {
                dis = new java.io.DataInputStream(in);
            }
        } catch (Exception ignored) {
        }
        if (dis == null) {
            throw new NullPointerException();
        }
        return dis;
    }

    /**
     * {@code HG.a:()[Ljavax/microedition/lcdui/Font;} — {@code load_fonts}: build the
     * three device fonts. Pre-fill all three slots with {@code getDefaultFont()}, then
     * read the {@code /f} font descriptor (a {@code readShort} count of records, each a
     * {@code readShort} flag word) and, per record, decode the face/size/style bits and
     * overwrite the slot with {@code Font.getFont(face, style, size)}. Any read failure
     * is swallowed, keeping whatever slots were already filled. Bit map: 0 -> monospace
     * face, else 2 -> proportional; 4 -> small size, else 5 -> large; 6 -> bold,
     * 7 -> italic, 8 -> underlined.
     */
    public static javax.microedition.lcdui.Font[] load_fonts() {
        javax.microedition.lcdui.Font[] fonts = null;
        fonts = new javax.microedition.lcdui.Font[3];
        for (int i = 0; i < 3; i++) {
            fonts[i] = javax.microedition.lcdui.Font.getDefaultFont();
        }
        try {
            DataInputStream in;
            short count = (in = new DataInputStream(open_resource_stream("f"))).readShort();
            for (int i = 0; i < count; i++) {
                short flags = in.readShort();
                int face = 0;
                int size = 0;
                int style = 0;
                if (((flags >> 0) & 1) == 1) {
                    face = javax.microedition.lcdui.Font.FACE_MONOSPACE;
                } else if (((flags >> 2) & 1) == 1) {
                    face = javax.microedition.lcdui.Font.FACE_PROPORTIONAL;
                }
                if (((flags >> 4) & 1) == 1) {
                    size = javax.microedition.lcdui.Font.SIZE_SMALL;
                } else if (((flags >> 5) & 1) == 1) {
                    size = javax.microedition.lcdui.Font.SIZE_LARGE;
                }
                if (((flags >> 6) & 1) == 1) {
                    style = javax.microedition.lcdui.Font.STYLE_BOLD;
                }
                if (((flags >> 7) & 1) == 1) {
                    style |= javax.microedition.lcdui.Font.STYLE_ITALIC;
                }
                if (((flags >> 8) & 1) == 1) {
                    style |= javax.microedition.lcdui.Font.STYLE_UNDERLINED;
                }
                fonts[i] = javax.microedition.lcdui.Font.getFont(face, style, size);
            }
        } catch (Exception e) {
        }
        return fonts;
    }

    /**
     * {@code HG.d:()V} — {@code build_font_metrics}: measure each of the three
     * device fonts by rendering "(Fg)" into an offscreen image and scanning the
     * ink bounds, packing the pen dx/dy and line height into
     * {@code GameCanvas.font_metrics[i]} bytes 0/1/2.
     */
    public static void build_font_metrics() {
        GameCanvas.font_metrics = new int[3];
        int height = GameCanvas.fonts[0].getHeight() + 14;
        int width = GameCanvas.fonts[0].stringWidth("(Fg)") + 14;
        int[] pixels = new int[height * width];
        javax.microedition.lcdui.Image image =
                javax.microedition.lcdui.Image.createImage(width, height);
        javax.microedition.lcdui.Graphics graphics = image.getGraphics();
        for (int slot = 0; slot < 3; slot++) {
            graphics.setColor(GameCanvas.color_palette[0]);
            graphics.fillRect(0, 0, width, height);
            graphics.setFont(GameCanvas.fonts[slot]);
            graphics.setColor(GameCanvas.color_palette[3]);
            graphics.drawString("(Fg)", 7, 7, 20);
            int min_x = -1;
            int min_y = -1;
            int max_y = -1;
            image.getRGB(pixels, 0, width, 0, 0, width, height);
            int background = pixels[0] & 0xFFFFFF;
            for (int p = 1; p < pixels.length; p++) {
                int row = p / width;
                int col = p % width;
                if ((pixels[p] & 0xFFFFFF) != background) {
                    if (col < min_x || min_x == -1) {
                        min_x = col;
                    }
                    if (row < min_y || min_y == -1) {
                        min_y = row;
                    }
                    if (row > max_y || max_y == -1) {
                        max_y = row;
                    }
                }
            }
            int ink_h = max_y - min_y;
            int pad = 0;
            if (ink_h < GameCanvas.fonts[slot].getHeight()) {
                pad = (GameCanvas.fonts[slot].getHeight() - ink_h) / 2 + 0;
                ink_h += 2 * pad;
            }
            GameCanvas.font_metrics[slot] = GameCanvas.font_metrics[slot] & 0xFFFFFF00;
            GameCanvas.font_metrics[slot] =
                    GameCanvas.font_metrics[slot] | (byte) (7 - min_x) & 255;
            GameCanvas.font_metrics[slot] = GameCanvas.font_metrics[slot] & 0xFFFF00FF;
            GameCanvas.font_metrics[slot] =
                    GameCanvas.font_metrics[slot] | (byte) (7 - min_y + pad) << 8 & 0xFF00;
            GameCanvas.font_metrics[slot] = GameCanvas.font_metrics[slot] & 0xFF00FFFF;
            GameCanvas.font_metrics[slot] =
                    GameCanvas.font_metrics[slot] | (byte) ink_h << 16 & 0xFF0000;
        }
    }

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

    // -----------------------------------------------------------------------
    // The MMAPI sound engine — priority-arbitrated single-channel audio.
    // The sound bank's 8 columns are:
    //   {logicalId, fileNumber, category, priority, flags, group, chainNext, durationMs}
    // and flags bits: 0 preload, 1 keep-on-stop, 2 async-via-ticker, 3 music-
    // context, 4 context-matched-stop.
    // -----------------------------------------------------------------------

    /** {@code HG.b:[[I} — the sound bank: one row per available sound. */
    public static int[][] sound_bank;

    /** {@code HG.a:[[I} — per-channel {logicalId, fileNumber, playerIndex, -} table. */
    public static int[][] sound_channels;

    /** {@code HG.a:[Ljava/lang/Object;} — the per-channel MMAPI {@code Player}s. */
    public static Object[] sound_players;

    /** {@code HG.b:[B} — channel state: -1 idle / 0 playing / 1 stopped / 2 ended / 3 paused / 4 pending. */
    public static byte[] sound_channel_state;

    /** {@code HG.a:[I} — the id each paused channel resumes with. */
    public static int[] sound_resume_id;

    /** {@code HG.a:[J} — per-channel expiry wall-clock (ms); -1 none. */
    public static long[] sound_expiry_ms;

    /** {@code HG.u:I} — the channel count ({@code sound_bank.length}). */
    public static int sound_channel_count;

    /** {@code HG.w:I} — the allocate-retry counter (at most two retries). */
    public static int audio_alloc_retry;

    /** {@code HG.k:I} — the start-ready retry counter (at most three passes). */
    public static int audio_ready_retry;

    /** {@code HG.j:Z} — the in-game flag (audio runs through the ticker, expiries armed). */
    public static boolean in_game;

    /** {@code HG.a:Z} (boolean) — deallocate-on-stop device mode. */
    public static boolean audio_dealloc_mode;

    /** {@code HG.h:Z} — priority ties win (>= instead of >). */
    public static boolean sound_priority_ties_win;

    /** {@code HG.o:Z} — rewind ({@code setMediaTime(0)}) before {@code start()}. */
    public static boolean rewind_before_start;

    /** {@code HG.p:Z} — rewind after {@code start()}. */
    public static boolean rewind_after_start;

    /** {@code HG.b:Z} (boolean) — defer mode: a play request parks in {@link #deferred_sound_id}. */
    public static boolean audio_defer_mode;

    /** {@code HG.k:Z} (boolean) — never restart an already-playing/pending id. */
    public static boolean audio_no_restart_playing;

    /** {@code HG.m:Z} (boolean) — the category-0-vs-7 stop exemption. */
    public static boolean audio_category_stop_rule;

    /** {@code HG.c:Z} (boolean) — the audio pause flag. */
    public static boolean audio_paused;

    /** {@code HG.x:I} — the deferred sound id (-1 none). */
    public static int deferred_sound_id = -1;

    /** {@code HG.a:J} (long) — when the audio pause started (wall clock ms). */
    public static long audio_pause_started_ms;

    /** {@code HG.f:Z} — the audio system is initialized. */
    public static boolean audio_ready;

    /** {@code HG.a:Ld;} — the background ticker thread instance (null until started). */
    public static BackgroundTicker ticker_thread;

    /** {@code HG.e:[B} — the game-context register the music gating reads. */
    public static byte[] context_register = new byte[7];

    /** {@code HG.a:[C} — {@code TEXT_BREAK_CHARS}: the word-wrap break set. */
    public static char[] TEXT_BREAK_CHARS = {'\n', ' ', ',', '?', '-', ':', ';', '/', '.', '!'};

    /** {@code HG.a:Ljava/util/Random;} — {@code rng}: the one RNG (production seeds from wall time). */
    public static java.util.Random rng = new java.util.Random();

    /** {@code HG.g:I} — {@code color_table_count}: -1 until the palette loads. */
    public static int color_table_count = -1;

    /** {@code HG.c:[Ljava/lang/String;} — {@code AUDIO_EXTENSIONS} by category. */
    public static String[] AUDIO_EXTENSIONS = {
        ".mid", ".amr", ".wav", ".mp3", ".ott", ".mmf", ".spf", ".wav"
    };

    /** {@code HG.a:[Ljava/lang/String;} — {@code AUDIO_MIME_TYPES} by category. */
    public static String[] AUDIO_MIME_TYPES = {
        "audio/midi", "audio/amr", "audio/x-wav", "audio/mpeg", "", "audio/mmf", "", "audio/x-wav"
    };

    /**
     * {@code HG.h:()V} — {@code build_sound_bank}. Hard-code the 34-row sound
     * table, probe each row's audio resource, and keep only the rows whose file
     * exists.
     */
    private static void build_sound_bank() {
        int[][] table = new int[][] {
            {0, 0, 0, 0, 4, -1, 1, 19814}, {1, 1, 0, 0, 8, -1, -1, 48410},
            {2, 2, 0, 0, 8, -1, -1, 66431}, {3, 3, 0, 0, 8, -1, -1, 145382},
            {4, 4, 0, 0, 8, -1, -1, 99005}, {5, 5, 0, 0, 8, -1, -1, 37399},
            {6, 6, 0, 0, 8, -1, -1, 58859}, {7, 10, 0, 6, 4, -1, -1, 2116},
            {8, 11, 0, 6, 4, -1, -1, 3749}, {9, 20, 0, 0, 4, -1, -1, 906},
            {10, 21, 0, 0, 4, -1, -1, 699}, {11, 22, 0, 0, 4, -1, -1, 1247},
            {12, 23, 0, 0, 4, -1, -1, 1247}, {13, 24, 0, 0, 4, -1, -1, 1871},
            {14, 25, 0, 0, 4, -1, -1, 1410}, {15, 26, 0, 0, 4, -1, -1, 2139},
            {16, 27, 0, 0, 4, -1, -1, 1410}, {17, 28, 0, 0, 4, -1, -1, 2139},
            {18, 30, 0, 0, 4, -1, -1, 1087}, {19, 31, 0, 0, 4, -1, -1, 518},
            {20, 32, 0, 0, 4, -1, -1, 1087}, {21, 33, 0, 0, 4, -1, -1, 647},
            {22, 34, 0, 1, 4, -1, -1, 831}, {23, 35, 0, 5, 4, -1, -1, 1088},
            {24, 35, 0, 5, 4, -1, -1, 1088}, {25, 35, 0, 5, 4, -1, -1, 1088},
            {26, 35, 0, 5, 4, -1, -1, 1088}, {27, 35, 0, 5, 4, -1, -1, 1088},
            {28, 35, 0, 5, 4, -1, -1, 1088}, {29, 35, 0, 5, 4, -1, -1, 1088},
            {30, 43, 0, 9, 4, -1, -1, 4747}, {31, 50, 0, 0, 4, -1, -1, 704},
            {32, 51, 0, 0, 4, -1, -1, 862}, {33, 52, 0, 0, 4, -1, -1, 702}
        };
        int kept = 0;
        int[] exists = new int[table.length];
        String path = null;
        java.io.InputStream probe = null;
        for (int i = 0; i < table.length; ++i) {
            path = table[i][1] < 10
                    ? "/0" + table[i][1] + AUDIO_EXTENSIONS[table[i][2]]
                    : "/" + table[i][1] + AUDIO_EXTENSIONS[table[i][2]];
            probe = "".getClass().getResourceAsStream(path);
            if (probe == null) {
                exists[i] = 0;
            } else {
                exists[i] = 1;
                ++kept;
                try {
                    probe.close();
                } catch (Exception exception) {
                }
            }
        }
        sound_bank = new int[kept][8];
        int out = 0;
        for (int i = 0; i < table.length; ++i) {
            if (exists[i] != 1) continue;
            System.arraycopy(table[i], 0, sound_bank[out], 0, 8);
            ++out;
        }
    }

    /**
     * {@code HG.l:()V} — {@code init_audio}. Build the bank, allocate the
     * per-channel arrays (once), clear every channel, preload the flagged
     * players, start the ticker when any row (or in-game) wants it, and mark
     * the audio ready. Steps the load bar across 75..100.
     */
    public static void init_audio() {
        build_sound_bank();
        sound_channel_count = sound_bank.length;
        if (sound_players == null) {
            sound_players = new Object[sound_channel_count];
            sound_channels = new int[sound_channel_count][4];
            sound_channel_state = new byte[sound_channel_count];
            sound_resume_id = new int[sound_channel_count];
            sound_expiry_ms = new long[sound_channel_count];
        }
        for (int i = 0; i < sound_channel_count; ++i) {
            sound_channels[i][0] = -1;
            sound_channels[i][1] = -1;
            sound_channels[i][2] = -1;
            sound_channel_state[i] = -1;
            sound_resume_id[i] = -1;
            sound_expiry_ms[i] = -1L;
            sound_players[i] = null;
        }
        System.gc();
        int wants_ticker = 0;
        for (int i = 0; i < sound_channel_count; ++i) {
            int flags = sound_bank[i][4];
            boolean async = (flags >> 2 & 1) == 1;
            boolean preload = (flags >> 0 & 1) == 1;
            if (preload && sound_players[i] == null) {
                allocate_audio_player(i);
            }
            if (async || in_game) {
                wants_ticker = 1;
            }
            LevelLoadTask.PROGRESS_PERCENT = 25 * i / sound_channel_count + 75;
        }
        if (wants_ticker != 0 && ticker_thread == null) {
            ticker_thread = new BackgroundTicker();
            ticker_thread.start();
        }
        audio_ready = true;
    }

    /**
     * {@code HG.r:(I)V} — {@code allocate_audio_player}. Reuse an existing
     * channel's player for the same file when one is allocated, else read the
     * audio resource, {@code Manager.createPlayer} it, realize/prefetch, and
     * (outside the game) attach the listener. On failure, clear the matching
     * channels — the comparand {@code sound_channels[channel][1]} is RE-READ
     * each iteration, so clearing the channel's own row stops the sweep (the
     * self-limiting quirk, crosswalk finding G-10) — and retry at most twice.
     */
    public static void allocate_audio_player(int channel) {
        if (channel >= 0) {
            int logical_id = sound_bank[channel][0];
            int file_number = sound_bank[channel][1];
            int category = sound_bank[channel][2];
            boolean fresh = true;
            if (sound_channels[channel][1] != -1) {
                fresh = false;
            }
            if (fresh) {
                for (int i = 0; i < sound_channel_count; ++i) {
                    if (sound_channels[i][1] != file_number) continue;
                    fresh = false;
                    sound_channels[channel][0] = logical_id;
                    sound_channels[channel][1] = sound_channels[i][1];
                    sound_channels[channel][2] = i;
                    break;
                }
            }
            if (fresh) {
                String zero = "";
                if (file_number < 10) {
                    zero = "0";
                }
                String path = "/" + zero + file_number + AUDIO_EXTENSIONS[category];
                String mime = AUDIO_MIME_TYPES[category];
                ByteArrayInputStream bytes = null;
                try {
                    java.io.InputStream in = instance.getClass().getResourceAsStream(path);
                    byte[] raw = new byte[in.available()];
                    in.read(raw);
                    in.close();
                    bytes = new ByteArrayInputStream(raw);
                } catch (Exception exception) {
                }
                try {
                    bytes.available();
                    sound_players[channel] = Manager.createPlayer(bytes, mime);
                } catch (Exception exception) {
                }
                Player player = (Player) sound_players[channel];
                try {
                    player.realize();
                } catch (Exception exception) {
                }
                try {
                    player.prefetch();
                } catch (Exception exception) {
                }
                if (!in_game) {
                    try {
                        player.addPlayerListener(instance);
                    } catch (Exception exception) {
                    }
                }
                sound_players[channel] = player;
                sound_channels[channel][0] = logical_id;
                sound_channels[channel][2] = channel;
                sound_channels[channel][1] = file_number;
                try {
                    bytes.close();
                } catch (Exception exception) {
                }
            }
            if (sound_players[sound_channels[channel][2]] == null) {
                for (int i = 0; i < sound_channel_count; ++i) {
                    if (sound_channels[i][1] != sound_channels[channel][1]) continue;
                    sound_channels[i][2] = -1;
                    sound_channels[i][1] = -1;
                    sound_channels[i][0] = -1;
                }
                if (++audio_alloc_retry <= 2) {
                    allocate_audio_player(channel);
                }
            }
        }
    }

    /**
     * {@code HG.l:(I)V} — {@code start_sound}. Priority-arbitrated start: the
     * request must beat the highest priority among the PLAYING channels
     * ({@code >=} when ties win, else {@code >}); it then stops the lower
     * priorities, (re)allocates until the player is prefetched (at most three
     * passes, stopping everything on a non-ready pass), rewinds per the device
     * flags, starts, and — in game — arms the expiry clock.
     */
    public static void start_sound(int id) {
        Player player = null;
        int channel = channel_for_sound(id);
        int incumbent = Integer.MIN_VALUE;
        if (channel >= 0) {
            int priority;
            for (int i = 0; i < sound_channel_count; ++i) {
                if (sound_channel_state[i] != 0 || incumbent >= (priority = sound_bank[i][3])) {
                    continue;
                }
                incumbent = priority;
            }
            int wins = 0;
            if (channel >= 0) {
                priority = sound_bank[channel][3];
                if (sound_priority_ties_win) {
                    wins = priority >= incumbent ? 1 : 0;
                } else {
                    wins = priority > incumbent ? 1 : 0;
                }
            }
            if (wins != 0) {
                int state;
                stop_lower_priority_sounds(id);
                int player_index = sound_channels[channel][2];
                boolean ready = false;
                while (!ready && audio_ready_retry < 3) {
                    if (player_index < 0) {
                        allocate_audio_player(channel);
                        player_index = sound_channels[channel][2];
                    }
                    if (player_index >= 0 && sound_players[player_index] != null) {
                        player = (Player) sound_players[player_index];
                        if (audio_dealloc_mode) {
                            ready = player.getState() == 200 || player.getState() == 300;
                        } else {
                            ready = player.getState() == 300;
                        }
                        if (!ready) {
                            stop_all_sounds();
                        }
                    }
                    ++audio_ready_retry;
                }
                audio_ready_retry = 0;
                if (ready) {
                    try {
                        state = player.getState();
                        if (state != 300 && state != 0) {
                            player.prefetch();
                        }
                    } catch (Exception exception) {
                        return;
                    }
                    try {
                        if (rewind_before_start) {
                            player.setMediaTime(0L);
                        }
                    } catch (Exception exception) {
                    }
                    try {
                        player.setLoopCount(1);
                        player.start();
                        sound_channel_state[channel] = 0;
                    } catch (Exception exception) {
                    }
                    try {
                        if (rewind_after_start) {
                            player.setMediaTime(0L);
                        }
                    } catch (Exception exception) {
                    }
                    if (in_game) {
                        state = sound_bank[channel][7];
                        if (state > 0) {
                            sound_expiry_ms[channel] = System.currentTimeMillis() + (long) state;
                            return;
                        }
                        sound_expiry_ms[channel] =
                                System.currentTimeMillis() + player.getDuration() / 1000L;
                    }
                }
            }
        }
    }

    /**
     * {@code HG.t:(I)V} — {@code stop_player}. Stop the channel's player, mark
     * the channel stopped, deallocate per the device mode, and — unless the
     * keep flag (bit 1) is set — deallocate/close and clear the channel. The
     * player-slot null goes to the CHANNEL index, not the (possibly shared)
     * player index — faithful.
     */
    public static void stop_player(int id) {
        int channel;
        int player_index;
        Player player = null;
        if (id >= 0 && (player_index = sound_channels[channel = channel_for_sound(id)][2]) >= 0) {
            player = (Player) sound_players[player_index];
            try {
                if (player.getState() != 0) {
                    player.stop();
                }
            } catch (Exception exception) {
            }
            sound_channel_state[channel] = 1;
            if (audio_dealloc_mode) {
                try {
                    if (player.getState() != 0) {
                        player.deallocate();
                    }
                } catch (Exception exception) {
                }
            }
            if ((sound_bank[channel][4] >> 1 & 1) != 1) {
                try {
                    if (player.getState() == 300) {
                        player.deallocate();
                    }
                    if (player.getState() == 200 || player.getState() == 100) {
                        player.close();
                    }
                } catch (Exception exception) {
                }
                sound_players[channel] = null;
                sound_channels[channel][0] = -1;
                sound_channels[channel][1] = -1;
                sound_channels[channel][2] = -1;
                sound_channel_state[channel] = -1;
            }
        }
    }

    /**
     * {@code HG.s:(I)V} — {@code stop_sound}. Route through the ticker (async
     * flag bit 2, or in game) or stop directly.
     */
    public static void stop_sound(int id) {
        if (id >= 0) {
            int channel = channel_for_sound(id);
            int flags = sound_bank[channel][4];
            boolean async = (flags >> 2 & 1) == 1;
            if (async || in_game) {
                BackgroundTicker.stop_track(id);
                return;
            }
            stop_player(id);
        }
    }

    /** {@code HG.k:()V} — {@code stop_all_sounds}: stop every channel's logical id. */
    public static void stop_all_sounds() {
        for (int i = 0; i < sound_channel_count; ++i) {
            int id = sound_channels[i][0];
            stop_sound(id);
        }
    }

    /**
     * {@code HG.c:(I)V} — {@code stop_lower_priority_sounds}. Stop each channel
     * below the requested priority (per the tie flag) that is playing/pending
     * (ended channels always match), subject to the music-context matching rule
     * (flags bits 3/4).
     */
    public static void stop_lower_priority_sounds(int id) {
        int channel = channel_for_sound(id);
        if (channel >= 0) {
            int priority = sound_bank[channel][3];
            int flags = sound_bank[channel][4];
            boolean requested_music = (flags >> 3 & 1) == 1;
            for (int i = 0; i < sound_channel_count; ++i) {
                boolean below;
                if (sound_priority_ties_win) {
                    below = sound_bank[i][3] <= priority;
                } else {
                    below = sound_bank[i][3] < priority;
                }
                if (sound_channel_state[i] != 0 && sound_channel_state[i] != 4) {
                    below = false;
                }
                if (sound_channel_state[i] == 2) {
                    below = true;
                }
                if (!below) continue;
                int victim = sound_channels[i][0];
                int victim_flags = sound_bank[i][4];
                boolean victim_music = (victim_flags >> 3 & 1) == 1;
                boolean context_matched = (victim_flags >> 4 & 1) == 1;
                boolean stop = false;
                if (context_matched) {
                    if (victim_music && requested_music || !victim_music && !requested_music) {
                        stop = true;
                    }
                } else {
                    stop = true;
                }
                if (!stop) continue;
                stop_sound_for(victim, id);
            }
        }
    }

    /**
     * {@code HG.b:(II)V} — {@code stop_sound_for}. Conditionally stop one id on
     * behalf of another: never restart-stop the same playing id (device rule),
     * never stop category 0 for category 7 (device rule), defer mode stops
     * everything. Preserved quirk: the channel guard is {@code > 0} — channel 0
     * is never stopped this way.
     */
    public static void stop_sound_for(int victim, int requested) {
        boolean stop = true;
        int channel = channel_for_sound(victim);
        if (channel > 0) {
            if (audio_no_restart_playing
                    && victim == requested
                    && (sound_channel_state[channel] == 0 || sound_channel_state[channel] == 4)) {
                stop = false;
            }
            if (audio_category_stop_rule) {
                int victim_category = sound_bank[channel][2];
                int requested_category = sound_bank[channel_for_sound(requested)][2];
                if (victim_category == 0 && requested_category == 7) {
                    stop = false;
                }
            }
            if (stop) {
                if (audio_defer_mode) {
                    stop_all_sounds();
                    return;
                }
                sound_channel_state[channel] = 1;
                stop_sound(victim);
            }
        }
    }

    /**
     * {@code HG.a:(I)Z} — {@code advance_sound_chain}. On channel {@code channel}:
     * play its chainNext (bank column 6) when set; else, for an ended
     * music-context channel, re-request its id — or a random OTHER member of its
     * group (rerolled until different). Returns whether it chained. Quirk kept:
     * the channel row is read before the negative guard, so a negative index
     * crashes exactly as retail's array access does.
     */
    public static boolean advance_sound_chain(int channel) {
        boolean chained = false;
        int logical_id = sound_channels[channel][0];
        if (channel >= 0) {
            int flags = sound_bank[channel][4];
            boolean music = (flags >> 3 & 1) == 1;
            boolean ended = sound_channel_state[channel] == 2;
            if (sound_bank[channel][6] > 0) {
                sound_channel_state[channel] = 2;
                request_sound(sound_bank[channel][6]);
                return true;
            }
            if (music && ended) {
                int chosen = logical_id;
                if (sound_bank[channel][5] >= 0) {
                    int group = sound_bank[channel][5];
                    java.util.Vector members = new java.util.Vector(1, 1);
                    for (int i = 0; i < sound_channel_count; ++i) {
                        if (sound_bank[channel][5] < 0
                                || sound_bank[i][5] != group
                                || logical_id == sound_bank[i][0]) continue;
                        members.addElement(new Integer(sound_bank[i][0]));
                    }
                    int size = members.size();
                    if (size > 1) {
                        while (chosen == logical_id) {
                            chosen = ((Integer) members.elementAt(random_below(size))).intValue();
                        }
                    }
                }
                if (chosen < 0) {
                    chosen = sound_bank[channel][0];
                }
                sound_channel_state[channel] = 2;
                request_sound(chosen);
                chained = true;
            }
        }
        return chained;
    }

    /**
     * {@code HG.m:(I)V} — {@code request_sound}. Gate the play by the game
     * context (music-context sounds need context 1/5; others need context 2, a
     * file-0 row, or context 5; context 0 blocks everything), optionally pick a
     * random member of the sound's group (self included, one draw), then route
     * through the ticker (async/in-game — starting it on demand) or play
     * directly; a non-playing channel is marked pending (4).
     */
    public static void request_sound(int id) {
        int channel;
        if (id >= 0 && (channel = channel_for_sound(id)) >= 0) {
            int flags = sound_bank[channel][4];
            if ((flags >> 3 & 1) == 1 && !test_context(1) && !test_context(5)
                    || (flags >> 3 & 1) != 1
                            && !test_context(2)
                            && sound_bank[channel][1] != 0
                            && !test_context(5)
                    || test_context(0)) {
                return;
            }
            boolean async = (flags >> 2 & 1) == 1 || in_game;
            int chosen = id;
            if (sound_bank[channel][5] >= 0) {
                java.util.Vector members = new java.util.Vector(1, 1);
                int group = sound_bank[channel][5];
                for (int i = 0; i < sound_channel_count; ++i) {
                    if (sound_bank[channel][5] < 0 || sound_bank[i][5] != group) continue;
                    members.addElement(new Integer(sound_bank[i][0]));
                }
                int size = members.size();
                if (size > 1) {
                    chosen = ((Integer) members.elementAt(random_below(size))).intValue();
                }
            }
            id = chosen;
            boolean play = true;
            if (audio_no_restart_playing && sound_channel_state[channel] == 0) {
                play = false;
            }
            if (play) {
                if (async) {
                    if (!BackgroundTicker.thread_running) {
                        ticker_thread = new BackgroundTicker();
                        ticker_thread.start();
                    }
                    BackgroundTicker.enqueue_command(id);
                } else {
                    play_or_defer_sound(id);
                }
                if (sound_channel_state[channel] != 0) {
                    sound_channel_state[channel] = 4;
                }
            }
        }
    }

    /**
     * {@code HG.u:(I)V} — {@code play_or_defer_sound}. Paused: drop. Defer mode:
     * park the id in {@link #deferred_sound_id} unless a higher-priority id is
     * already parked. Otherwise start it now.
     */
    public static void play_or_defer_sound(int id) {
        if (!audio_paused) {
            if (audio_defer_mode) {
                boolean park = true;
                if (deferred_sound_id >= 0) {
                    int parked_channel = channel_for_sound(deferred_sound_id);
                    int new_channel = channel_for_sound(id);
                    int parked_priority = sound_bank[parked_channel][3];
                    int new_priority = sound_bank[new_channel][3];
                    boolean loses;
                    if (sound_priority_ties_win) {
                        loses = new_priority < parked_priority;
                    } else {
                        loses = new_priority <= parked_priority;
                    }
                    if (loses) {
                        park = false;
                    }
                }
                if (park) {
                    deferred_sound_id = id;
                    return;
                }
            } else {
                start_sound(id);
            }
        }
    }

    /** {@code HG.a:()V} — {@code flush_deferred_sound}: start and clear the parked id. */
    public static void flush_deferred_sound() {
        if (deferred_sound_id >= 0) {
            boolean unused = false; // dead local — present in the original bytecode
            start_sound(deferred_sound_id);
            deferred_sound_id = -1;
        }
    }

    /**
     * {@code HG.p:()V} — {@code pause_all_sounds}. Record the pause start (once),
     * then stop every playing/pending channel, remembering its id and marking it
     * paused (3).
     */
    public static void pause_all_sounds() {
        if (!audio_paused) {
            audio_pause_started_ms = System.currentTimeMillis();
        }
        audio_paused = true;
        for (int i = 0; i < sound_channel_count; ++i) {
            int id;
            if (sound_channel_state[i] != 0 && sound_channel_state[i] != 4) continue;
            sound_resume_id[i] = id = sound_channels[i][0];
            stop_sound(id);
            sound_channel_state[i] = 3;
        }
    }

    /**
     * {@code HG.f:()V} — {@code resume_all_sounds}. For each paused channel,
     * shift its armed expiry by the elapsed pause (in game) and re-request it.
     */
    public static void resume_all_sounds() {
        audio_paused = false;
        for (int i = 0; i < sound_channel_count; ++i) {
            if (sound_channel_state[i] != 3) continue;
            int id = sound_resume_id[i];
            if (in_game) {
                long now = System.currentTimeMillis();
                long gap = now - audio_pause_started_ms;
                if (sound_expiry_ms[i] > 0L) {
                    sound_expiry_ms[i] = sound_expiry_ms[i] + gap;
                }
            }
            request_sound(id);
        }
    }

    /**
     * {@code HG.h:(I)I} — {@code channel_for_sound}. The channel whose
     * allocation (column 0) matches the id, else the bank row whose logical id
     * matches, else -1.
     */
    public static int channel_for_sound(int id) {
        int found = -1;
        for (int i = 0; i < sound_channel_count; ++i) {
            if (sound_channels[i][0] != id) continue;
            found = i;
            break;
        }
        if (found == -1) {
            for (int i = 0; i < sound_channel_count; ++i) {
                if (sound_bank[i][0] != id) continue;
                found = i;
                break;
            }
        }
        return found;
    }

    /** {@code HG.b:(I)I} — {@code sound_state}: the channel-state byte for an id, -1 if none. */
    public static int sound_state(int id) {
        int channel = channel_for_sound(id);
        byte state = -1;
        if (channel >= 0) {
            state = sound_channel_state[channel];
        }
        return state;
    }

    /**
     * {@code HG.a:(II)V} — {@code set_context}. Write the context register with
     * mutual exclusion among slots 1/2/5 (slot 0 clears them all); values other
     * than 0/1 are ignored.
     */
    public static void set_context(int slot, int value) {
        if (slot < -1 || slot >= context_register.length || value != 0 && value != 1) {
            return;
        }
        if (slot == 1 && value == 1) {
            context_register[1] = 1;
            context_register[2] = 0;
            context_register[5] = 0;
            return;
        }
        if (slot == 2 && value == 1) {
            context_register[1] = 0;
            context_register[2] = 1;
            context_register[5] = 0;
            return;
        }
        if (slot == 0 && value == 1) {
            context_register[1] = 0;
            context_register[2] = 0;
            context_register[5] = 0;
            return;
        }
        if (slot == 5 && value == 1) {
            context_register[1] = 0;
            context_register[2] = 0;
            context_register[5] = 1;
            return;
        }
        context_register[slot] = (byte) value;
    }

    /** {@code HG.b:(I)Z} — {@code test_context}: slot 0 means none of 1/2/5 set. */
    public static boolean test_context(int slot) {
        if (slot < -1 || slot >= context_register.length) {
            return false;
        }
        if (slot == 0) {
            return context_register[1] == 0
                    && context_register[2] == 0
                    && context_register[5] == 0;
        }
        return context_register[slot] == 1;
    }

    /** {@code HG.e:(I)I} — {@code random_below}: a uniform int in [0, n), or 0 when n <= 0. */
    public static int random_below(int n) {
        if (n <= 0) {
            return 0;
        }
        return (rng.nextInt() & Integer.MAX_VALUE) % n;
    }

    /** {@code HG.c:()I} — {@code random_nonnegative}: {@code nextInt()} with the sign bit cleared. */
    public static int random_nonnegative() {
        return rng.nextInt() & Integer.MAX_VALUE;
    }

    // -----------------------------------------------------------------------
    // Menu surface the input controller (c.Y) drives — bodies pending.
    // -----------------------------------------------------------------------

    /** {@code HG.a:S} — the current menu/screen id (-1 none). */
    public static short current_menu_id = -1;

    /** {@code HG.a:I} (int) — the inventory screen's active category 0..5. */
    public static int inventory_category;

    /** {@code HG.c:I} — the selected row's resolved item slot index. */
    public static int selected_item_ref;

    /** {@code HG.b:[I} — the item/entity row the info/detail screen shows. */
    public static int[] info_subject_item;

    /** {@code HG.c:[I} — the seven-row item-detail modifier scratch, fully reset per use. */
    public static int[] item_compare_scratch = new int[7];

    /** {@code HG.d:Ljava/lang/String;} — the info/detail screen's title text. */
    public static String info_title;

    /** {@code HG.B:I} — the shop/container row index handed to the take/buy action (low). */
    public static int shop_row_B;

    /** {@code HG.m:I} (int) — the stats screen's page 0..3. */
    public static int stats_page;

    /** {@code HG.h:I} — {@code quest_tab}: the quest screen's tab (1 active, 2 completed; init 1). */
    public static int quest_tab = 1;

    /** {@code HG.s:I} — field 1 of the FIRST menu row when it is an action override (-1 none). */
    public static int menu_row2_f1 = -1;

    /** {@code HG.E:I} — field 1 of the FIRST row-3 action override (-1 none). */
    public static int menu_row3_f1 = -1;

    /** {@code HG.t:I} — field 0 of the FIRST type-2 action-override row (-1 none). */
    public static int menu_row2_f0 = -1;

    /** {@code HG.r:I} — field 3 of the FIRST type-2 action-override row (-1 none). */
    public static int menu_row2_f3 = -1;

    /** {@code HG.y:I} — field 0 of the FIRST type-3 action-override row (-1 none). */
    public static int menu_row3_f0 = -1;

    /** {@code HG.z:I} — field 3 of the FIRST type-3 action-override row (-1 none). */
    public static int menu_row3_f3 = -1;

    /** {@code HG.d:Z} — whether the current screen shows a category-tab strip. */
    public static boolean screen_tabs_visible;

    /** {@code HG.b:Ljava/util/Vector;} — the item-detail screen's value column. */
    public static java.util.Vector info_values;

    /** {@code HG.b:I} (int) — the highlighted value-line cursor (-1 none). */
    public static int info_value_cursor = -1;

    /** {@code HG.g:Z} — paint emitted a label row this frame (arms the up-scroll cursors). */
    public static boolean paint_row_emitted;

    /** {@code HG.d:I} (int) — the last label row paint actually drew. */
    public static int paint_last_drawn_row;

    /** {@code HG.e:Z} — whether a campaign is in progress (enables Continue/Save). */
    public static boolean game_in_progress;

    /**
     * {@code HG.a:Ljava/util/Stack;} — the screen back-stack: {@code (menu id,
     * selected row)} Integer pairs pushed by submenu entry and the EXAMINE
     * action, popped by {@code menu_back}.
     */
    public static java.util.Stack screen_stack = new java.util.Stack();

    /** {@code HG.b:Ljava/lang/String;} — the promo URL read from {@code /mi} (null: none). */
    public static String promo_url;

    /** {@code HG.b:[Ljava/lang/String;} — the current menu's per-row label strings. */
    public static String[] menu_item_strings;

    /** {@code HG.c:[[Ljava/lang/String;} — the current menu's wrapped list-content blocks. */
    public static String[][] menu_list_content;

    /** {@code HG.p:I} — the current menu's row count ({@code menus[id].length / 4}). */
    public static int menu_row_count;

    /** {@code HG.e:I} (int) — the current menu's count of type-106/107 option rows. */
    public static int menu_option_count;

    /** {@code HG.a:[B} — per-102-row on/off bytes (the settings radio groups). */
    public static byte[] menu_context_flags;

    /** {@code HG.l:I} — the menu scroll baseline (starts at {@code menu_layout_y}). */
    public static int menu_scroll_baseline;

    /** {@code HG.q:I} — the current menu's measured total content height. */
    public static int menu_total_height;

    /** {@code HG.F:I} — the menu panel rectangle's x. */
    public static int menu_layout_x;

    /** {@code HG.A:I} — the menu panel rectangle's y. */
    public static int menu_layout_y;

    /** {@code HG.n:I} (int) — the menu panel rectangle's width. */
    public static int menu_layout_w;

    /** {@code HG.f:I} — the menu panel rectangle's height. */
    public static int menu_layout_h;

    /** {@code HG.i:Z} — paint reported content clipped BELOW the panel (can scroll down). */
    public static boolean paint_can_scroll_down;

    /** {@code HG.n:Z} (boolean) — paint reported content clipped ABOVE the panel (can scroll up). */
    public static boolean paint_can_scroll_up;

    /** {@code HG.o:I} (int) — the first row the paint could not fit (-1 none). */
    public static int paint_first_hidden_row = -1;

    /** {@code HG.D:I} — the paint's up-scroll marker row (-1 none). */
    public static int paint_scroll_marker_row = -1;

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;)V} —
     * {@code paint_title_label}: the type-1 titled label row — palette-5 ink,
     * the label in scroll region 2, font 2. Does not advance the running y.
     */
    public static void paint_title_label(
            javax.microedition.lcdui.Graphics graphics, String label) {
        graphics.setColor(GameCanvas.color_palette[5]);
        GameCanvas.draw_text_line(label, 2, 2, graphics);
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;IIIZ)I} —
     * {@code paint_icon_grid_item}: the type-106/107 icon-grid slot. The grid
     * geometry comes from the sprite metrics and {@code menu_option_count}: the
     * usable width less the panel insets, the 1650/1655 and 1651/1656 cell
     * quotients, the even gap, and the centred column position. Sprite 150 frame
     * {@code arg} draws at the slot; a SELECTED slot adds the 150/59 highlight,
     * stamps the caption ({@code quickslot_info_text = label} — the one owner)
     * and paints it. Always returns 0 (the grid consumes no list height; the
     * {@code y} argument is unread in retail).
     */
    public static int paint_icon_grid_item(
            javax.microedition.lcdui.Graphics graphics,
            String label,
            int y,
            int arg,
            int column,
            boolean selected) {
        if (graphics == null) {
            return 0;
        }
        int usable_w = GameCanvas.screen_width
                - ((GameCanvas.sprite_meta[1386] + GameCanvas.sprite_meta[1529])
                        + (2 * GameCanvas.sprite_meta[1518]));
        int cell_w = GameCanvas.sprite_meta[1650] / GameCanvas.sprite_meta[1655];
        int cell_h = GameCanvas.sprite_meta[1651] / GameCanvas.sprite_meta[1656];
        int gap = (usable_w - (cell_w * menu_option_count)) / (menu_option_count + 1);
        int pitch = cell_w + gap;
        int slot_x = ((GameCanvas.screen_width - ((pitch * menu_option_count) + gap)) >> 1)
                + (column * pitch) + gap;
        int slot_y = GameCanvas.screen_height
                - ((GameCanvas.sprite_meta[1387] + GameCanvas.sprite_meta[1607]) - 7);
        int cap = GameCanvas.screen_height - (cell_h + 5);
        if (slot_y > cap) {
            slot_y = cap;
        }
        graphics.setClip(0, 0, GameCanvas.screen_width, GameCanvas.screen_height);
        GameCanvas.draw_sprite_frame(slot_x, slot_y, 150, arg, graphics);
        if (!selected) {
            return 0;
        }
        GameCanvas.draw_sprite_frame(slot_x, slot_y, 150, 59, graphics);
        GameCanvas.quickslot_info_text = label;
        GameCanvas.paint_quickslot_caption(graphics);
        return 0;
    }

    /**
     * {@code HG.a:(III)V} — {@code scroll_to_selected}: nudge the scroll
     * baseline so the row starting at {@code top} with {@code height} fits the
     * panel window, snapping to the top when the row is the menu's default
     * selection.
     */
    public static void scroll_to_selected(int top, int height, int row) {
        int delta;
        int bottom = top + height;
        int limit = menu_layout_y + menu_layout_h;
        if (bottom > limit) {
            delta = bottom - limit;
            menu_scroll_baseline -= delta;
        } else if (top < menu_layout_y) {
            delta = menu_layout_y - top;
            menu_scroll_baseline += delta;
        }
        delta = default_menu_index(current_menu_id);
        if (row == delta) {
            menu_scroll_baseline = menu_layout_y;
        }
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;)V} — {@code paint_menu}:
     * the whole menu-screen painter. The pause overlay short-circuits; ids
     * &lt;= 17 draw the framed background first; then every row paints by
     * kind — list blocks (50), item rows (105), scrolled list blocks (103/104,
     * arming the up-scroll cursors), detail blocks (108), titled labels (1),
     * icon-grid items (106/107), shortcut rows (109), status bars (5), the
     * framed-overlay chrome (6), and the label/radio default (102 shares the
     * default arm) which culls to the panel window and arms the down-scroll
     * cursors — before the 19/21 separator line and the footer.
     */
    public static void paint_menu(javax.microedition.lcdui.Graphics graphics) {
        if (GameCanvas.paused) {
            GameCanvas.paint_pause_overlay(graphics);
            return;
        }
        if (current_menu_id == -1) {
            return;
        }
        if (current_menu_id <= 17) {
            paint_menu_background(graphics);
        }
        short[] rows = menus[current_menu_id];
        int pen_y = menu_scroll_baseline;
        int content_block = 0;
        int radio_ordinal = 0;
        int icon_column = 0;
        paint_can_scroll_down = false;
        paint_can_scroll_up = false;
        boolean drew_list = false;
        paint_row_emitted = false;
        paint_first_hidden_row = -1;
        paint_scroll_marker_row = -1;
        for (int row = 0; row < menu_row_count; ++row) {
            String label = null;
            short kind = rows[(row << 2) + 2];
            if (kind < 0) {
                continue;
            }
            label = menu_item_strings != null && menu_item_strings[row] != null
                    ? menu_item_strings[row]
                    : "null";
            boolean unused = false;
            graphics.setClip(menu_layout_x, menu_layout_y, menu_layout_w, menu_layout_h);
            switch (kind) {
                case 50: {
                    String[] lines = menu_list_content[content_block];
                    ++content_block;
                    int block_h = paint_list_block(graphics, lines, pen_y);
                    pen_y += block_h;
                    continue;
                }
                case 105: {
                    boolean selected = row == menu_selected_index;
                    int item = rows[(row << 2) + 3];
                    int row_h = paint_item_row(graphics, label, selected, pen_y, item);
                    pen_y += row_h;
                    continue;
                }
                case 103:
                case 104: {
                    int list_selection;
                    String[] lines = menu_list_content[content_block];
                    ++content_block;
                    int style = (byte) (rows[(row << 2) + 3] & 0xFF);
                    int block_h = paint_scroll_list_block(null, lines, pen_y, -1, style);
                    int block_bottom = pen_y + block_h;
                    int window_bottom = menu_layout_y + menu_layout_h;
                    if (block_bottom > menu_layout_y && pen_y < window_bottom) {
                        list_selection = rows[(row << 2) + 3] >> 8 & 0xFF;
                        paint_scroll_list_block(graphics, lines, pen_y, list_selection, style);
                        drew_list = true;
                        if (paint_row_emitted && paint_last_drawn_row < menu_selected_index) {
                            paint_can_scroll_up = true;
                            paint_scroll_marker_row = row;
                        }
                    }
                    pen_y += block_h;
                    continue;
                }
                case 108: {
                    int block_h = paint_detail_lines(graphics, pen_y);
                    pen_y += block_h;
                    continue;
                }
                case 1: {
                    paint_title_label(graphics, label);
                    continue;
                }
                case 106:
                case 107: {
                    boolean selected = row == menu_selected_index;
                    int arg = rows[(row << 2) + 3];
                    pen_y += paint_icon_grid_item(graphics, label, pen_y, arg, icon_column, selected);
                    ++icon_column;
                    continue;
                }
                case 109: {
                    boolean selected = row == menu_selected_index;
                    int arg = rows[(row << 2) + 3];
                    pen_y += paint_shortcut_row(graphics, label, arg, pen_y, selected);
                    continue;
                }
                case 102:
                default: {
                    boolean selected = row == menu_selected_index;
                    int row_h = 0;
                    row_h = kind == 102
                            ? paint_radio_row(null, label, pen_y, selected, radio_ordinal)
                            : paint_menu_item(null, label, pen_y, selected);
                    paint_row_emitted = true;
                    int row_bottom = pen_y + row_h;
                    int window_bottom = menu_layout_y + menu_layout_h;
                    if (row_bottom > menu_layout_y && pen_y < window_bottom || selected) {
                        if (kind == 102) {
                            paint_radio_row(graphics, label, pen_y, selected, radio_ordinal);
                            ++radio_ordinal;
                        } else {
                            paint_menu_item(graphics, label, pen_y, selected);
                        }
                        if (drew_list && row > menu_selected_index) {
                            paint_can_scroll_down = true;
                            if (paint_first_hidden_row < 0) {
                                paint_first_hidden_row = row;
                            }
                        }
                        paint_row_emitted = true;
                        paint_last_drawn_row = row;
                    } else if (kind == 102) {
                        ++radio_ordinal;
                    }
                    pen_y += row_h;
                    continue;
                }
                case 5: {
                    short arg = rows[(row << 2) + 3];
                    GameCanvas.paint_status_bars(graphics, arg);
                    continue;
                }
                case 6: {
                    short flags = rows[(row << 2) + 3];
                    boolean framed = (flags & 2) == 2 || (flags & 1) == 1;
                    boolean top = (flags & 4) == 4 || (flags & 1) == 1;
                    boolean bottom = (flags & 8) == 8 || (flags & 1) == 1;
                    if (!framed) {
                        continue;
                    }
                    GameCanvas.paint_screen_chrome(
                            graphics, top, bottom, true, GameCanvas.screen_header_sprite);
                    if ((menu_flags & 1) == 0) {
                        continue;
                    }
                    graphics.setClip(0, 0, GameCanvas.screen_width, GameCanvas.screen_height);
                    graphics.setColor(GameCanvas.color_palette[5]);
                    int strip_x = GameCanvas.sprite_meta[1518] + GameCanvas.sprite_meta[1386] - 1 + 7;
                    int strip_w = GameCanvas.screen_width - strip_x - 1 - 7;
                    int strip_h = (byte) (GameCanvas.font_metrics[2] >> 16 & 0xFF) + 5 + 5;
                    int strip_y = GameCanvas.screen_height
                            - strip_h
                            - (GameCanvas.sprite_meta[1387] - strip_h >> 1)
                            - GameCanvas.sprite_meta[1607];
                    GameCanvas.set_scroll_region_bounds(
                            10, strip_x + 4, strip_y + 4, strip_w - 8, strip_h - 8, 156);
                    GameCanvas.draw_text_line(
                            localized_text(406) + localized_text(309), 10, 2, graphics);
                }
                case 2:
                case 3:
                case 4:
            }
        }
        if (current_menu_id == 19 || current_menu_id == 21) {
            graphics.setColor(GameCanvas.color_palette[5]);
            graphics.drawLine(
                    menu_layout_x,
                    menu_layout_y,
                    menu_layout_x + menu_layout_w - 1,
                    menu_layout_y);
        }
        paint_menu_footer(graphics);
    }

    /**
     * {@code HG.b:(Ljavax/microedition/lcdui/Graphics;)V} —
     * {@code paint_menu_background}: the framed menu backdrop — the full-screen
     * fill, the triple border, the corner sprites, the main menu's logo (id 0)
     * or the sub-menu's title bar, and the content panel with its frame
     * sprites.
     */
    public static void paint_menu_background(javax.microedition.lcdui.Graphics graphics) {
        graphics.setClip(0, 0, GameCanvas.screen_width, GameCanvas.screen_height);
        graphics.setColor(GameCanvas.color_palette[8]);
        graphics.fillRect(0, 0, GameCanvas.screen_width, GameCanvas.screen_height);
        int corner_w = GameCanvas.sprite_meta[1738] / GameCanvas.sprite_meta[1743];
        boolean unused = false;
        int frame_w = GameCanvas.screen_width - 10;
        int frame_h = GameCanvas.screen_height - 10;
        int center_x = 0;
        int frame_y = 5;
        if (current_menu_id != 0) {
            frame_y = GameCanvas.sprite_meta[1728] >> 1;
            frame_h = GameCanvas.screen_height - frame_y - 5;
        }
        graphics.setColor(GameCanvas.color_palette[3]);
        graphics.drawRect(7, frame_y + 2, frame_w - 3, frame_h - 3);
        graphics.setColor(GameCanvas.color_palette[6]);
        graphics.drawRect(6, frame_y + 1, frame_w - 3, frame_h - 3);
        graphics.setColor(GameCanvas.color_palette[5]);
        graphics.drawRect(5, frame_y, frame_w - 3, frame_h - 3);
        GameCanvas.draw_sprite_frame(5, frame_y, 158, 0, graphics);
        GameCanvas.draw_sprite_frame(5 + frame_w - corner_w, frame_y, 158, 1, graphics);
        frame_y += 3;
        if (current_menu_id == 0) {
            GameCanvas.draw_sprite_frame(
                    GameCanvas.screen_width >> 1, frame_y += 5, 159, 0, graphics);
            frame_y += GameCanvas.sprite_meta[1750] + 5;
        } else {
            frame_y = 6 + GameCanvas.sprite_meta[1728];
            frame_h = GameCanvas.screen_height - 10;
            frame_w = GameCanvas.screen_width - 26;
            GameCanvas.draw_sprite_frame(GameCanvas.screen_width >> 1, 3, 157, 0, graphics);
            graphics.setColor(GameCanvas.color_palette[4]);
            int title_h = (byte) (GameCanvas.font_metrics[2] >> 16 & 0xFF) + 5;
            graphics.fillRect(13, frame_y, frame_w, title_h);
            graphics.setColor(GameCanvas.color_palette[6]);
            graphics.drawRect(13, frame_y, frame_w, title_h);
            graphics.drawRect(14, frame_y + 1, frame_w - 1, title_h - 1);
            graphics.setColor(GameCanvas.color_palette[5]);
            graphics.drawRect(13, frame_y, frame_w - 1, title_h - 1);
            frame_y += title_h - 1;
        }
        frame_w = GameCanvas.screen_width - 26;
        graphics.setColor(GameCanvas.color_palette[3]);
        graphics.fillRect(
                13, frame_y, frame_w, frame_h -= frame_y + GameCanvas.sprite_meta[1486] + 3);
        graphics.setColor(GameCanvas.color_palette[6]);
        graphics.drawRect(13, frame_y, frame_w, frame_h);
        graphics.drawRect(14, frame_y + 1, frame_w - 1, frame_h - 1);
        graphics.setColor(GameCanvas.color_palette[5]);
        graphics.drawRect(13, frame_y, frame_w - 1, frame_h - 1);
        GameCanvas.draw_sprite_frame(13, frame_y, 152, 0, graphics);
        GameCanvas.draw_sprite_frame_transformed(13 + frame_w, frame_y, 152, 0, 0, 2, graphics);
        center_x = GameCanvas.screen_width >> 1;
        GameCanvas.draw_sprite_frame(center_x, frame_y += frame_h, 152, 0, graphics);
        GameCanvas.draw_sprite_frame_transformed(center_x, frame_y, 152, 0, 0, 2, graphics);
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;)I} —
     * {@code paint_menu_footer}: the two soft-key hint sprites (overridden by
     * the type-2/type-3 action-override rows, suppressed for override 35 or a
     * scroll-content selection) and the up/down scroll arrows when content
     * extends past the panel.
     */
    public static int paint_menu_footer(javax.microedition.lcdui.Graphics graphics) {
        graphics.setClip(0, 0, GameCanvas.screen_width, GameCanvas.screen_height);
        if (graphics != null) {
            int kind;
            int anchor_y;
            boolean draw_left = false;
            boolean draw_right = false;
            int left_frame = 0;
            int right_frame = 2;
            int left_sprite = 135;
            int right_sprite = 135;
            if (hud_overlay_active) {
                anchor_y = menu_selected_index;
                short[] rows = menus[current_menu_id];
                if (anchor_y >= 0) {
                    kind = rows[(anchor_y << 2) + 2];
                    draw_left = kind != 103 && kind != 104 && kind != 108;
                }
                boolean has_stack = draw_right = screen_stack.size() > 0;
                if (menu_row3_f3 >= 0) {
                    left_frame = menu_row3_f3;
                    left_sprite = menu_row3_f0;
                    draw_left = true;
                }
                if (menu_row2_f3 >= 0) {
                    right_frame = menu_row2_f3;
                    right_sprite = menu_row2_f0;
                    draw_right = true;
                }
                if (menu_row2_f1 == 35) {
                    draw_right = false;
                }
                if (menu_row3_f1 == 35) {
                    draw_left = false;
                }
            }
            int inset = 0;
            if (current_menu_id <= 17) {
                inset = 10 + (GameCanvas.sprite_meta[left_sprite * 11 + 0]
                        / GameCanvas.sprite_meta[left_sprite * 11 + 5] >> 1);
                anchor_y = GameCanvas.screen_height - 10;
            } else {
                anchor_y = GameCanvas.screen_height;
                inset = GameCanvas.sprite_meta[1606] >> 1;
            }
            if (draw_left) {
                GameCanvas.draw_sprite_frame(inset, anchor_y, left_sprite, left_frame, graphics);
            }
            if (draw_right) {
                GameCanvas.draw_sprite_frame(
                        GameCanvas.screen_width - inset, anchor_y, right_sprite, right_frame, graphics);
            }
            anchor_y = menu_layout_y + menu_layout_h + 2;
            kind = GameCanvas.sprite_meta[1639] / GameCanvas.sprite_meta[1644];
            int scrolled = menu_scroll_baseline - menu_layout_y;
            if (scrolled < 0) {
                GameCanvas.draw_sprite_frame(
                        (GameCanvas.screen_width >> 1) - kind, anchor_y, 149, 0, graphics);
            }
            if (scrolled > menu_layout_h - menu_total_height) {
                GameCanvas.draw_sprite_frame(
                        GameCanvas.screen_width >> 1, anchor_y, 149, 1, graphics);
            }
        }
        return 0;
    }

    /** {@code HG.C:I} — the quest row whose detail screen (menu 26) is open. */
    public static int quest_detail_row;

    /**
     * {@code HG.a:()Z} — {@code request_promo_url}: {@code platformRequest} the
     * promo URL (when one was loaded), returning MIDP's "must exit first" flag;
     * a failed request is swallowed as false.
     */
    public static boolean request_promo_url() {
        boolean must_exit = false;
        if (promo_url != null) {
            try {
                must_exit = instance.platformRequest(promo_url);
            } catch (Exception ignored) {
            }
        }
        return must_exit;
    }

    /**
     * {@code HG.f:(I)I} — {@code build_dialogue_menu} (menu 21, jadx m16f): the
     * container/trade/loot list — the item chain head from the tile's spatial
     * chain (skipping non-item categories) or the holder's {@code
     * container_contents} slot ({@code resolve_container_slot_base +
     * container_tab}); the trade/corpse/loot title; thirty fixed type-105 rows
     * (descriptor name, sprite 21, the master index with the 0x8000 unusable
     * bit); the empty-door 228 title; the first-item selection seed. Returns the
     * item count.
     */
    public static int build_dialogue_menu(int menu) {
        int head;
        int count = 0;
        int at = 4;
        menu_flags |= 1;
        short[] rows = menus[menu];
        int flags = World.entities[GameCanvas.interaction_target_id][3];
        if ((flags & 0x20) == 0 && (flags & 0x1000) == 0) {
            int walk =
                    World.entity_spatial_grid[
                            (short) ((World.entities[GameCanvas.interaction_target_id][0] & 0xFFFF0000) >> 16)][
                            (short) (World.entities[GameCanvas.interaction_target_id][0] & 0xFFFF)];
            while (true) {
                head = walk;
                if (head < 0 || (World.entities[head][3] & 10176) > 0) {
                    break;
                }
                walk = (short) (World.entities[head][1] & 0xFFFF);
            }
        } else {
            head =
                    (short)
                            (GameCanvas.container_contents[
                                            World.resolve_container_slot_base(
                                                            GameCanvas.interaction_target_id, (int[]) null)
                                                    + container_tab]
                                    & 0xFFFF);
        }
        boolean trading =
                (flags & 0x20) != 0
                        && (World.entities[GameCanvas.interaction_target_id][13] & 2) == 0;
        boolean looting_corpse =
                ((flags & 0x20) == 0
                                || (World.entities[GameCanvas.interaction_target_id][13] & 2) == 0)
                        ? false
                        : true;
        GameCanvas.screen_header_sprite = 126;
        if (trading) {
            screen_tabs_visible = true;
            info_title = localized_text(232 + container_tab);
            GameCanvas.screen_header_sprite = 113;
        } else if (looting_corpse) {
            screen_tabs_visible = false;
            info_title = World.entity_display_name(World.entities[GameCanvas.interaction_target_id]);
        } else {
            screen_tabs_visible = false;
            info_title = localized_text(221);
        }
        int last = 0;
        for (int row = 0; row < 30; ++row) {
            if (head >= 0) {
                int[] descriptor = GameCanvas.entity_descriptor(World.entities[head]);
                short ref = (short) head;
                if (((World.entities[head][3] & 0x40) != 0 || (World.entities[head][3] & 0x80) != 0)
                        && !GameCanvas.item_requirement_met(World.entities[head])) {
                    ref = (short) (ref | Short.MIN_VALUE);
                }
                rows[at + 0] = (short) descriptor[0];
                rows[at + 1] = 21;
                rows[at + 2] = 105;
                rows[at + 3] = ref;
                int next = World.entities[head][1];
                while (true) {
                    head = (short) (next & 0xFFFF);
                    if (head < 0 || (World.entities[head][3] & 10176) > 0) {
                        break;
                    }
                    next = World.entities[head][1];
                }
                ++count;
                last = row + 1;
                if (menu_selected_index == -1) {
                    menu_selected_index = row + 1;
                }
            } else {
                rows[at + 0] = -1;
                rows[at + 1] = -1;
                rows[at + 2] = 4;
                rows[at + 3] = -1;
                if (menu_selected_index == row + 1) {
                    menu_selected_index = -1;
                }
            }
            at += 4;
        }
        menus[menu] = rows;
        if (count == 0 && (World.entities[GameCanvas.interaction_target_id][3] & 0x1000) != 0) {
            info_title = localized_text(228);
            screen_tabs_visible = false;
        }
        if (menu_selected_index == -1) {
            menu_selected_index = last;
        }
        return count;
    }

    /**
     * {@code HG.c:()V} — {@code persist_context_register}: write the
     * settings/context byte block into RMS slot 0, ignoring the status.
     */
    public static void persist_context_register() {
        write_save_record(0, context_register);
    }

    /**
     * {@code HG.q:()V} — {@code load_context_register}: read the
     * settings/context byte block from RMS slot 0; a length mismatch replaces
     * it with a fresh block WITHOUT persisting, a missing slot zeroes the
     * live block and persists it.
     */
    public static void load_context_register() {
        if (save_slot_openable(0)) {
            context_register = read_save_record(0);
            if (context_register.length != 7) {
                context_register = new byte[7];
                return;
            }
        } else {
            context_register[0] = 0;
            context_register[1] = 0;
            context_register[2] = 0;
            context_register[5] = 0;
            context_register[6] = 0;
            context_register[3] = 0;
            context_register[4] = 0;
            persist_context_register();
        }
    }

    /**
     * {@code HG.q:(I)V} — {@code menu_action}: the menu-action dispatcher
     * behind row activation (types 101/105/106/109), the soft keys, and the
     * modal confirm boxes. Case 4 (Save &amp; Exit) deliberately falls through
     * into case 34 (Exit to main menu). Cases 23 and 24 call DIFFERENT
     * {@code c.a(boolean)} overloads — the sell/give commit
     * {@code give_transfer} ({@code (Z)V}) versus the container/shop buy
     * commit {@code take_or_buy_container_item} ({@code (Z)Z}) — see finding
     * G-17.
     */
    public static void menu_action(int action) {
        switch (action) {
            case 6: {
                menu_back();
                return;
            }
            case 103: {
                int sp = GameCanvas.active_scripts[GameCanvas.dialog_resume_slot][9];
                GameCanvas.active_scripts[GameCanvas.dialog_resume_slot][sp++] = 1;
                GameCanvas.active_scripts[GameCanvas.dialog_resume_slot][9] = sp;
                GameCanvas.active_scripts[GameCanvas.dialog_resume_slot][0] = 1;
                return;
            }
            case 104: {
                int sp = GameCanvas.active_scripts[GameCanvas.dialog_resume_slot][9];
                GameCanvas.active_scripts[GameCanvas.dialog_resume_slot][sp++] = 0;
                GameCanvas.active_scripts[GameCanvas.dialog_resume_slot][9] = sp;
                GameCanvas.active_scripts[GameCanvas.dialog_resume_slot][0] = 1;
                return;
            }
            case 105: {
                GameCanvas.active_scripts[GameCanvas.dialog_resume_slot][0] = 1;
                return;
            }
            case 102: {
                GameCanvas.dispatch_trigger(10, 0, 0, 0, 0, true);
                GameCanvas.load_task.configure_map_load(
                        canvas,
                        GameCanvas.dialog_resume_slot,
                        GameCanvas.dialog_resume_r,
                        GameCanvas.dialog_resume_ag,
                        true);
                new Thread(GameCanvas.load_task).start();
                return;
            }
            case 100: {
                GameCanvas.travel_resume_regs[0] = 1;
                GameCanvas.run_script_action(
                        GameCanvas.travel_resume_regs, GameCanvas.travel_resume_slot);
                GameCanvas.travel_resume_regs = null;
                GameCanvas.travel_resume_slot = -1;
                GameCanvas.dispatch_trigger(10, 0, 0, 0, 0, true);
                GameCanvas.load_task.configure_map_load(
                        canvas,
                        GameCanvas.dialog_resume_slot,
                        GameCanvas.dialog_resume_r,
                        GameCanvas.dialog_resume_ag,
                        false);
                new Thread(GameCanvas.load_task).start();
                return;
            }
            case 101: {
                if (GameCanvas.travel_resume_regs != null) {
                    GameCanvas.travel_resume_regs[0] = 0;
                    GameCanvas.travel_resume_regs = null;
                    GameCanvas.travel_resume_slot = -1;
                }
                GameCanvas.in_message_box = false;
                return;
            }
            case 11: {
                hud_overlay_active = false;
                menu_flags = 0;
                menu_selected_index = -1;
                GameCanvas.reset_key_release_state();
                return;
            }
            case 40: {
                set_menu_state(15);
                return;
            }
            case 27: {
                screen_stack.push(new Integer(current_menu_id));
                screen_stack.push(new Integer(menu_selected_index));
                set_menu_state(24);
                return;
            }
            case 21: {
                short[] rows = menus[current_menu_id];
                int subject = rows[menu_selected_index * 4 + 3] & 32767;
                info_subject_item = World.entities[subject];
                shop_row_B = menu_selected_index - 1;
                screen_stack.push(new Integer(current_menu_id));
                screen_stack.push(new Integer(menu_selected_index));
                set_menu_state(22);
                return;
            }
            case 12: {
                short[] rows = menus[current_menu_id];
                selected_item_ref = rows[menu_selected_index * 4 + 3] & 32767;
                info_subject_item = GameCanvas.inventory[inventory_category][selected_item_ref];
                screen_stack.push(new Integer(current_menu_id));
                screen_stack.push(new Integer(menu_selected_index));
                set_menu_state(20);
                return;
            }
            case 13: {
                int[] item = GameCanvas.inventory[inventory_category][selected_item_ref];
                if ((item[3] & 256) != 0) {
                    String body = localized_text(224) + "\n" + localized_text(242) + ": @x@@";
                    GameCanvas.show_quantity_box(
                            body, World.entity_display_name(item), 26, 101, 1, item[6], 0);
                    return;
                }
                GameCanvas.remove_item_slot(inventory_category, selected_item_ref, 1, false, true);
                if (current_menu_id != 19 && current_menu_id != 21) {
                    menu_back();
                    return;
                }
                build_menu_strings(current_menu_id);
                return;
            }
            case 29: {
                short saved_x = (short) (GameCanvas.player_state[0] & 0xFFFF);
                short saved_y = (short) ((GameCanvas.player_state[0] & 0xFFFF0000) >> 16);
                short target_x =
                        (short) (World.entities[GameCanvas.interaction_target_id][0] & 0xFFFF);
                short target_y =
                        (short) ((World.entities[GameCanvas.interaction_target_id][0] & 0xFFFF0000)
                                >> 16);
                GameCanvas.player_state[0] =
                        (short) target_x & 0xFFFF | (short) target_y << 16 & 0xFFFF0000;
                GameCanvas.remove_item_slot(
                        inventory_category, selected_item_ref, GameCanvas.spinner_value, false, true);
                GameCanvas.player_state[0] =
                        (short) saved_x & 0xFFFF | (short) saved_y << 16 & 0xFFFF0000;
                if (current_menu_id != 19 && current_menu_id != 21) {
                    menu_back();
                    return;
                }
                build_menu_strings(current_menu_id);
                return;
            }
            case 26: {
                GameCanvas.remove_item_slot(
                        inventory_category, selected_item_ref, GameCanvas.spinner_value, false, true);
                if (current_menu_id != 19 && current_menu_id != 21) {
                    menu_back();
                    return;
                }
                build_menu_strings(current_menu_id);
                return;
            }
            case 25: {
                GameCanvas.give_transfer(false);
                return;
            }
            case 22: {
                boolean unused = false;
                int[] item = GameCanvas.inventory[inventory_category][selected_item_ref];
                if ((World.entities[GameCanvas.interaction_target_id][3] & 32) != 0
                        && (World.entities[GameCanvas.interaction_target_id][13] & 2) == 0) {
                    String body = localized_text(249) + "\n" + localized_text(252) + ": ";
                    int value = World.entity_value(item);
                    if (value % 2 != 0) {
                        ++value;
                    }
                    value = value * 40 / 100;
                    if ((item[3] & 256) != 0) {
                        body = body + "@1@@\n" + localized_text(242) + ": @x@@";
                        GameCanvas.show_quantity_box(
                                body, World.entity_display_name(item), 23, 101, 1, item[6], value);
                    } else {
                        body = body + value;
                        GameCanvas.show_message_box(body, World.entity_display_name(item), 23, 101);
                    }
                } else if ((10176 & World.entities[GameCanvas.interaction_target_id][3]) > 0) {
                    if ((item[3] & 256) != 0) {
                        String body = localized_text(224) + "\n" + localized_text(242) + ": @x@@";
                        GameCanvas.show_quantity_box(
                                body, World.entity_display_name(item), 29, 101, 1, item[6], 0);
                    } else {
                        GameCanvas.spinner_value = 1;
                        menu_action(29);
                        return;
                    }
                } else {
                    if ((item[3] & 256) != 0) {
                        String body = localized_text(224) + "\n" + localized_text(242) + ": @x@@";
                        GameCanvas.show_quantity_box(
                                body,
                                World.entity_display_name(item),
                                25,
                                101,
                                1,
                                item[6],
                                World.entity_value(item));
                    } else {
                        if (current_menu_id != 19 && current_menu_id != 21) {
                            menu_back();
                        }
                        GameCanvas.give_transfer(false);
                        return;
                    }
                }
                if (current_menu_id == 19 || current_menu_id == 21) {
                    return;
                }
                menu_back();
                return;
            }
            case 23: {
                GameCanvas.give_transfer(true);
                return;
            }
            case 24: {
                GameCanvas.take_or_buy_container_item(true);
                return;
            }
            case 19: {
                int head = 0;
                int first_head = 0;
                int target_flags = World.entities[GameCanvas.interaction_target_id][3];
                int unused = 0;
                if ((target_flags & 32) != 0 || (target_flags & 4096) != 0) {
                    int base =
                            World.resolve_container_slot_base(GameCanvas.interaction_target_id, null)
                                    + container_tab;
                    head = (short) (GameCanvas.container_contents[base] & 0xFFFF);
                } else {
                    short lo = (short) (World.entities[GameCanvas.interaction_target_id][0] & 0xFFFF);
                    short hi =
                            (short) ((World.entities[GameCanvas.interaction_target_id][0] & 0xFFFF0000)
                                    >> 16);
                    head = World.entity_spatial_grid[hi][lo];
                    while (head >= 0 && (World.entities[head][3] & 10176) <= 0) {
                        head = (short) (World.entities[head][1] & 0xFFFF);
                    }
                }
                first_head = head;
                int row = 0;
                int shop_item = -1;
                while (head != -1) {
                    if (shop_row_B == row) {
                        shop_item = (short) (World.entities[head][2] & 0xFFFF);
                        break;
                    }
                    ++row;
                    head = (short) (World.entities[head][1] & 0xFFFF);
                    while (head >= 0 && (World.entities[head][3] & 10176) <= 0) {
                        head = (short) (World.entities[head][1] & 0xFFFF);
                    }
                }
                if ((World.entities[GameCanvas.interaction_target_id][3] & 32) != 0
                        && (World.entities[GameCanvas.interaction_target_id][13] & 2) == 0) {
                    String body = localized_text(219) + "\n" + localized_text(252) + ": ";
                    if ((World.entities[shop_item][3] & 256) != 0) {
                        body = body + "@1@@\n" + localized_text(242) + ": @x@@";
                        GameCanvas.show_quantity_box(
                                body,
                                World.entity_display_name(World.entities[shop_item]),
                                24,
                                101,
                                1,
                                World.entities[shop_item][6],
                                World.entity_value(World.entities[shop_item]));
                    } else {
                        body = body + World.entity_value(World.entities[shop_item]);
                        GameCanvas.show_message_box(
                                body, World.entity_display_name(World.entities[shop_item]), 24, 101);
                    }
                    if (current_menu_id == 19 || current_menu_id == 21) {
                        return;
                    }
                    menu_back();
                    return;
                }
                if ((10176 & World.entities[GameCanvas.interaction_target_id][3]) > 0) {
                    GameCanvas.pick_up_object(shop_item);
                    int status = build_dialogue_menu(21);
                    if (status == 0) {
                        menu_action(11);
                        return;
                    }
                    if (status == 1) {
                        World.entities[first_head][3] &= ~0x80000;
                        World.entities[first_head][3] &= ~0x100000;
                    }
                    if (current_menu_id == 19 || current_menu_id == 21) {
                        return;
                    }
                    GameCanvas.probe_interaction(
                            (short) (GameCanvas.player_state[0] & 0xFFFF),
                            (short) ((GameCanvas.player_state[0] & 0xFFFF0000) >> 16));
                    menu_back();
                    return;
                }
                if (GameCanvas.take_or_buy_container_item(false)) {
                    menu_back();
                    return;
                }
                menu_action(11);
                return;
            }
            case 14: {
                GameCanvas.use_inventory_item(inventory_category, selected_item_ref);
                if (current_menu_id != 19 && current_menu_id != 21) {
                    menu_back();
                    return;
                }
                build_menu_strings(current_menu_id);
                return;
            }
            case 15: {
                hud_overlay_active = false;
                menu_flags = 0;
                menu_selected_index = -1;
                GameCanvas.build_quickslot_name();
                GameCanvas.quickslot_assign_open = true;
                return;
            }
            case 28: {
                for (int quest = 0; quest < GameCanvas.quest_table.length; ++quest) {
                    if (GameCanvas.quest_table[quest][3] == menu_selected_index) {
                        quest_detail_row = quest;
                        break;
                    }
                }
                screen_stack.push(new Integer(current_menu_id));
                screen_stack.push(new Integer(menu_selected_index));
                set_menu_state(26);
                return;
            }
            case 9: {
                if (test_context(0)) {
                    set_context(1, 1);
                    persist_context_register();
                }
                canvas.set_state(2);
                return;
            }
            case 10: {
                set_context(0, 1);
                persist_context_register();
                canvas.set_state(2);
                return;
            }
            case 31: {
                if (save_slot_openable(2) || save_slot_openable(3)) {
                    screen_stack.push(new Integer(current_menu_id));
                    screen_stack.push(new Integer(menu_selected_index));
                    set_menu_state(1);
                    return;
                }
                menu_action(1);
                return;
            }
            case 30: {
                game_in_progress = true;
                hud_overlay_active = false;
                menu_flags = 0;
                menu_selected_index = -1;
                GameCanvas.game_state = 5;
                GameCanvas.alloc_core_arrays();
                GameCanvas.init_new_game_player();
                GameCanvas.load_game(2);
                GameCanvas.load_task.configure_map_load(
                        canvas,
                        GameCanvas.player_state[11],
                        (short) (GameCanvas.player_state[0] & 0xFFFF),
                        (short) ((GameCanvas.player_state[0] & 0xFFFF0000) >> 16),
                        false);
                new Thread(GameCanvas.load_task).start();
                return;
            }
            case 39: {
                game_in_progress = true;
                hud_overlay_active = false;
                menu_flags = 0;
                menu_selected_index = -1;
                GameCanvas.game_state = 5;
                GameCanvas.alloc_core_arrays();
                GameCanvas.init_new_game_player();
                GameCanvas.load_game(3);
                GameCanvas.load_task.configure_map_load(
                        canvas,
                        GameCanvas.player_state[11],
                        (short) (GameCanvas.player_state[0] & 0xFFFF),
                        (short) ((GameCanvas.player_state[0] & 0xFFFF0000) >> 16),
                        false);
                new Thread(GameCanvas.load_task).start();
                return;
            }
            case 1: {
                game_in_progress = true;
                hud_overlay_active = false;
                menu_flags = 0;
                menu_selected_index = -1;
                GameCanvas.reset_key_release_state();
                GameCanvas.alloc_core_arrays();
                GameCanvas.init_new_game_player();
                GameCanvas.load_task.configure_map_load(canvas, 13, 7, 3, false);
                new Thread(GameCanvas.load_task).start();
                return;
            }
            case 2: {
                canvas.set_state(4);
                instance.destroyApp(false);
                return;
            }
            case 3: {
                screen_stack.removeAllElements();
                hud_overlay_active = false;
                menu_flags = 0;
                menu_selected_index = -1;
                GameCanvas.reset_key_release_state();
                return;
            }
            case 33: {
                if ((short) (GameCanvas.player_state[12] & 0xFFFF) <= 0) {
                    menu_action(34);
                    return;
                }
                screen_stack.push(new Integer(current_menu_id));
                screen_stack.push(new Integer(menu_selected_index));
                if (GameCanvas.player_state[11] == -1) {
                    set_menu_state(16);
                    return;
                }
                set_menu_state(15);
                return;
            }
            case 4: {
                GameCanvas.save_game(2);
            }
            case 34: {
                game_in_progress = false;
                screen_stack.removeAllElements();
                World.unload_world();
                canvas.set_state(5);
                set_menu_state(0);
                stop_all_sounds();
                request_sound(1);
                hud_overlay_active = true;
                return;
            }
            case 38: {
                GameCanvas.show_message_box_localized(313, 238, 39, 6);
                return;
            }
            case 36: {
                GameCanvas.show_message_box_localized(312, 238, 30, 6);
                return;
            }
            case 37: {
                GameCanvas.show_message_box_localized(462, 247, 32, 6);
                return;
            }
            case 32: {
                GameCanvas.save_game(2);
                return;
            }
            case 7: {
                persist_context_register();
                if (test_context(0)) {
                    stop_all_sounds();
                } else if (test_context(2)) {
                    if (sound_state(0) != 0) {
                        stop_all_sounds();
                    }
                } else if (game_in_progress) {
                    if (GameCanvas.active_enemy_count > 0) {
                        if (sound_state(2) != 0) {
                            stop_all_sounds();
                            request_sound(2);
                        }
                    } else if (sound_state(GameCanvas.region_music_track) != 0) {
                        stop_all_sounds();
                        request_sound(GameCanvas.region_music_track);
                    }
                } else if (sound_state(1) != 0 && sound_state(0) != 0) {
                    stop_all_sounds();
                    request_sound(1);
                }
                menu_back();
                return;
            }
            case 8: {
                load_context_register();
                menu_back();
                return;
            }
            case 35: {
                return;
            }
            case 5: {
                if (promo_url != null) {
                    if (request_promo_url()) {
                        canvas.set_state(4);
                        return;
                    }
                    set_menu_state(0);
                    return;
                }
                set_menu_state(13);
            }
        }
    }

    /**
     * {@code HG.i:()V} — {@code select_menu_row}: activate the current row. A
     * submenu row (100/107) pushes {@code (current_menu_id,
     * menu_selected_index)} onto the screen back-stack and enters the target
     * submenu; an action row (101/105/106/109) dispatches {@code menu_action};
     * a settings-radio row (102) recomputes the radio ordinals, clears the
     * other members of the row's group, sets this row's flag, and applies the
     * context write. An out-of-range selection (and every other row type) is a
     * no-op.
     */
    public static void select_menu_row() {
        int total = menus[current_menu_id].length / 4;
        if (menu_selected_index >= 0 && menu_selected_index < total) {
            short[] rows = menus[current_menu_id];
            int base = menu_selected_index * 4;
            short field1 = rows[base + 1];
            short group = rows[base + 3];
            short kind = rows[base + 2];
            switch (kind) {
                case 100:
                case 107: {
                    screen_stack.push(new Integer(current_menu_id));
                    screen_stack.push(new Integer(menu_selected_index));
                    set_menu_state(field1);
                    return;
                }
                case 101:
                case 105:
                case 106:
                case 109: {
                    menu_action(field1);
                    return;
                }
                case 102: {
                    int radio_ordinal = -1;
                    for (int row = 0; row <= menu_selected_index; ++row) {
                        short[] rows2 = menus[current_menu_id];
                        short kind2 = rows2[(row << 2) + 2];
                        if (kind2 == 102) {
                            ++radio_ordinal;
                        }
                    }
                    int count = count_menu_rows(current_menu_id);
                    int wanted_group = group;
                    if (wanted_group >= 0) {
                        int ordinal = 0;
                        for (int row = 0; row < count; ++row) {
                            short[] rows3 = menus[current_menu_id];
                            short kind3 = rows3[(row << 2) + 2];
                            if (kind3 == 102) {
                                short other_group = rows3[(row << 2) + 3];
                                if (other_group == wanted_group) {
                                    menu_context_flags[ordinal] = 0;
                                }
                                ++ordinal;
                            }
                        }
                    }
                    menu_context_flags[radio_ordinal] = 1;
                    apply_context_choice(field1, 1);
                }
            }
        }
    }

    /**
     * {@code HG.c:(II)V} — {@code apply_context_choice}: the tail of the
     * settings-radio arm. Map the activated radio row's field-1 to its context
     * write (only when {@code value == 1}): rows 0/1/2 arm context slots
     * 0/1/2, row 8 arms slot 6, row 9 CLEARS slot 6; rows 3..7 and every other
     * argument are no-ops.
     */
    public static void apply_context_choice(int row_arg, int value) {
        switch (row_arg) {
            case 0: {
                if (value != 1) {
                    break;
                }
                set_context(0, 1);
                return;
            }
            case 1: {
                if (value != 1) {
                    break;
                }
                set_context(1, 1);
                return;
            }
            case 2: {
                if (value != 1) {
                    break;
                }
                set_context(2, 1);
                return;
            }
            case 8: {
                if (value != 1) {
                    break;
                }
                set_context(6, 1);
                return;
            }
            case 9: {
                if (value != 1) {
                    break;
                }
                set_context(6, 0);
            }
        }
    }

    /**
     * {@code HG.n:()V} — {@code menu_back}: pop the screen back-stack (saved
     * selection, then saved menu id), re-enter the saved menu, and restore the
     * saved selection when that row is still selectable. Empty stack: no-op.
     */
    public static void menu_back() {
        if (!screen_stack.empty()) {
            int saved_row = ((Integer) screen_stack.pop()).intValue();
            int saved_menu = ((Integer) screen_stack.pop()).intValue();
            menu_selected_index = saved_row;
            set_menu_state(saved_menu);
            if (menus[current_menu_id][saved_row * 4 + 2] > 99
                    && menus[current_menu_id][saved_row * 4 + 2] < 200) {
                menu_selected_index = saved_row;
            }
        }
    }

    /**
     * {@code HG.o:()V} — {@code navigate_up}: step the selection to the
     * previous selectable row (type 100..199), recursing past decorative rows
     * and wrapping above the first selectable row to the last one. On a
     * scroll-area row (103/104/108) it instead raises the scroll baseline
     * toward {@code menu_layout_y} (by the font-2 glyph height) before
     * stepping, consuming {@code paint_can_scroll_up}; on a plain row it jumps
     * to {@code paint_scroll_marker_row} when the paint recorded one below the
     * selection. Does NOT reset the font offsets.
     */
    public static void navigate_up() {
        boolean has_selectable = count_selectable_rows(current_menu_id) > 0;
        int previous = menu_selected_index;
        if (has_selectable) {
            short[] rows = menus[current_menu_id];
            short kind = rows[menu_selected_index * 4 + 2];
            boolean unused = false;
            if (kind == 103 || kind == 104 || kind == 108) {
                if (menu_scroll_baseline < menu_layout_y) {
                    menu_scroll_baseline += (byte) (GameCanvas.font_metrics[2] >> 16 & 0xFF);
                } else {
                    --menu_selected_index;
                }
                if (paint_can_scroll_up && previous == menu_selected_index) {
                    --menu_selected_index;
                }
            } else if (paint_scroll_marker_row >= 0 && paint_scroll_marker_row < menu_selected_index) {
                menu_selected_index = paint_scroll_marker_row;
            } else {
                --menu_selected_index;
            }
            int first = default_menu_index(current_menu_id);
            int last = last_selectable_row(current_menu_id);
            if (menu_selected_index < first) {
                menu_selected_index = last;
            }
            if ((kind = rows[menu_selected_index * 4 + 2]) <= 99 || kind >= 200) {
                navigate_up();
            }
        }
    }

    /**
     * {@code HG.e:()V} — {@code navigate_down}: advance the selection to the
     * next selectable row (type 100..199), recursing past decorative rows and
     * wrapping to row 0 (resetting the scroll baseline). On a scroll-area row
     * (103/104/108) it instead lowers the scroll baseline while content
     * remains below, then — when {@code paint_can_scroll_down} — jumps to
     * {@code paint_first_hidden_row} (or steps once) and returns WITHOUT
     * resetting the font offsets; every other path ends in
     * {@code reset_font_offsets}.
     */
    public static void navigate_down() {
        boolean has_selectable = count_selectable_rows(current_menu_id) > 0;
        if (has_selectable) {
            short[] rows = menus[current_menu_id];
            short kind = rows[menu_selected_index * 4 + 2];
            int total = rows.length / 4;
            if (kind == 103 || kind == 104 || kind == 108) {
                int limit = menu_total_height - menu_layout_y - menu_layout_h;
                if (-menu_scroll_baseline < limit) {
                    menu_scroll_baseline -= (byte) (GameCanvas.font_metrics[2] >> 16 & 0xFF);
                }
                if (paint_can_scroll_down) {
                    if (paint_first_hidden_row >= 0) {
                        menu_selected_index = paint_first_hidden_row;
                        return;
                    }
                    ++menu_selected_index;
                }
                return;
            }
            ++menu_selected_index;
            if (menu_selected_index >= total) {
                menu_selected_index = 0;
                menu_scroll_baseline = menu_layout_y;
            }
            if ((kind = rows[menu_selected_index * 4 + 2]) <= 99 || kind >= 200) {
                navigate_down();
            }
        }
        reset_font_offsets();
    }

    /**
     * {@code HG.a:([SISS)V} — {@code set_menu_entry}: patch the two continue/load
     * save rows at {@code offset} from the two save timestamps — both present:
     * the NEWER slot's row (label 373 with {@code slot3_action} for slot 3,
     * 374/{@code slot2_action} for slot 2) first, the other second; one present:
     * that row then a type-4 filler; none: two fillers.
     */
    public static void set_menu_entry(short[] rows, int offset, short slot2_action, short slot3_action) {
        if (GameCanvas.save_time_slot3 >= 0 && GameCanvas.save_time_slot2 >= 0) {
            if (GameCanvas.save_time_slot3 > GameCanvas.save_time_slot2) {
                rows[offset + 0] = 373;
                rows[offset + 1] = slot3_action;
            } else {
                rows[offset + 0] = 374;
                rows[offset + 1] = slot2_action;
            }
            rows[offset + 2] = 101;
            rows[offset + 3] = -1;
            int second = offset + 4;
            if (GameCanvas.save_time_slot3 > GameCanvas.save_time_slot2) {
                rows[second + 0] = 374;
                rows[second + 1] = slot2_action;
            } else {
                rows[second + 0] = 373;
                rows[second + 1] = slot3_action;
            }
            rows[second + 2] = 101;
            rows[second + 3] = -1;
            return;
        }
        if (GameCanvas.save_time_slot2 >= 0) {
            rows[offset + 0] = 374;
            rows[offset + 1] = slot2_action;
            rows[offset + 2] = 101;
        } else if (GameCanvas.save_time_slot3 >= 0) {
            rows[offset + 0] = 373;
            rows[offset + 1] = slot3_action;
            rows[offset + 2] = 101;
        } else {
            rows[offset + 0] = -1;
            rows[offset + 1] = -1;
            rows[offset + 2] = 4;
        }
        rows[offset + 3] = -1;
        int second = offset + 4;
        rows[second + 0] = -1;
        rows[second + 1] = -1;
        rows[second + 2] = 4;
        rows[second + 3] = -1;
    }

    /**
     * {@code HG.a:(I)V} — {@code build_ingame_menu} (jadx m18a): the menu-14
     * content — the save-game row (247/37) gated on a live in-map player, then
     * the continue/load pair at 16..23 with the in-game actions 36/38.
     */
    public static void build_ingame_menu(int menu_id) {
        short[] rows = menus[menu_id];
        if (GameCanvas.player_state[11] == -1 || (short) (GameCanvas.player_state[12] & 0xFFFF) <= 0) {
            rows[12] = -1;
            rows[13] = -1;
            rows[14] = 4;
            rows[15] = -1;
        } else {
            rows[12] = 247;
            rows[13] = 37;
            rows[14] = 101;
            rows[15] = -1;
        }
        set_menu_entry(rows, 16, (short) 36, (short) 38);
        menus[menu_id] = rows;
    }

    /**
     * {@code HG.b:(I)V} — {@code build_save_slot_menu} (jadx m19b): the menu-1
     * (boot main menu) content — the continue/load pair at 4..11 with the boot
     * actions 30/39.
     */
    public static void build_save_slot_menu(int menu_id) {
        set_menu_entry(menus[menu_id], 4, (short) 30, (short) 39);
    }

    /**
     * {@code HG.p:(I)V} — the inventory-item info menu (20) content builder
     * (behavioral name). NOT YET RECOVERED.
     */
    public static void build_item_info_menu(int menu_id) {
        short[] rows = menus[menu_id];
        info_title = World.entity_display_name(info_subject_item);
        screen_tabs_visible = false;
        rows[4] = 217;
        rows[5] = 14;
        rows[6] = 109;
        rows[7] = 40;
        if ((inventory_category == 0 && selected_item_ref == GameCanvas.player_state[42])
                || (inventory_category == 1 && selected_item_ref == GameCanvas.player_state[41])
                || (inventory_category == 3
                        && (selected_item_ref == (short) (GameCanvas.player_state[43] & 0xFFFF)
                                || selected_item_ref
                                        == (short) ((GameCanvas.player_state[43] & 0xFFFF0000) >> 16)
                                || selected_item_ref == GameCanvas.player_state[44]))
                || (inventory_category == 4 && selected_item_ref == GameCanvas.player_state[45])) {
            rows[4] = 222;
        } else if (inventory_category != 2 && inventory_category != 5) {
            rows[4] = 217;
        } else if (inventory_category == 2 || inventory_category == 5) {
            if (inventory_category == 5 || GameCanvas.def_r[info_subject_item[4]][3] == 0) {
                rows[4] = -1;
                rows[5] = -1;
                rows[6] = 4;
                rows[7] = -1;
            } else {
                rows[4] = 251;
            }
        }
        if (inventory_category == 5 || inventory_category == 4 || GameCanvas.player_state[11] == 0) {
            rows[12] = -1;
            rows[13] = -1;
            rows[14] = 4;
            rows[15] = -1;
        } else if ((menu_flags & 1) != 0) {
            if ((World.entities[GameCanvas.interaction_target_id][3] & 0x20) == 0
                    || (World.entities[GameCanvas.interaction_target_id][13] & 2) != 0) {
                rows[12] = 223;
            } else {
                rows[12] = 248;
            }
            rows[13] = 22;
            rows[14] = 109;
            rows[15] = 44;
        } else {
            rows[12] = 226;
            rows[13] = 13;
            rows[14] = 109;
            rows[15] = 44;
        }
        if (inventory_category == 1
                || inventory_category == 5
                || (menu_flags & 1) != 0
                || (inventory_category == 2 && GameCanvas.def_r[info_subject_item[4]][3] == 0)) {
            rows[16] = -1;
            rows[17] = -1;
            rows[18] = 4;
            rows[19] = -1;
            return;
        }
        rows[16] = 246;
        rows[17] = 15;
        rows[18] = 109;
        rows[19] = 47;
    }

    /**
     * {@code HG.n:(I)V} — the world-entity info menu (22) content builder
     * (behavioral name). NOT YET RECOVERED.
     */
    public static void build_entity_info_menu(int menu_id) {
        short[] rows = menus[menu_id];
        info_title = World.entity_display_name(info_subject_item);
        screen_tabs_visible = false;
        if ((World.entities[GameCanvas.interaction_target_id][3] & 0x20) == 0
                || (World.entities[GameCanvas.interaction_target_id][13] & 2) != 0) {
            rows[4] = 250;
            rows[7] = 43;
        } else {
            rows[4] = 218;
            rows[7] = 45;
        }
    }

    /**
     * {@code HG.o:(I)V} — the quest-detail menu (26) content builder
     * (behavioral name). NOT YET RECOVERED.
     */
    public static void build_quest_detail_menu(int menu_id) {
        info_title = localized_text(GameCanvas.quest_table[quest_detail_row][1]);
        screen_tabs_visible = false;
    }

    /**
     * {@code HG.b:()V} — {@code build_inventory_menu} (jadx {@code b}): the menu
     * id-19 (inventory / character) CONTENT builder. Rebuild {@code menus[19]}'s
     * item rows in place from the ONE inventory owner
     * ({@code GameCanvas.inventory} = {@code c.a:[[[I}) for the current
     * {@code inventory_category} ({@code HG.a:I}). Each occupied slot
     * ({@code iArr[i6][4] != -1}) becomes a type-105 item row
     * {@code [def[0], 12, 105, ref]}: the item's def-row field-0 (its packed
     * localized-text id) from the category's DEFINITION table ({@code iArr2},
     * selected by the switch), sprite 12, type 105, and the slot index
     * {@code ref} — OR-ed with {@code 0x8000} in categories 0/1 when the player
     * fails the slot's requirement ({@code GameCanvas.item_requirement_met},
     * {@code c.a:([I)Z}). Each empty slot becomes a blank type-4 row
     * {@code [-1, -1, 4, -1]}. Side effects: the screen title
     * ({@code info_title = localized_text(232 + category)}), the tab strip
     * ({@code screen_tabs_visible = true}), and the header sprite
     * ({@code GameCanvas.screen_header_sprite = 126}, {@code c.am}); category 2
     * first reconciles its stacks ({@code GameCanvas.reconcile_category2_stacks},
     * {@code c.t()}) before reading {@code def_r}. Also seeds the default
     * selection ({@code menu_selected_index}, {@code HG.j}). Reached only from
     * {@code menu_layout} case 19 (which returns keep-selection = true).
     */
    public static void build_inventory_menu() {
        menu_flags |= 2;
        short[] sArr = menus[19];
        int[][] iArr = GameCanvas.inventory[inventory_category];
        int[][] iArr2 = (int[][]) null;
        info_title = localized_text(232 + inventory_category);
        screen_tabs_visible = true;
        GameCanvas.screen_header_sprite = 126;
        switch (inventory_category) {
            case 0:
                iArr2 = GameCanvas.def_e;
                break;
            case 1:
                iArr2 = GameCanvas.def_p;
                break;
            case 2:
                GameCanvas.reconcile_category2_stacks();
                iArr2 = GameCanvas.def_r;
                break;
            case 3:
                iArr2 = GameCanvas.def_h;
                break;
            case 4:
                iArr2 = GameCanvas.def_u;
                break;
            case 5:
                iArr2 = GameCanvas.def_c;
                break;
        }
        int i3 = 4;
        int i4 = 0;
        int i5 = 0;
        int i6 = 0;
        while (i6 < iArr.length) {
            if (iArr[i6][4] != -1) {
                short i7 = (short) i6;
                if (inventory_category == 0 || inventory_category == 1) {
                    if (!GameCanvas.item_requirement_met(iArr[i6])) {
                        i7 = (short) (i7 | 32768);
                    }
                }
                sArr[i3 + 0] = (short) iArr2[iArr[i6][4]][0];
                sArr[i3 + 1] = 12;
                sArr[i3 + 2] = 105;
                sArr[i3 + 3] = i7;
                i4 = i6 + 1;
                if (menu_selected_index == -1) {
                    menu_selected_index = i6 + 1;
                }
            } else {
                sArr[i3 + 0] = -1;
                sArr[i3 + 1] = -1;
                sArr[i3 + 2] = 4;
                sArr[i3 + 3] = -1;
                if (menu_selected_index == i6 + 1) {
                    menu_selected_index = -1;
                }
            }
            i3 += 4;
            i6++;
        }
        i3 += 4;
        if ((menu_flags & 1) != 0) {
            sArr[i3 + 1] = 11;
        } else {
            sArr[i3 + 1] = 6;
        }
        menus[19] = sArr;
        if (menu_selected_index == -1) {
            menu_selected_index = i4;
        }
    }

    /** {@code HG.b:(I)Ljava/lang/String;} — {@code format_signed_delta}: " (+N)" / " (N)". */
    public static String format_signed_delta(int delta) {
        if (delta < 0) {
            return " (" + delta + ")";
        }
        return " (+" + delta + ")";
    }

    /**
     * {@code HG.a:(Ljava/lang/String;Ljava/lang/String;Z)V} —
     * {@code append_info_lines}: append one label/value line pair to the
     * item-detail columns; a multi-line label spreads with the value on the last
     * row (plus one blank-label carry row when the combined wrap is taller), and
     * {@code highlight} moves the value cursor to the new row.
     */
    public static void append_info_lines(String label, String value, boolean highlight) {
        int width = menu_layout_w - 16;
        javax.microedition.lcdui.Font font = GameCanvas.fonts[2];
        String[] combined =
                value.length() > 0
                        ? word_wrap(label + " " + value, font, width, 0)
                        : word_wrap(label, font, width, 0);
        int length = combined.length;
        if (combined.length > 1) {
            String[] label_lines = word_wrap(label, font, width, 0);
            for (int i = 0; i < label_lines.length; i++) {
                info_lines.addElement(label_lines[i]);
                if (i < length - 1) {
                    info_values.addElement("");
                } else {
                    info_values.addElement(value);
                }
            }
            if (length > label_lines.length) {
                info_lines.addElement("");
                info_values.addElement(value);
            }
        } else {
            info_lines.addElement(label);
            info_values.addElement(value);
        }
        if (highlight) {
            info_value_cursor = info_values.size() - 1;
        }
    }

    /**
     * {@code HG.i:(I)V} — {@code build_stats_page} (menu 23): rebuild the info
     * line/value columns for the current stats page — 0: gold/XP/next-level (or
     * max-level)/learning points; 1: HP/MP current/max with base-delta suffixes
     * and the two split stats; 2: the four skill pairs with the equipped weapon's
     * class routing {@code w[51]} into its skill, and the crit split; 3: the
     * kills header and two counters.
     */
    public static void build_stats_page(int menu_id) {
        info_value_cursor = -1;
        screen_tabs_visible = true;
        info_lines.removeAllElements();
        info_values.removeAllElements();
        info_title = localized_text(51 + stats_page);
        GameCanvas.screen_header_sprite = 126;
        switch (stats_page) {
            case 0: {
                append_info_lines(
                        localized_text(58),
                        new StringBuffer().append("").append(GameCanvas.player_state[18]).toString(),
                        false);
                append_info_lines(
                        localized_text(51),
                        new StringBuffer().append("").append(GameCanvas.player_state[17]).toString(),
                        false);
                int threshold = GameCanvas.level_xp_threshold(GameCanvas.player_state[18]);
                if (threshold >= 0) {
                    append_info_lines(
                            localized_text(66),
                            new StringBuffer().append("").append(threshold).toString(),
                            false);
                } else {
                    append_info_lines(localized_text(63), "", false);
                }
                append_info_lines(
                        localized_text(57),
                        new StringBuffer().append("").append(GameCanvas.player_state[19]).toString(),
                        false);
                break;
            }
            case 1: {
                append_info_lines(
                        localized_text(55),
                        new StringBuffer()
                                .append((int) (short) (GameCanvas.player_state[12] & 0xFFFF))
                                .append("/")
                                .append((int) (short) ((GameCanvas.player_state[12] & 0xFFFF0000) >> 16))
                                .append(format_signed_delta(
                                        (short) ((GameCanvas.player_state[12] & 0xFFFF0000) >> 16)
                                                - (short) (GameCanvas.player_state[54] & 0xFFFF)))
                                .toString(),
                        false);
                append_info_lines(
                        localized_text(61),
                        new StringBuffer()
                                .append((int) (short) (GameCanvas.player_state[13] & 0xFFFF))
                                .append("/")
                                .append((int) (short) ((GameCanvas.player_state[13] & 0xFFFF0000) >> 16))
                                .append(format_signed_delta(
                                        (short) ((GameCanvas.player_state[13] & 0xFFFF0000) >> 16)
                                                - (short) ((GameCanvas.player_state[54] & 0xFFFF0000) >> 16)))
                                .toString(),
                        false);
                append_info_lines(
                        localized_text(33),
                        new StringBuffer()
                                .append("")
                                .append((int) (short) (GameCanvas.player_state[14] & 0xFFFF))
                                .append(format_signed_delta(
                                        (short) (GameCanvas.player_state[14] & 0xFFFF)
                                                - (short) ((GameCanvas.player_state[14] & 0xFFFF0000) >> 16)))
                                .toString(),
                        false);
                append_info_lines(
                        localized_text(34),
                        new StringBuffer()
                                .append("")
                                .append((int) (short) (GameCanvas.player_state[15] & 0xFFFF))
                                .append(format_signed_delta(
                                        (short) (GameCanvas.player_state[15] & 0xFFFF)
                                                - (short) ((GameCanvas.player_state[15] & 0xFFFF0000) >> 16)))
                                .toString(),
                        false);
                break;
            }
            case 2: {
                int melee =
                        (short) (GameCanvas.player_state[20] & 0xFFFF)
                                - (short) ((GameCanvas.player_state[20] & 0xFFFF0000) >> 16);
                int ranged =
                        (short) (GameCanvas.player_state[21] & 0xFFFF)
                                - (short) ((GameCanvas.player_state[21] & 0xFFFF0000) >> 16);
                int sneak =
                        (short) (GameCanvas.player_state[22] & 0xFFFF)
                                - (short) ((GameCanvas.player_state[22] & 0xFFFF0000) >> 16);
                int lockpick =
                        (short) (GameCanvas.player_state[23] & 0xFFFF)
                                - (short) ((GameCanvas.player_state[23] & 0xFFFF0000) >> 16);
                switch (GameCanvas.weapon_class(GameCanvas.equipped_weapon())) {
                    case 0: {
                        melee += GameCanvas.player_state[51];
                        break;
                    }
                    case 1: {
                        ranged += GameCanvas.player_state[51];
                        break;
                    }
                    case 2: {
                        sneak += GameCanvas.player_state[51];
                        break;
                    }
                    case 3: {
                        lockpick += GameCanvas.player_state[51];
                        break;
                    }
                }
                append_info_lines(
                        localized_text(67),
                        new StringBuffer()
                                .append("")
                                .append((int) (short) (GameCanvas.player_state[20] & 0xFFFF))
                                .append(format_signed_delta(melee))
                                .toString(),
                        false);
                append_info_lines(
                        localized_text(72),
                        new StringBuffer()
                                .append("")
                                .append((int) (short) (GameCanvas.player_state[21] & 0xFFFF))
                                .append(format_signed_delta(ranged))
                                .toString(),
                        false);
                append_info_lines(
                        localized_text(43),
                        new StringBuffer()
                                .append("")
                                .append((int) (short) (GameCanvas.player_state[22] & 0xFFFF))
                                .append(format_signed_delta(sneak))
                                .toString(),
                        false);
                append_info_lines(
                        localized_text(44),
                        new StringBuffer()
                                .append("")
                                .append((int) (short) (GameCanvas.player_state[23] & 0xFFFF))
                                .append(format_signed_delta(lockpick))
                                .toString(),
                        false);
                append_info_lines(
                        localized_text(46),
                        new StringBuffer()
                                .append("")
                                .append((int) (short) (GameCanvas.player_state[25] & 0xFFFF))
                                .append(format_signed_delta(
                                        (short) (GameCanvas.player_state[25] & 0xFFFF)
                                                - (short) ((GameCanvas.player_state[25] & 0xFFFF0000) >> 16)))
                                .toString(),
                        false);
                break;
            }
            case 3: {
                append_info_lines(localized_text(68), "", false);
                append_info_lines(
                        new StringBuffer().append("  ").append(localized_text(47)).toString(),
                        new StringBuffer().append("").append(GameCanvas.player_state[27]).toString(),
                        false);
                append_info_lines(
                        new StringBuffer().append("  ").append(localized_text(70)).toString(),
                        new StringBuffer().append("").append(GameCanvas.player_state[28]).toString(),
                        false);
                break;
            }
        }
    }

    /**
     * {@code HG.k:(I)V} — {@code build_quest_menu} (menu 25): title from the quest
     * tab, header sprite 126, tabs visible; clear every quest's col-3 row cursor,
     * (re)size the row table to the tab's quest count plus the three frame rows,
     * then the type-6 header, the tab's main quests (col-0 high 1) then side
     * quests (high 0) as type-109 rows stamping their 1-based list position back
     * into col 3, and the two trailing 136 rows.
     */
    public static void build_quest_menu(int menu_id) {
        short[] rows = menus[menu_id];
        info_title = localized_text(244 + (quest_tab - 1));
        GameCanvas.screen_header_sprite = 126;
        screen_tabs_visible = true;
        int count = 3;
        for (int i = 0; i < GameCanvas.quest_table.length; ++i) {
            GameCanvas.quest_table[i][3] = -1;
            if ((short) (GameCanvas.quest_table[i][0] & 0xFFFF) == quest_tab) {
                ++count;
            }
        }
        if (rows.length != count * 4) {
            rows = new short[count * 4];
        }
        rows[0] = -1;
        rows[1] = -1;
        rows[2] = 6;
        rows[3] = 1;
        int at = 0 + 4;
        int position = 1;
        for (int i = 0; i < GameCanvas.quest_table.length; ++i) {
            if ((short) (GameCanvas.quest_table[i][0] & 0xFFFF) == quest_tab
                    && (short) ((GameCanvas.quest_table[i][0] & 0xFFFF0000) >> 16) == 1) {
                rows[at + 0] = (short) GameCanvas.quest_table[i][1];
                rows[at + 1] = 28;
                rows[at + 2] = 109;
                rows[at + 3] = 37;
                at += 4;
                GameCanvas.quest_table[i][3] = position;
                ++position;
            }
        }
        for (int i = 0; i < GameCanvas.quest_table.length; ++i) {
            if ((short) (GameCanvas.quest_table[i][0] & 0xFFFF) == quest_tab
                    && (short) ((GameCanvas.quest_table[i][0] & 0xFFFF0000) >> 16) == 0) {
                rows[at + 0] = (short) GameCanvas.quest_table[i][1];
                rows[at + 1] = 28;
                rows[at + 2] = 109;
                rows[at + 3] = 37;
                at += 4;
                GameCanvas.quest_table[i][3] = position;
                ++position;
            }
        }
        rows[at + 0] = 136;
        rows[at + 1] = 11;
        rows[at + 2] = 3;
        rows[at + 3] = 1;
        int tail = at + 4;
        rows[tail + 0] = 136;
        rows[tail + 1] = 6;
        rows[tail + 2] = 2;
        rows[tail + 3] = 0;
        menus[menu_id] = rows;
    }

    /** {@code HG.a:([I[I)V} — {@code build_item_compare_lines}. */
    public static void build_item_compare_lines(int[] item, int[] def) {
        boolean requirement_met = true;
        if ((item[3] & 64) != 0 || (item[3] & 128) != 0) {
            requirement_met = GameCanvas.item_requirement_met(item);
            if (!requirement_met) {
                append_info_lines("\n" + localized_text(292), "", false);
                append_info_lines(
                        localized_text(64 + (short) (def[10] & 0xFFFF)),
                        "" + (short) ((def[10] & 0xFFFF0000) >> 16),
                        true);
            }
        }
        int modifier_count = 0;
        for (int i = 0; i < item_compare_scratch.length; ++i) {
            item_compare_scratch[i] = -1;
        }
        for (int i = 0; i < 2; ++i) {
            if (item[6 + i] != -1) {
                item_compare_scratch[i] =
                        (short) GameCanvas.def_g[(short) ((item[6 + i] & 0xFFFF0000) >> 16)][3]
                                        & 0xFFFF
                                | (short) (item[6 + i] & 0xFFFF) << 16 & 0xFFFF0000;
                ++modifier_count;
            }
        }
        for (int i = 0; i < 5; ++i) {
            if (def[5 + i] != -1) {
                item_compare_scratch[2 + i] = def[5 + i];
                ++modifier_count;
            }
        }
        if (modifier_count != 0) {
            append_info_lines("\n" + localized_text(60), "", false);
            for (int i = 0; i < item_compare_scratch.length; ++i) {
                if (item_compare_scratch[i] != -1) {
                    short stat = (short) (item_compare_scratch[i] & 0xFFFF);
                    short magnitude =
                            (short) ((item_compare_scratch[i] & 0xFFFF0000) >> 16);
                    if (magnitude < 0) {
                        append_info_lines(localized_text(29 + stat), "" + magnitude, false);
                    } else {
                        append_info_lines(localized_text(29 + stat), "+" + magnitude, false);
                    }
                }
            }
        }
        if ((item[3] & 64) != 0) {
            GameCanvas.apply_equip_effect(0, GameCanvas.player_state[42], false);
            GameCanvas.apply_item_stat_effect(item, true);
            int item_class = GameCanvas.weapon_class(item);
            int item_offense = GameCanvas.offense_by_type(item_class, GameCanvas.player_state);
            int item_max =
                    GameCanvas.damage_max(
                            (short) (GameCanvas.player_state[14] & 0xFFFF),
                            GameCanvas.offense_by_type(item_class, GameCanvas.player_state),
                            GameCanvas.weapon_damage(item));
            int item_min =
                    GameCanvas.damage_min(
                            (short) (GameCanvas.player_state[14] & 0xFFFF),
                            GameCanvas.offense_by_type(item_class, GameCanvas.player_state),
                            GameCanvas.weapon_damage(item));
            int item_speed = GameCanvas.weapon_speed(item);
            int item_hit =
                    GameCanvas.hit_chance(
                            item_offense, (short) (GameCanvas.player_state[15] & 0xFFFF));
            int item_crit =
                    GameCanvas.crit_chance(
                            GameCanvas.weapon_crit_bonus(item)
                                    + (short) (GameCanvas.player_state[26] & 0xFFFF),
                            (short) (GameCanvas.player_state[14] & 0xFFFF),
                            (short) (GameCanvas.player_state[15] & 0xFFFF),
                            item_offense);
            int item_range = GameCanvas.weapon_range(item) * 10 / 4096;
            GameCanvas.apply_item_stat_effect(item, false);
            GameCanvas.apply_equip_effect(0, GameCanvas.player_state[42], true);

            int equipped_class = GameCanvas.weapon_class(GameCanvas.equipped_weapon());
            int equipped_offense =
                    GameCanvas.offense_by_type(equipped_class, GameCanvas.player_state);
            int equipped_max =
                    GameCanvas.damage_max(
                            (short) (GameCanvas.player_state[14] & 0xFFFF),
                            GameCanvas.offense_by_type(item_class, GameCanvas.player_state),
                            GameCanvas.weapon_damage(GameCanvas.equipped_weapon()));
            int equipped_min =
                    GameCanvas.damage_min(
                            (short) (GameCanvas.player_state[14] & 0xFFFF),
                            GameCanvas.offense_by_type(item_class, GameCanvas.player_state),
                            GameCanvas.weapon_damage(GameCanvas.equipped_weapon()));
            int equipped_speed = GameCanvas.weapon_speed(GameCanvas.equipped_weapon());
            int equipped_hit =
                    GameCanvas.hit_chance(
                            equipped_offense,
                            (short) (GameCanvas.player_state[15] & 0xFFFF));
            int equipped_crit =
                    GameCanvas.crit_chance(
                            GameCanvas.weapon_crit_bonus(GameCanvas.equipped_weapon())
                                    + (short) (GameCanvas.player_state[26] & 0xFFFF),
                            (short) (GameCanvas.player_state[14] & 0xFFFF),
                            (short) (GameCanvas.player_state[15] & 0xFFFF),
                            equipped_offense);
            int equipped_range = GameCanvas.weapon_range(GameCanvas.equipped_weapon()) * 10 / 4096;

            append_info_lines(
                    "\n" + localized_text(290),
                    "" + item_max + format_signed_delta(item_max - equipped_max),
                    false);
            append_info_lines(
                    localized_text(291),
                    "" + item_min + format_signed_delta(item_min - equipped_min),
                    false);
            append_info_lines(
                    localized_text(289),
                    "" + item_hit + format_signed_delta(item_hit - equipped_hit),
                    false);
            append_info_lines(
                    localized_text(287),
                    "" + item_speed + format_signed_delta(item_speed - equipped_speed),
                    false);
            append_info_lines(
                    localized_text(69),
                    "" + item_range + format_signed_delta(item_range - equipped_range),
                    false);
            append_info_lines(
                    localized_text(288),
                    "" + item_crit + format_signed_delta(item_crit - equipped_crit),
                    false);
            if (requirement_met) {
                append_info_lines(
                        "\n" + localized_text(64 + (short) (def[10] & 0xFFFF)),
                        "" + (short) ((def[10] & 0xFFFF0000) >> 16),
                        false);
            }
        }
        if ((item[3] & 128) != 0) {
            GameCanvas.apply_equip_effect(1, GameCanvas.player_state[41], false);
            GameCanvas.apply_item_stat_effect(item, true);
            int item_armor = GameCanvas.player_state[27];
            int item_protection = GameCanvas.player_state[28];
            GameCanvas.apply_item_stat_effect(item, false);
            GameCanvas.apply_equip_effect(1, GameCanvas.player_state[41], true);
            int equipped_armor = GameCanvas.player_state[27];
            int equipped_protection = GameCanvas.player_state[28];
            append_info_lines("\n" + localized_text(68), "", false);
            append_info_lines(
                    localized_text(47),
                    "" + item_armor + format_signed_delta(item_armor - equipped_armor),
                    false);
            append_info_lines(
                    localized_text(70),
                    "" + item_protection
                            + format_signed_delta(item_protection - equipped_protection),
                    false);
            if (requirement_met) {
                append_info_lines(
                        "\n" + localized_text(64 + (short) (def[10] & 0xFFFF)),
                        "" + (short) ((def[10] & 0xFFFF0000) >> 16),
                        false);
            }
        }
    }

    /** {@code HG.f:(I)V} — {@code build_item_detail_page}. */
    public static void build_item_detail_page(int menu_id) {
        info_lines.removeAllElements();
        info_values.removeAllElements();
        info_title = World.entity_display_name(info_subject_item);
        info_value_cursor = -1;
        screen_tabs_visible = false;
        int[] def = GameCanvas.entity_descriptor(info_subject_item);
        if ((info_subject_item[3] & 64) != 0) {
            append_info_lines(localized_text(def[15] + 73), "", false);
            append_info_lines(localized_text(252), "" + World.entity_value(info_subject_item), false);
            build_item_compare_lines(info_subject_item, def);
            return;
        }
        if ((info_subject_item[3] & 128) != 0) {
            append_info_lines(localized_text(252), "" + World.entity_value(info_subject_item), false);
            build_item_compare_lines(info_subject_item, def);
            return;
        }
        if ((info_subject_item[3] & 8192) != 0) {
            append_info_lines(localized_text(77 + def[10]), "", false);
            append_info_lines(localized_text(252), "" + World.entity_value(info_subject_item), false);
            build_item_compare_lines(info_subject_item, def);
        } else if ((info_subject_item[3] & 256) != 0) {
            append_info_lines(localized_text(def[0] + 1), "", false);
            if (def[3] != 0) {
                if (def[3] > 0) {
                    append_info_lines(localized_text(29 + def[6]), "+" + def[3], false);
                } else {
                    append_info_lines(localized_text(29 + def[6]), "" + def[3], false);
                }
            }
            append_info_lines(localized_text(252), "" + World.entity_value(info_subject_item), false);
            return;
        } else if ((info_subject_item[3] & 1024) != 0) {
            append_info_lines(localized_text(def[10]), "", false);
        } else if ((info_subject_item[3] & 512) != 0) {
            append_info_lines(localized_text(def[3]), "", false);
        }
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;IZ)I} —
     * {@code paint_menu_item}: one 100/101 label row at running-y {@code y}.
     * A selected row gets the highlight bar, its scroll region, the label, and
     * the scroll nudge; an unselected VISIBLE row gets its region and label; a
     * null graphics or label just measures the height.
     */
    public static int paint_menu_item(
            javax.microedition.lcdui.Graphics graphics, String label, int y, boolean selected) {
        byte line = (byte) (GameCanvas.font_metrics[2] >> 16 & 0xFF);
        int height = line + 5;
        if (graphics != null && label != null) {
            graphics.setFont(GameCanvas.fonts[2]);
            if (selected) {
                graphics.setColor(GameCanvas.color_palette[10]);
                graphics.fillRect(menu_layout_x, y, menu_layout_w, line + 2);
                graphics.setColor(GameCanvas.color_palette[5]);
                GameCanvas.set_scroll_region_bounds(1, menu_layout_x, y, menu_layout_w, line, 284);
                GameCanvas.draw_text_line(label, 1, 2, graphics);
                scroll_to_selected(y, height, menu_selected_index);
            } else if (y > -height && y <= GameCanvas.screen_height) {
                graphics.setColor(GameCanvas.color_palette[5]);
                GameCanvas.set_scroll_region_bounds(0, menu_layout_x, y, menu_layout_w, line, 284);
                GameCanvas.draw_text_line(label, 0, 2, graphics);
            }
        }
        return height;
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;ZII)I} —
     * {@code paint_item_row}: one type-105 inventory/character item row at
     * running-y {@code y} for the packed item reference {@code item} (bit
     * 0x8000 dims a not-yet-usable item). The name and icon resolve from the
     * inventory (menu 19) or the master entity list (menu 21); the equipped
     * weapon/off-hand/ammo/spell slots light the highlight colors; a stack
     * (category 2, count &gt; 1) prefixes {@code "<n>x "}. A null graphics or
     * label just measures.
     */
    public static int paint_item_row(
            javax.microedition.lcdui.Graphics graphics,
            String label,
            boolean selected,
            int y,
            int item) {
        byte line = (byte) (GameCanvas.font_metrics[1] >> 16 & 0xFF);
        int height = line + 5;
        if (graphics != null && label != null) {
            boolean dimmed = (item & 0x8000) != 0;
            item &= 32767;
            int unselected_fill = GameCanvas.color_palette[9];
            int selected_fill = GameCanvas.color_palette[10];
            int icon_frame = 0;
            int icon_w = GameCanvas.sprite_meta[1650] / GameCanvas.sprite_meta[1655];
            int icon_h = GameCanvas.sprite_meta[1651] / GameCanvas.sprite_meta[1656];
            if (current_menu_id == 19) {
                label = World.entity_display_name(GameCanvas.inventory[inventory_category][item]);
                int[] descriptor =
                        GameCanvas.entity_descriptor(GameCanvas.inventory[inventory_category][item]);
                icon_frame = descriptor[2];
                if (inventory_category == 0 && item == GameCanvas.player_state[42]) {
                    unselected_fill = GameCanvas.color_palette[11];
                    selected_fill = GameCanvas.color_palette[12];
                } else if (inventory_category == 2
                        && GameCanvas.inventory[inventory_category][item][6] > 1) {
                    label = GameCanvas.inventory[inventory_category][item][6] + "x " + label;
                } else if (inventory_category == 1 && item == GameCanvas.player_state[41]) {
                    unselected_fill = GameCanvas.color_palette[11];
                    selected_fill = GameCanvas.color_palette[12];
                } else if (inventory_category == 4 && item == GameCanvas.player_state[45]) {
                    unselected_fill = GameCanvas.color_palette[11];
                    selected_fill = GameCanvas.color_palette[12];
                } else if (inventory_category == 3) {
                    if (descriptor[10] == 1 && GameCanvas.player_state[44] == item) {
                        unselected_fill = GameCanvas.color_palette[11];
                        selected_fill = GameCanvas.color_palette[12];
                    } else if (descriptor[10] == 0
                            && ((short) (GameCanvas.player_state[43] & 0xFFFF) == item
                                    || (short) ((GameCanvas.player_state[43] & 0xFFFF0000) >> 16)
                                            == item)) {
                        unselected_fill = GameCanvas.color_palette[11];
                        selected_fill = GameCanvas.color_palette[12];
                    }
                }
            } else if (current_menu_id == 21) {
                label = World.entity_display_name(World.entities[item]);
                icon_frame = GameCanvas.entity_descriptor(World.entities[item])[2];
                if ((World.entities[item][3] & 0x100) != 0 && World.entities[item][6] > 1) {
                    label = World.entities[item][6] + "x " + label;
                }
            }
            graphics.setFont(GameCanvas.fonts[1]);
            if (selected) {
                graphics.setColor(selected_fill);
                graphics.fillRect(menu_layout_x, y, menu_layout_w, line + 5);
                graphics.setColor(GameCanvas.color_palette[5]);
                graphics.drawRect(menu_layout_x, y, menu_layout_w - 1, line + 5);
                int icon_y = (line + 5 - icon_h >> 1) + 1;
                GameCanvas.draw_sprite_frame(menu_layout_x + 3, y + icon_y, 150, icon_frame, graphics);
                GameCanvas.set_scroll_region_bounds(
                        1,
                        menu_layout_x + 2 + icon_w + 5,
                        y + 1,
                        menu_layout_w - icon_w - 5 - 4,
                        line + 5,
                        409);
                if (dimmed) {
                    graphics.setColor(GameCanvas.color_palette[16]);
                }
                GameCanvas.draw_text_line(label, 1, 1, graphics);
                scroll_to_selected(y, height, menu_selected_index);
            } else if (y > -height && y <= GameCanvas.screen_height) {
                graphics.setColor(unselected_fill);
                graphics.fillRect(menu_layout_x, y, menu_layout_w, line + 5);
                graphics.setColor(GameCanvas.color_palette[5]);
                graphics.drawRect(menu_layout_x, y, menu_layout_w - 1, line + 5);
                int icon_y = (line + 5 - icon_h >> 1) + 1;
                GameCanvas.draw_sprite_frame(menu_layout_x + 3, y + icon_y, 150, icon_frame, graphics);
                GameCanvas.set_scroll_region_bounds(
                        0,
                        menu_layout_x + 2 + icon_w + 5,
                        y + 1,
                        menu_layout_w - icon_w - 5 - 4,
                        line + 5,
                        281);
                if (dimmed) {
                    graphics.setColor(GameCanvas.color_palette[16]);
                }
                GameCanvas.draw_text_line(label, 0, 1, graphics);
            }
        }
        return height;
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;I)I} —
     * {@code paint_detail_lines}: the item-detail screen's label/value rows —
     * {@code info_lines} left-anchored, {@code info_values} right-anchored,
     * the {@code info_value_cursor} line in the accent color — culled to the
     * content rect; returns the block height.
     */
    public static int paint_detail_lines(javax.microedition.lcdui.Graphics graphics, int y) {
        int count = info_lines.size();
        byte line = (byte) (GameCanvas.font_metrics[2] >> 16 & 0xFF);
        if (graphics != null) {
            int pen_y = y + 5;
            graphics.setClip(menu_layout_x, menu_layout_y, menu_layout_w, menu_layout_h - 2);
            graphics.setFont(GameCanvas.fonts[2]);
            for (int i = 0; i < count; ++i) {
                if (pen_y >= menu_layout_y + 5 && pen_y + line <= menu_layout_y + menu_layout_h) {
                    graphics.drawString(
                            (String) info_lines.elementAt(i),
                            menu_layout_x + 8 + (byte) (GameCanvas.font_metrics[2] & 0xFF),
                            pen_y + (byte) (GameCanvas.font_metrics[2] >> 8 & 0xFF),
                            20);
                    if (info_value_cursor == i) {
                        graphics.setColor(GameCanvas.color_palette[16]);
                    } else {
                        graphics.setColor(GameCanvas.color_palette[5]);
                    }
                    graphics.drawString(
                            (String) info_values.elementAt(i),
                            menu_layout_x + menu_layout_w - 8
                                    + (byte) (GameCanvas.font_metrics[2] & 0xFF),
                            pen_y + (byte) (GameCanvas.font_metrics[2] >> 8 & 0xFF),
                            24);
                }
                pen_y += line;
            }
        }
        return line * count + 5 + 10;
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;[Ljava/lang/String;I)I} —
     * {@code paint_list_block}. NOT YET RECOVERED.
     */
    public static int paint_list_block(
            javax.microedition.lcdui.Graphics graphics, String[] lines, int y) {
        byte line = (byte) ((GameCanvas.font_metrics[2] >> 16) & 0xFF);
        int count = lines.length;
        if (graphics != null) {
            int pen_y = y;
            int center = GameCanvas.screen_width >> 1;
            graphics.setColor(GameCanvas.color_palette[26]);
            graphics.setFont(GameCanvas.fonts[2]);
            for (String str : lines) {
                if (pen_y >= menu_layout_y && pen_y + line <= menu_layout_y + menu_layout_h) {
                    graphics.drawString(
                            str,
                            center + (byte) (GameCanvas.font_metrics[2] & 0xFF),
                            pen_y + (byte) ((GameCanvas.font_metrics[2] >> 8) & 0xFF),
                            17);
                }
                pen_y += line;
            }
        }
        return line * count;
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;[Ljava/lang/String;III)I} —
     * {@code paint_scroll_list_block}. NOT YET RECOVERED.
     */
    public static int paint_scroll_list_block(
            javax.microedition.lcdui.Graphics graphics,
            String[] lines,
            int y,
            int selection,
            int style) {
        int x;
        if (lines == null) {
            return 0;
        }
        byte line = (byte) ((GameCanvas.font_metrics[2] >> 16) & 0xFF);
        int block = line * lines.length;
        if (graphics != null) {
            int pen_y = y;
            int left = menu_layout_x;
            if (current_menu_id > 17) {
                pen_y += 5;
                x = left + 8;
            } else {
                x = left + 3;
            }
            if (selection <= 0) {
                graphics.setColor(GameCanvas.color_palette[5]);
            } else {
                graphics.setColor(GameCanvas.color_palette[selection]);
            }
            graphics.setFont(GameCanvas.fonts[2]);
            for (String str : lines) {
                if (pen_y >= menu_layout_y && pen_y + line <= menu_layout_y + menu_layout_h) {
                    graphics.drawString(
                            str,
                            x + (byte) (GameCanvas.font_metrics[2] & 0xFF),
                            pen_y + (byte) ((GameCanvas.font_metrics[2] >> 8) & 0xFF),
                            20);
                }
                pen_y += line;
            }
        }
        return current_menu_id > 17 ? block + style + 5 : block + style;
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;IZI)I} —
     * {@code paint_radio_row}. NOT YET RECOVERED.
     */
    public static int paint_radio_row(
            javax.microedition.lcdui.Graphics graphics,
            String label,
            int y,
            boolean on,
            int index) {
        byte line = (byte) ((GameCanvas.font_metrics[2] >> 16) & 0xFF);
        int height = line + 5;
        if (graphics != null && label != null) {
            int icon = GameCanvas.sprite_meta[1717] / GameCanvas.sprite_meta[1721];
            int icon_x = 5 + menu_layout_x;
            int icon_dy = (height >> 1) - 1;
            int indent = icon + 10 + 0;
            if (on) {
                graphics.setColor(GameCanvas.color_palette[10]);
                graphics.fillRect(menu_layout_x, y, menu_layout_w, line + 2);
                graphics.setColor(GameCanvas.color_palette[5]);
                GameCanvas.set_scroll_region_bounds(
                        1, menu_layout_x + indent, y, menu_layout_w - indent, line, 281);
                GameCanvas.draw_text_line(label, 1, 2, graphics);
                scroll_to_selected(y, height, menu_selected_index);
            } else if (y > -height && y <= GameCanvas.screen_height) {
                graphics.setColor(GameCanvas.color_palette[5]);
                GameCanvas.set_scroll_region_bounds(
                        0, menu_layout_x + indent, y, menu_layout_w - indent, line, 281);
                GameCanvas.draw_text_line(label, 0, 2, graphics);
            }
            if (y > -height && y <= GameCanvas.screen_height) {
                graphics.setClip(menu_layout_x, menu_layout_y, menu_layout_w, menu_layout_h);
                GameCanvas.draw_sprite_frame(
                        icon_x, y + icon_dy, 156, menu_context_flags[index], graphics);
            }
        }
        return height;
    }

    /**
     * {@code HG.a:(Ljavax/microedition/lcdui/Graphics;Ljava/lang/String;IIZ)I} —
     * {@code paint_shortcut_row}. NOT YET RECOVERED.
     */
    public static int paint_shortcut_row(
            javax.microedition.lcdui.Graphics graphics,
            String label,
            int y,
            int index,
            boolean selected) {
        byte line = (byte) ((GameCanvas.font_metrics[1] >> 16) & 0xFF);
        int height = line + 5;
        if (graphics != null && label != null) {
            graphics.setClip(menu_layout_x, menu_layout_y + 1, menu_layout_w, menu_layout_h - 2);
            int icon = GameCanvas.sprite_meta[1650] / GameCanvas.sprite_meta[1655];
            int text_dy =
                    (((line + 5) - GameCanvas.sprite_meta[1651] / GameCanvas.sprite_meta[1656]) >> 1)
                            + 1;
            graphics.setFont(GameCanvas.fonts[1]);
            if (selected) {
                graphics.setColor(GameCanvas.color_palette[10]);
                graphics.fillRect(menu_layout_x, y, menu_layout_w, line + 5);
                graphics.setColor(GameCanvas.color_palette[5]);
                graphics.drawRect(menu_layout_x, y, menu_layout_w - 1, line + 5);
                GameCanvas.draw_sprite_frame(menu_layout_x + 3, y + text_dy, 150, index, graphics);
                GameCanvas.set_scroll_region_bounds(
                        1,
                        menu_layout_x + 2 + icon + 5,
                        y + 1,
                        ((menu_layout_w - icon) - 5) - 6,
                        line + 5,
                        409);
                GameCanvas.draw_text_line(label, 1, 1, graphics);
                scroll_to_selected(y, height, menu_selected_index);
            } else if (y > -height && y <= GameCanvas.screen_height) {
                graphics.setColor(GameCanvas.color_palette[9]);
                graphics.fillRect(menu_layout_x, y, menu_layout_w, line + 5);
                graphics.setColor(GameCanvas.color_palette[5]);
                graphics.drawRect(menu_layout_x, y, menu_layout_w - 1, line + 5);
                GameCanvas.draw_sprite_frame(menu_layout_x + 3, y + text_dy, 150, index, graphics);
                GameCanvas.set_scroll_region_bounds(
                        0,
                        menu_layout_x + 2 + icon + 5,
                        y + 1,
                        ((menu_layout_w - icon) - 5) - 6,
                        line + 5,
                        281);
                GameCanvas.draw_text_line(label, 0, 1, graphics);
            }
        }
        return height;
    }

    /** {@code HG.b:(II)I} — {@code random_in_range}: a uniform int in [lo, hi] (the args swap when reversed). */
    public static int random_in_range(int lo, int hi) {
        if (hi == lo) {
            return lo;
        }
        if (hi < lo) {
            int swap = lo;
            lo = hi;
            hi = swap;
        }
        int span = hi - lo + 1;
        return lo + (rng.nextInt() & Integer.MAX_VALUE) % span;
    }

    /**
     * {@code HG.g:(I)V} — {@code set_menu_state}: enter menu screen
     * {@code state} — clear the previous menu's model, set the current id, and
     * (re)build the new menu's row model.
     */
    public static void set_menu_state(int state) {
        short id = (short) state;
        clear_menu(current_menu_id);
        current_menu_id = id;
        build_menu_strings(id);
    }

    /**
     * {@code HG.a:(S)Z} — {@code menu_layout}: compute the menu panel
     * rectangle and scroll regions — a full-screen framed menu (first row type
     * 6 with field-3 1) sizes from the sprite-atlas frame metrics, the main
     * menu (id 0) and every titled sub-menu from the fixed 17-pixel margin —
     * then run the per-menu-id content builder. Returns whether the builder
     * drives its own selection (the inventory and dialogue screens).
     */
    public static boolean menu_layout(short menu) {
        short[] rows = menus[menu];
        short row3 = rows[3];
        short row2 = rows[2];
        boolean keep_selection = false;
        if (row2 == 6 && row3 == 1) {
            menu_layout_x = GameCanvas.sprite_meta[1617] / GameCanvas.sprite_meta[1622];
            menu_layout_y = GameCanvas.menu_header_height(true) + 3;
            menu_layout_w =
                    GameCanvas.screen_width
                            - (GameCanvas.sprite_meta[1617] / GameCanvas.sprite_meta[1622]
                                    + GameCanvas.sprite_meta[1617] / GameCanvas.sprite_meta[1622]);
            menu_layout_h =
                    GameCanvas.screen_height
                            - (GameCanvas.menu_header_height(true) + 3
                                    + (GameCanvas.sprite_meta[1607]
                                            + GameCanvas.sprite_meta[1387]
                                            + GameCanvas.sprite_meta[1617]
                                                    / GameCanvas.sprite_meta[1622]
                                            + GameCanvas.sprite_meta[1640]
                                            + 5));
            int inset = GameCanvas.sprite_meta[1650] / GameCanvas.sprite_meta[1655] + 5;
            GameCanvas.set_scroll_region(
                    0, menu_layout_x + inset, menu_layout_y, menu_layout_w, menu_layout_h);
            GameCanvas.set_scroll_region(
                    1, menu_layout_x + inset, menu_layout_y, menu_layout_w, menu_layout_h);
        } else if (current_menu_id == 0) {
            menu_layout_x = 17;
            menu_layout_y = 20 + GameCanvas.sprite_meta[1750] + GameCanvas.sprite_meta[1486];
            menu_layout_w = GameCanvas.screen_width - 2 * menu_layout_x;
            menu_layout_h =
                    GameCanvas.screen_height
                            - 10
                            - 5
                            - GameCanvas.sprite_meta[1486]
                            - menu_layout_y
                            - (GameCanvas.sprite_meta[1640] + 5);
            GameCanvas.set_scroll_region(
                    0, menu_layout_x, menu_layout_y, menu_layout_w, menu_layout_h);
            GameCanvas.set_scroll_region(
                    1, menu_layout_x, menu_layout_y, menu_layout_w, menu_layout_h);
        } else {
            int line = (byte) (GameCanvas.font_metrics[2] >> 16 & 0xFF) + 5;
            menu_layout_x = 17;
            menu_layout_y = GameCanvas.sprite_meta[1728] + 8 + line + GameCanvas.sprite_meta[1486];
            menu_layout_w = GameCanvas.screen_width - 2 * menu_layout_x;
            menu_layout_h =
                    GameCanvas.screen_height
                            - 10
                            - (menu_layout_y + GameCanvas.sprite_meta[1486] + 4)
                            - (GameCanvas.sprite_meta[1640] + 5);
            GameCanvas.set_scroll_region_bounds(
                    2,
                    menu_layout_x + 2,
                    GameCanvas.sprite_meta[1728] + 6,
                    menu_layout_w - 4,
                    line,
                    28);
            GameCanvas.set_scroll_region(
                    0, menu_layout_x, menu_layout_y, menu_layout_w, menu_layout_h);
            GameCanvas.set_scroll_region(
                    1, menu_layout_x, menu_layout_y, menu_layout_w, menu_layout_h);
        }
        switch (menu) {
            case 1: {
                build_save_slot_menu(menu);
                break;
            }
            case 19: {
                build_inventory_menu();
                keep_selection = true;
                break;
            }
            case 21: {
                build_dialogue_menu(menu);
                keep_selection = true;
                break;
            }
            case 22: {
                build_entity_info_menu(menu);
                break;
            }
            case 20: {
                build_item_info_menu(menu);
                break;
            }
            case 23: {
                menu_flags |= 8;
                build_stats_page(menu);
                break;
            }
            case 24: {
                build_item_detail_page(menu);
                break;
            }
            case 25: {
                menu_flags |= 4;
                build_quest_menu(menu);
                break;
            }
            case 26: {
                build_quest_detail_menu(menu);
                break;
            }
            case 14: {
                build_ingame_menu(menu);
                break;
            }
            case 18: {
                menu_flags = 0;
            }
        }
        reset_font_offsets();
        return keep_selection;
    }

    /**
     * {@code HG.g:(I)I} — {@code measure_menu_height}: sum the menu's row
     * heights for the scroll extent by running every measurable row's painter
     * with a null Graphics — list blocks (50), item rows (105), scroll-list
     * blocks (103/104 with the row's low-byte style), radio rows (102),
     * detail blocks (108), shortcut rows (109), and plain label rows
     * (100/101). Also refreshes the row count.
     */
    public static int measure_menu_height(int menu) {
        int height = 0;
        short[] rows = menus[menu];
        menu_row_count = count_menu_rows(menu);
        int block = 0;
        int unused = 0;
        int unused2 = 0;
        for (int row = 0; row < menu_row_count; ++row) {
            short kind = rows[(row << 2) + 2];
            switch (kind) {
                case 50: {
                    String[] lines = menu_list_content[block++];
                    height += paint_list_block(null, lines, 0);
                    break;
                }
                case 105: {
                    height += paint_item_row(null, null, false, 0, 0);
                    break;
                }
                case 103:
                case 104: {
                    String[] lines = menu_list_content[block++];
                    height +=
                            paint_scroll_list_block(
                                    null, lines, 0, -1, (byte) (rows[(row << 2) + 3] & 0xFF));
                    break;
                }
                case 102: {
                    height += paint_radio_row(null, null, 0, false, 0);
                    break;
                }
                case 108: {
                    height += paint_detail_lines(null, 0);
                    break;
                }
                case 109: {
                    height += paint_shortcut_row(null, null, 0, 0, false);
                    break;
                }
                case 100:
                case 101: {
                    height += paint_menu_item(null, null, 0, false);
                }
            }
        }
        return height;
    }

    /**
     * {@code HG.a:(Ljava/lang/String;Ljavax/microedition/lcdui/Font;II)[Ljava/lang/String;}
     * — {@code word_wrap}.
     */
    public static String[] word_wrap(
            String text, javax.microedition.lcdui.Font font, int width, int mode) {
        String token;
        text.length();
        int line_width = 0;
        int line_count = 0;
        String line = "";
        String output = "";
        if (mode > 0) {
            width -= mode * font.charWidth(' ');
        }
        while (text.length() > 0) {
            int cut = text.length();
            for (int i = 0; i < TEXT_BREAK_CHARS.length; ++i) {
                int found = text.indexOf(TEXT_BREAK_CHARS[i]);
                if (found < cut && found != -1) {
                    cut = found;
                }
            }
            if (cut == text.length()) {
                token = text.substring(0, cut);
                text = "";
            } else {
                token = text.substring(0, cut + 1);
                text = text.substring(cut + 1, text.length());
            }
            int token_width =
                    token.length() <= 1
                            ? font.charsWidth(token.toCharArray(), 0, token.length())
                            : font.charsWidth(token.trim().toCharArray(), 0, token.trim().length());
            int trailing_space =
                    token.trim().length() != token.length() ? font.charWidth(' ') : 0;
            if (line_width + token_width >= width || line.indexOf(10) != -1) {
                int at = 0;
                if (token_width > width) {
                    while (at < token.length()) {
                        if (line_width + font.charWidth(token.charAt(at)) < width) {
                            line_width += font.charWidth(token.charAt(at));
                            ++at;
                        } else {
                            if (at > 1) {
                                line = line + token.substring(0, at - 1);
                                token = token.substring(at - 1, token.length());
                                token_width =
                                        font.charsWidth(
                                                token.trim().toCharArray(),
                                                0,
                                                token.trim().length());
                            }
                            if (token_width < width) {
                                if (line.indexOf(10) == 0) {
                                    ++line_count;
                                }
                                output = output + line;
                                if (line.indexOf(10) == -1 || line.indexOf(10) == 0) {
                                    output = output + '\n';
                                }
                                line = token;
                                line_width = token_width + trailing_space;
                                ++line_count;
                                break;
                            }
                            if (line.indexOf(10) == 0) {
                                ++line_count;
                            }
                            output = output + line;
                            if (line.indexOf("\n") == -1 || line.indexOf(10) == 0) {
                                output = output + '\n';
                            }
                            line = "";
                            ++line_count;
                            line_width = 0;
                            at = 0;
                        }
                    }
                } else {
                    if (line.length() > 0) {
                        if (line.indexOf(10) == -1 && token.indexOf(10) != 0) {
                            line = line + '\n';
                        }
                        output = output + line;
                        if (token.indexOf(10) != 0
                                || ((text.indexOf(10) == 0 && token.indexOf(10) == 0)
                                        || line.indexOf(10) != -1)) {
                            if (token.indexOf(10) != -1 && line.indexOf(10) == -1) {
                                --line_count;
                            }
                            ++line_count;
                        }
                    }
                    line = token;
                    line_width = token_width + trailing_space;
                }
            } else {
                line = line + token;
                line_width += token_width + trailing_space;
            }
            if (text.length() == 0 && token.length() > 0) {
                output = output + line;
            }
        }
        String[] lines = new String[line_count + 1];
        String prefix = "";
        if (mode > 0) {
            for (int i = 0; i < mode; ++i) {
                prefix = prefix + ' ';
            }
        }
        int newline = 0;
        int row = 0;
        while (newline != -1 && line_count + 1 != row) {
            newline = output.indexOf("\n");
            lines[row] =
                    (newline == -1
                                    ? output.substring(0, output.length())
                                    : output.substring(0, newline))
                            .trim();
            if (mode > 0) {
                lines[row] = prefix + lines[row];
            }
            if (newline >= output.length() || newline == -1) {
                output = "";
                break;
            }
            output = output.substring(newline + 1, output.length());
            ++row;
        }
        if (line_count > 0 && output.length() > 0) {
            if (mode > 0) {
                lines[row] = prefix + output;
            } else {
                lines[row] = output;
            }
        }
        return lines;
    }

    /**
     * {@code HG.a:(ILjavax/microedition/lcdui/Font;I)[Ljava/lang/String;} —
     * {@code wrap_localized_text}. NOT YET RECOVERED.
     */
    public static String[] wrap_localized_text(
            int text_id, javax.microedition.lcdui.Font font, int width) {
        String[] lines = null;
        switch (text_id) {
            case 1: {
                char[] date = new String("11-01-2008").toCharArray();
                lines =
                        word_wrap(
                                new StringBuffer()
                                        .append("(c) 20")
                                        .append(date[8])
                                        .append(date[9])
                                        .append(",\n")
                                        .append(localized_text(473))
                                        .append("\n")
                                        .append(localized_text(13))
                                        .append("\nv ")
                                        .append(instance.getAppProperty("MIDlet-Version"))
                                        .toString(),
                                font,
                                width,
                                0);
                break;
            }
            case 2: {
                lines =
                        word_wrap(
                                new StringBuffer()
                                        .append(localized_text(303)).append(", ").append(localized_text(293)).append(":\n").append(localized_text(201)).append("\n\n")
                                        .append(localized_text(300)).append(", ").append(localized_text(297)).append(":\n").append(localized_text(195)).append("\n\n")
                                        .append(localized_text(302)).append(", ").append(localized_text(295)).append(":\n").append(localized_text(199)).append("\n\n")
                                        .append(localized_text(304)).append(", ").append(localized_text(296)).append(":\n").append(localized_text(203)).append("\n\n")
                                        .append(localized_text(306)).append(", ").append(localized_text(294)).append(":\n").append(localized_text(207)).append("\n\n")
                                        .append(localized_text(299)).append(":\n").append(localized_text(193)).append("\n\n")
                                        .append(localized_text(301)).append(":\n").append(localized_text(197)).append("\n\n")
                                        .append(localized_text(305)).append(":\n").append(localized_text(205)).append("\n\n")
                                        .append(localized_text(307)).append(":\n").append(localized_text(209)).append("\n\n")
                                        .append(localized_text(309)).append(":\n").append(localized_text(213)).append("\n\n")
                                        .append(localized_text(308)).append(":\n").append(localized_text(189)).append("\n\n")
                                        .append(localized_text(310)).append(":\n").append(localized_text(191)).append("\n\n")
                                        .append(localized_text(311)).append(":\n").append(localized_text(211))
                                        .toString(),
                                font,
                                width,
                                0);
                break;
            }
            case 3: {
                lines =
                        word_wrap(
                                new StringBuffer()
                                        .append(localized_text(303)).append(", ").append(localized_text(293)).append(":\n").append(localized_text(200)).append("\n\n")
                                        .append(localized_text(300)).append(", ").append(localized_text(297)).append(":\n").append(localized_text(194)).append("\n\n")
                                        .append(localized_text(302)).append(", ").append(localized_text(295)).append(":\n").append(localized_text(198)).append("\n\n")
                                        .append(localized_text(304)).append(", ").append(localized_text(296)).append(":\n").append(localized_text(202)).append("\n\n")
                                        .append(localized_text(306)).append(", ").append(localized_text(294)).append(":\n").append(localized_text(206)).append("\n\n")
                                        .append(localized_text(309)).append(":\n").append(localized_text(212)).append("\n\n")
                                        .append(localized_text(310)).append(":\n").append(localized_text(190)).append("\n\n")
                                        .append(localized_text(311)).append(":\n").append(localized_text(210)).append("\n\n\n")
                                        .append(localized_text(298)).append(":\n").append(localized_text(407))
                                        .toString(),
                                font,
                                width,
                                0);
                break;
            }
            case 4: {
                if ((short) (GameCanvas.quest_table[quest_detail_row][0] & 0xFFFF) == 1) {
                    lines =
                            word_wrap(
                                    localized_text(
                                            GameCanvas.quest_table[quest_detail_row][1]
                                                    + GameCanvas.quest_table[quest_detail_row][2]),
                                    font,
                                    width,
                                    0);
                }
                break;
            }
            case 5: {
                int first = GameCanvas.quest_table[quest_detail_row][1];
                int last = first + GameCanvas.quest_table[quest_detail_row][2];
                if ((short) (GameCanvas.quest_table[quest_detail_row][0] & 0xFFFF) == 1) {
                    --last;
                }
                String text = "";
                for (int at = last; at > first; --at) {
                    text =
                            ((short) (GameCanvas.quest_table[quest_detail_row][0] & 0xFFFF) == 1
                                            || at != last)
                                    ? new StringBuffer().append(text).append("\n").append(localized_text(at)).toString()
                                    : new StringBuffer().append(text).append(localized_text(at)).toString();
                    if (at > first + 1) {
                        text = new StringBuffer().append(text).append("\n").toString();
                    }
                }
                if (text.length() > 0) {
                    lines = word_wrap(text, font, width, 0);
                }
                break;
            }
            case 6: {
                lines =
                        word_wrap(
                                new StringBuffer()
                                        .append(localized_text(299)).append(":\n").append(localized_text(192)).append("\n\n")
                                        .append(localized_text(301)).append(":\n").append(localized_text(196)).append("\n\n")
                                        .append(localized_text(305)).append(":\n").append(localized_text(204)).append("\n\n")
                                        .append(localized_text(307)).append(":\n").append(localized_text(208)).append("\n\n")
                                        .append(localized_text(308)).append(":\n").append(localized_text(188))
                                        .toString(),
                                font,
                                width,
                                0);
                break;
            }
        }
        return lines;
    }

    /**
     * {@code HG.a:(S)V} — {@code build_menu_strings}: (re)build menu
     * {@code menu}'s row model — run the per-menu layout/content pass, reset
     * the scroll baseline, size the label array, capture the type-2/type-3
     * action-override rows, count the option rows, build the labels, fill the
     * settings-radio flags from the context register, word-wrap the list
     * content blocks, measure the total height, and (re)validate the
     * selection.
     */
    public static void build_menu_strings(short menu) {
        boolean keep_selection = menu_layout(menu);
        menu_scroll_baseline = menu_layout_y;
        short[] rows = null;
        rows = menus[current_menu_id];
        menu_row_count = count_menu_rows(menu);
        if (menu_item_strings == null || menu_item_strings.length != menu_row_count) {
            menu_item_strings = new String[menu_row_count];
        }
        int list_rows = 0;
        int radio_rows = 0;
        menu_option_count = 0;
        menu_row3_f1 = -1;
        menu_row2_f1 = -1;
        menu_row3_f3 = -1;
        menu_row2_f3 = -1;
        menu_row3_f0 = -1;
        menu_row2_f0 = -1;
        for (short row = 0; row < menu_row_count; row = (short) (row + 1)) {
            short kind = rows[(row << 2) + 2];
            switch (kind) {
                case 50:
                case 103:
                case 104: {
                    ++list_rows;
                    continue;
                }
                case 106:
                case 107: {
                    ++menu_option_count;
                    menu_item_strings[row] = localized_text_by_parts(menu, row);
                    continue;
                }
                case 3: {
                    menu_row3_f1 = rows[(row << 2) + 1];
                    menu_row3_f3 = rows[(row << 2) + 3];
                    menu_row3_f0 = rows[(row << 2) + 0];
                    continue;
                }
                case 2: {
                    menu_row2_f1 = rows[(row << 2) + 1];
                    menu_row2_f3 = rows[(row << 2) + 3];
                    menu_row2_f0 = rows[(row << 2) + 0];
                    continue;
                }
                case 4:
                case 5:
                case 6: {
                    continue;
                }
                case 102: {
                    ++radio_rows;
                }
                default: {
                    menu_item_strings[row] = localized_text_by_parts(menu, row);
                }
            }
        }
        if (radio_rows > 0) {
            if (menu_context_flags == null || menu_context_flags.length != radio_rows) {
                menu_context_flags = new byte[radio_rows];
            }
            int flag = 0;
            for (int row = 0; row < menu_row_count; ++row) {
                short kind = rows[(row << 2) + 2];
                if (kind == 102) {
                    short row_arg = rows[(row << 2) + 1];
                    menu_context_flags[flag] = context_byte_for_row(row_arg);
                    ++flag;
                }
            }
        }
        if (list_rows > 0) {
            menu_list_content = new String[list_rows][];
            int block = 0;
            for (short row = 0; row < menu_row_count; row = (short) (row + 1)) {
                short kind = rows[(row << 2) + 2];
                if (kind == 103 || kind == 50) {
                    menu_list_content[block] =
                            word_wrap(
                                    localized_text_by_parts(menu, row),
                                    GameCanvas.fonts[2],
                                    menu_layout_w - 6,
                                    0);
                    ++block;
                    continue;
                }
                if (kind != 104) {
                    continue;
                }
                short text_id = rows[(row << 2) + 1];
                menu_list_content[block] =
                        wrap_localized_text(text_id, GameCanvas.fonts[2], menu_layout_w - 8 - 8);
                ++block;
            }
        }
        menu_total_height = measure_menu_height(menu);
        if (!keep_selection) {
            menu_selected_index = default_menu_index(menu);
        }
        if (menu_selected_index < 0
                || menu_selected_index * 4 + 2 >= menus[menu].length
                || menus[menu][menu_selected_index * 4 + 2] <= 99
                || menus[menu][menu_selected_index * 4 + 2] >= 200) {
            menu_selected_index = default_menu_index(menu);
        }
    }

    /**
     * {@code HG.j:(I)V} — {@code clear_menu}: drop the built row model (labels,
     * list content, row count). The argument is unused.
     */
    public static void clear_menu(int menu) {
        menu_item_strings = null;
        menu_list_content = null;
        menu_row_count = 0;
    }

    /**
     * {@code HG.j:()V} — {@code reset_font_offsets}: reset the three menu font
     * slots to their default (dx, dy) offsets.
     */
    public static void reset_font_offsets() {
        GameCanvas.set_font_slot(0, 0, 0);
        GameCanvas.set_font_slot(1, -2, 0);
        GameCanvas.set_font_slot(2, -2, 0);
    }

    /**
     * {@code HG.g:()V} — {@code load_promo_url}: read the {@code /mi} promo
     * string (u16 big-endian length + bytes) into {@code promo_url}; any
     * failure (missing resource, short read) leaves it null, and the stream
     * close is forced in a finally with its own swallowed failure. When a URL
     * was found, patch the main menu (id 0): insert a promo action row after
     * the row tagged 383 (or at the end when absent).
     */
    public static void load_promo_url() {
        java.io.InputStream stream = null;
        promo_url = null;
        try {
            stream = instance.getClass().getResourceAsStream("/mi");
            byte[] buffer = new byte[2];
            stream.read(buffer, 0, 2);
            int length = (buffer[0] & 0xFF) << 8 | buffer[1] & 0xFF;
            if (length > 0) {
                buffer = new byte[length];
                if (stream.read(buffer, 0, length) == length) {
                    promo_url = new String(buffer);
                }
            }
        } catch (Exception exception) {
        } finally {
            try {
                stream.close();
            } catch (Exception exception) {
            }
        }
        if (promo_url != null) {
            int row = find_menu_row_by_arg0(0, 383);
            if (row == -1) {
                row = menus[0].length / 4 - 1;
            }
            insert_menu_row(0, row + 1, 388, 5, 101, -1);
        }
    }

    /**
     * {@code HG.j:(I)I} — {@code count_menu_rows}: the number of 4-short rows
     * in menu {@code menu} ({@code menus[menu].length / 4}, accumulated with
     * short narrowing). The cursor and per-row locals are vestigial — this is
     * {@code count_selectable_rows} with the type filter deleted.
     */
    public static int count_menu_rows(int menu) {
        short count = 0;
        short[] rows = menus[menu];
        int total = rows.length / 4;
        int cursor = 0;
        for (int row = 0; row < total; ++row) {
            int unused = 0;
            count = (short) (count + 1);
        }
        return count;
    }

    /**
     * {@code HG.i:(I)I} — {@code count_selectable_rows}: the number of
     * selectable rows in menu {@code menu} (type field {@code rows[row*4+2]}
     * in 100..199), accumulated with short narrowing.
     */
    public static int count_selectable_rows(int menu) {
        short count = 0;
        short[] rows = menus[menu];
        int total = rows.length / 4;
        int cursor = 0;
        for (int row = 0; row < total; ++row) {
            short kind = rows[cursor + 2];
            cursor += 4;
            if (kind > 99 && kind < 200) {
                count = (short) (count + 1);
            }
        }
        return count;
    }

    /**
     * {@code HG.d:(I)I} — {@code default_menu_index}: the row index of the
     * FIRST selectable entry (type in 100..199), or -1 when none. The bounds
     * probe is {@code offset <= rows.length} — on a hypothetical misaligned
     * row array an offset EQUAL to the length passes the probe and the read
     * throws; with 4-short rows the offset parity makes equality unreachable.
     */
    public static int default_menu_index(int menu) {
        int result = -1;
        boolean unused = false;
        short[] rows = menus[menu];
        boolean done = false;
        int row = 0;
        while (!done) {
            int offset = (row << 2) + 2;
            if (offset <= rows.length) {
                short kind = rows[offset];
                if (kind > 99 && kind < 200) {
                    result = row;
                    done = true;
                }
            } else {
                done = true;
            }
            ++row;
        }
        return result;
    }

    /**
     * {@code HG.c:(I)I} — {@code last_selectable_row}: the row index of the
     * LAST selectable entry (type in 100..199), or -1. {@code navigate_up}
     * wraps to it when stepping above the first selectable row.
     */
    public static int last_selectable_row(int menu) {
        int result = -1;
        short[] rows = menus[menu];
        int total = rows.length / 4;
        for (int row = total - 1; row >= 0; --row) {
            short kind = rows[(row << 2) + 2];
            if (kind > 99 && kind < 200) {
                result = row;
                break;
            }
        }
        return result;
    }

    /**
     * {@code HG.a:(I)B} — {@code context_byte_for_row}: map a settings-radio
     * row argument to its current on/off byte by querying the context register
     * — rows 0/1/2 read slots 0/1/2, rows 7/8 read slots 5/6, row 9 reads slot
     * 6 INVERTED; every other argument reads 0.
     */
    public static byte context_byte_for_row(int row_arg) {
        byte on = 0;
        switch (row_arg) {
            case 0: {
                if (!test_context(0)) {
                    break;
                }
                on = 1;
                break;
            }
            case 1: {
                if (!test_context(1)) {
                    break;
                }
                on = 1;
                break;
            }
            case 2: {
                if (!test_context(2)) {
                    break;
                }
                on = 1;
                break;
            }
            case 7: {
                if (!test_context(5)) {
                    break;
                }
                on = 1;
                break;
            }
            case 8: {
                if (!test_context(6)) {
                    break;
                }
                on = 1;
                break;
            }
            case 9: {
                if (test_context(6)) {
                    break;
                }
                on = 1;
            }
        }
        return on;
    }

    /**
     * {@code HG.a:(II)I} — {@code find_menu_row_by_arg0}: the row index in
     * menu {@code menu} whose field-0 short equals {@code wanted}, or -1 (a
     * menu index out of range is also -1).
     */
    public static int find_menu_row_by_arg0(int menu, int wanted) {
        if (menu < 0 || menu >= menus.length) {
            return -1;
        }
        short[] rows = menus[menu];
        for (int offset = 0; offset < rows.length; offset += 4) {
            if (rows[offset + 0] == wanted) {
                return offset / 4;
            }
        }
        return -1;
    }

    /**
     * {@code HG.a:(IIIIII)V} — {@code insert_menu_row}: splice the 4-short row
     * {@code [field0, field1, kind, field3]} into menu {@code menu} at row
     * position {@code at}, growing the array by one row via the three
     * arraycopy cases (front, end, middle). A menu index or byte offset out of
     * range is a no-op.
     */
    public static void insert_menu_row(int menu, int at, int field0, int field1, int kind, int field3) {
        if (menu < 0 || menu >= menus.length) {
            return;
        }
        short[] rows = menus[menu];
        int offset = at * 4;
        if (offset < 0 || offset > rows.length) {
            return;
        }
        short[] grown = new short[rows.length + 4];
        if (offset == 0) {
            System.arraycopy(rows, 0, grown, 4, rows.length);
        } else if (offset == rows.length) {
            System.arraycopy(rows, 0, grown, 0, rows.length);
        } else {
            System.arraycopy(rows, 0, grown, 0, offset);
            System.arraycopy(rows, offset, grown, offset + 4, rows.length - offset);
        }
        grown[offset + 0] = (short) field0;
        grown[offset + 1] = (short) field1;
        grown[offset + 2] = (short) kind;
        grown[offset + 3] = (short) field3;
        menus[menu] = grown;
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

    /** {@code HG.startApp:()V} — empty: the real boot runs from the constructor path. */
    public void startApp() {}

    /** {@code HG.pauseApp:()V} — enter the pause screen when the canvas exists. */
    public void pauseApp() {
        if (canvas != null) {
            GameCanvas.enter_pause();
        }
    }

    /** {@code HG.destroyApp:(Z)V} — {@code notifyDestroyed()} unconditionally. */
    public void destroyApp(boolean unconditional) {
        notifyDestroyed();
    }

    /** {@code HG.commandAction:(Command,Displayable)V} — empty: no LCDUI Commands are registered. */
    public void commandAction(Command command, Displayable displayable) {}

    /**
     * {@code HG.playerUpdate} — the {@code PlayerListener} callback. Outside the
     * game and unpaused: find the reporting player's channel (it must be
     * PLAYING) and, on {@code "stopped"} / {@code "endOfMedia"}, stop it — the
     * end of media also marks the channel ended and advances its chain. The
     * event comparison is REFERENCE equality against the interned constant,
     * exactly as the original compares the MMAPI constant object.
     */
    public final void playerUpdate(Player player, String event, Object eventData) {
        if (!in_game && !audio_paused) {
            int id;
            int player_index = -1;
            for (id = 0; id < sound_channel_count; ++id) {
                Player candidate = (Player) sound_players[id];
                if (player != candidate) continue;
                player_index = id;
                break;
            }
            id = -1;
            int channel = -1;
            for (int i = 0; i < sound_channel_count; ++i) {
                int pi = sound_channels[i][2];
                if (player_index != pi || sound_channel_state[i] != 0) continue;
                id = sound_channels[i][0];
                channel = channel_for_sound(id);
                break;
            }
            if (channel >= 0) {
                if (event == "stopped") {
                    stop_sound(id);
                    return;
                }
                if (event == "endOfMedia") {
                    stop_sound(id);
                    sound_channel_state[channel] = 2;
                    advance_sound_chain(channel);
                }
            }
        }
    }
}
