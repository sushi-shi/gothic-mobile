//! `d` (BackgroundTicker) — the `Thread` that every ~110 ms fires due sound
//! expiries, drains the queued sound commands, and services the audio pause.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `d` (jadx `d.java`): `enqueue_command` (`a:(I)V`), `stop_track`
//! (`b:(I)V`), `run` (`run:()V`). Numeric shape of `run` (R8):
//! `[iadd, lcmp, lcmp, iinc, iinc]` (the `tick_count++`, the two long expiry
//! comparisons, the two loop counters).

use crate::game::Game;
use crate::stubs;
use gothic_jvm::Clock;

/// `d.a:(I)V` — `enqueue_command`. Lazily create the queue and append the id;
/// clears `queue_aborted` if the ticker is currently idle.
pub fn enqueue_command(g: &mut Game, i: i32) {
    if g.background_ticker.command_queue.is_none() {
        g.background_ticker.command_queue = Some(Vec::new()); // new Vector(1,1)
    }
    if g.background_ticker.idle {
        g.background_ticker.queue_aborted = false;
    }
    g.background_ticker.command_queue.as_mut().unwrap().push(i); // addElement(new Integer(i))
}

/// `d.b:(I)V` — `stop_track`. Stop a channel's player if the id is non-negative.
pub fn stop_track(g: &mut Game, i: i32) {
    if i >= 0 {
        stubs::stop_player(g, i); // HG.t(i)
    }
}

/// `d.run:()V` — the infinite ticker loop: fire due sound expiries (in-game),
/// drain the command queue, service the audio pause, sleep ~110 ms; swallows
/// every exception.
///
/// Faithful control flow around not-yet-ported sound-engine callees; the loop
/// never returns and executing it panics once a stubbed callee is reached (a
/// later Phase-3 increment ports the sound engine). `System.currentTimeMillis()`
/// routes through the injected [`Clock`] (never called literally, per gothic-jvm).
pub fn run(g: &mut Game, clock: &dyn Clock) {
    loop {
        // try { ... } catch (Exception) {}  — modeled by keeping the body panic-free
        // for the not-executed happy path; a real exception would be swallowed here.
        g.background_ticker.tick_count = g.background_ticker.tick_count.wrapping_add(1); // f268a++
        g.background_ticker.idle = false; // c = false
        g.background_ticker.thread_running = true; // b = true
        let size = match g.background_ticker.command_queue.as_ref() {
            Some(q) => q.len() as i32,
            None => 0,
        };
        if g.shell.in_game {
            let now = clock.current_time_millis();
            let mut i = 0;
            while i < g.shell.sound_channel_count {
                let idx = i as usize;
                if g.shell.sound_expiry_ms[idx] > 0
                    && now >= g.shell.sound_expiry_ms[idx]
                    && g.shell.sound_channel_state[idx] != 1
                {
                    g.shell.sound_expiry_ms[idx] = -1;
                    let i2 = g.shell.sound_channels[idx][0];
                    if g.shell.sound_channel_state[idx] == 0 {
                        stubs::stop_sound(g, i2); // HG.s(i2)
                        g.shell.sound_channel_state[idx] = 2;
                        stubs::advance_sound_chain(g, i); // HG.m12a(i)
                    }
                }
                i += 1;
            }
        }
        if size > 0 && !g.shell.audio_paused && !g.background_ticker.queue_aborted {
            let mut i3 = 0;
            while i3 < size {
                let v = g.background_ticker.command_queue.as_ref().unwrap()[0];
                if !g.background_ticker.queue_aborted {
                    stubs::play_or_defer_sound(g, v); // HG.u(v)
                }
                g.background_ticker
                    .command_queue
                    .as_mut()
                    .unwrap()
                    .remove(0);
                i3 += 1;
            }
        }
        if g.shell.audio_paused {
            stubs::pause_all_sounds(g); // HG.p()
        }
        g.background_ticker.idle = true; // c = true
        stubs::host_sleep_ms(110); // sleep(110)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;

    #[test]
    fn enqueue_lazily_creates_queue_and_appends() {
        let mut g = Game::default();
        class_init_all(&mut g);
        assert!(g.background_ticker.command_queue.is_none());
        enqueue_command(&mut g, 5);
        enqueue_command(&mut g, 9);
        assert_eq!(
            g.background_ticker.command_queue.as_ref().unwrap(),
            &vec![5, 9]
        );
    }

    #[test]
    fn enqueue_clears_abort_only_when_idle() {
        let mut g = Game::default();
        class_init_all(&mut g);
        // Not idle: an abort in flight is preserved across an enqueue.
        g.background_ticker.idle = false;
        g.background_ticker.queue_aborted = true;
        enqueue_command(&mut g, 1);
        assert!(g.background_ticker.queue_aborted);
        // Idle: the enqueue clears the abort.
        g.background_ticker.idle = true;
        g.background_ticker.queue_aborted = true;
        enqueue_command(&mut g, 2);
        assert!(!g.background_ticker.queue_aborted);
    }

    #[test]
    fn stop_track_ignores_negative_ids() {
        let mut g = Game::default();
        class_init_all(&mut g);
        // A negative id must NOT reach the (panicking) stop_player stub.
        stop_track(&mut g, -1);
        // Reaching here means the guard held.
    }
}
