//! `javax.microedition.media` (MMAPI) — the `Player`/`Manager` state model the
//! `HG` sound engine drives, as idiomatic Rust whose *observable* behavior
//! matches the Java ME contract.
//!
//! **R9 — model the channel as STATE, emit host operations; never synthesize
//! audio.** A real MMAPI `Player` owns one audio stream; `getState()` walks the
//! lifecycle `UNREALIZED → REALIZED → PREFETCHED → STARTED` (and `CLOSED`), and
//! the transitions that actually reach the device — `start()` (play),
//! `stop()`, `setMediaTime(0)` (rewind) — are recorded here as [`HostAudioOp`]s
//! the host later renders. Decode/output is the host's job; this module models
//! the STATE MACHINE and what the host is asked to do, matching a device where a
//! `start()` that follows a `stop()` + `setMediaTime(0)` rewinds the same buffer
//! rather than spawning a process.
//!
//! Object references become handles into an arena the runtime owns (R10):
//! [`Manager::create_player`] returns a [`PlayerId`] into [`MediaRuntime`]; the
//! ordered op sink has ONE owner (the runtime), so a caller can assert the exact
//! sequence of operations reaching the host (R4).
//!
//! Types are strict (R10): the state is an enum (no raw ints stored), and
//! `getState()` projects it to the MMAPI integer the game compares against.

use gothic_jvm::JavaError;

/// The MMAPI `Player` lifecycle states. The integer each maps to (via
/// [`PlayerState::as_mmapi_int`]) is the value `Player.getState()` returns and
/// the game compares against literally (`0`, `100`, `200`, `300`, `400`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerState {
    /// `Player.CLOSED` (0) — released; no further calls except `close()`.
    Closed,
    /// `Player.UNREALIZED` (100) — created, not yet realized.
    Unrealized,
    /// `Player.REALIZED` (200) — media located; not prefetched.
    Realized,
    /// `Player.PREFETCHED` (300) — buffered and ready to start.
    Prefetched,
    /// `Player.STARTED` (400) — actively playing.
    Started,
}

impl PlayerState {
    /// The integer `Player.getState()` returns for this state.
    pub fn as_mmapi_int(self) -> i32 {
        match self {
            PlayerState::Closed => 0,
            PlayerState::Unrealized => 100,
            PlayerState::Realized => 200,
            PlayerState::Prefetched => 300,
            PlayerState::Started => 400,
        }
    }
}

/// `Player.TIME_UNKNOWN`.
pub const TIME_UNKNOWN: i64 = -1;

/// A handle into the [`MediaRuntime`] player arena — a `javax...media.Player`
/// reference (R10). `Copy`, like a Java reference held in an `Object[]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerId(pub usize);

/// One operation the state model asks the host to perform. R9: these are what
/// reaches the audio device; a test asserts this sequence instead of samples.
/// `track` is the file number the player was created for (what the host plays).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostAudioOp {
    /// `Manager.createPlayer` — a player for `track` (file number) with `mime`.
    Create {
        player: PlayerId,
        track: i32,
        mime: String,
    },
    /// `realize()` — media located (no sound).
    Realize { player: PlayerId },
    /// `prefetch()` — buffered ready (no sound).
    Prefetch { player: PlayerId },
    /// `setLoopCount(count)`.
    SetLoopCount { player: PlayerId, count: i32 },
    /// `setMediaTime(us)` — a rewind is `us == 0`.
    SetMediaTime {
        player: PlayerId,
        media_time_us: i64,
    },
    /// `start()` — begin playing `track` (the audible op).
    Start { player: PlayerId, track: i32 },
    /// `stop()` — halt `track` (the audible op).
    Stop { player: PlayerId, track: i32 },
    /// `deallocate()` — release device resources back to REALIZED.
    Deallocate { player: PlayerId },
    /// `close()` — release the player entirely.
    Close { player: PlayerId },
}

/// One player in the arena.
#[derive(Debug, Clone)]
struct PlayerCell {
    state: PlayerState,
    /// The file number the player renders (what the host plays).
    track: i32,
    loop_count: i32,
    media_time_us: i64,
    /// `getDuration()`; `TIME_UNKNOWN` unless the host reports one.
    duration_us: i64,
    /// Whether a `PlayerListener` is attached (the game routes end-of-media /
    /// stopped events back through `HG.playerUpdate` when so).
    has_listener: bool,
}

/// The `javax.microedition.media` runtime: the player arena plus the single
/// ordered host-operation sink (R4). Held by the game shell like any other
/// device-runtime surface.
#[derive(Debug, Default)]
pub struct MediaRuntime {
    players: Vec<PlayerCell>,
    ops: Vec<HostAudioOp>,
}

fn illegal_state(what: &'static str) -> JavaError {
    JavaError::Media(what.to_string())
}

impl MediaRuntime {
    /// A fresh runtime with no players and an empty op log.
    pub fn new() -> Self {
        Self::default()
    }

    // --- host-op sink (R4: one owner) --------------------------------------

    /// The ops emitted so far, in order.
    pub fn ops(&self) -> &[HostAudioOp] {
        &self.ops
    }

    /// Take (and clear) the emitted ops — e.g. between test phases.
    pub fn drain_ops(&mut self) -> Vec<HostAudioOp> {
        std::mem::take(&mut self.ops)
    }

    /// Clear the op log without reading it.
    pub fn clear_ops(&mut self) {
        self.ops.clear();
    }

    fn cell(&self, p: PlayerId) -> Result<&PlayerCell, JavaError> {
        self.players.get(p.0).ok_or(JavaError::NullPointer)
    }

    fn cell_mut(&mut self, p: PlayerId) -> Result<&mut PlayerCell, JavaError> {
        self.players.get_mut(p.0).ok_or(JavaError::NullPointer)
    }

    // --- Manager -----------------------------------------------------------

    /// `Manager.createPlayer(InputStream, mime)` — a new player for `track` (the
    /// sound's file number) in the `UNREALIZED` state, as the game then
    /// `realize()`s and `prefetch()`es it. Returns its handle.
    pub fn create_player(&mut self, track: i32, mime: &str) -> PlayerId {
        let id = PlayerId(self.players.len());
        self.players.push(PlayerCell {
            state: PlayerState::Unrealized,
            track,
            loop_count: 1,
            media_time_us: 0,
            duration_us: TIME_UNKNOWN,
            has_listener: false,
        });
        self.ops.push(HostAudioOp::Create {
            player: id,
            track,
            mime: mime.to_string(),
        });
        id
    }

    /// The file number (`track`) a player renders.
    pub fn track_of(&self, p: PlayerId) -> Result<i32, JavaError> {
        Ok(self.cell(p)?.track)
    }

    // --- Player lifecycle --------------------------------------------------

    /// `getState()`.
    pub fn get_state(&self, p: PlayerId) -> Result<i32, JavaError> {
        Ok(self.cell(p)?.state.as_mmapi_int())
    }

    /// `getDuration()` in microseconds (`TIME_UNKNOWN` unless the host set one).
    pub fn get_duration(&self, p: PlayerId) -> Result<i64, JavaError> {
        Ok(self.cell(p)?.duration_us)
    }

    /// Host hook: report a real media duration (microseconds) for a player.
    pub fn set_duration(&mut self, p: PlayerId, duration_us: i64) -> Result<(), JavaError> {
        self.cell_mut(p)?.duration_us = duration_us;
        Ok(())
    }

    /// `addPlayerListener(...)` — the game passes itself; here we only record
    /// that end-of-media / stopped events should route back to the game.
    pub fn add_player_listener(&mut self, p: PlayerId) -> Result<(), JavaError> {
        self.cell_mut(p)?.has_listener = true;
        Ok(())
    }

    /// Whether a listener is attached.
    pub fn has_listener(&self, p: PlayerId) -> Result<bool, JavaError> {
        Ok(self.cell(p)?.has_listener)
    }

    /// `realize()` — `UNREALIZED → REALIZED`; a no-op at or past REALIZED;
    /// `IllegalStateException` on a closed player.
    pub fn realize(&mut self, p: PlayerId) -> Result<(), JavaError> {
        let c = self.cell_mut(p)?;
        if c.state == PlayerState::Closed {
            return Err(illegal_state("realize on CLOSED"));
        }
        if c.state == PlayerState::Unrealized {
            c.state = PlayerState::Realized;
        }
        self.ops.push(HostAudioOp::Realize { player: p });
        Ok(())
    }

    /// `prefetch()` — realizes if needed, then `→ PREFETCHED`; a no-op when
    /// already prefetched or started; `IllegalStateException` on a closed player.
    pub fn prefetch(&mut self, p: PlayerId) -> Result<(), JavaError> {
        let c = self.cell_mut(p)?;
        match c.state {
            PlayerState::Closed => return Err(illegal_state("prefetch on CLOSED")),
            PlayerState::Unrealized | PlayerState::Realized => {
                c.state = PlayerState::Prefetched;
            }
            PlayerState::Prefetched | PlayerState::Started => {}
        }
        self.ops.push(HostAudioOp::Prefetch { player: p });
        Ok(())
    }

    /// `setLoopCount(n)` — legal only before `start()`; `IllegalStateException`
    /// when STARTED or CLOSED.
    pub fn set_loop_count(&mut self, p: PlayerId, count: i32) -> Result<(), JavaError> {
        let c = self.cell_mut(p)?;
        if matches!(c.state, PlayerState::Started | PlayerState::Closed) {
            return Err(illegal_state("setLoopCount when STARTED/CLOSED"));
        }
        c.loop_count = count;
        self.ops
            .push(HostAudioOp::SetLoopCount { player: p, count });
        Ok(())
    }

    /// `start()` — prefetches if needed, then `→ STARTED` and asks the host to
    /// play. A no-op (no op emitted) if already STARTED. `IllegalStateException`
    /// on a closed player.
    pub fn start(&mut self, p: PlayerId) -> Result<(), JavaError> {
        let (track, was_started) = {
            let c = self.cell_mut(p)?;
            if c.state == PlayerState::Closed {
                return Err(illegal_state("start on CLOSED"));
            }
            let was = c.state == PlayerState::Started;
            if !was {
                c.state = PlayerState::Started;
            }
            (c.track, was)
        };
        if !was_started {
            self.ops.push(HostAudioOp::Start { player: p, track });
        }
        Ok(())
    }

    /// `stop()` — `STARTED → PREFETCHED` and asks the host to halt. A no-op (no
    /// op emitted) if not started. `IllegalStateException` on a closed player.
    pub fn stop(&mut self, p: PlayerId) -> Result<(), JavaError> {
        let (track, was_started) = {
            let c = self.cell_mut(p)?;
            if c.state == PlayerState::Closed {
                return Err(illegal_state("stop on CLOSED"));
            }
            let was = c.state == PlayerState::Started;
            if was {
                c.state = PlayerState::Prefetched;
            }
            (c.track, was)
        };
        if was_started {
            self.ops.push(HostAudioOp::Stop { player: p, track });
        }
        Ok(())
    }

    /// `setMediaTime(us)` — sets the play head (a rewind is `us == 0`); returns
    /// the resulting media time. Needs at least REALIZED.
    pub fn set_media_time(&mut self, p: PlayerId, media_time_us: i64) -> Result<i64, JavaError> {
        let (set, dur) = {
            let c = self.cell_mut(p)?;
            if matches!(c.state, PlayerState::Closed | PlayerState::Unrealized) {
                return Err(illegal_state("setMediaTime before REALIZED"));
            }
            // Clamp to a known duration, as a device would; TIME_UNKNOWN => as-is.
            let set = if c.duration_us >= 0 && media_time_us > c.duration_us {
                c.duration_us
            } else {
                media_time_us.max(0)
            };
            c.media_time_us = set;
            (set, c.duration_us)
        };
        let _ = dur;
        self.ops.push(HostAudioOp::SetMediaTime {
            player: p,
            media_time_us: set,
        });
        Ok(set)
    }

    /// `deallocate()` — stops first if STARTED, then releases buffers back to
    /// REALIZED (a no-op on a CLOSED player).
    pub fn deallocate(&mut self, p: PlayerId) -> Result<(), JavaError> {
        // A STARTED player is stopped first (emitting its Stop), per MMAPI.
        let started = matches!(self.cell(p)?.state, PlayerState::Started);
        if started {
            self.stop(p)?;
        }
        let c = self.cell_mut(p)?;
        if c.state != PlayerState::Closed {
            c.state = PlayerState::Realized;
        }
        self.ops.push(HostAudioOp::Deallocate { player: p });
        Ok(())
    }

    /// `close()` — `→ CLOSED` (idempotent).
    pub fn close(&mut self, p: PlayerId) -> Result<(), JavaError> {
        self.cell_mut(p)?.state = PlayerState::Closed;
        self.ops.push(HostAudioOp::Close { player: p });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mmapi_state_integers_match_the_contract() {
        assert_eq!(PlayerState::Closed.as_mmapi_int(), 0);
        assert_eq!(PlayerState::Unrealized.as_mmapi_int(), 100);
        assert_eq!(PlayerState::Realized.as_mmapi_int(), 200);
        assert_eq!(PlayerState::Prefetched.as_mmapi_int(), 300);
        assert_eq!(PlayerState::Started.as_mmapi_int(), 400);
    }

    #[test]
    fn lifecycle_walks_the_states_and_emits_ops() {
        let mut m = MediaRuntime::new();
        let p = m.create_player(7, "audio/midi");
        assert_eq!(m.get_state(p).unwrap(), 100);
        m.realize(p).unwrap();
        assert_eq!(m.get_state(p).unwrap(), 200);
        m.prefetch(p).unwrap();
        assert_eq!(m.get_state(p).unwrap(), 300);
        m.set_loop_count(p, 1).unwrap();
        m.start(p).unwrap();
        assert_eq!(m.get_state(p).unwrap(), 400);
        m.stop(p).unwrap();
        assert_eq!(m.get_state(p).unwrap(), 300);

        // The audible ops are Start then Stop, carrying the track.
        let ops = m.ops();
        assert!(ops.contains(&HostAudioOp::Start {
            player: p,
            track: 7
        }));
        assert!(ops.contains(&HostAudioOp::Stop {
            player: p,
            track: 7
        }));
    }

    #[test]
    fn rewind_is_set_media_time_zero_not_a_new_process() {
        // Play, stop, rewind, replay the SAME player (buffer replacement, R9):
        // there is no second player id — the stream is reused.
        let mut m = MediaRuntime::new();
        let p = m.create_player(3, "audio/midi");
        m.realize(p).unwrap();
        m.prefetch(p).unwrap();
        m.start(p).unwrap();
        m.stop(p).unwrap();
        m.clear_ops();
        assert_eq!(m.set_media_time(p, 0).unwrap(), 0);
        m.start(p).unwrap();
        assert_eq!(
            m.drain_ops(),
            vec![
                HostAudioOp::SetMediaTime {
                    player: p,
                    media_time_us: 0
                },
                HostAudioOp::Start {
                    player: p,
                    track: 3
                },
            ]
        );
    }

    #[test]
    fn start_on_started_is_a_silent_noop() {
        let mut m = MediaRuntime::new();
        let p = m.create_player(1, "audio/midi");
        m.prefetch(p).unwrap();
        m.start(p).unwrap();
        m.clear_ops();
        m.start(p).unwrap(); // already STARTED
        assert!(m.drain_ops().is_empty());
    }

    #[test]
    fn set_loop_count_rejected_while_started() {
        let mut m = MediaRuntime::new();
        let p = m.create_player(1, "audio/midi");
        m.prefetch(p).unwrap();
        m.start(p).unwrap();
        assert!(m.set_loop_count(p, 1).is_err());
    }

    #[test]
    fn closed_player_rejects_transitions() {
        let mut m = MediaRuntime::new();
        let p = m.create_player(1, "audio/midi");
        m.close(p).unwrap();
        assert_eq!(m.get_state(p).unwrap(), 0);
        assert!(m.realize(p).is_err());
        assert!(m.prefetch(p).is_err());
        assert!(m.start(p).is_err());
    }
}
