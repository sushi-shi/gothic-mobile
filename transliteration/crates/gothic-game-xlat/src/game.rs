//! The `Game` ownership backbone (rulebook R4).
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//!
//! Every Java **static** across the five game classes has exactly ONE persistent
//! owner: a field on this `Game`, grouped into a per-class sub-struct. The
//! transliterated methods are FREE FUNCTIONS `fn f(g: &mut Game)`, never `impl`
//! methods. Screens/HUD/host borrow or derive a frame-local view — never a second
//! stored copy.
//!
//! Field names are the reviewed semantic names from
//! `java/reconstruction/symbols.toml`; the obfuscated `(class.obf: descriptor)`
//! is noted where useful. Types follow the primitive mapping (`byte -> i8`,
//! `byte[] -> Vec<i8>`, `short -> i16`, `int -> i32`, reference -> `Option<..>`).
//!
//! Fields not yet exercised are present so later increments have a home; they
//! carry faithful types and default (zero/empty) values, with the real
//! `<clinit>`/`<init>` values applied by [`crate::class_init`].
//!
//! R4 object-graph note: the Java singletons are cross-linked (`HG.canvas -> c`,
//! `c.shell -> HG`, `HG.instance`, `b.canvas`, the `d` thread handle, the `b`
//! load-lock monitor). Under one-owner they COLLAPSE into this single `Game`;
//! those handle fields are intentionally absent and their methods reach the peer
//! sub-struct directly. `synchronized`/`Thread`/`System.gc()` are single-threaded
//! no-ops here (recorded deviations in docs/PORT_PROGRESS.md).

use std::collections::HashMap;

use crate::jio::{ByteSink, ByteSource};
use crate::jrandom::JavaRandom;
use crate::rms::RmsRuntime;
use gothic_me::media::{MediaRuntime, PlayerId};

/// A Java ME device object reference whose behavior this increment does not yet
/// model (Player, Image, Graphics, Font, the live sprite-index DataInputStream).
/// It gives the owning static a home (R4); it is typed concretely when the
/// methods that use it are ported. Ported code never dereferences it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unmodeled;

/// The whole program's state: one owner per Java static (R4).
#[derive(Debug, Default)]
pub struct Game {
    /// `HG` — the MIDlet application shell (GameShell).
    pub shell: GameShell,
    /// `a` — the world data-pack loader + entity/item model (World).
    pub world: World,
    /// `b` — the one-shot level-load worker (LevelLoadTask).
    pub level_load_task: LevelLoadTask,
    /// `c` — the game canvas / engine (GameCanvas).
    pub canvas: GameCanvas,
    /// `d` — the background sound ticker (BackgroundTicker).
    pub background_ticker: BackgroundTicker,
}

// ===========================================================================
// HG — GameShell
// ===========================================================================

/// `HG` (GameShell): MIDlet lifecycle, `.lng` localization, RMS save/load, the
/// MMAPI sound engine, and the HUD/menu/dialogue presentation layer.
#[derive(Debug, Default)]
pub struct GameShell {
    // --- localization (the .lng system) ---
    /// `HG.a: [C` — word-wrap break characters (`\n`, space, `,?-:;/.!`). Java
    /// `char` is a 16-bit code unit, hence `u16`.
    pub text_break_chars: Vec<u16>,
    /// `HG.d: [Ljava/lang/String;` — `{MAIN, DIALOGUE_INITRIA, DIALOGUE_KHORINIS,
    /// DIALOGUE_MISC, QUESTS}`.
    pub language_table_names: Vec<String>,
    /// `HG.c: [B` — per-table load policy `{1,2,2,2,2}` (1 resident, 2 on-demand,
    /// 4 lazy-reload).
    pub language_table_load_policy: Vec<i8>,
    /// `HG.a: [Z` — per-table "wanted" flag.
    pub language_table_wanted: Vec<bool>,
    /// `HG.b: [[Ljava/lang/String;` — decoded strings `[table][index]`. A null
    /// table is `None`; a null slot is `None`.
    pub language_strings: Vec<Option<Vec<Option<String>>>>,
    /// `HG.d: [B` — scratch buffer of the currently-parsed `.lng` file (the file
    /// bytes AFTER the leading 2-byte size); nulled after decode.
    pub lng_decode_buffer: Option<Vec<i8>>,
    /// `HG.a: B` — `/ldf` language mode: 0 none, 1 fixed, 2 passed, 3 code-mapped.
    pub language_mode: i8,
    /// `HG.a: Ljava/lang/String;` — default language code from `/ldf`.
    pub default_language_code: String,
    /// `HG.a: [[Ljava/lang/String;` — mode-3 code→code map.
    pub language_code_map: Option<Vec<Vec<Option<String>>>>,
    /// `HG.c: Ljava/lang/String;` — resolved current language code.
    pub current_language_code: String,

    // --- RMS save / serialization streams ---
    /// `HG.i: I` — last RMS op result (0 / -1 / -2).
    pub rms_status: i32,
    /// `HG.a: Ljava/io/ByteArrayOutputStream;` — the one owner of the save bytes.
    pub save_buffer: Option<ByteSink>,
    /// `HG.a: Ljava/io/DataOutputStream;` — wraps `save_buffer` (marker; writes
    /// route to the single buffer, R4).
    pub save_out: Option<()>,
    /// `HG.a: Ljava/io/ByteArrayInputStream;` — the one owner of the load bytes.
    pub load_buffer: Option<ByteSource>,
    /// `HG.a: Ljava/io/DataInputStream;` — wraps `load_buffer` (marker).
    pub load_in: Option<()>,
    /// `HG.g: I` — count of ints in the color table `/c` (init -1).
    pub color_table_count: i32,

    // --- MMAPI sound engine ---
    /// `HG.b: [[I` (jadx `f12b`) — 8-column sound definitions
    /// `[logicalId, fileNumber, category, priority, flags, group, chainNext,
    /// durationMs]`. `None` until `build_sound_bank`.
    pub sound_bank: Option<Vec<Vec<i32>>>,
    /// `HG.a: [Ljava/lang/Object;` (jadx `f13a`) — per-channel `Player` handles
    /// into [`GameShell::media`] (R10). `None` = no player allocated.
    pub sound_players: Vec<Option<PlayerId>>,
    /// `HG.a: [[I` (jadx `f14a`) — per-channel allocation
    /// `[logicalId, fileNumber, playerIndex, _]`.
    pub sound_channels: Vec<Vec<i32>>,
    /// `HG.b: [B` (jadx `f15b`) — per-channel play-state byte (0 playing,
    /// 1 stopped, 2 ended, 3 paused, 4 pending; -1 unallocated).
    pub sound_channel_state: Vec<i8>,
    /// `HG.a: [I` (jadx `f16a`) — per-channel logical-id backup for pause/resume.
    pub sound_resume_id: Vec<i32>,
    /// `HG.a: [J` (jadx `f17a`) — per-channel expiry deadline (ms).
    pub sound_expiry_ms: Vec<i64>,
    /// `HG.c: [Ljava/lang/String;` (jadx `f18c`) — the extension per category
    /// `{.mid,.amr,.wav,.mp3,.ott,.mmf,.spf,.wav}`.
    pub audio_extensions: Vec<String>,
    /// `HG.a: [Ljava/lang/String;` (jadx `f19a`) — the parallel MIME types.
    pub audio_mime_types: Vec<String>,
    /// `HG.u: I` — channel count (= `sound_bank.length`).
    pub sound_channel_count: i32,
    /// `HG.j: Z` — gameplay-active flag.
    pub in_game: bool,
    /// `HG.f: Z` — audio initialized.
    pub audio_ready: bool,
    /// `HG.x: I` — deferred sound id (-1 idle).
    pub deferred_sound_id: i32,
    /// `HG.c: Z` (jadx `f24c`) — audio paused.
    pub audio_paused: bool,
    /// `HG.a: J` (jadx `f25a`) — timestamp audio was paused.
    pub audio_pause_started_ms: i64,
    /// `HG.h: Z` — `>=` vs `>` on priority ties.
    pub sound_priority_ties_win: bool,
    /// `HG.o: Z` — rewind before `start()`.
    pub rewind_before_start: bool,
    /// `HG.p: Z` — rewind after `start()`.
    pub rewind_after_start: bool,
    /// `HG.b: Z` (jadx `f22b`) — route through the deferred id instead of playing
    /// now.
    pub audio_defer_mode: bool,
    /// `HG.a: Z` (jadx `f21a`, obf `a:Z`) — audio dealloc/readiness mode. When
    /// set, `start_sound` also accepts a merely-REALIZED player as ready and
    /// `stop_player` deallocates the player after stopping. NOT in symbols.toml
    /// (behavioral name; recorded in PORT_PROGRESS.md). Default false.
    pub audio_dealloc_mode: bool,
    /// `HG.k: Z` (jadx `k`, obf `k:Z`) — when set, `request_sound` skips a sound
    /// already playing on its channel and `stop_sound_for` suppresses a self-stop.
    /// NOT in symbols.toml (behavioral name). Default false.
    pub audio_no_restart_playing: bool,
    /// `HG.m: Z` (jadx `m`, obf `m:Z`) — when set, `stop_sound_for` applies the
    /// category rule (don't let a category-0 stop a category-7). NOT in
    /// symbols.toml (behavioral name). Default false.
    pub audio_category_stop_rule: bool,
    /// `HG.w: I` (jadx `w`) — `allocate_audio_player` retry counter (retries a
    /// failed allocation up to twice; never reset — a preserved latent quirk).
    /// NOT in symbols.toml. Default 0.
    pub audio_alloc_retry: i32,
    /// `HG.k: I` (jadx `f23k`, obf `k:I`) — `start_sound` readiness-probe retry
    /// counter (bounded `< 3`, reset to 0 after the probe loop). NOT in
    /// symbols.toml. Default 0.
    pub audio_ready_retry: i32,
    /// `HG.a: Ld;` (jadx `f20a`, `ticker_thread`) — the `d` background thread
    /// instance. Under R4/D6 the thread is collapsed into `Game`; this bool is
    /// `f20a != null` (whether the ticker has been created/started). `.start()` is
    /// a host concern (D7), so this only gates the "start the ticker" branches.
    pub ticker_thread_started: bool,

    /// `javax.microedition.media` runtime: the `Player` arena + the single
    /// host-operation sink the sound engine drives (device surface, R10/R9).
    pub media: MediaRuntime,

    // --- HUD / menu / dialogue presentation (skeleton) ---
    /// `HG.d: Ljava/lang/String;` — current panel title.
    pub info_title: Option<String>,
    /// `HG.a: Ljava/util/Vector;` — wrapped label lines (left column).
    pub info_lines: Vec<String>,
    /// `HG.b: Ljava/util/Vector;` — parallel value column.
    pub info_values: Vec<String>,
    /// `HG.a: [[S` — menu layout table; each menu is a `short[]` of 4-field
    /// entries `[labelId, iconId, kind, target]`.
    pub menus: Vec<Vec<i16>>,
    /// `HG.a: Ljava/util/Stack;` — screen back-stack.
    pub screen_stack: Vec<i32>,
    /// `HG.m: I` — which stats page.
    pub stats_page: i32,
    /// `HG.b: [I` — the item/entity record currently detailed.
    pub info_subject_item: Option<Vec<i32>>,

    // --- platform + context register + singletons ---
    /// `HG.a: Ljava/util/Random;` — the single RNG behind `random_*`.
    pub rng: JavaRandom,
    /// `HG.b: Ljava/lang/String;` — the `/mi` promo URL.
    pub promo_url: Option<String>,
    /// `HG.e: [B` — private `byte[7]` game-context register (radio slots 1/2/5).
    pub context_register: Vec<i8>,

    // --- runtime support (device surface owned here per DEVICE_RUNTIME.md) ---
    /// The classpath `getResourceAsStream` reads: resource path → bytes. Not a
    /// Java static; it stands in for `HG.instance.getClass().getResourceAsStream`.
    pub resources: HashMap<String, Vec<i8>>,
    /// The RMS namespace the save methods persist into (stand-in until `gothic-me`
    /// models `RecordStore`).
    pub rms: RmsRuntime,
}

// ===========================================================================
// a — World
// ===========================================================================

/// `a` (World): the `"d"`-pack loader, the entity/item model, and combat math.
#[derive(Debug, Default)]
pub struct World {
    /// `a.d: [[I` — the master entity table.
    pub entities: Vec<Vec<i32>>,
    /// `a.b: [[I` — the level tile grid.
    pub tile_map: Vec<Vec<i32>>,
}

// ===========================================================================
// b — LevelLoadTask
// ===========================================================================

/// `b` (LevelLoadTask): a one-shot `Runnable` that loads a map off the paint
/// thread (or runs one deferred canvas op) and reports 0→100 progress.
#[derive(Debug, Default)]
pub struct LevelLoadTask {
    /// `b.a: I` (static PROGRESS_PERCENT) — the loading-bar value.
    pub progress_percent: i32,
    /// `b.c: I` — if > 0, run the deferred canvas op instead of a map load
    /// (init -1).
    pub deferred_op: i32,
    /// `b.e: I` — the map id (init -1).
    pub map_id: i32,
    /// `b.b: I` — spawn X (init -1).
    pub spawn_x: i32,
    /// `b.d: I` — spawn Y (init -1).
    pub spawn_y: i32,
    /// `b.a: Z` — spawn from saved coords (with the `c.w[0]` fallback).
    pub use_saved_spawn: bool,
    // `b.a: Lc;` (canvas) and `b.a: Ljava/lang/Object;` (load-lock monitor) are
    // collapsed into `Game` (R4): run() reaches the peer sub-structs directly and
    // the monitor is a single-threaded no-op.
}

// ===========================================================================
// c — GameCanvas
// ===========================================================================

/// `c` (GameCanvas): the engine — game loop, state machine, renderer, input, the
/// entity/AI/combat sim, and save-payload serialization. Only the reviewed
/// **named** subset of its 249 fields is present as the skeleton.
#[derive(Debug, Default)]
pub struct GameCanvas {
    // --- loop + lifecycle ---
    /// `c.k: Z` — main-loop guard.
    pub loop_running: bool,
    /// `c.y: Z` — paused.
    pub paused: bool,
    /// `c.g: J` — previous tick timestamp (ms).
    pub last_tick_ms: i64,
    /// `c.y: I` — per-tick counter (mod 100000).
    pub frame_counter: i32,
    /// `c.I: I` — current state/screen id.
    pub game_state: i32,

    // --- player / entities / inventory / defs ---
    /// `c.w: [I` — the ~55-int player entity record.
    pub player_state: Vec<i32>,
    /// `c.q: [[I` — runtime NPC/creature records.
    pub npc_entities: Vec<Vec<i32>>,
    /// `c.a: [[[I` — inventory: 6 categories of item-slot rows.
    pub inventory: Vec<Vec<Vec<i32>>>,
    /// `c.a: [[I` — creature/NPC definition table.
    pub npc_defs: Vec<Vec<i32>>,
    /// `c.s: [[I` — small persistent map/NPC state table.
    pub persistent_state: Vec<Vec<i32>>,
    /// `c.Q: [I` — container/shop linked-list heads.
    pub container_contents: Vec<i32>,

    // --- per-level progress bitmasks (serialized) ---
    /// `c.D: [I` — per-level progress bitmask.
    pub progress_mask_d: Vec<i32>,
    /// `c.s: [I` — per-level enemies-killed bitmask.
    pub enemies_killed_mask: Vec<i32>,

    // --- rendering ---
    /// `c.F: [I` — the color palette.
    pub color_palette: Vec<i32>,
    /// `c.a: [Ljavax/microedition/lcdui/Font;` — the 3 fonts.
    pub fonts: Vec<Option<Unmodeled>>,
    /// `c.f: [I` — per-font packed metrics.
    pub font_metrics: Vec<i32>,
    /// `c.q: I` — camera pixel X.
    pub camera_x: i32,
    /// `c.c: I` — camera pixel Y.
    pub camera_y: i32,
    /// `c.a: Ljavax/microedition/lcdui/Image;` — offscreen tile cache.
    pub tile_buffer: Option<Unmodeled>,
    /// `c.a: Ljavax/microedition/lcdui/Graphics;` — the tile buffer's Graphics.
    pub tile_buffer_gfx: Option<Unmodeled>,
    /// `c.b: Ljavax/microedition/lcdui/Image;` — splash/intro image.
    pub splash_image: Option<Unmodeled>,
    /// `c.b: [S` — 11 shorts per sprite.
    pub sprite_meta: Vec<i16>,
    /// `c.c: [[S` — 7 shorts per frame region.
    pub sprite_regions: Vec<Vec<i16>>,
    /// `c.a: [[Ljavax/microedition/lcdui/Image;` — decoded frame images.
    pub sprite_frames: Vec<Vec<Option<Unmodeled>>>,
    /// `c.j: [I` — per-sprite load-request bitmask.
    pub sprite_load_flags: Vec<i32>,
    /// `c.a: Ljava/io/DataInputStream;` — open stream over the packed `/i` index.
    pub sprite_index_stream: Option<Unmodeled>,
    /// `c.g: [B` — scratch buffer for the current packed image bytes.
    pub image_read_buffer: Vec<i8>,

    // --- live sim ---
    /// `c.j: [[I` — live projectiles.
    pub projectiles: Vec<Vec<i32>>,
    /// `c.o: [[I` — live particle FX.
    pub particles: Vec<Vec<i32>>,
    /// `c.v: [[I` — active spell casts.
    pub active_spells: Vec<Vec<i32>>,
    /// `c.k: [[I` — active script-action slots.
    pub active_scripts: Vec<Vec<i32>>,
    /// `c.t: [[I` — the trigger/event table.
    pub triggers: Vec<Vec<i32>>,

    // --- input ---
    /// `c.d: [[B` — action→keys table (41 actions).
    pub action_key_map: Vec<Vec<i8>>,
    /// `c.d: [B` — per-button key-down state.
    pub key_down_state: Vec<i8>,
    /// `c.c: [B` — per-button key-up state.
    pub key_up_state: Vec<i8>,
    /// `c.e: [B` — per-action input state.
    pub action_state: Vec<i8>,

    // --- HUD / dialogue / target / audio ---
    /// `c.ai: I` — world-object id under the interaction probe.
    pub interaction_target_id: i32,
    /// `c.ae: I` — locked combat target index.
    pub combat_target: i32,
    /// `c.Q: I` — context action id for the HUD prompt.
    pub hud_action_id: i32,
    /// `c.q: Z` — conversation UI open.
    pub in_conversation: bool,
    /// `c.t: Z` — modal message box up.
    pub in_message_box: bool,
    /// `c.i: Ljava/lang/String;` — interaction tooltip.
    pub tooltip_text: Option<String>,
    /// `c.d: Ljava/lang/String;` — location banner text.
    pub location_banner: Option<String>,
    /// `c.e: I` — count of live hostiles (consulted by `b.run`).
    pub active_enemy_count: i32,
    /// `c.ad: I` — the region's music track id.
    pub region_music_track: i32,
    /// `c.v: Z` — god-mode cheat.
    pub god_mode: bool,
    /// `c.d: J` — save-slot-3 timestamp.
    pub save_time_slot3: i64,
    /// `c.a: J` — save-slot-2 timestamp.
    pub save_time_slot2: i64,
}

// ===========================================================================
// d — BackgroundTicker
// ===========================================================================

/// `d` (BackgroundTicker): a `Thread` that every ~110 ms fires due sound
/// expiries, drains the queued sound commands, and services the audio pause.
#[derive(Debug, Default)]
pub struct BackgroundTicker {
    /// `d.a: Ljava/util/Vector;` (static) — queued `Integer` sound ids; null
    /// until the first enqueue.
    pub command_queue: Option<Vec<i32>>,
    /// `d.b: Z` (static) — the thread's run() has begun.
    pub thread_running: bool,
    /// `d.a: Z` (static) — cancel a stale drain.
    pub queue_aborted: bool,
    /// `d.c: Z` (static) — true between passes.
    pub idle: bool,
    /// `d.a: I` (static) — loop-pass counter.
    pub tick_count: i32,
}
