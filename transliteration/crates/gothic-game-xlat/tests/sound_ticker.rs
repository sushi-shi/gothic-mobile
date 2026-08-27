//! `d.run` (BackgroundTicker) end-to-end over the real MMAPI sound engine.
//!
//! Increment 2 retired the sound stubs, so a ticker pass runs for real. These
//! tests drive one tick at a time (`run_tick`, the faithful single-pass split of
//! the infinite `d.run` loop) under a deterministic
//! [`VirtualClock`](gothic_jvm::VirtualClock) and assert the **host audio
//! operations** the engine emits (R9: operations reaching the host, not samples).
//! Each assertion is paired with a control that makes it fail (R3).

use gothic_game_xlat::background_ticker::{enqueue_command, run_tick};
use gothic_game_xlat::class_init::class_init_all;
use gothic_game_xlat::shell_sound::{channel_for_sound, init_audio, start_sound};
use gothic_game_xlat::Game;
use gothic_jvm::VirtualClock;
use gothic_me::media::HostAudioOp;

/// A game with the given audio files present and `init_audio` run.
fn game_with_audio(files: &[&str]) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    for f in files {
        g.shell.resources.insert((*f).to_string(), vec![0i8; 4]);
    }
    init_audio(&mut g);
    g
}

fn started_tracks(g: &Game) -> Vec<i32> {
    g.shell
        .media
        .ops()
        .iter()
        .filter_map(|op| match op {
            HostAudioOp::Start { track, .. } => Some(*track),
            _ => None,
        })
        .collect()
}

fn stopped_tracks(g: &Game) -> Vec<i32> {
    g.shell
        .media
        .ops()
        .iter()
        .filter_map(|op| match op {
            HostAudioOp::Stop { track, .. } => Some(*track),
            _ => None,
        })
        .collect()
}

#[test]
fn tick_drains_the_command_queue_into_a_host_play() {
    let clock = VirtualClock::new(0);
    // logical 9 -> fileNumber 20 ("/20.mid"); enqueued directly, so the play
    // routes through play_or_defer_sound -> start_sound (no context gate).
    let mut g = game_with_audio(&["/20.mid"]);
    enqueue_command(&mut g, 9);
    assert_eq!(
        g.background_ticker.command_queue.as_deref(),
        Some(&[9i32][..])
    );

    run_tick(&mut g, &clock);

    // The host was asked to play fileNumber 20, and the queue was drained.
    assert_eq!(started_tracks(&g), vec![20]);
    assert!(g
        .background_ticker
        .command_queue
        .as_deref()
        .unwrap()
        .is_empty());
    // The pass also marked the ticker running and idle between passes.
    assert!(g.background_ticker.thread_running);
    assert!(g.background_ticker.idle);
    assert_eq!(g.background_ticker.tick_count, 1);
}

#[test]
fn tick_does_not_drain_an_aborted_queue() {
    // R3 control for the drain assertion: an aborted queue is left untouched.
    let clock = VirtualClock::new(0);
    let mut g = game_with_audio(&["/20.mid"]);
    enqueue_command(&mut g, 9);
    g.background_ticker.queue_aborted = true;

    run_tick(&mut g, &clock);

    assert!(started_tracks(&g).is_empty());
    // The command is still queued (the drain was skipped).
    assert_eq!(
        g.background_ticker.command_queue.as_deref(),
        Some(&[9i32][..])
    );
}

#[test]
fn tick_fires_a_due_sound_expiry_and_stops_the_host() {
    // logical 9 -> fileNumber 20, duration 906 ms; in-game so an expiry is armed.
    let clock = VirtualClock::new(1000);
    let mut g = game_with_audio(&["/20.mid"]);
    g.shell.in_game = true;
    start_sound(&mut g, 9, &clock);
    let ch = channel_for_sound(&g, 9) as usize;
    assert_eq!(g.shell.sound_channel_state[ch], 0); // playing
    assert_eq!(g.shell.sound_expiry_ms[ch], 1000 + 906);
    g.shell.media.clear_ops();

    // R3 control: a tick BEFORE the deadline does not fire.
    clock.set(1500); // < 1906
    run_tick(&mut g, &clock);
    assert!(stopped_tracks(&g).is_empty());
    assert_eq!(g.shell.sound_channel_state[ch], 0); // still playing

    // A tick past the deadline stops the channel at the host and ends it.
    clock.set(5000); // >= 1906
    run_tick(&mut g, &clock);
    assert_eq!(stopped_tracks(&g), vec![20]);
    assert_eq!(g.shell.sound_channel_state[ch], 2); // ended
    assert_eq!(g.shell.sound_expiry_ms[ch], -1); // deadline cleared
}

#[test]
fn tick_expiry_loop_is_skipped_when_not_in_game() {
    // R3 control for the expiry path: with in_game false, a past deadline is
    // ignored (the menu-music path does not auto-expire on the ticker).
    let clock = VirtualClock::new(1000);
    let mut g = game_with_audio(&["/20.mid"]);
    g.shell.in_game = true;
    start_sound(&mut g, 9, &clock);
    let ch = channel_for_sound(&g, 9) as usize;
    g.shell.media.clear_ops();

    g.shell.in_game = false; // leave the deadline armed but disable the loop
    clock.set(5000);
    run_tick(&mut g, &clock);
    assert!(stopped_tracks(&g).is_empty());
    assert_eq!(g.shell.sound_channel_state[ch], 0); // untouched, still playing
}
