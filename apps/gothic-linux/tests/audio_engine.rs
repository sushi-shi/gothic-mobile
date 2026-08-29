//! THE AUDIO GATE — the sim's MMAPI sound ops reach real PCM on the output graph.
//!
//! The transliteration models MMAPI as a state machine that emits an ordered log of
//! `HostAudioOp`s; the host's [`gothic_linux::audio`] engine renders the selected track
//! to samples. This gate proves the whole path over the REAL `_originals` MIDI:
//!
//!   1. `parse_smf` decodes a shipped `.mid` into a non-empty note stream.
//!   2. THE HEADLINE — a known sound event driven through the REAL sound engine
//!      (`start_sound(logical 1)`, the menu song) selects the correct TRACK (file 1)
//!      and its rendered samples actually REACH THE GRAPH (non-silent PCM), not a
//!      "ready"/selected label. The `started_count` telemetry moves only when a
//!      non-silent track was played.
//!   3. R3 CONTROLS (proven-red shape): an engine that received NO start renders pure
//!      silence, and a `Start` for a track whose `.mid` was never supplied plays
//!      nothing — so the non-silent samples in (2) are caused by the real event + the
//!      real track bytes, not by construction.
//!
//! Reads the baseline JAR from `_originals`; FAILS loudly if absent.

use std::collections::HashMap;
use std::path::PathBuf;

use gothic_jvm::VirtualClock;
use gothic_linux::audio::{parse_smf, AudioEngine};
use gothic_linux::jar::Jar;

use gothic_game_xlat::class_init_all;
use gothic_game_xlat::shell_sound::{init_audio, start_sound};
use gothic_game_xlat::Game;
use gothic_me::media::HostAudioOp;

const SR: usize = gothic_linux::audio::SAMPLE_RATE as usize;

fn baseline_jar() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let originals = dir.join("_originals");
        if originals.is_dir() {
            for entry in std::fs::read_dir(&originals).expect("read _originals") {
                let p = entry.expect("dir entry").path();
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if name.starts_with("Gothic-3-The-Beginning_J2ME_EN_v10") && name.ends_with(".jar")
                {
                    return p;
                }
            }
            panic!("no baseline EN v10 JAR under {}", originals.display());
        }
        if !dir.pop() {
            panic!("could not locate `_originals/` — run `just bootstrap`");
        }
    }
}

/// The seven shipped MIDI music tracks (`00.mid`..`06.mid`) as raw bytes, keyed by the
/// file number the sim's `Start { track }` names.
fn music_tracks() -> HashMap<i32, Vec<u8>> {
    let mut jar = Jar::open(&baseline_jar()).expect("open baseline JAR");
    let mut map = HashMap::new();
    for track in 0..=6 {
        let bytes = jar
            .member_i8(&format!("{track:02}.mid"))
            .unwrap_or_else(|_| panic!("{track:02}.mid must ship in the baseline JAR"));
        map.insert(track, bytes.into_iter().map(|b| b as u8).collect());
    }
    map
}

/// The largest absolute sample magnitude in a rendered buffer.
fn peak(buf: &[f32]) -> f32 {
    buf.iter().fold(0.0f32, |m, &s| m.max(s.abs()))
}

#[test]
fn parse_smf_decodes_a_shipped_mid_into_notes() {
    let tracks = music_tracks();
    for (track, bytes) in &tracks {
        let song = parse_smf(bytes);
        assert!(
            !song.is_empty(),
            "track {track:02}.mid parsed to an empty note stream"
        );
    }
}

/// Build a minimal game whose seven MIDI resources are present (so `build_sound_bank`
/// keeps the music rows) and whose sound engine is initialized, ready to arbitrate.
fn game_with_music(tracks: &HashMap<i32, Vec<u8>>) -> Game {
    let mut g = Game::default();
    class_init_all(&mut g);
    for (track, bytes) in tracks {
        // The sim only needs the resource to EXIST to keep the bank row and emit the
        // Start op; it never renders. The real bytes go to the audio engine below.
        let i8s: Vec<i8> = bytes.iter().map(|&b| b as i8).collect();
        g.shell.resources.insert(format!("/{track:02}.mid"), i8s);
    }
    init_audio(&mut g);
    g
}

/// THE HEADLINE — a known sound event selects the correct track and its samples reach
/// the graph.
#[test]
fn a_known_sound_event_puts_the_correct_track_on_the_audio_graph() {
    let tracks = music_tracks();
    let clock = VirtualClock::new(0);

    // Drive the REAL sound engine: logical sound 1 is the menu song (file number 1).
    let mut g = game_with_music(&tracks);
    start_sound(&mut g, 1, &clock);

    // The sim asked the host to play file 1 (single channel).
    let ops = g.shell.media.ops().to_vec();
    let started: Vec<i32> = ops
        .iter()
        .filter_map(|o| match o {
            HostAudioOp::Start { track, .. } => Some(*track),
            _ => None,
        })
        .collect();
    assert_eq!(
        started,
        vec![1],
        "the menu-song event must start file number 1 on the single channel"
    );

    // Feed those ops to the host audio engine (loaded with the real MIDI bytes) and
    // render half a second: the CORRECT track is selected and real PCM is produced.
    let mut engine = AudioEngine::with_tracks(tracks.clone());
    for op in &ops {
        engine.apply_op(op);
    }
    assert_eq!(
        engine.current_track(),
        Some(1),
        "the engine selected the started track"
    );
    assert_eq!(
        engine.started_count(),
        1,
        "a non-silent track reached the render path (not merely a 'ready' label)"
    );

    let mut buf = vec![0.0f32; SR / 2];
    engine.render(&mut buf);
    let level = peak(&buf);
    assert!(
        level > 0.01,
        "the started track produced no audible samples on the graph (peak {level})"
    );
}

/// R3 CONTROL A — an engine that received no `Start` renders pure silence. So the
/// non-silent samples above are caused by the event, not by the engine.
#[test]
fn without_a_start_the_graph_is_silent() {
    let mut engine = AudioEngine::with_tracks(music_tracks());
    let mut buf = vec![0.0f32; SR / 2];
    engine.render(&mut buf);
    assert_eq!(
        peak(&buf),
        0.0,
        "an engine with no started track must render exact silence"
    );
    assert_eq!(engine.started_count(), 0, "nothing was started");
}

/// R3 CONTROL B — a `Start` for a track whose `.mid` bytes were never supplied plays
/// nothing: the samples in the headline come from the real track bytes, not from the
/// bare act of starting. (Track 9 has no shipped file — the region-music case.)
#[test]
fn starting_a_track_with_no_bytes_is_silent() {
    // An engine that knows only track 1's bytes.
    let mut only_one = HashMap::new();
    only_one.insert(1, music_tracks().remove(&1).unwrap());
    let mut engine = AudioEngine::with_tracks(only_one);

    engine.apply_op(&HostAudioOp::Start {
        player: gothic_me::media::PlayerId(0),
        track: 9,
    });
    assert_eq!(
        engine.current_track(),
        None,
        "a track with no bytes cannot become the playing channel"
    );
    let mut buf = vec![0.0f32; SR / 4];
    engine.render(&mut buf);
    assert_eq!(peak(&buf), 0.0, "no bytes -> no samples");
    assert_eq!(engine.started_count(), 0, "no non-silent track was started");
}

/// A second `Start` on another track REPLACES the first (MMAPI single channel): the
/// graph carries the new track, not a mix.
#[test]
fn a_second_start_replaces_the_channel() {
    let tracks = music_tracks();
    let mut engine = AudioEngine::with_tracks(tracks);
    engine.apply_op(&HostAudioOp::Start {
        player: gothic_me::media::PlayerId(0),
        track: 1,
    });
    engine.apply_op(&HostAudioOp::Start {
        player: gothic_me::media::PlayerId(1),
        track: 3,
    });
    assert_eq!(
        engine.current_track(),
        Some(3),
        "the later Start owns the single channel"
    );
    let mut buf = vec![0.0f32; SR / 2];
    engine.render(&mut buf);
    assert!(peak(&buf) > 0.01, "the replacing track is audible");
}
