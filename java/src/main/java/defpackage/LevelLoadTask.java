package defpackage;

/**
 * The off-thread level loader — obfuscated class {@code b} of the
 * {@code handygames_en_v10} baseline.
 *
 * <p>A one-shot {@code Runnable} that either loads a map off the paint thread
 * or runs one deferred canvas op, reporting 0→100 progress. This class is
 * recovered WHOLE — every member below is the reviewed reconstruction of the
 * original body (names from {@code java/reconstruction/symbols.toml}).
 */
public final class LevelLoadTask implements Runnable {

    /** {@code b.a:Lc;} — the canvas whose state machine the task drives. */
    public GameCanvas canvas;

    /** {@code b.a:I} — {@code PROGRESS_PERCENT}: the loading-bar percent 0..100. */
    public static int PROGRESS_PERCENT = 0;

    /** {@code b.c:I} — the deferred canvas op (>0 selects the boot branch). */
    public int deferred_op = -1;

    /** {@code b.e:I} — the map id to load. */
    public int map_id = -1;

    /** {@code b.b:I} — the spawn tile X. */
    public int spawn_x = -1;

    /** {@code b.d:I} — the spawn tile Y. */
    public int spawn_y = -1;

    /** {@code b.a:Z} — restore the spawn from the saved {@code player_state[0]} pack. */
    public boolean use_saved_spawn = false;

    /** {@code b.a:Ljava/lang/Object;} — the load monitor the run body synchronizes on. */
    public Object load_lock = new Object();

    /**
     * {@code b.a:(Lc;IIIZ)V} — {@code configure_map_load}. Set the map/spawn
     * fields, clear the deferred op, and reset the progress bar.
     */
    public final void configure_map_load(
            GameCanvas the_canvas, int map, int x, int y, boolean saved_spawn) {
        this.canvas = the_canvas;
        this.map_id = map;
        this.spawn_x = x;
        this.spawn_y = y;
        this.deferred_op = -1;
        this.use_saved_spawn = saved_spawn;
        PROGRESS_PERCENT = 0;
    }

    /**
     * {@code b.a:(Lc;I)V} — {@code configure_deferred_op}. Set the deferred
     * canvas op, clear the map fields, and reset the progress bar.
     */
    public final void configure_deferred_op(GameCanvas the_canvas, int op) {
        this.canvas = the_canvas;
        this.deferred_op = op;
        this.map_id = -1;
        this.spawn_x = -1;
        this.spawn_y = -1;
        this.use_saved_spawn = false;
        PROGRESS_PERCENT = 0;
    }

    /**
     * {@code b.run:()V} — either the deferred canvas op ({@code boot_engine}),
     * or: state 3, load the map inside the synchronized block (with the
     * saved-spawn fallback unpacking {@code player_state[0]}), pick the
     * combat-vs-region music, state 6; progress 100 either way.
     */
    public final void run() {
        if (this.deferred_op > 0) {
            this.canvas.boot_engine(this.deferred_op);
        } else {
            this.canvas.set_state(3);
            Thread.yield();
            synchronized (this.load_lock) {
                System.gc();
                if (this.use_saved_spawn) {
                    short saved_x = (short) (GameCanvas.player_state[0] & 0xFFFF);
                    short saved_y = (short) ((GameCanvas.player_state[0] & 0xFFFF0000) >> 16);
                    if (!World.try_load_map(this.map_id, this.spawn_x, this.spawn_y)) {
                        System.gc();
                        World.load_map(0, saved_x, saved_y);
                    }
                } else {
                    World.load_map(this.map_id, this.spawn_x, this.spawn_y);
                }
                if (GameCanvas.active_enemy_count > 0) {
                    if (GameShell.sound_state(2) != 0) {
                        GameShell.stop_all_sounds();
                        GameShell.request_sound(2);
                    }
                } else if (GameShell.sound_state(GameCanvas.region_music_track) != 0) {
                    GameShell.stop_all_sounds();
                    GameShell.request_sound(GameCanvas.region_music_track);
                }
            }
            this.canvas.set_state(6);
        }
        PROGRESS_PERCENT = 100;
    }
}
