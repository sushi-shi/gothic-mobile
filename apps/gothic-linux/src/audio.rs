//! Audio output for the native host — a HOST concern (never in the transliteration).
//!
//! The sim models MMAPI (`javax.microedition.media`) as a STATE MACHINE that emits an
//! ordered log of [`HostAudioOp`]s ([`gothic_me::media::MediaRuntime`], owned by
//! `g.shell.media`); it never synthesizes audio. This module is the host end of that
//! contract: it drains those ops each frame and renders the selected track to PCM.
//!
//! **Single channel (MMAPI).** The `HG` sound engine arbitrates to ONE active player
//! at a time (priority + context gating), so this engine plays at most one track: a
//! `Start { track }` selects and plays it, a `Stop` halts it, a later `Start` on
//! another track replaces it. `SetLoopCount`/`SetMediaTime` map onto the one player.
//!
//! **Pure-Rust synthesis, no committed asset (R1).** The game ships seven Standard
//! MIDI files (`00.mid`..`06.mid`). We parse them here (a minimal SMF reader) and
//! render note events through a tiny polyphonic oscillator + envelope — enough to make
//! the music audible and, crucially, to put real PCM samples on the graph a test can
//! assert. No SoundFont is bundled; a richer SoundFont-backed synth could be added
//! behind the same [`AudioEngine`] later, degrading to this built-in synth (or to
//! silence) when none is available.
//!
//! **Graceful device.** [`AudioDevice`] opens a cpal output stream that pulls from the
//! shared engine; if no device/host is available it simply does not start, and the
//! game stays fully playable in silence — audio is never load-bearing for play.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use gothic_me::media::HostAudioOp;

/// The host output sample rate. MIDI is time-based, so any rate works; 44.1 kHz is the
/// device default.
pub const SAMPLE_RATE: u32 = 44_100;

// ===========================================================================
// Standard MIDI File parsing (minimal — note on/off + tempo + end-of-track)
// ===========================================================================

/// A note event resolved to an absolute sample index (at [`SAMPLE_RATE`]).
#[derive(Debug, Clone, Copy)]
struct TimedNote {
    /// Sample at which the event fires.
    sample: u64,
    /// True for note-on (velocity > 0), false for note-off.
    on: bool,
    /// MIDI key 0..127.
    key: u8,
    /// Velocity 0..127 (0 on a note-on means note-off).
    vel: u8,
}

/// A parsed song: note events in sample order and the total length in samples.
#[derive(Debug, Clone, Default)]
pub struct Song {
    notes: Vec<TimedNote>,
    total_samples: u64,
}

impl Song {
    /// Whether the song carries any note events (an empty/parse-failed song is silent).
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }
}

/// A forward, bounds-checked reader over the SMF bytes — every read stays in range or
/// returns `None`, so a truncated/corrupt file never panics (R10).
struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Reader { buf, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let s = self.buf.get(self.pos..end)?;
        self.pos = end;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|s| u16::from_be_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    /// A MIDI variable-length quantity (7 bits per byte, high bit = continue).
    fn vlq(&mut self) -> Option<u32> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let b = self.u8()?;
            value = (value << 7) | u32::from(b & 0x7F);
            if b & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }
}

/// One raw event at an absolute tick (before tempo → sample conversion).
struct RawEvent {
    tick: u64,
    kind: RawKind,
}

enum RawKind {
    NoteOn { key: u8, vel: u8 },
    NoteOff { key: u8 },
    Tempo { us_per_qn: u32 },
}

/// Parse a Standard MIDI File (format 0/1) into a [`Song`] at [`SAMPLE_RATE`]. Returns
/// an empty song for anything malformed — never panics (R10). Only note on/off and
/// tempo meta events are kept; everything else (controllers, program change, sysex,
/// other meta) is correctly skipped so the note stream stays aligned.
pub fn parse_smf(bytes: &[u8]) -> Song {
    parse_smf_inner(bytes).unwrap_or_default()
}

fn parse_smf_inner(bytes: &[u8]) -> Option<Song> {
    let mut r = Reader::new(bytes);
    if r.take(4)? != b"MThd" {
        return None;
    }
    let header_len = r.u32()?;
    if header_len < 6 {
        return None;
    }
    let _format = r.u16()?;
    let ntrks = r.u16()?;
    let division = r.u16()?;
    // Skip any extra header bytes beyond the standard 6.
    r.take(header_len as usize - 6)?;
    // SMPTE division (high bit set) is not used by these files; treat it as unsupported.
    if division & 0x8000 != 0 || division == 0 {
        return None;
    }
    let ticks_per_qn = u64::from(division);

    // Merge every track's events onto one absolute-tick timeline.
    let mut raw: Vec<RawEvent> = Vec::new();
    for _ in 0..ntrks {
        if r.take(4)? != b"MTrk" {
            return None;
        }
        let len = r.u32()? as usize;
        let start = r.pos;
        let end = start.checked_add(len)?;
        if end > bytes.len() {
            return None;
        }
        let mut tr = Reader::new(&bytes[start..end]);
        let mut tick: u64 = 0;
        let mut running_status: u8 = 0;
        while let Some(delta) = tr.vlq() {
            tick += u64::from(delta);
            let Some(mut status) = tr.u8() else { break };
            if status < 0x80 {
                // Running status: reuse the previous status byte; `status` was data.
                tr.pos -= 1;
                status = running_status;
                if status < 0x80 {
                    break;
                }
            } else if status < 0xF0 {
                running_status = status;
            }
            match status & 0xF0 {
                0x80 => {
                    let key = tr.u8()?;
                    let _vel = tr.u8()?;
                    raw.push(RawEvent {
                        tick,
                        kind: RawKind::NoteOff { key },
                    });
                }
                0x90 => {
                    let key = tr.u8()?;
                    let vel = tr.u8()?;
                    raw.push(RawEvent {
                        tick,
                        kind: if vel == 0 {
                            RawKind::NoteOff { key }
                        } else {
                            RawKind::NoteOn { key, vel }
                        },
                    });
                }
                // Two-data-byte channel messages we ignore (but must consume).
                0xA0 | 0xB0 | 0xE0 => {
                    tr.u8()?;
                    tr.u8()?;
                }
                // One-data-byte channel messages.
                0xC0 | 0xD0 => {
                    tr.u8()?;
                }
                0xF0 => match status {
                    0xFF => {
                        let meta = tr.u8()?;
                        let n = tr.vlq()? as usize;
                        let data = tr.take(n)?;
                        if meta == 0x51 && data.len() == 3 {
                            let us =
                                ((data[0] as u32) << 16) | ((data[1] as u32) << 8) | data[2] as u32;
                            raw.push(RawEvent {
                                tick,
                                kind: RawKind::Tempo { us_per_qn: us },
                            });
                        }
                        // 0x2F end-of-track ends this track's stream.
                        if meta == 0x2F {
                            break;
                        }
                    }
                    0xF0 | 0xF7 => {
                        let n = tr.vlq()? as usize;
                        tr.take(n)?;
                    }
                    _ => break,
                },
                _ => break,
            }
        }
        r.pos = end;
    }

    // Stable-sort by tick so tempo changes at a tick apply before notes at that tick.
    raw.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| tempo_first(&a.kind).cmp(&tempo_first(&b.kind)))
    });

    // Second pass: accumulate seconds across tempo segments → sample indices.
    let mut notes: Vec<TimedNote> = Vec::new();
    let mut cur_tick: u64 = 0;
    let mut cur_sample: f64 = 0.0;
    let mut us_per_qn: f64 = 500_000.0; // MIDI default (120 BPM)
    let sr = f64::from(SAMPLE_RATE);
    let mut max_sample: u64 = 0;
    for ev in &raw {
        let dtick = ev.tick.saturating_sub(cur_tick);
        if dtick > 0 {
            let secs = (dtick as f64) * (us_per_qn / 1_000_000.0) / (ticks_per_qn as f64);
            cur_sample += secs * sr;
            cur_tick = ev.tick;
        }
        let sample = cur_sample as u64;
        max_sample = max_sample.max(sample);
        match ev.kind {
            RawKind::Tempo { us_per_qn: t } => us_per_qn = f64::from(t),
            RawKind::NoteOn { key, vel } => notes.push(TimedNote {
                sample,
                on: true,
                key,
                vel,
            }),
            RawKind::NoteOff { key } => notes.push(TimedNote {
                sample,
                on: false,
                key,
                vel: 0,
            }),
        }
    }
    // A short tail so the last note's release is audible.
    Some(Song {
        notes,
        total_samples: max_sample + u64::from(SAMPLE_RATE) / 2,
    })
}

fn tempo_first(k: &RawKind) -> u8 {
    match k {
        RawKind::Tempo { .. } => 0,
        _ => 1,
    }
}

// ===========================================================================
// Synthesis — a tiny polyphonic oscillator with a linear attack/release envelope
// ===========================================================================

/// One sounding note.
#[derive(Clone, Copy)]
struct Voice {
    key: u8,
    phase: f32,
    inc: f32,
    /// Target amplitude while held (from velocity).
    level: f32,
    /// Current envelope value 0..level.
    env: f32,
    /// True once the note-off arrived (envelope releasing to 0).
    releasing: bool,
}

/// The MIDI frequency for a key: `440 * 2^((key-69)/12)`.
fn key_freq(key: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(key) - 69.0) / 12.0)
}

/// Plays one [`Song`], advancing an internal sample cursor and mixing active voices.
/// Sample-accurate: events fire at their sample index as the cursor passes them.
struct Player {
    song: Song,
    cursor: u64,
    ev_idx: usize,
    voices: Vec<Voice>,
    /// Remaining loops (`i32::MAX` for indefinite). Decrements when the song wraps.
    loops_left: i32,
    finished: bool,
}

impl Player {
    fn new(song: Song, loop_count: i32) -> Self {
        Player {
            song,
            cursor: 0,
            ev_idx: 0,
            voices: Vec::new(),
            loops_left: if loop_count <= 0 {
                i32::MAX
            } else {
                loop_count
            },
            finished: false,
        }
    }

    fn rewind(&mut self) {
        self.cursor = 0;
        self.ev_idx = 0;
        self.voices.clear();
    }

    /// The attack/release rate (per sample) — ~8 ms ramps.
    const ENV_RATE: f32 = 1.0 / (0.008 * SAMPLE_RATE as f32);

    /// Render `out.len()` mono samples, ADDING into `out`. Returns false once the song
    /// (and its loops) is exhausted and no voice is sounding.
    fn render_add(&mut self, out: &mut [f32]) -> bool {
        if self.finished {
            return false;
        }
        for slot in out.iter_mut() {
            // Fire every event scheduled at or before the cursor.
            while self.ev_idx < self.song.notes.len()
                && self.song.notes[self.ev_idx].sample <= self.cursor
            {
                let n = self.song.notes[self.ev_idx];
                if n.on {
                    self.voices.push(Voice {
                        key: n.key,
                        phase: 0.0,
                        inc: key_freq(n.key) / SAMPLE_RATE as f32,
                        level: (f32::from(n.vel) / 127.0) * 0.20,
                        env: 0.0,
                        releasing: false,
                    });
                } else if let Some(v) = self
                    .voices
                    .iter_mut()
                    .find(|v| v.key == n.key && !v.releasing)
                {
                    v.releasing = true;
                }
                self.ev_idx += 1;
            }

            // Mix and advance the voices.
            let mut sample = 0.0f32;
            for v in self.voices.iter_mut() {
                if v.releasing {
                    v.env -= Self::ENV_RATE * v.level;
                } else if v.env < v.level {
                    v.env += Self::ENV_RATE * v.level;
                    v.env = v.env.min(v.level);
                }
                // A soft triangle-ish tone (sine is fine; cheap and band-limited).
                let s = (v.phase * std::f32::consts::TAU).sin();
                sample += s * v.env.max(0.0);
                v.phase += v.inc;
                if v.phase >= 1.0 {
                    v.phase -= 1.0;
                }
            }
            self.voices.retain(|v| !(v.releasing && v.env <= 0.0));
            *slot += sample;

            // Advance the cursor; wrap at end for loops.
            self.cursor += 1;
            if self.cursor >= self.song.total_samples && self.ev_idx >= self.song.notes.len() {
                if self.loops_left != i32::MAX {
                    self.loops_left -= 1;
                }
                if self.loops_left <= 0 {
                    self.finished = self.voices.is_empty();
                    if self.finished {
                        return false;
                    }
                } else {
                    self.rewind();
                }
            }
        }
        true
    }
}

// ===========================================================================
// The engine — HostAudioOp-driven, single channel
// ===========================================================================

/// Renders the sim's audio: consumes [`HostAudioOp`]s to select/start/stop the one
/// active track and renders it to PCM. Holds the parsed songs for every track it has
/// seen. Cheap to construct with no songs (a silent host).
#[derive(Default)]
pub struct AudioEngine {
    /// Parsed songs by track (file number). Filled lazily from `raw` on first play.
    songs: HashMap<i32, Song>,
    /// Raw `.mid` bytes by track, supplied by the host at boot.
    raw: HashMap<i32, Vec<u8>>,
    /// The one active player (MMAPI single channel).
    current: Option<(i32, Player)>,
    /// Loop count requested for the next `Start` (MMAPI `setLoopCount`).
    pending_loops: i32,
    /// Count of tracks whose samples have actually reached the graph (gate telemetry).
    started_count: u64,
    /// Changes whenever an external transport operation invalidates already-rendered
    /// look-ahead. The device resampler uses it to prevent a buffered sample from the
    /// previous track/position leaking across Start, Stop, or rewind.
    transport_generation: u64,
}

impl AudioEngine {
    /// A silent engine with no tracks (used when audio is off).
    pub fn new() -> Self {
        Self::default()
    }

    /// An engine that can play the given raw `.mid` payloads, keyed by track (file
    /// number). Parsing is deferred to first play so construction is cheap.
    pub fn with_tracks(raw: HashMap<i32, Vec<u8>>) -> Self {
        AudioEngine {
            raw,
            ..Self::default()
        }
    }

    /// The parsed song for `track`, parsing and caching its raw bytes on first use.
    fn song_for(&mut self, track: i32) -> Option<Song> {
        if let Some(s) = self.songs.get(&track) {
            return Some(s.clone());
        }
        let bytes = self.raw.get(&track)?;
        let song = parse_smf(bytes);
        self.songs.insert(track, song.clone());
        Some(song)
    }

    /// Apply one host audio operation. Only the operations that reach the device
    /// (`Start`, `Stop`, `SetLoopCount`, `SetMediaTime` rewind) change playback; the
    /// lifecycle ops (`Create`/`Realize`/`Prefetch`/…) are state the sim already
    /// tracks and need nothing here.
    pub fn apply_op(&mut self, op: &HostAudioOp) {
        match op {
            HostAudioOp::SetLoopCount { count, .. } => self.pending_loops = *count,
            HostAudioOp::Start { track, .. } => self.start(*track),
            HostAudioOp::Stop { track, .. } => {
                if matches!(&self.current, Some((t, _)) if t == track) {
                    self.current = None;
                    self.transport_generation = self.transport_generation.wrapping_add(1);
                }
            }
            HostAudioOp::SetMediaTime {
                media_time_us: 0, ..
            } => {
                if let Some((_, p)) = self.current.as_mut() {
                    p.rewind();
                    self.transport_generation = self.transport_generation.wrapping_add(1);
                }
            }
            _ => {}
        }
    }

    /// Select and start `track` (replacing any current one — single channel). A track
    /// with no parseable notes plays nothing but still becomes current.
    fn start(&mut self, track: i32) {
        self.transport_generation = self.transport_generation.wrapping_add(1);
        let loops = self.pending_loops;
        self.pending_loops = 1;
        match self.song_for(track) {
            Some(song) => {
                if !song.is_empty() {
                    self.started_count += 1;
                }
                self.current = Some((track, Player::new(song, loops)));
            }
            // No bytes for this track: nothing to play, but honour the channel switch.
            None => self.current = None,
        }
    }

    /// The track currently selected for playback, if any.
    pub fn current_track(&self) -> Option<i32> {
        self.current.as_ref().map(|(t, _)| *t)
    }

    /// How many times a non-silent track has been started (the samples actually
    /// reached the render path). Gate telemetry — a "ready" label would not move this.
    pub fn started_count(&self) -> u64 {
        self.started_count
    }

    /// Monotonic transport epoch for a stateful device-rate adapter.
    pub fn transport_generation(&self) -> u64 {
        self.transport_generation
    }

    /// Render `out.len()` mono samples of the current track into `out` (OVERWRITING).
    /// Silence when nothing is playing. This is the graph the device pulls from and the
    /// gate inspects.
    pub fn render(&mut self, out: &mut [f32]) {
        for s in out.iter_mut() {
            *s = 0.0;
        }
        let done = match self.current.as_mut() {
            Some((_, p)) => !p.render_add(out),
            None => false,
        };
        if done {
            self.current = None;
        }
    }
}

/// Streaming linear resampler from the engine's fixed [`SAMPLE_RATE`] to one
/// device rate. It retains both fractional phase and source look-ahead across
/// callbacks. That continuity is load-bearing: independently rendering
/// `ceil(frames * ratio) + 2` source samples per callback discards the unused tail,
/// advancing the song too far and producing both a sharp pitch and periodic cracks.
#[derive(Debug)]
pub struct OutputResampler {
    ratio: f64,
    phase: f64,
    source: Vec<f32>,
    seen_generation: u64,
}

impl OutputResampler {
    /// Construct an adapter for `device_rate` frames per second.
    pub fn new(device_rate: u32) -> Self {
        assert!(device_rate > 0, "audio device rate must be positive");
        OutputResampler {
            ratio: SAMPLE_RATE as f64 / device_rate as f64,
            phase: 0.0,
            source: Vec::new(),
            seen_generation: u64::MAX,
        }
    }

    /// Render device-rate mono frames while advancing the engine by exactly the
    /// consumed source duration. Callback partitioning does not change the result.
    pub fn render(&mut self, engine: &mut AudioEngine, out: &mut [f32]) {
        let generation = engine.transport_generation();
        if generation != self.seen_generation {
            self.source.clear();
            self.phase = 0.0;
            self.seen_generation = generation;
        }
        if out.is_empty() {
            return;
        }

        // Generate through the next callback boundary, retaining at least one source
        // sample after the consumed prefix for the following interpolation.
        let next_position = self.phase + out.len() as f64 * self.ratio;
        let last_position = self.phase + (out.len() - 1) as f64 * self.ratio;
        let required = (next_position.floor() as usize + 1).max(last_position.floor() as usize + 2);
        if self.source.len() < required {
            let old_len = self.source.len();
            self.source.resize(required, 0.0);
            engine.render(&mut self.source[old_len..]);
        }

        let mut position = self.phase;
        for slot in out {
            let index = position.floor() as usize;
            let fraction = (position - index as f64) as f32;
            let a = self.source[index];
            let b = self.source[index + 1];
            *slot = a + (b - a) * fraction;
            position += self.ratio;
        }

        let consumed = next_position.floor() as usize;
        self.source.copy_within(consumed.., 0);
        self.source.truncate(self.source.len() - consumed);
        self.phase = next_position - consumed as f64;
    }

    fn clear(&mut self) {
        self.source.clear();
        self.phase = 0.0;
        self.seen_generation = u64::MAX;
    }
}

// ===========================================================================
// Device output (cpal) — graceful; never load-bearing for play
// ===========================================================================

/// A live cpal output stream pulling mono samples from a shared [`AudioEngine`]. Held
/// by the host; dropping it stops the stream. Construction NEVER fails the game — when
/// no audio host/device is available it returns an engine handle with no stream, and
/// the game runs in silence.
pub struct AudioDevice {
    engine: Arc<Mutex<AudioEngine>>,
    // The live stream; `None` when no device could be opened (silent, still playable).
    _stream: Option<cpal::Stream>,
}

impl AudioDevice {
    /// Open the default output device and start pulling from a fresh engine seeded with
    /// `raw` tracks. Any failure degrades to a silent, stream-less handle.
    pub fn open(raw: HashMap<i32, Vec<u8>>) -> AudioDevice {
        let engine = Arc::new(Mutex::new(AudioEngine::with_tracks(raw)));
        let stream = Self::try_open_stream(Arc::clone(&engine));
        if stream.is_none() {
            eprintln!("gothic-linux: no audio output device — running silent");
        }
        AudioDevice {
            engine,
            _stream: stream,
        }
    }

    fn try_open_stream(engine: Arc<Mutex<AudioEngine>>) -> Option<cpal::Stream> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let sample_format = supported.sample_format();
        let channels = supported.channels() as usize;
        let device_rate = supported.sample_rate().0;
        let config = supported.config();
        let err = |e| eprintln!("gothic-linux: audio stream error: {e}");

        // Fill one device callback's worth of interleaved samples of type `T` from the
        // engine's mono graph, written through `write` (per-sample f32 → T). Factored
        // out because the device's native format is NOT always f32 — on ALSA it is often
        // i16, and building an f32 stream on an i16 device fails, which silently degraded
        // the whole game to no audio (the "device opened but nothing audible" bug).
        fn filler<T: cpal::Sample>(
            engine: Arc<Mutex<AudioEngine>>,
            channels: usize,
            device_rate: u32,
            write: impl Fn(f32) -> T + Send + 'static,
        ) -> impl FnMut(&mut [T], &cpal::OutputCallbackInfo) + Send + 'static {
            let mut mono: Vec<f32> = Vec::new();
            let mut resampler = OutputResampler::new(device_rate);
            move |data: &mut [T], _| {
                let ch = channels.max(1);
                let frames = data.len() / ch;
                mono.resize(frames, 0.0);
                if let Ok(mut e) = engine.lock() {
                    resampler.render(&mut e, &mut mono);
                } else {
                    mono.iter_mut().for_each(|s| *s = 0.0);
                    resampler.clear();
                }
                for (frame, sample) in data.chunks_mut(ch).zip(&mono) {
                    let v = write(*sample);
                    for slot in frame.iter_mut() {
                        *slot = v;
                    }
                }
            }
        }

        let stream = match sample_format {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config,
                filler(Arc::clone(&engine), channels, device_rate, |v| v),
                err,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &config,
                filler(Arc::clone(&engine), channels, device_rate, f32_to_i16),
                err,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                &config,
                filler(Arc::clone(&engine), channels, device_rate, f32_to_u16),
                err,
                None,
            ),
            other => {
                eprintln!(
                    "gothic-linux: unsupported audio sample format {other:?} — running silent"
                );
                return None;
            }
        }
        .ok()?;
        stream.play().ok()?;
        Some(stream)
    }

    /// The shared engine — the host feeds it [`HostAudioOp`]s each frame.
    pub fn engine(&self) -> &Arc<Mutex<AudioEngine>> {
        &self.engine
    }
}

/// Convert one engine sample (nominally `-1.0..=1.0`) to signed 16-bit PCM. Used when
/// the output device's native format is `I16` (common on ALSA) — building an f32 stream
/// on such a device fails, which is exactly how "the device opened but nothing is
/// audible" happened.
pub(crate) fn f32_to_i16(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
}

/// Convert one engine sample to unsigned 16-bit PCM (device native format `U16`).
pub(crate) fn f32_to_u16(v: f32) -> u16 {
    ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16
}

#[cfg(test)]
mod format_tests {
    use super::*;

    fn a4_track() -> HashMap<i32, Vec<u8>> {
        // Format-0, 480 ticks/quarter: A4 on at tick 0, off at tick 480.
        let bytes = vec![
            b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 0, 0, 1, 1, 0xE0, b'M', b'T', b'r', b'k', 0, 0,
            0, 13, 0, 0x90, 69, 127, 0x83, 0x60, 0x80, 69, 0, 0, 0xFF, 0x2F, 0,
        ];
        HashMap::from([(0, bytes)])
    }

    fn started_a4() -> AudioEngine {
        let mut engine = AudioEngine::with_tracks(a4_track());
        engine.apply_op(&HostAudioOp::Start {
            player: gothic_me::media::PlayerId(0),
            track: 0,
        });
        engine
    }

    fn positive_crossing_hz(samples: &[f32], rate: u32) -> f64 {
        let skip = rate as usize / 20; // skip the attack's first 50 ms
        let window = &samples[skip..];
        let crossings: Vec<usize> = window
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| pair[0] <= 0.0 && pair[1] > 0.0)
            .map(|(index, _)| index)
            .collect();
        let periods = crossings.len().saturating_sub(1);
        periods as f64 * rate as f64
            / (crossings.last().unwrap() - crossings.first().unwrap()) as f64
    }

    /// The device-format conversions must carry a non-silent f32 signal through to a
    /// non-silent i16/u16 signal. A conversion that flattened the audio (the failure the
    /// f32-only stream produced by simply not opening) would leave the samples at their
    /// zero level — this catches that.
    #[test]
    fn non_silent_f32_survives_the_device_format_conversions() {
        // A loud-ish sample and silence.
        assert!(f32_to_i16(0.5).abs() > 1000, "i16 conversion went silent");
        assert!(f32_to_i16(-0.5).abs() > 1000, "i16 conversion went silent");
        assert_eq!(f32_to_i16(0.0), 0, "silence must stay silent (i16)");
        // U16 is offset-binary: silence maps to mid-scale (~32768), a loud sample away.
        let mid = f32_to_u16(0.0) as i32;
        assert!(
            (mid - 32768).abs() <= 1,
            "u16 silence must sit at mid-scale"
        );
        assert!(
            (f32_to_u16(0.5) as i32 - mid).abs() > 1000,
            "u16 conversion went silent"
        );
        // Clamping keeps out-of-range input from wrapping to a quiet value.
        assert_eq!(f32_to_i16(9.0), i16::MAX, "over-range must clamp, not wrap");
    }

    #[test]
    fn streaming_resampler_preserves_a4_pitch_at_48khz() {
        let mut engine = started_a4();
        let mut resampler = OutputResampler::new(48_000);
        let mut out = vec![0.0; 48_000 * 2 / 5];
        resampler.render(&mut engine, &mut out);
        let hz = positive_crossing_hz(&out, 48_000);
        assert!(
            (hz - 440.0).abs() < 2.0,
            "A4 changed pitch during 44.1->48 kHz conversion: {hz:.2} Hz"
        );
    }

    #[test]
    fn resampling_is_independent_of_device_callback_partitioning() {
        let frames = 12_000;
        let mut whole_engine = started_a4();
        let mut whole_resampler = OutputResampler::new(48_000);
        let mut whole = vec![0.0; frames];
        whole_resampler.render(&mut whole_engine, &mut whole);

        let mut split_engine = started_a4();
        let mut split_resampler = OutputResampler::new(48_000);
        let mut split = Vec::with_capacity(frames);
        let sizes = [1usize, 7, 64, 127, 509, 31];
        let mut part = 0;
        while split.len() < frames {
            let count = sizes[part % sizes.len()].min(frames - split.len());
            let mut buf = vec![0.0; count];
            split_resampler.render(&mut split_engine, &mut buf);
            split.extend(buf);
            part += 1;
        }

        let max_error = whole
            .iter()
            .zip(&split)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            max_error < 1.0e-5,
            "callback boundaries changed the waveform (max error {max_error})"
        );
    }

    #[test]
    fn former_per_callback_tail_discard_is_a_proven_sharp_pitch_control() {
        // Recreate the removed algorithm as a red-control calculation: it rendered
        // ceil(frames*ratio)+2 source samples, selected only part of them, then threw
        // the rest away at every callback boundary.
        let rate = 48_000u32;
        let ratio = SAMPLE_RATE as f64 / rate as f64;
        let mut engine = started_a4();
        let mut old = Vec::new();
        let mut frac = 0.0;
        while old.len() < rate as usize * 2 / 5 {
            let frames = 128usize.min(rate as usize * 2 / 5 - old.len());
            let need = (frames as f64 * ratio).ceil() as usize + 2;
            let mut source = vec![0.0; need];
            engine.render(&mut source);
            let mut position = frac;
            for _ in 0..frames {
                old.push(source[position as usize]);
                position += ratio;
            }
            frac = position - position.floor();
        }
        let hz = positive_crossing_hz(&old, rate);
        assert!(
            hz > 446.0,
            "the removed tail-discard control should expose its pitch defect ({hz:.2} Hz)"
        );
    }
}
