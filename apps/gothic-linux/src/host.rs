//! [`GameHost`] — the game-driving core, with NO windowing.
//!
//! It owns the transliterated [`Game`], the `gothic-me` device [`Canvas`] (the MIDP
//! serial paint/input queue, R9), an ARGB framebuffer [`Image`], and an injected
//! [`Clock`]. [`GameHost::tick`] advances one frame through the transliteration's
//! single frame-drive entry [`main_loop_tick`] (`c.run`, one iteration), and
//! [`GameHost::frame`] hands back the painted framebuffer. Because it carries no
//! window, the R3 smoke drives it directly with no display.
//!
//! ## What actually runs — the loop is now LIVE
//! `main_loop_tick(game, gfx, clock)` runs a full frame end to end: it pumps the
//! spawned level-load task, services the input controller (`c.Y`
//! `process_input_actions`), steps the in-world sim (`c.ag` → `world_step`:
//! scripts, the creature AI, the player move, and the camera/projectile/particle/
//! spell drivers), flushes a deferred sound, and paints the composed canvas frame
//! (`c.paint` → [`world_paint::paint`], the world under any HUD/menu overlay). The
//! host adds only the loop-wrapper concerns the transliteration leaves to it: the
//! per-tick `frame_counter` advance (`c.y`, the animation clock) and the R9 serial
//! key delivery.
//!
//! - [`Scene::Menu`] boots to the real main menu (state 5) and lets the loop drive
//!   it: the arrows move the highlight bar, and every frame paints through the same
//!   `c.paint`. Activating a *non-New-Game* item (settings, a save slot, pause)
//!   still reaches an unported subsystem and will hit a recorded boundary — a limit
//!   of the current port, not of the host.
//! - [`Scene::Ingame`] boots to the menu and then drives the **real New Game** path
//!   through the input controller (FIRE on the default Play row → `menu_action`
//!   31 → 1), pumps the level-load over the real `d` pack, and enters the playable
//!   start map (13). From there every [`GameHost::tick`] runs `main_loop_tick`, so a
//!   held movement key WALKS the player and the world advances and repaints live.
//!
//! Boundaries the common path avoids (documented in `docs/NATIVE_HOST.md`): the
//! pause / inventory / dialogue / save screens, and the trigger-script interpreter —
//! each reaches a deep-`c` increment. The host keeps to the walk/fight path.

use gothic_jvm::{Clock, WallClock};

use gothic_me::canvas::KEY_FIRE;
use gothic_me::graphics::Graphics;
use gothic_me::{Canvas, CanvasEvent, Display, Image};

use gothic_game_xlat::campaign_save;
use gothic_game_xlat::canvas::{boot_engine, load_master_data, main_loop_tick};
use gothic_game_xlat::class_init_all;
use gothic_game_xlat::input::{key_pressed, key_released};
use gothic_game_xlat::rms::RmsRuntime;
use gothic_game_xlat::shell_menu::set_menu_state;
use gothic_game_xlat::shell_paint::load_palette;
use gothic_game_xlat::sprite::load_sprite_frame;
use gothic_game_xlat::world_paint;
use gothic_game_xlat::Game;

use crate::audio::AudioDevice;
use crate::jar::{Jar, JarError};
use crate::persist::{self, Persist};

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The music track file numbers the game ships (`00.mid`..`06.mid`) — the seven MIDI
/// songs the sim starts through MMAPI. The host loads these at boot so the audio engine
/// can render whichever one a `HostAudioOp::Start` selects.
const MUSIC_TRACKS: std::ops::RangeInclusive<i32> = 0..=6;

/// The MIDP `Canvas`/game dimensions (the Russian-N70-class 240×320 the paint code
/// and the crate's tests use).
pub const W: i32 = 240;
pub const H: i32 = 320;

/// The baseline main menu runs in `game_state` 5 (the loading state with the menu
/// overlaid) — the same state `tests/game_loop_live.rs` boots and drives.
const MENU_STATE: i32 = 5;
/// The in-world state (`c.f` paints the tile world; `c.ag` steps it).
const INGAME_STATE: i32 = 6;

/// Which surface the host constructs and presents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// The live, navigable main menu (default).
    Menu,
    /// A live New Game: the real world, walked through the loop.
    Ingame,
}

/// One host input event, as the raw Nokia code the game's `keyPressed(int)` sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    /// `keyPressed(code)`.
    Press(i32),
    /// `keyReleased(code)`.
    Release(i32),
}

/// Read-only evidence that the native host honored the translated retail boot
/// contract.  This intentionally exposes side effects, not host implementation
/// steps, so an integration test can prove a shortcut did not silently skip a
/// required caller action while all of the individual callees still pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootContractSnapshot {
    /// Resolved `/ldf` language code.
    pub language_code: String,
    /// Per-table wanted flags after language selection (QUESTS is index 4).
    pub language_table_wanted: Vec<bool>,
    /// Whether each localized table is resident.
    pub language_table_loaded: Vec<bool>,
    /// Count of decoded, nonempty strings in each table.
    pub language_table_nonempty: Vec<usize>,
    /// The two localized strings assembled by `boot_engine` are present.
    pub boot_strings_ready: bool,
    /// `/mi` was read and the promo row patch had an input URL.
    pub promo_url_ready: bool,
    /// Save timestamps peeked from RMS slots 3 and 2 before menu construction.
    pub save_time_slot3: i64,
    pub save_time_slot2: i64,
    /// Atlas/model/audio/loading-frame effects of the case-1 engine build.
    pub sprite_slot_count: usize,
    pub model_slot_count: usize,
    pub sound_bank_rows: usize,
    pub sound_channel_count: i32,
    pub audio_ready: bool,
    pub ticker_started: bool,
    pub loading_sprite_ready: bool,
    /// Native direct-to-menu adapter: every atlas-present sprite has frame 0
    /// resident before menu construction reads its decoded dimensions.
    pub present_sprite_count: usize,
    pub present_sprite_frame0_ready_count: usize,
    /// Host-tail evidence: menu 0 has been constructed after the boot contract.
    pub current_menu_id: i16,
    pub menu_row_count: i32,
}

/// Fatal host construction errors (loud; never a panic on missing content, R1/R2).
#[derive(Debug)]
pub enum HostError {
    /// A JAR member could not be materialized.
    Jar(JarError),
    /// `load_master_data` (`c.b`) failed over the real `/a` pack.
    MasterData,
    /// The New Game drive did not reach the in-world state through the loop.
    NewGameFailed,
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::Jar(e) => write!(f, "{e}"),
            HostError::MasterData => write!(f, "load_master_data failed over the real /a pack"),
            HostError::NewGameFailed => write!(
                f,
                "the New Game drive did not reach the in-world state (game_state 6) through main_loop_tick"
            ),
        }
    }
}

impl std::error::Error for HostError {}

impl From<JarError> for HostError {
    fn from(e: JarError) -> Self {
        HostError::Jar(e)
    }
}

/// The windowless game driver.
pub struct GameHost {
    game: Game,
    device: Canvas,
    fb: Image,
    scene: Scene,
    clock: Box<dyn Clock>,
    /// Disk persistence for the RMS (settings + save slots), keyed by the build.
    /// `None` runs entirely in memory (the headless gate; the frame oracle capture;
    /// a host with no data dir).
    persist: Option<Persist>,
    /// The raw `.mid` payloads (track file number → bytes) loaded at boot, so
    /// [`GameHost::enable_audio`] can seed the engine without re-reading the JAR.
    midi_tracks: HashMap<i32, Vec<u8>>,
    /// The live audio output. `None` until [`GameHost::enable_audio`] (the window path
    /// opts in); the headless gate and the frame-oracle capture stay silent.
    audio: Option<AudioDevice>,
}

impl GameHost {
    /// Construct the game from a real `_originals` JAR and boot it to `scene`, using
    /// the production wall clock, PERSISTING the RMS (settings + save slots) to the
    /// per-user data directory keyed by the build. When no data directory is available
    /// the host runs in memory (still fully playable — saves just won't outlive the
    /// process). See [`GameHost::with_clock`] (in-memory) and
    /// [`GameHost::with_clock_persistent`] (explicit directory).
    pub fn new(jar_path: &Path, scene: Scene) -> Result<GameHost, HostError> {
        let mut host = match persist::data_dir() {
            Some(dir) => {
                GameHost::with_clock_persistent(jar_path, scene, Box::new(WallClock), &dir)?
            }
            None => GameHost::with_clock(jar_path, scene, Box::new(WallClock))?,
        };
        // The real session gets sound: open the audio device and render the sim's music
        // ops. Graceful — a missing device is silent, never a failure.
        host.enable_audio();
        Ok(host)
    }

    /// Open the audio output device and start rendering the sim's [`HostAudioOp`]s (the
    /// MIDI music the `HG` sound engine drives). Idempotent; a no-op with no tracks. The
    /// device degrades to silence when no output is available, so the game stays fully
    /// playable. Left OFF by the headless smoke and the frame-oracle capture (they use
    /// [`GameHost::with_clock`], which never calls this) so those stay deterministic and
    /// touch no device.
    pub fn enable_audio(&mut self) {
        if self.audio.is_none() {
            self.audio = Some(AudioDevice::open(self.midi_tracks.clone()));
        }
    }

    /// Construct the game with an explicit [`Clock`], running the RMS entirely IN
    /// MEMORY (no disk persistence). Used by the headless R3 smoke and the frame
    /// oracle capture, which must not touch the user's data directory. See
    /// [`GameHost::build`] for the boot sequence.
    pub fn with_clock(
        jar_path: &Path,
        scene: Scene,
        clock: Box<dyn Clock>,
    ) -> Result<GameHost, HostError> {
        GameHost::build(jar_path, scene, clock, None)
    }

    /// Construct the game with an explicit [`Clock`], persisting the RMS to a file
    /// under `data_dir` keyed by the build's content hash. The persisted RMS is
    /// restored BEFORE the boot's settings read, so a save made in an earlier session
    /// (or persisted settings) is visible; it is written back whenever the RMS changes
    /// (a menu Save, a map-transition autosave, the first-boot settings write) and on
    /// a clean drop.
    pub fn with_clock_persistent(
        jar_path: &Path,
        scene: Scene,
        clock: Box<dyn Clock>,
        data_dir: &Path,
    ) -> Result<GameHost, HostError> {
        GameHost::build(jar_path, scene, clock, Some(data_dir.to_path_buf()))
    }

    /// The shared boot. Opens the JAR, restores any persisted RMS (when `data_dir` is
    /// set), boots to the main menu, paints the initial frame so [`GameHost::frame`]
    /// is valid before the first [`GameHost::tick`], then — for [`Scene::Ingame`] —
    /// drives the real New Game through the input controller until the loop enters the
    /// in-world state.
    fn build(
        jar_path: &Path,
        scene: Scene,
        clock: Box<dyn Clock>,
        data_dir: Option<PathBuf>,
    ) -> Result<GameHost, HostError> {
        let mut jar = Jar::open(jar_path)?;

        // Set up persistence and restore any on-disk RMS BEFORE booting, so the boot's
        // settings read (`load_context_register`, RMS slot 0) sees persisted state and
        // earlier saves are already present. A malformed file restores nothing (R10).
        let (persist, restored) = match data_dir {
            Some(dir) => {
                let path = persist::rms_path(&dir, jar_path)
                    .map_err(|e| HostError::Jar(JarError::Io(e)))?;
                let (handle, restored) = Persist::load(path);
                (Some(handle), restored)
            }
            None => (None, None),
        };

        let mut game = boot_shared(&mut jar, restored)?;
        boot_menu(&mut game);

        // The MENU MUSIC (song 0). The real boot fires `request_sound(0)` from the
        // state-2 dispatch it reaches after sound activation / the first-run language
        // accept; the host shortcuts straight to state 5 and skips that state, so it
        // fires the same request here. Enqueued on the sound ticker (async) and played by
        // the per-frame ticker pump on the first tick. Context-gated exactly like the
        // real request, so a persisted "No sound" setting still silences it.
        gothic_game_xlat::shell_sound::request_sound(&mut game, 0, clock.as_ref());

        // Load the seven MIDI music payloads (a missing one is simply skipped — the
        // track then plays nothing). Cheap: seven small files. Kept for a later
        // `enable_audio` so the engine need not re-open the JAR.
        let mut midi_tracks = HashMap::new();
        for track in MUSIC_TRACKS {
            if let Ok(bytes) = jar.member_i8(&format!("{track:02}.mid")) {
                midi_tracks.insert(track, bytes.into_iter().map(|b| b as u8).collect());
            }
        }

        // Show the canvas: becoming current owes the first paint (R9), which the
        // construction-time pump services into the framebuffer.
        let mut device = Canvas::new(W, H);
        let mut display = Display::get_display();
        display.set_current(&mut device);

        let mut host = GameHost {
            game,
            device,
            fb: Image::create_mutable(W, H),
            scene,
            clock,
            persist,
            midi_tracks,
            audio: None,
        };
        host.pump(); // service the initial owed paint -> the menu frame 0
                     // The first-boot settings write (RMS slot 0) may have populated the RMS;
                     // persist it so a brand-new profile exists on disk from frame 0.
        host.flush_persist();

        if scene == Scene::Ingame {
            host.start_new_game()?; // drive the real New Game to the in-world state
        }
        Ok(host)
    }

    /// Advance one frame. Deliver `inputs` into the R9 serial queue and drain it —
    /// the owed paint (if any) is serviced BEFORE the queued keys are routed into the
    /// game — advance the per-tick animation counter (`c.y`, a host concern), then run
    /// the single frame-drive entry [`main_loop_tick`] once: it services the input
    /// controller, steps the world, and paints the composed frame synchronously (R9).
    pub fn tick(&mut self, inputs: &[InputEvent]) {
        for ev in inputs {
            // A code outside the game's vocabulary is rejected by the queue (R10),
            // reported as Err — the host simply does not enqueue it.
            let _ = match ev {
                InputEvent::Press(code) => self.device.key_pressed(*code),
                InputEvent::Release(code) => self.device.key_released(*code),
            };
        }
        // R9: any owed paint is dispatched before the queued keys route into the game.
        // In steady state the loop's own synchronous `serviceRepaints` (inside
        // `main_loop_tick`) has already consumed the owe, so this just routes the keys.
        self.pump();

        // One full frame through the single drive entry (input → world step → paint).
        self.drive();

        // D7 — pump the background SOUND ticker (`d.run`), a host-driven thread. The sim
        // never plays music directly: `request_sound` enqueues a command on the ticker
        // and sets `ticker_thread_started`, expecting the host to run `d.run`, which
        // drains the queue through `play_or_defer_sound` → `start_sound` (emitting the
        // MMAPI Start the audio engine renders). Without this pump the menu song — and
        // every later sound — is enqueued and NEVER played: the game boots SILENT. One
        // pass per frame is the same thread-collapse as the D6 load task; it emits audio
        // ops only (no paint), so it cannot change a captured frame.
        if self.game.shell.ticker_thread_started {
            let GameHost { game, clock, .. } = self;
            gothic_game_xlat::background_ticker::run_tick(game, clock.as_ref());
        }

        // Mirror the RMS to disk if this tick changed it (a menu Save, a map-transition
        // autosave, or the settings write). Change-detected, so a normal frame is free.
        self.flush_persist();

        // Feed this frame's audio operations (the sim's MMAPI Start/Stop/… on the one
        // channel) to the output engine. Drained so the op log stays bounded; a no-op
        // when audio is off (the ops simply accumulate for a short capture run).
        self.drive_audio();
    }

    /// Hand the frame's [`HostAudioOp`]s to the audio engine (when audio is enabled),
    /// draining the sim's op log so it stays bounded over a long session.
    fn drive_audio(&mut self) {
        if let Some(dev) = self.audio.as_ref() {
            let ops = self.game.shell.media.drain_ops();
            if !ops.is_empty() {
                if let Ok(mut engine) = dev.engine().lock() {
                    for op in &ops {
                        engine.apply_op(op);
                    }
                }
            }
        }
    }

    /// The most recently painted framebuffer (ARGB `0xAARRGGBB`).
    pub fn frame(&self) -> &Image {
        &self.fb
    }

    /// Telemetry: how many non-silent music tracks the live audio engine has actually
    /// STARTED onto the render path (not merely selected). `0` when audio is disabled
    /// or nothing has played yet. The boot-audio gate asserts this moves once the game
    /// boots — i.e. the sim really fired the menu song through the ticker.
    pub fn audio_started_count(&self) -> u64 {
        self.audio
            .as_ref()
            .and_then(|d| d.engine().lock().ok().map(|e| e.started_count()))
            .unwrap_or(0)
    }

    /// Telemetry: the music track the live audio engine currently has selected, or
    /// `None` when audio is off / nothing is playing.
    pub fn current_music_track(&self) -> Option<i32> {
        self.audio
            .as_ref()
            .and_then(|d| d.engine().lock().ok().and_then(|e| e.current_track()))
    }

    /// Render `buf.len()` mono samples from the live audio engine (the exact graph the
    /// cpal device pulls from). Silence when audio is off / nothing is playing. Lets a
    /// gate assert the boot music is AUDIBLE, not merely selected.
    pub fn render_audio(&self, buf: &mut [f32]) {
        if let Some(d) = self.audio.as_ref() {
            if let Ok(mut e) = d.engine().lock() {
                e.render(buf);
            }
        }
    }

    /// Save the whole campaign into RMS slot `slot` through the sim's real save path
    /// (`c.e`, [`campaign_save::save_game`]), then persist to disk immediately. Returns
    /// whether the save committed. This is the host realization of the player choosing
    /// Save — the same RMS the menu's in-game Save writes.
    pub fn save_slot(&mut self, slot: i32) -> bool {
        let ok = campaign_save::save_game(&mut self.game, slot, self.clock.as_ref());
        self.flush_persist();
        ok
    }

    /// Load the campaign from RMS slot `slot` through the sim's real load path (`c.d`,
    /// [`campaign_save::load_game`]). Returns whether the restore completed (a missing
    /// or malformed slot returns `false` without panicking — R10).
    pub fn load_slot(&mut self, slot: i32) -> bool {
        campaign_save::load_game(&mut self.game, slot)
    }

    /// Whether save slot `slot` currently has a stored record (the sim's `c.o`).
    pub fn save_slot_exists(&mut self, slot: i32) -> bool {
        campaign_save::save_slot_exists(&mut self.game, slot)
    }

    /// The campaign's whole player record (`c.w`): gold (`[46]`), world X/Y
    /// (`[4]`/`[5]`), current map (`[11]`), HP (`[12]`), … — surfaced so a test can
    /// assert a loaded campaign matches the one that was saved.
    pub fn player_state(&self) -> &[i32] {
        &self.game.canvas.player_state
    }

    /// Snapshot every externally relevant side effect in the shared boot contract.
    /// Kept as one object so additions to `boot_engine` must update one explicit,
    /// reviewable integration-test surface.
    pub fn boot_contract_snapshot(&self) -> BootContractSnapshot {
        let language_table_loaded = self
            .game
            .shell
            .language_strings
            .iter()
            .map(Option::is_some)
            .collect();
        let language_table_nonempty = self
            .game
            .shell
            .language_strings
            .iter()
            .map(|table| {
                table
                    .as_ref()
                    .map(|rows| {
                        rows.iter()
                            .filter(|row| row.as_deref().is_some_and(|text| !text.is_empty()))
                            .count()
                    })
                    .unwrap_or(0)
            })
            .collect();
        let loading_sprite_ready = self
            .game
            .canvas
            .sprite_frames
            .get(159)
            .and_then(Option::as_ref)
            .and_then(|frames| frames.first())
            .and_then(Option::as_ref)
            .is_some();

        BootContractSnapshot {
            language_code: self.game.shell.current_language_code.clone(),
            language_table_wanted: self.game.shell.language_table_wanted.clone(),
            language_table_loaded,
            language_table_nonempty,
            boot_strings_ready: self
                .game
                .canvas
                .boot_version_text
                .as_deref()
                .is_some_and(|text| !text.is_empty())
                && self
                    .game
                    .canvas
                    .boot_about_text
                    .as_deref()
                    .is_some_and(|text| !text.is_empty()),
            promo_url_ready: self.game.shell.promo_url.is_some(),
            save_time_slot3: self.game.canvas.save_time_slot3,
            save_time_slot2: self.game.canvas.save_time_slot2,
            sprite_slot_count: self.game.canvas.sprite_meta.len() / 11,
            model_slot_count: self.game.canvas.models.len(),
            sound_bank_rows: self
                .game
                .shell
                .sound_bank
                .as_ref()
                .map(Vec::len)
                .unwrap_or(0),
            sound_channel_count: self.game.shell.sound_channel_count,
            audio_ready: self.game.shell.audio_ready,
            ticker_started: self.game.shell.ticker_thread_started,
            loading_sprite_ready,
            present_sprite_count: self
                .game
                .canvas
                .sprite_meta
                .chunks_exact(11)
                .filter(|meta| (meta[9] & 4) != 0)
                .count(),
            present_sprite_frame0_ready_count: self
                .game
                .canvas
                .sprite_meta
                .chunks_exact(11)
                .enumerate()
                .filter(|(_, meta)| (meta[9] & 4) != 0)
                .filter(|(slot, _)| {
                    self.game
                        .canvas
                        .sprite_frames
                        .get(*slot)
                        .and_then(Option::as_ref)
                        .and_then(|frames| frames.first())
                        .and_then(Option::as_ref)
                        .is_some()
                })
                .count(),
            current_menu_id: self.game.shell.current_menu_id,
            menu_row_count: self.game.shell.menu_row_count,
        }
    }

    /// Current menu screen id (`HG.a:S`). Useful for proving a persisted save is
    /// visible to the Play action on a fresh process, not merely loadable by a test
    /// calling the campaign serializer directly.
    pub fn current_menu_id(&self) -> i16 {
        self.game.shell.current_menu_id
    }

    /// Force the current RMS to disk if it changed since the last write (a no-op when
    /// persistence is off or nothing changed). A persistence error is reported but
    /// never fatal — the game stays fully playable without a writable data directory.
    fn flush_persist(&mut self) {
        if let Some(p) = self.persist.as_mut() {
            if let Err(e) = p.flush(&self.game.shell.rms) {
                eprintln!(
                    "gothic-linux: could not persist saves to {}: {e}",
                    p.path().display()
                );
            }
        }
    }

    /// Which surface this host is presenting.
    pub fn scene(&self) -> Scene {
        self.scene
    }

    /// The game's current state id (`c.I`): 5 = the menu, 6 = in-world.
    pub fn game_state(&self) -> i32 {
        self.game.canvas.game_state
    }

    /// Advance the injected clock by `ms` (a no-op for the production `WallClock`,
    /// which already moves). Lets a headless driver step past a time-gated grace —
    /// e.g. the opening conversation's 500 ms advance guard — under a `VirtualClock`.
    pub fn advance_clock(&self, ms: i64) {
        self.clock.advance(ms);
    }

    /// The player's world X (`player_state[4]`, fixed-point) — moves as the player
    /// walks, so the smoke can prove the sim advanced.
    pub fn player_x(&self) -> i32 {
        self.game.canvas.player_state.get(4).copied().unwrap_or(0)
    }

    /// Whether a dialogue/conversation is open (`c.q`) — the scripted narrative that
    /// the map-entry trigger opens on New Game, and every world talk. Surfaced so a
    /// headless driver can advance past it (FIRE per line) before expecting movement.
    pub fn in_conversation(&self) -> bool {
        self.game.canvas.in_conversation
    }

    /// Whether the in-world pause overlay is active (`c.paused`). Surfaced so the
    /// smoke can assert the pause MODE was entered — a real state check the paused
    /// frame's pixels cannot give on their own (the pause fill F[3] == the black
    /// screen-clear in the baseline palette, so a black frame is ambiguous).
    pub fn paused(&self) -> bool {
        self.game.canvas.paused
    }

    /// Whether the MIDlet requested `destroyApp(false)`. The matched game action sets
    /// this flag; the native window loop consumes it by exiting its event loop.
    pub fn exit_requested(&self) -> bool {
        self.game.canvas.app_destroy_requested
    }

    /// Run the single frame-drive entry against `(game, fb, clock)`.
    fn drive(&mut self) {
        let GameHost {
            game, fb, clock, ..
        } = self;
        let mut gfx = Graphics::new(fb);
        main_loop_tick(game, &mut gfx, clock.as_ref());
    }

    /// Drain the device queue against the game: an owed paint repaints the frame
    /// (the composed `c.paint`), a key routes into the transliterated handler. This is
    /// the R9 serial pump.
    fn pump(&mut self) {
        while let Some(ev) = self.device.poll_event() {
            match ev {
                CanvasEvent::Paint => self.paint(),
                CanvasEvent::KeyPressed(k) => key_pressed(&mut self.game, k.to_raw()),
                CanvasEvent::KeyReleased(k) => key_released(&mut self.game, k.to_raw()),
            }
        }
    }

    /// Redraw the framebuffer through the composed canvas paint (`c.paint`) — the same
    /// entry `main_loop_tick` uses — so an owed paint and a loop paint are identical.
    fn paint(&mut self) {
        let GameHost { game, fb, .. } = self;
        let mut gfx = Graphics::new(fb);
        world_paint::paint(game, &mut gfx); // c.paint — the world under any overlay
    }

    /// Drive the real New Game selection through the input controller until the loop
    /// enters the in-world state (mirrors `tests/game_loop_live.rs`'s boot). Holds
    /// FIRE on the default-selected Play row across the edge-forming ticks so
    /// `is_action(65)` fires (`menu_action` 31 → 1, New Game), releases it before the
    /// world frames, then pumps the level-load through the loop to `game_state` 6.
    fn start_new_game(&mut self) -> Result<(), HostError> {
        // Hold FIRE and tick until the New-Game action has run (bounded).
        self.tick(&[InputEvent::Press(KEY_FIRE)]);
        for _ in 0..6 {
            if self.game.shell.game_in_progress {
                break;
            }
            self.tick(&[]);
        }
        self.tick(&[InputEvent::Release(KEY_FIRE)]);
        if !self.game.shell.game_in_progress {
            return Err(HostError::NewGameFailed);
        }

        // Pump the level-load + world entry through the loop until in-world (bounded).
        for _ in 0..12 {
            if self.game.canvas.game_state == INGAME_STATE {
                break;
            }
            self.tick(&[]);
        }
        if self.game.canvas.game_state != INGAME_STATE {
            return Err(HostError::NewGameFailed);
        }
        Ok(())
    }
}

impl Drop for GameHost {
    /// A clean exit flushes any unpersisted RMS change — the last line of defense so a
    /// save made just before quitting reaches disk even if no further tick ran.
    fn drop(&mut self) {
        self.flush_persist();
    }
}

/// The boot every scene shares: class inits, the `/a`,`/i`,`/c` packs, the `d` map
/// pack the New-Game load reads, master data, the sprite atlas, the palette, and the
/// device metrics the paint code reads. `restored_rms` (when present) seeds
/// `g.shell.rms` BEFORE the settings read, so a save from an earlier session and the
/// persisted settings are visible.
fn boot_shared(jar: &mut Jar, restored_rms: Option<RmsRuntime>) -> Result<Game, HostError> {
    let mut game = Game::default();
    class_init_all(&mut game);

    // Restore the persisted RMS (settings + save slots) BEFORE the settings read below,
    // so a save from an earlier session is present and `load_context_register` reads the
    // real persisted slot 0 rather than zeroing a fresh in-memory store.
    if let Some(rms) = restored_rms {
        game.shell.rms = rms;
    }

    for member in ["a", "i", "c"] {
        let bytes = jar.member_i8(member)?;
        game.shell.resources.insert(format!("/{member}"), bytes);
    }
    // The exact boot contract opens these two optional resources by absolute name:
    // `/ldf` selects the language and `/mi` supplies the promo URL. Stage them before
    // `boot_engine`; a missing member remains the caught/missing retail path.
    for member in ["ldf", "mi"] {
        if let Ok(bytes) = jar.member_i8(member) {
            game.shell.resources.insert(format!("/{member}"), bytes);
        }
    }
    // `HG.load_fonts` opens this resource by the bare name `"f"`. It is
    // optional in retail: the caught loader keeps three default fonts if the
    // member is absent or malformed.
    if let Ok(bytes) = jar.member_i8("f") {
        game.shell.resources.insert("f".to_string(), bytes);
    }
    // The `d` map/level pack the load task reads — under the bare key `"d"`
    // (`getResourceAsStream("d")`, no leading slash, unlike the others).
    let d_pack = jar.member_i8("d")?;
    game.shell.resources.insert("d".to_string(), d_pack);

    // The composed-character MODEL packs (`100.mdl`..`107.mdl`, the `f185d` slot table):
    // the hero is slot 0 = `100.mdl`. `load_model` reads them via getResourceAsStream
    // ("/100.mdl", …); the host must stage them in `resources` or every composed
    // character (the PLAYER, every NPC) fails to load and paints NOTHING — the character
    // was invisible in-world (human playtest). A missing model is simply skipped.
    for slot in 0..8 {
        let file_id = 100 + slot;
        if let Ok(bytes) = jar.member_i8(&format!("{file_id}.mdl")) {
            game.shell
                .resources
                .insert(format!("/{file_id}.mdl"), bytes);
        }
    }

    // Register every localized table before `boot_engine` selects the language.
    // In particular, retail marks table 4 (QUESTS) wanted during that call; merely
    // registering it later leaves the non-lazy policy-2 table unloaded forever.
    for table in [
        "MAIN",
        "DIALOGUE_INITRIA",
        "DIALOGUE_KHORINIS",
        "DIALOGUE_MISC",
        "QUESTS",
    ] {
        let member = format!("EN.{table}.lng");
        if let Ok(bytes) = jar.member_i8(&member) {
            game.shell.resources.insert(format!("/{member}"), bytes);
        }
    }

    // c.b — a `true` return is failure (every exception swallowed, tables partial).
    if load_master_data(&mut game) {
        return Err(HostError::MasterData);
    }
    game.canvas.color_palette = load_palette(&mut game); // /c palette

    game.canvas.screen_width = W;
    game.canvas.screen_height = H;
    // The device fonts the boot's font init (`HG.m2a`) supplies from `f`, then the
    // MEASURED per-font metrics from the ported builder `HG.d` (`build_font_metrics`)
    // — it renders "(Fg)" with each font over the loaded palette and scans the glyph
    // box, so text layout uses metrics consistent with the substitute glyph face
    // (DEVICE_RUNTIME.md), not a hand-picked placeholder.
    game.canvas.fonts = gothic_game_xlat::shell_text::load_fonts(&game);
    gothic_game_xlat::shell_text::build_font_metrics(&mut game);

    // The MIDlet ctor's settings load (`HG.q()`, batch 6): read the persisted
    // context register from RMS slot 0 — a fresh (in-memory) store zeroes and
    // persists it, the retail first-boot path.
    gothic_game_xlat::shell_serialization::load_context_register(&mut game);

    // "Activate sound?" — the real MIDlet's boot prompt (SOFT1 = YES) ARMS the sound
    // context (context 1, background music) before the menu. On the all-zero default
    // register `test_context(0)` reads "no sound", so nothing plays — and that all-zero
    // state is exactly what a fresh profile AND a persisted "No sound" both look like.
    // The host boots straight past the prompt, so it answers YES itself whenever the
    // loaded register reads "no sound", matching the emulator's YES path (the oracle
    // route dismisses the prompt with SOFT1, so the reference is ALWAYS sound-on) and the
    // player's expectation of music on launch. A player who chose "Background music"
    // (context 1 set) is left as loaded. The prompt is re-answered each launch, so a
    // deliberate "No sound" is re-enabled — the faithful device re-shows the prompt too.
    if gothic_game_xlat::shell_sound::test_context(&game, 0) {
        gothic_game_xlat::shell_sound::set_context(&mut game, 1, 1); // a(1, 1) — YES
        gothic_game_xlat::shell_serialization::persist_context_register(&mut game);
    }

    // The seven MIDI music payloads the sound bank references (`/00.mid`..`/06.mid`,
    // category-0 `.mid`). They MUST be in `resources` before `init_audio`: its
    // `build_sound_bank` keeps only rows whose file resource exists, so without them the
    // bank drops every music row and the game is silent. This build ships music only (no
    // SFX files), so the seven `.mid` are the whole sound set.
    for track in MUSIC_TRACKS {
        if let Ok(bytes) = jar.member_i8(&format!("{track:02}.mid")) {
            game.shell
                .resources
                .insert(format!("/{track:02}.mid"), bytes);
        }
    }
    // Run the translated retail boot tail as one contract. Besides the engine build
    // (atlas, model slots, audio, loading sprite), it selects EN, marks/loads QUESTS,
    // builds the boot strings/promo row, and reads the restored slot-2/3 timestamps.
    // Keeping this call whole prevents host shortcuts from silently dropping a caller
    // side effect while every callee remains exhaustively matched.
    boot_engine(&mut game, 1);

    // The native host enters state 5 directly, bypassing the device loading loop
    // that makes atlas pages resident before their decoded dimensions are used by
    // menu construction. Preserve that host boundary explicitly: frame 0 of every
    // atlas-present slot is enough to materialize its frame table and width/height.
    // This must remain after `boot_engine` (which initializes the atlas) and before
    // `boot_menu` (which reads those dimensions).
    preload_present_sprite_frames(&mut game);

    Ok(game)
}

/// Native direct-to-menu readiness boundary omitted by the host's state jump.
fn preload_present_sprite_frames(game: &mut Game) {
    let sprite_slots = game.canvas.sprite_meta.len() / 11;
    for slot in 0..sprite_slots {
        if (game.canvas.sprite_meta[slot * 11 + 9] & 4) != 0 {
            load_sprite_frame(game, slot as i32, 0);
        }
    }
}

/// Finish booting the interactive main menu: the MAIN string table, the menu model,
/// the preloaded sprite frames, the menu game-state, and the overlay flag so the
/// composed `c.paint` draws the menu on top of the cleared frame.
fn boot_menu(game: &mut Game) {
    set_menu_state(game, 0); // HG.m27g(0) — build the main-menu model

    game.canvas.game_state = MENU_STATE; // 5: keyPressed records presses; menu arm runs
    game.shell.hud_overlay_active = true; // HG.l — the composed paint draws the menu
}
