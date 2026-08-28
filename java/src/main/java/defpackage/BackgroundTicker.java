package defpackage;

import java.util.Vector;

/**
 * The background audio ticker — obfuscated class {@code d} of the
 * {@code handygames_en_v10} baseline.
 *
 * <p>A {@code Thread} that every ~110 ms fires due sound expiries (in-game),
 * drains the queued sound commands, and services the audio pause. This class
 * is recovered WHOLE — every member below is the reviewed reconstruction of
 * the original body (names from {@code java/reconstruction/symbols.toml}).
 */
public final class BackgroundTicker extends Thread {

    /** {@code d.a:Ljava/util/Vector;} — the queued sound-command ids (lazily created). */
    public static Vector command_queue;

    /** {@code d.b:Z} — whether the ticker thread has started running. */
    public static boolean thread_running = false;

    /** {@code d.a:Z} — abort flag: a drain in progress skips the remaining commands. */
    public static boolean queue_aborted = false;

    /** {@code d.c:Z} — true between ticks (the thread is sleeping/idle). */
    public static boolean idle = false;

    /** {@code d.a:I} — the tick counter. */
    public static int tick_count = 0;

    /**
     * {@code d.a:(I)V} — {@code enqueue_command}. Lazily create the queue and
     * append the id; an enqueue while the ticker is idle clears the abort flag.
     */
    public static void enqueue_command(int id) {
        if (command_queue == null) {
            command_queue = new Vector(1, 1);
        }
        if (idle) {
            queue_aborted = false;
        }
        command_queue.addElement(new Integer(id));
    }

    /** {@code d.b:(I)V} — {@code stop_track}: stop a non-negative id's player. */
    public static void stop_track(int id) {
        if (id >= 0) {
            GameShell.stop_player(id);
        }
    }

    /**
     * {@code d.run:()V} — the infinite ticker loop. Each tick: bump the
     * counter, fire every due in-game sound expiry (stop the still-playing
     * channel, mark it ended, advance its chain), drain the command queue
     * (unless paused or aborted), service the audio pause, and sleep 110 ms.
     * The whole tick body is one swallowed {@code catch (Exception)}.
     */
    public final void run() {
        while (true) {
            try {
                tick_count++;
                idle = false;
                thread_running = true;
                int size = command_queue != null ? command_queue.size() : 0;
                if (GameShell.in_game) {
                    long now = System.currentTimeMillis();
                    for (int i = 0; i < GameShell.sound_channel_count; i++) {
                        if (GameShell.sound_expiry_ms[i] > 0
                                && now >= GameShell.sound_expiry_ms[i]
                                && GameShell.sound_channel_state[i] != 1) {
                            GameShell.sound_expiry_ms[i] = -1;
                            int id = GameShell.sound_channels[i][0];
                            if (GameShell.sound_channel_state[i] == 0) {
                                GameShell.stop_sound(id);
                                GameShell.sound_channel_state[i] = 2;
                                GameShell.advance_sound_chain(i);
                            }
                        }
                    }
                }
                if (size > 0 && !GameShell.audio_paused && !queue_aborted) {
                    for (int i = 0; i < size; i++) {
                        int id = ((Integer) command_queue.elementAt(0)).intValue();
                        if (!queue_aborted) {
                            GameShell.play_or_defer_sound(id);
                        }
                        command_queue.removeElementAt(0);
                    }
                }
                if (GameShell.audio_paused) {
                    GameShell.pause_all_sounds();
                }
                idle = true;
                sleep(110L);
            } catch (Exception exception) {
            }
        }
    }
}
