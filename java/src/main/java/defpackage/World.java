package defpackage;

/**
 * The world/level model — obfuscated class {@code a} of the
 * {@code handygames_en_v10} baseline.
 *
 * <p>The original class loads the {@code d} data pack, owns the master entity
 * table and tile map, and computes derived stats. This canonical source is
 * recovered incrementally from the baseline bytecode (the authority) with the
 * jadx/CFR decompiles as drafting aids; member names come from
 * {@code java/reconstruction/symbols.toml} (behavioral names are marked).
 *
 * <p>Recovered so far: the surface the trigger byte-script interpreter
 * ({@link GameCanvas#run_script_action}) dispatches into. Bodies marked
 * {@code NOT YET RECOVERED} exist in the original; only their recovery is
 * pending.
 */
public final class World {

    /** {@code a.e:I} — the door-facing override the next map's spawn consumes. */
    public static int door_facing;

    /**
     * {@code a.s:I} — the map id currently loading (behavioral name mirrored
     * from the Rust owner; low confidence).
     */
    public static int loading_map;

    /** {@code a.a:([I)V} — {@code link_entity}: link an entity row into the live world. */
    public static void link_entity(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([I)V");
    }

    /** {@code a.b:([I)V} — {@code unlink_entity}. */
    public static void unlink_entity(int[] entity) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.b:([I)V");
    }

    /** {@code a.a:([III)V} — {@code place_entity} at a tile. */
    public static void place_entity(int[] entity, int x, int y) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:([III)V");
    }

    /** {@code a.b:()I} — {@code door_mask_read}: the current area's door-consumed mask. */
    public static int door_mask_read() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.b:()I");
    }

    /** {@code a.a:(I)V} — {@code door_mask_write}. */
    public static void door_mask_write(int mask) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:(I)V");
    }

    /**
     * {@code a.a:()I} — the first index 0..3 whose {@code c.Q[base + i]} high
     * short is positive, else -1 (behavioral name, low confidence; consumed by
     * the script opcode 52 menu open).
     */
    public static int first_occupied_q_slot() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: a.a:()I");
    }
}
