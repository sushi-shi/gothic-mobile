package defpackage;

/**
 * The off-thread level loader — obfuscated class {@code b} of the
 * {@code handygames_en_v10} baseline.
 *
 * <p>A {@code Runnable} worker that loads a map off the paint thread (or runs
 * one deferred canvas op) and reports progress. Recovered incrementally; the
 * script interpreter's map-teleport opcode (45) configures it and starts a
 * fresh {@code Thread} over it.
 */
public final class LevelLoadTask implements Runnable {

    /** {@code b.a:I} — {@code PROGRESS_PERCENT}: the loading-bar percent 0..100. */
    public static int PROGRESS_PERCENT;

    /** {@code b.a:(Lc;IIIZ)V} — {@code configure_map_load}: set map/spawn, clear progress. */
    public static void configure_map_load(
            GameCanvas canvas, int map, int spawn_x, int spawn_y, boolean deferred) {
        throw new UnsupportedOperationException("NOT YET RECOVERED: b.a:(Lc;IIIZ)V");
    }

    /** {@code b.run:()V} — NOT YET RECOVERED. */
    public void run() {
        throw new UnsupportedOperationException("NOT YET RECOVERED: b.run:()V");
    }
}
