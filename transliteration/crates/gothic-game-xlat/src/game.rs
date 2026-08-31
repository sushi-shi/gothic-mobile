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
    /// `com.nokia.mid.ui.DeviceControl` runtime: the vibration state and ordered
    /// host-operation sink used by player death, critical hits, and cheat feedback.
    /// This is a host capability owner rather than a Java game static (R9).
    pub device_control: gothic_me::DeviceControl,

    // --- HUD / menu / dialogue presentation (skeleton) ---
    /// `HG.l: Z` (jadx `f39l`, init true) — HUD/menu overlay draw flag: `paint`
    /// draws the overlay (`HG.m26a`) when set. Cleared entering state 2 (menu
    /// reset), set true once gameplay begins. Behavioral name (medium; not the
    /// obfuscated letter, R10).
    pub hud_overlay_active: bool,
    /// `HG.e: Z` (jadx `e`, init false) — a game is in progress. Set true when the
    /// New-Game / map-change [`crate::shell_menu::menu_action`] arms spawn the load
    /// task; cleared on the return-to-main-menu arm. Gates menu-nav / boot arms
    /// (`else if (e)`). Behavioral name (medium; not the obfuscated letter, R10).
    pub game_in_progress: bool,
    /// `HG.v: I` (init 0) — menu/HUD state bitfield (`v |= 1`, `v |= 2`, `v & 1`
    /// gate the overlay draw); reset to 0 entering state 2. Behavioral name (low).
    pub menu_flags: i32,
    /// `HG.j: I` (jadx `f41j`, init 0) — highlighted menu-entry index tracked
    /// during menu layout (set to `entry + 1`, cleared to the `-1` sentinel);
    /// reset to -1 entering state 2. Behavioral name (medium). Distinct from the
    /// gameplay-active bool `in_game` (`HG.j: Z`).
    pub menu_selected_index: i32,
    /// `HG.d: Ljava/lang/String;` — current panel title.
    pub info_title: Option<String>,
    /// `HG.a: Ljava/util/Vector;` — wrapped label lines (left column).
    pub info_lines: Vec<String>,
    /// `HG.b: Ljava/util/Vector;` — parallel value column.
    pub info_values: Vec<String>,
    /// `HG.b: I` (jadx `f31b`, `<clinit>` -1) — the item-DETAIL screen's
    /// HIGHLIGHTED value-line cursor: the index into [`Self::info_values`] whose
    /// value string paints in the accent colour (`color_palette[16]`) instead of
    /// the normal `color_palette[5]`. Set to `info_values.len() - 1` by
    /// `append_info_line` when its `z2` flag marks the just-added line (the
    /// unmet-requirement line), reset to -1 whenever a detail page is rebuilt
    /// (`item_detail_builder`, `build_character_detail`). Its ONE owner (R4):
    /// `paint_detail_lines` reads it, nothing mirrors it. Descriptor disambiguated
    /// by `javap -p HG` (the `int b` member, distinct from the `int[] b`
    /// `info_subject_item`, the `Vector b` `info_values`, and the `short/String`
    /// `HG.b` members). Behavioral name (medium).
    pub info_value_cursor: i32,
    /// `HG.a: [[S` — menu layout table; each menu is a `short[]` of 4-field
    /// entries `[labelId, iconId, kind, target]`.
    pub menus: Vec<Vec<i16>>,
    /// `HG.a: Ljava/util/Stack;` — screen back-stack.
    pub screen_stack: Vec<i32>,
    /// `HG.m: I` — which stats page.
    pub stats_page: i32,
    /// `HG.h: I` (jadx `f37h`, init 1) — `quest_tab`: the quest screen's status
    /// tab (1 active, 2 completed). `build_quest_menu` titles and filters on it;
    /// the menu-25 left/right handler cycles it.
    pub quest_tab: i32,
    /// `HG.G: I` — `container_tab`: the container/trade screen's slot tab
    /// (0..3 into the holder's four `c.Q` slots); the menu-21 tab handler
    /// cycles it modulo 4.
    pub container_tab: i32,
    /// `HG.B: I` — `shop_row_B` (Rust `shop_row_b`): the shop/container row
    /// index handed to the take/buy action — the menu-21 row handlers stamp
    /// `menu_selected_index - 1` before dispatching examine (27) / take (19).
    pub shop_row_b: i32,
    /// `HG.C: I` — `quest_detail_row`: the quest_table row the quest-detail
    /// screen (menu 26) shows; set by the quest-list select.
    pub quest_detail_row: i32,
    /// `HG.b: [I` — the item/entity record currently detailed.
    pub info_subject_item: Option<Vec<i32>>,
    /// `HG.a: I` (obf `a`, descriptor `I`, `<clinit>` 0) — the INVENTORY CATEGORY
    /// scalar (0..=5), the category shown by the item-list screen (menu id 19).
    /// **The increment-31 R10 disambiguation:** in the CFR/jadx decompile this
    /// field collides by obfuscated letter with `menus` (`HG.a: [[S`) and
    /// `current_menu_id` (`HG.a: S`); the bytecode of `c.Y`'s inventory arm and
    /// `build_inventory_menu` (`HG.b:()V`) `getstatic`/`putstatic` it by the `I`
    /// descriptor, so it is the DISTINCT int owner they read. Cycled 0..=5 with
    /// wraparound by the category LEFT/RIGHT keys; selects which `inventory[cat]`
    /// table and which per-category def table the row builder walks. Behavioral
    /// name (medium; not the obfuscated letter, R10).
    pub inventory_category: i32,
    /// `HG.c: I` (obf `c`, descriptor `I`, `<clinit>` 0) — the currently-acted item
    /// row's REFERENCE (the selected menu row's field-3 short masked `& 0x7FFF`),
    /// an index into `inventory[inventory_category]`. Set by `c.Y`'s inventory
    /// action arms just before they resolve [`Self::info_subject_item`]
    /// (`= inventory[category][selected_item_ref]`) and dispatch the item action.
    /// Behavioral name (medium). Distinct from the many other `HG.c` members.
    pub selected_item_ref: i32,

    // --- menu construction (set_menu_state -> build_menu_strings, inc 5) ---
    /// `HG.a: S` (jadx `f40a`, init -1) — the current menu screen id; indexes
    /// `menus`. Set by `set_menu_state`; -1 means no menu is shown.
    pub current_menu_id: i16,
    /// `HG.b: [Ljava/lang/String;` (jadx `f43b`) — the per-row rendered menu item
    /// labels (`None` for a decorative row). `None` (whole array) = null. Rebuilt
    /// by `build_menu_strings`; cleared by `clear_menu`.
    pub menu_item_strings: Option<Vec<Option<String>>>,
    /// `HG.c: [[Ljava/lang/String;` (jadx `f44c`) — per-list-row word-wrapped
    /// content lines; allocated only when the menu has list rows (the fill is a
    /// recorded text-metrics boundary). Cleared by `clear_menu`.
    pub menu_list_content: Option<Vec<Vec<Option<String>>>>,
    /// `HG.p: I` (jadx `f45p`) — the current menu's row count (`menus[id].len/4`).
    pub menu_row_count: i32,
    /// `HG.e: I` (jadx `f46e`) — count of option (106/107) rows in the menu.
    /// Distinct from the `HG.e: [B` context register and `HG.e: Z` audio flag.
    pub menu_option_count: i32,
    /// `HG.a: [B` (jadx `f47a`) — per-102-row context-flag byte (from `m20a`);
    /// `None` = null (allocated only when the menu has 102 rows).
    pub menu_context_flags: Option<Vec<i8>>,
    /// `HG.l: I` (jadx `l`) — vertical scroll baseline (set to `menu_layout_y`
    /// when a menu is built). Distinct from the `HG.l: Z` overlay flag
    /// `hud_overlay_active` (a different field, same obfuscated letter).
    pub menu_scroll_baseline: i32,
    /// `HG.q: I` — the menu's total content height (from `measure_menu_height`).
    pub menu_total_height: i32,
    /// `HG.F: I` — menu layout rectangle x.
    pub menu_layout_x: i32,
    /// `HG.A: I` — menu layout rectangle y (top).
    pub menu_layout_y: i32,
    /// `HG.n: I` — menu layout rectangle width.
    pub menu_layout_w: i32,
    /// `HG.f: I` (jadx `f34f`) — menu layout rectangle height. Distinct from the
    /// `HG.f: Z` audio flag `audio_ready`.
    pub menu_layout_h: i32,
    /// `HG.t: I` / `HG.s: I` / `HG.r: I` (init -1) — field 0/1/3 of the FIRST
    /// type-2 decorative menu row (`build_menu_strings` case 2). The paint footer
    /// uses fields 0/3 for its back indicator and input uses field 1 as the
    /// soft-key action override; reset to -1 each build.
    pub menu_row2_f0: i32,
    pub menu_row2_f1: i32,
    pub menu_row2_f3: i32,
    /// `HG.y: I` / `HG.E: I` / `HG.z: I` (init -1) — field 0/1/3 of the FIRST
    /// type-3 decorative menu row (`build_menu_strings` case 3). Roles
    /// unresolved; reset to -1 each build. Low.
    pub menu_row3_f0: i32,
    pub menu_row3_f1: i32,
    pub menu_row3_f3: i32,
    /// `HG.i: Z` (jadx `f48i`) — the menu paint found a row below the selection
    /// (a down-scroll is possible). Written by `paint_menu`; consumed by
    /// `navigate_down`. Distinct from the
    /// `HG.i: Z` in_game flag? No — `f48i` is the paint's own bool.
    pub paint_can_scroll_down: bool,
    /// `HG.n: Z` (jadx `f49n`) — a list row scrolled above the selection (an
    /// up-scroll is possible). Paint-only; behavioral home (D24).
    pub paint_can_scroll_up: bool,
    /// `HG.g: Z` (jadx `f50g`) — a paint row was emitted this pass. Paint-only;
    /// behavioral home (D24).
    pub paint_row_emitted: bool,
    /// `HG.o: I` (jadx `f52o`, init -1) — the first row index past the visible
    /// window. Paint-only; behavioral home (D24).
    pub paint_first_hidden_row: i32,
    /// `HG.d: I` (jadx `f51d`, init -1) — the last row the paint drew. Paint-only;
    /// behavioral home (D24).
    pub paint_last_drawn_row: i32,
    /// `HG.D: I` (init -1) — the list row that triggered an up-scroll marker.
    /// Paint-only; behavioral home (D24).
    pub paint_scroll_marker_row: i32,
    /// `HG.d: Z` — whether the current SCREEN shows a category-tab strip (the
    /// inventory/character/settings chrome `paint_screen_chrome` reads it: it draws
    /// the tab dividers `160` and offsets the scroll region by the tab width). A
    /// DISTINCT field from the `HG.d: I` paint cursor `paint_last_drawn_row` above
    /// (same obfuscated letter — Java `if (HG.d)` forces the boolean identity, D49).
    /// Written by `build_menu_strings` and its tabbed-screen builders; `false` at
    /// `<clinit>`, so the base chrome renders untabbed.
    pub screen_tabs_visible: bool,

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
    /// `System.getProperty("microedition.locale")` — the host locale. Not a Java
    /// static; the host provides it (like `resources`). `None` models the property
    /// returning null (the default on many devices), which `boot_engine` handles.
    pub system_locale: Option<String>,
    /// The host-supplied `MIDlet-Version` app property (the About text appends
    /// it; Java's null appends the literal "null"). A host/test sets it.
    pub midlet_version: Option<String>,
}

// ===========================================================================
// a — World
// ===========================================================================

/// Which owning table an [`EntityRef`] points into. `build_entity_table` (`a.o`)
/// assembles the master entity table `a.d` from `c.w` (the player) plus the eight
/// decoded placement tables and three level-build tables, appending each row **by
/// reference** — in Java `d[k]` and `c.q[i]` alias the same `int[]`. Under R4 the
/// placement tables are the single owners; `a.d` is the ordered *reference list*
/// (a secondary view), so an [`EntityRef`] names the owner + row rather than
/// copying the row (which would create an unsynchronized mirror).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntitySource {
    /// `c.w` — the single player record (`a.d[0]`).
    Player,
    /// `c.q` — `npc_entities` (creatures).
    Npc,
    /// `c.f118x` — `placement_exits`.
    Exit,
    /// `c.i` — `placement_category_0`.
    Cat0,
    /// `c.n` — `placement_category_1`.
    Cat1,
    /// `c.f115l` — `placement_objects`.
    Object,
    /// `c.f116d` — `placement_items`.
    Item,
    /// `c.f121y` — `placement_category_2`.
    Cat2,
    /// `c.f122f` — `placement_markers`.
    Marker,
    /// `c.j` — level-build table (not filled by the placement decode).
    TableJ,
    /// `c.o` — level-build table (not filled by the placement decode).
    TableO,
    /// `c.f244v` — level-build table (not filled by the placement decode).
    TableV,
}

/// One entry of the master entity table `a.d`: the owning placement/level table
/// and the row index within it. Resolving a ref yields the actual owned `int[]`
/// row, so a stamp through `a.d` mutates the one owner (aliasing preserved, R4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityRef {
    pub src: EntitySource,
    pub row: usize,
}

/// `a` (World): the `"d"`-pack loader, the entity/item model, and combat math.
#[derive(Debug, Default)]
pub struct World {
    /// `a.d: [[I` — the master entity table. In Java an `int[][]` whose rows alias
    /// the placement tables; modeled as the ordered reference list (R4). Element 0
    /// is the player (`c.w`), the rest are the placement/level-build rows in build
    /// order. Assembled by `build_entity_table` (`a.o`).
    pub entities: Vec<EntityRef>,
    /// `a.f59a: [[I` — the entity spatial grid (`new int[dim1][dim0]`, init -1).
    /// `f59a[y][x]` holds the head (a running index into `a.d`) of the linked list
    /// of entities occupying tile `(x, y)`; the list threads through each entity
    /// row's col 1 low half. Allocated by `alloc_entity_spatial_grid` (`a.f`),
    /// populated by `link_entity` (`a.a:([I)V`).
    pub entity_spatial_grid: Vec<Vec<i32>>,
    /// `a.a: I` (jadx `f90a`) — the wilderness-party KIND count (1-2), rolled by
    /// `roll_wilderness_party` (`a.m`) for an overworld encounter.
    pub party_kind_count: i32,
    /// `a.j: [I` (jadx `f91j`) — the party's creature def TYPES (def col 27),
    /// level-eligible (def col5 - 3 <= w[18], type < 5), shuffled. Empty = null.
    pub party_kinds: Vec<i32>,
    /// `a.i: [I` (jadx `f92i`) — the per-kind GROUP SIZE (3..6, scaled by the
    /// player level against the kind's avg def col 5).
    pub party_group_sizes: Vec<i32>,
    /// `a.m: [I` (jadx `f93m`) — the per-kind CANDIDATE count (<= 2).
    pub party_candidate_counts: Vec<i32>,
    /// `a.g: [[I` (jadx `f94g`) — the per-kind candidate def indices, shuffled.
    pub party_candidates: Vec<Vec<i32>>,

    // --- the procedural overworld generator (`a.m45a` and friends, batch 9). ---
    /// `a.a: [[B` (jadx `f72a`) — the generator's terrain-cell grid (`[y][x]`).
    pub gen_cells: Vec<Vec<i8>>,
    /// `a.b: [[B` (jadx `f73b`) — the automata's swap buffer.
    pub gen_cells_swap: Vec<Vec<i8>>,
    /// `a.e: [[I` (jadx `f74e`) — the BAKED tile grid the generator commits as the
    /// live `tile_map` (`b = f74e`).
    pub gen_tiles: Vec<Vec<i32>>,
    /// `a.w: [I` — the generator's candidate/pick scratch list (town corners,
    /// template anchors, creature scatter).
    pub gen_pick_scratch: Vec<i32>,
    /// `a.a: [[[I` (jadx `f75a`) — the preloaded wilderness TEMPLATE grids
    /// (`map_exists` reads the `"d"` sections >= 53). `None` row = Java null.
    pub template_grids: Vec<Option<Vec<Vec<i32>>>>,
    /// `a.b: [[[I` (jadx `f76b`) — each template's parsed exit rows (saved
    /// `c.f118x` per preload).
    pub template_exits: Vec<Option<Vec<Vec<i32>>>>,
    /// `a.x/a.o: I` (jadx `f77x`/`f78o`) — the river/road CENTER crossing tile.
    pub gen_cross_x: i32,
    /// See [`Self::gen_cross_x`].
    pub gen_cross_y: i32,
    /// `a.z/a.y: I` — the NORTH edge entry tile.
    pub gen_north_x: i32,
    /// See [`Self::gen_north_x`].
    pub gen_north_y: i32,
    /// `a.O/a.G: I` — the EAST edge entry tile.
    pub gen_east_x: i32,
    /// See [`Self::gen_east_x`].
    pub gen_east_y: i32,
    /// `a.f/a.H: I` (jadx `f79f`) — the SOUTH edge entry tile.
    pub gen_south_x: i32,
    /// See [`Self::gen_south_x`].
    pub gen_south_y: i32,
    /// `a.A/a.q: I` (jadx `f80q`) — the WEST edge entry tile.
    pub gen_west_x: i32,
    /// See [`Self::gen_west_x`].
    pub gen_west_y: i32,
    /// `a.v/a.M: I` (jadx `f81v`) — the generated map's player SPAWN tile.
    pub gen_spawn_x: i32,
    /// See [`Self::gen_spawn_x`].
    pub gen_spawn_y: i32,
    /// `a.m: I` — the generated exit-row count.
    pub gen_exit_count: i32,
    /// `a.f: [[I` (jadx `f82f`) — the exit-row build list `k()` fills before the
    /// `c.f118x` commit. Empty = Java null.
    pub gen_exit_rows: Vec<Vec<i32>>,
    /// `a.k/a.g/a.u/a.t: I` (jadx `f83k`/`f84g`/`f85u`/`f86t`) — the placement-table
    /// capacity counters the generator accumulates (cat0/cat1/objects/cat2).
    pub gen_cap_cat0: i32,
    /// See [`Self::gen_cap_cat0`].
    pub gen_cap_cat1: i32,
    /// See [`Self::gen_cap_cat0`].
    pub gen_cap_objects: i32,
    /// See [`Self::gen_cap_cat0`].
    pub gen_cap_cat2: i32,
    /// `a.C: I` — the town terrain id `d(I)` stamps (3/9/11 by kind).
    pub gen_town_terrain: i32,
    /// `a.w/a.h: I` (jadx `f87w`/`f88h`) — the chosen 10×10 town corner (-1 none).
    pub gen_town_x: i32,
    /// See [`Self::gen_town_x`].
    pub gen_town_y: i32,
    /// `a.D: I` — the creature-scatter cursor `b(Z)`/`m42a` share.
    pub gen_scatter_cursor: i32,
    /// `a.b: [[I` — the level tile grid.
    pub tile_map: Vec<Vec<i32>>,

    // --- collision/movement scratch (class-`a` static int[] scratch, R4) ---
    // The move/collision methods (`a.a([III)`, `a.a([IIII)`, `a.a([I I)`,
    // `a.a([I ZZ)`, and the bbox helpers `d`/`b`/`c`) read and write a handful of
    // class-`a` static `int[]` scratch buffers. They are write-before-read WITHIN a
    // call, but at least one (`f62p`) is read STALE across calls (`axis_move`'s `h`
    // reads the previous call's `f62p` centre), so under R4 they are persistent
    // owners — modeled here as fixed-size arrays, never localized mirrors. The
    // value-returning bbox helpers assign into these where the Java writes the
    // global (e.g. `d(iArr, s)` ⇒ `scratch_s = entity_bbox(row)`), preserving the
    // stale-read quirk.
    /// `a.s: [I` (`new int[4]`) — the moving entity's swept bounding box.
    pub scratch_s: [i32; 4],
    /// `a.x: [I` (`new int[2]`) — the swept-box centre (`(s[0]+s[2])>>1`, …).
    pub scratch_x: [i32; 2],
    /// `a.o: [I` (`new int[4]`) — the pre-move bounding box in `axis_move`.
    pub scratch_o: [i32; 4],
    /// `a.h: [I` (`new int[2]`) — the pre-move box centre, from the STALE `f62p`.
    pub scratch_h: [i32; 2],
    /// `a.f60a: [I` (`new int[4]`) — a scanned entity's bounding box.
    pub scratch_f60a: [i32; 4],
    /// `a.f61b: [I` (`new int[2]`) — a scanned entity's box centre in `axis_move`.
    pub scratch_f61b: [i32; 2],
    /// `a.f62p: [I` (`new int[4]`) — the post-move bounding box; read stale by the
    /// next call's `scratch_h`.
    pub scratch_f62p: [i32; 4],
    /// `a.f63d: [I` (`new int[2]`) — a blocking entity's box centre in the move
    /// driver's slide resolution.
    pub scratch_f63d: [i32; 2],
    /// `a.e: [I` (`new int[4]`, jadx `f58e`) — the half-tile cell bounding box
    /// `rebuild_occupancy_region` (`c.a:(IIIIZ)V`) hands to `scan_entities`
    /// (`a.a:([II)I`). Its ONLY writer/reader pair (write-before-read within the
    /// cell loop, never read stale). Distinct static from the `a.e:I`
    /// `door_facing` int and the `a.e:[[I` def table (obf collision).
    pub scratch_e: [i32; 4],

    // --- `"d"`-pack loader statics (the tile-table geometry) ---
    /// `a.r: I` (init -1) — tile grid width (`dim0`); (re)set by `read_int_table`.
    pub dim0: i32,
    /// `a.F: I` (init -1) — tile grid height (`dim1`); (re)set by `read_int_table`.
    pub dim1: i32,
    /// `a.i: I` (init 16) — tile cell pixel width; the divisor in the def parsers
    /// and `read_packed_int_table` (rewritten 8/16 per current map).
    pub tile_w: i32,
    /// `a.p: I` (init 16) — tile cell pixel height.
    pub tile_h: i32,
    /// `a.N: I` (init 0) — packed level-origin id (low word plane 0, high word
    /// plane 1); set from each plane's flag byte by `read_packed_int_table`.
    pub level_origin: i32,
    /// `a.b: I` — the map-category selector `read_map_section` derives from the
    /// requested map id (consumed by the placement parsers). Distinct field from
    /// the `a.b: [[I` tile map.
    pub map_category: i32,

    // --- placement-parser tally counters, reset at the top of read_map_section ---
    /// `a.B: I`.
    pub tally_b: i32,
    /// `a.J: I`.
    pub tally_j: i32,
    /// `a.K: I`.
    pub tally_k: i32,
    /// `a.l: I`.
    pub tally_l: i32,
    /// `a.E: I`.
    pub tally_e: i32,
    /// `a.c: I`.
    pub tally_c: i32,
    /// `a.n: I`.
    pub tally_n: i32,
    /// `a.j: I` (init 0) — the placement item count `read_placement_items` stamps
    /// from its leading count byte (`a.j = b2`); reset by `a.q`. Distinct from the
    /// tally `a.J: I` ([`tally_j`](Self::tally_j)).
    pub placement_item_count: i32,

    // --- statics used by the (boundary) level-build / generator paths ---
    /// `a.a: Z` (init true) — rebuild-tile-render flag read by `build_level`.
    pub rebuild_tiles: bool,
    /// `a.d: I` — the "departed level" fallback (get/set_departed_level).
    pub departed_level: i32,
    /// `a.L: I` — the generated grid width (32).
    pub gen_w: i32,
    /// `a.I: I` — the generated grid height (32).
    pub gen_h: i32,
    /// `a.s: I` (jadx `f89s`) — the generated map's terrain KIND (`try_load_map`
    /// stamps it; 2 selects the 435 return-label text). Nee `loading_map` (a
    /// boundary-era misread; the bytecode stores the folded terrain kind).
    pub gen_terrain_kind: i32,
    /// `a.e: I` (`<clinit>` init -1) — the DOOR-FACING override. The trigger-script
    /// facing opcode 46 writes it (the direction the player should face on arriving
    /// at the destination map); the next map's player-spawn `teleport_player`
    /// (`c.m71f`) consumes it (`if (a.e >= 0) { w[30] = a.e; a.e = -1; }`) and clears
    /// it back to the -1 sentinel. ONE owner (R4). DISTINCT static from the method
    /// `a.e` (`read_def_u`) and the `a.e: [[I` def table, same obf letter.
    pub door_facing: i32,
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

/// One decoded composed-character model — the eight `.mdl` body sections
/// `c.c:(I)V` (`m97c`) reads, collapsed into a single owner per model slot (R4).
/// The obfuscator spreads them across `f188b`/`f189a`/`f190c`/`f192a`/`f193b`/
/// `f194a`/`f195c`/`f196a`; each field below names the section it holds and the
/// original static. Bytes stay `i8` (Java `byte`, signed) because the render math
/// reads several as signed anchors/offsets. See `docs/FORMATS.md` `.mdl` and
/// [`crate::model`].
#[derive(Debug, Clone, Default)]
pub struct Model {
    /// `f188b[slot]` — section 1 (part streams): `[frame][part(17)]` → a run of
    /// 5-byte entries `[duration, slot0, slot1, slot2, slot3]`.
    pub streams: Vec<Vec<Vec<i8>>>,
    /// `f189a[slot]` — section 2 (part attach): `[frame][state]` → 68 bytes
    /// (`17 parts × 4 slots`); each byte is a sprite id `b3` for `(part, slot)`,
    /// `-1` = empty.
    pub attach: Vec<Vec<Vec<i8>>>,
    /// `f192a[slot]` — section 3 (frame meta): a flat `sprite_count × 6` shorts
    /// table indexed `b3*6 + k`. `m97c` force-writes slot `k==1` to `-1`.
    pub meta: Vec<i16>,
    /// `f193b[slot]` — section 4 (blob table): `[index]` → bytes; the part
    /// substitution channel selects `blobs[s4][i5]` → a replacement sprite id.
    pub blobs: Vec<Vec<i8>>,
    /// `f194a[slot]` — section 5 (int matrices): `[matrix][row][col]` i32. Only
    /// the row/matrix lengths are read (channel-count bounds `h`/`m90e`).
    pub matrices: Vec<Vec<Vec<i32>>>,
    /// `f195c[slot]` — section 6 (trailing bytes): the per-channel bound table
    /// `f(iArr, i2)` reads.
    pub tail: Vec<i8>,
    /// `f190c[slot]` — section 7 region tables: `[sprite]` → 7-byte records
    /// `[?, anchorX, anchorY, w, h, offX, offY]`.
    pub regions: Vec<Vec<i8>>,
    /// `f196a[slot]` — section 7 payload images: `[sprite][variant]`; the decoded
    /// PNG (`None` = an unfilled/absent variant).
    pub images: Vec<Vec<Option<gothic_me::Image>>>,
    /// `f191a[slot]` — the DERIVED per-frame Mascot anchor/bbox table
    /// (`[frame][state][part(17)]` → `runs × 4` shorts `[minX, minY, maxX, maxY]`),
    /// computed by `load_model`'s tail from the streams/attach/regions and read by
    /// `mascot_frame_anchor` (`c.a:([IZ)[S`, jadx `m96a`).
    pub anchors: Vec<Vec<Vec<Vec<i16>>>>,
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
    /// Host model of the level-load `Thread` (`b`) being alive. Java spawns the load
    /// off-thread (`new Thread(c.a).start()`, `menu_action` New Game / map-change and
    /// the boot slide-show); the single-threaded transliteration collapses that thread
    /// into a host pump: [`crate::canvas::main_loop_tick`] runs the spawned task to
    /// completion at the top of the tick and clears this flag (the `d.run`
    /// host-capability pattern, D6). Not a Java static — a behavioral host field.
    pub load_task_active: bool,
    /// Host model of `c.a: Lb;` being non-null (the task object exists once the
    /// first `new b()` configure ran). `render_frame`'s states 1/3 read it: before
    /// any configure the boot paints the splash (state 1) or nothing (state 3)
    /// instead of the progress render. Set by `configure_map_load` /
    /// `configure_deferred_op` (the `new b()` collapse sites); never cleared, as
    /// retail never nulls `c.a`. A behavioral host field (R4 companion).
    pub load_task_constructed: bool,
    /// Host model of `MIDlet.destroyApp(false)` (the ag case-4 / menu Exit arm):
    /// the host reads it and quits. A behavioral host field (the D35 pattern).
    pub app_destroy_requested: bool,
    /// Host model of `platformRequest(url)` (the promo arm 5): the URL is stashed
    /// for the host; the modeled return is `false` (no browser-forced exit), so
    /// the arm falls to the menu — a reviewed host-capability decision.
    pub platform_request_url: Option<String>,

    // --- player / entities / inventory / defs ---
    /// `c.w: [I` — the ~55-int player entity record.
    pub player_state: Vec<i32>,
    /// `c.q: [[I` — runtime NPC/creature records.
    pub npc_entities: Vec<Vec<i32>>,
    /// `c.a: [[[I` — inventory: 6 categories of item-slot rows.
    pub inventory: Vec<Vec<Vec<i32>>>,
    /// `c.a: [[I` — the 30-column entity/item definition table filled by the
    /// `d`-pack header parser `read_entity_defs` (`a.i`). One row per definition.
    pub npc_defs: Vec<Vec<i32>>,
    /// `c.B: [I` (private int[]) — an int lookup table loaded from the `/a`
    /// master-data pack by `load_master_data`, indexed by shifted magnitudes
    /// (`B[i >> 8]`, `B[i >> 4] >> 2`, …) to derive a bit-length/scale in the
    /// coordinate math. Behavioral name (low; the obfuscated letter is `B`, R10).
    pub magnitude_lut: Vec<i32>,

    // --- `"d"`-pack header definition tables (one owner per c.* target, R4) ---
    // Each is filled once by its `a.*` header section parser and left resident
    // (later loads `skip(len-2)` over an already-populated table). Column widths
    // and the per-column field decode come from the parsers, not the stream.
    /// `c.r: [[I` (7 cols) — filled by `read_def_r` (`a.q`).
    pub def_r: Vec<Vec<i32>>,
    /// `c.c: [[I` (5 cols) — filled by `read_def_c` (`a.d`). Distinct field from
    /// the `c.c: [[S` sprite-region table.
    pub def_c: Vec<Vec<i32>>,
    /// `c.e: [[I` (17 cols) — filled by `read_def_e` (`a.c`).
    pub def_e: Vec<Vec<i32>>,
    /// `c.p: [[I` (14 cols) — filled by `read_def_p` (`a.l`). Distinct from the
    /// `c.p: [I` per-level bitmask.
    pub def_p: Vec<Vec<i32>>,
    /// `c.w: [[I` (6 cols) — sprite/tile-graphic definitions filled by
    /// `read_def_w` (`a.p`). Distinct field from the `c.w: [I` player record.
    pub def_w: Vec<Vec<i32>>,
    /// `c.h: [[I` (12 cols) — filled by `read_def_h` (`a.r`).
    pub def_h: Vec<Vec<i32>>,
    /// `c.u: [[I` (11 cols) — filled by `read_def_u` (`a.e`).
    pub def_u: Vec<Vec<i32>>,
    /// `c.g: [[I` (5 cols) — filled by `read_def_g` (`a.m`).
    pub def_g: Vec<Vec<i32>>,
    /// `c.t: I` — `read_def_g` tally of `def_g` rows whose col 1 == 0. Distinct
    /// from the `c.t: [[I` trigger table and the `c.t: [I` level bitmask.
    pub def_g_count_type0: i32,
    /// `c.ab: I` — `read_def_g` tally of `def_g` rows whose col 1 == 1.
    pub def_g_count_type1: i32,

    // --- per-level entity-state bitmask tables (int[map_count], read_map_section) ---
    // Allocated together (guarded on `c.n == null`) the first time a map section
    // is read; indexed by map id. `c.s` reuses [`enemies_killed_mask`].
    /// `c.n: [I`.
    pub level_bitmask_n: Vec<i32>,
    /// `c.O: [I`.
    pub level_bitmask_o: Vec<i32>,
    /// `c.K: [I`.
    pub level_bitmask_k: Vec<i32>,
    /// `c.t: [I` — distinct from the trigger table `c.t: [[I`.
    pub level_bitmask_t: Vec<i32>,
    /// `c.M: [I`.
    pub level_bitmask_m: Vec<i32>,
    /// `c.J: [I`.
    pub level_bitmask_j: Vec<i32>,
    /// `c.p: [I` — distinct from the def table `c.p: [[I`.
    pub level_bitmask_p: Vec<i32>,
    /// `c.Q: [I` — container/shop linked-list heads.
    pub container_contents: Vec<i32>,

    // --- per-map runtime placement tables (filled by the `a.b` placement sub-
    //     parsers each map load; nulled by `a.q` reset). One owner per c.* target
    //     (R4). Column widths + the per-column decode come from the parsers. ---
    /// `c.f200t: [[I` (7 cols) — the trigger table filled by `read_placement_triggers`
    /// (`a.k`): an opcode byte in col 0 selects a variable-width operand read.
    /// Distinct from the def-`g` tally `c.t: I` and the level bitmask `c.t: [I`.
    pub trigger_table: Vec<Vec<i32>>,
    /// `c.f199b: [[B` — the raw placement blob list filled by `read_placement_blobs`
    /// (`a.j`): `count` length-prefixed byte arrays read verbatim.
    pub placement_blobs: Vec<Vec<i8>>,
    /// `c.a: Ljava/util/Hashtable;` (jadx `f237a`) — raw dialogue-string bytes,
    /// keyed by the packed 24-bit text id. `prefetch_dialogue_texts` rebuilds it
    /// from the references in `placement_blobs`; `dialogue_text` decodes entries.
    pub text_cache: HashMap<i32, Vec<i8>>,
    /// `c.a: B` — encoding selector read from byte 2 of the most recently opened
    /// dialogue `.lng` header: 0 Latin-1, 1 UTF-16LE, 2 modified UTF-8.
    pub text_encoding_mode: i8,
    /// `c.f115l: [[I` (7 cols) — the object placement table filled by
    /// `read_placement_objects` (`a.g`). Sized `count + tally_j + 15` (the tail
    /// rows are reserved runtime slots). Distinct from the def table `c.p`.
    pub placement_objects: Vec<Vec<i32>>,
    /// `c.f116d: [[I` (6 cols) — the item placement table filled by
    /// `read_placement_items` (`a.a:(DIS)V`). Sized `count + tally_n`.
    pub placement_items: Vec<Vec<i32>>,
    /// `c.f122f: [[I` (6 cols) — the marker placement table filled by
    /// `read_placement_markers` (`a.n`). Sized exactly `count`.
    pub placement_markers: Vec<Vec<i32>>,
    /// `c.f123b: [[I` — the per-creature auxiliary table `read_placement_creatures`
    /// (`a.f`) allocates alongside `npc_entities` (`new int[count][]`, jagged: rows
    /// start empty/`null` and are filled by the `c` sim, not the parser).
    pub creature_aux: Vec<Vec<i32>>,
    /// `c.f118x: [[I` (11 cols) — the exit/portal placement table filled by
    /// `read_placement_exits` (`a.h`). Each record is a fixed 9-byte frame, then
    /// derived tile coordinates (`>>12`/`%4096` of `b*4096 ± (b*4096)/tile_w`) and
    /// RNG-seeded runtime state; sized exactly `count`. Merged into the master
    /// entity table `a.d` alongside the categories/objects/items.
    pub placement_exits: Vec<Vec<i32>>,
    /// `c.i: [[I` (9 cols) — placement category 0 (`read_placement_category`
    /// `a.a:(DIS,0)`), sized `count + tally_b + 15`; its rows link the `def_e`
    /// table (`c.a` flag bit 6/64). Distinct from the tile size `a.i:I`.
    pub placement_category_0: Vec<Vec<i32>>,
    /// `c.n: [[I` (9 cols) — placement category 1 (`a.a:(DIS,1)`), sized
    /// `count + tally_l + 15`; rows link the `def_p` table (flag bit 7/128).
    pub placement_category_1: Vec<Vec<i32>>,
    /// `c.f121y: [[I` (8 cols) — placement category 2 (`a.a:(DIS,2)`), sized
    /// `count + tally_k + 15`; rows link the `def_h` table (flag bit 13/8192).
    pub placement_category_2: Vec<Vec<i32>>,
    /// `c.f174n: Z` (init false) — a world/sim flag reset each frame by the `c`
    /// update and set by `read_placement_exits` when a `b6 == 5` exit lands under
    /// the `level_bitmask_n` bit; the `c` sim later reads it to force per-entity
    /// state decay (`update_npcs`). Written here by the exits parser (a behavioral
    /// home like the placement tallies); its full read semantics are a `c`-sim
    /// boundary. Low confidence.
    pub world_flag_n: bool,
    /// `c.j: [[I` (init null) — the level-build projectile table allocated by
    /// `build_table_j`, appended to the master table `a.d` by
    /// `build_entity_table` (`a.o`), and ticked by the projectile simulation.
    /// Distinct from the `c.j: Z` input flag
    /// ([`lockpick_open`](Self::lockpick_open)); G-16 establishes this as the one
    /// owner rather than a separate `projectiles` table.
    pub table_j: Vec<Vec<i32>>,
    /// `c.o: [[I` (init null) — the eight-row effect arena allocated by
    /// `build_table_o` and appended to `a.d` after `table_j`. Its `a.o` rows carry
    /// flags `0x40000|8|0x8000|0x10000`; G-16 establishes this as the one owner
    /// rather than a separate `particles` table.
    pub table_o: Vec<Vec<i32>>,
    /// `c.m: [[I` (jadx `f245m`, init null rows) — `spell_targets`: the per-slot
    /// spell TARGET reference (`w`, a `q` row, or a master row the bolt locks) —
    /// the Java aliases `int[]` rows; the Rust holds `Option<EntityRef>` (D27).
    pub spell_targets: Vec<Option<EntityRef>>,
    /// `c.b: [[S` (jadx `f127b`, `new short[8][60]` at the arena init `c.T`) —
    /// `effect_particles`: ten 6-short particle records per effect row (x, y,
    /// height, +3 unused) the kind-9/13 spawners seed and their steppers rise.
    pub effect_particles: Vec<Vec<i16>>,
    /// `c.w: I` (jadx `f250w`, `<clinit>` 0) — `effect_cursor`: the round-robin
    /// slot cursor of the eight-row effect arena (`++ % 8` per spawn).
    pub effect_cursor: i32,
    /// `c.f244v: [[I` (init null) — the ten-row spell table allocated by
    /// `build_table_v` and appended to `a.d` after `table_o`. Its `a.o` rows carry
    /// flags `0x4000|8`; G-16 establishes this as the one owner rather than a
    /// separate `active_spells` table.
    pub table_v: Vec<Vec<i32>>,
    /// `c.S: [I` (init null) — the tile render / occupancy grid, allocated by
    /// `build_level` as `new int[dim1*2 * dim0*2 * 3]` when `a.rebuild_tiles`. Each
    /// tile cell owns 3 ints; `+2` holds packed occupancy/collision bits. Empty
    /// (`null`) until that allocation; `register_in_occupancy_grid` (`c.b:([IZ)V`)
    /// early-returns while it is empty. Distinct from the method `c.S:()V`
    /// ([`crate::sprite`]'s `init_sprite_atlas`), same obfuscated letter.
    pub tile_render: Vec<i32>,

    // --- per-level progress bitmasks (serialized) ---
    /// `c.D: [I` — per-level progress bitmask.
    pub progress_mask_d: Vec<i32>,
    /// `c.s: [I` — per-level enemies-killed bitmask.
    pub enemies_killed_mask: Vec<i32>,
    /// `c.s: [[I` (`new int[19][4]`) — the QUEST/journal state table. Allocated by
    /// `alloc_core_arrays` (`c.z`) on New Game; the trigger-script quest opcodes 80
    /// (start/advance an objective) and 81 (complete it) are its ONE writer (R6, no
    /// runtime overlay). Row cols: `[0]` low-short = status (0 none / 1 active / 2
    /// done), high-short = the objective's dialogue/name id; `[1]` current value;
    /// `[2]` the span (max). DISTINCT static from `c.s: [I` (`enemies_killed_mask`)
    /// and `c.s: I`/`c.s: Z` (heavily obf-collided in `c`); the 2-D access
    /// (`s[n][col]`) pins it to the `int[][]` field.
    pub quest_table: Vec<Vec<i32>>,

    // --- rendering ---
    /// `c.F: [I` — the color palette.
    pub color_palette: Vec<i32>,
    /// `c.a: [Ljavax/microedition/lcdui/Font;` (jadx `f100a`) — the 3 device
    /// fonts `load_fonts` (`HG.m2a`) builds; slot 2 is the menu-item font the paint
    /// sets before drawing a row label. `None` = the pre-init `getDefaultFont`
    /// placeholder each slot starts as.
    pub fonts: Vec<Option<gothic_me::Font>>,
    /// `c.f: [I` — per-font packed metrics.
    pub font_metrics: Vec<i32>,
    /// `c.f: [S` (jadx `f107f`, `new short[165]`) — 15 scroll/layout regions of
    /// 11 shorts each; the menu layout writes a region's bounds (`set_scroll_*`).
    /// Distinct field from `c.f: [I` (font_metrics), same obfuscated letter.
    pub scroll_region_table: Vec<i16>,
    /// `c.g: [S` (jadx `f108g`, `new short[45]`) — 15 font slots of 3 shorts
    /// `[dx, dy, 0]`; written by `set_font_slot` (`c.f:(III)V`). Distinct from
    /// `c.g: [[I` (def_g) and `c.g: Ljava/lang/String;` (boot_about_text).
    pub font_offset_table: Vec<i16>,
    /// `c.c: [S` — `marquee_direction` (jadx `f109c`, `new short[15]`): the
    /// vertical-marquee direction cursor `draw_text_lines` stamps (0 idle /
    /// 1 bounced-down / 2 bounced-up). Retail reads it nowhere — modeled
    /// verbatim as the write-only owner (R7).
    pub marquee_direction: Vec<i16>,
    /// `c.aC: I` — canvas width (`getWidth()` in the `c` constructor); read by the
    /// menu layout. Not set by `<clinit>` (0 default) — a host/test supplies it.
    pub screen_width: i32,
    /// `c.l: I` — canvas height (`getHeight()`); read by the menu layout.
    pub screen_height: i32,
    /// `c.q: I` — camera pixel X.
    pub camera_x: i32,
    /// `c.c: I` — camera pixel Y.
    pub camera_y: i32,
    /// `c.F: I` (jadx `f168F`) — the camera-follow **target** pixel X: where the
    /// smoothed camera (`camera_x`) is easing toward. [`crate::canvas::update_camera`]
    /// (`c.k`) recomputes it each frame from the player (or the player↔combat-target
    /// midpoint) and low-pass filters `camera_x` toward it. Distinct field from the
    /// `c.F: [I` palette (`color_palette`) and the `c.F:()V` method, same letter.
    pub camera_target_x: i32,
    /// `c.f: I` (jadx `f169f`) — the camera-follow **target** pixel Y (see
    /// [`Self::camera_target_x`]). Distinct from the many other `c.f` members.
    pub camera_target_y: i32,
    /// `c.u: I` (jadx `f252u`, static, init 0) — the in-world HUD **top-banner
    /// height** in pixels. The overworld info-plate builder (`c.m:()V`) computes it
    /// from the loaded plate sprites + the level-name font height; the overworld
    /// HUD render (`c.a:(Graphics)V`) draws the plate to this height, and the
    /// overworld camera clamp in [`crate::canvas::update_camera`] uses it as the
    /// top scroll margin so the world does not scroll under the plate. `0` until the
    /// plate builder runs. Distinct from `c.u: [[I` (`def_u`) and the `c.u: Z` move
    /// flag, same letter.
    pub hud_top_margin: i32,
    /// `c.a: Ljavax/microedition/lcdui/Image;` (jadx `f132a`) — the offscreen tile
    /// cache. A mutable `gothic-me` Image `alloc_camera_tile_buffer` (`c.K`) sizes
    /// to `cache_cols*tile_w × cache_rows*tile_h`; `blit_tile_region` (`c.c`) paints
    /// the visible tile grid into it and `tile_background` (`c.p`) blits it to the
    /// screen. `None` until allocated (D28 was collapsed; increment 19 realizes it).
    pub tile_buffer: Option<gothic_me::Image>,
    /// `c.a: Ljavax/microedition/lcdui/Graphics;` (jadx `f133a`) — in Java the tile
    /// buffer's retained `getGraphics()`. Here the cache is drawn through a transient
    /// [`gothic_me::Graphics`] created over [`Self::tile_buffer`] per refresh (the
    /// same observable), so no persistent Graphics handle is stored; kept for
    /// provenance, always `None`.
    pub tile_buffer_gfx: Option<Unmodeled>,
    /// `c.X: I` (jadx `X`) — tile-cache width in tiles (`screen_width/tile_w + 2`),
    /// set by `alloc_camera_tile_buffer` (`c.K`).
    pub cache_cols: i32,
    /// `c.s: I` (jadx `f134s`) — tile-cache height in tiles (`screen_height/tile_h
    /// + 2`), set by `alloc_camera_tile_buffer` (`c.K`). (Distinct from `game_state`
    /// `c.I`; the task's `f134s` hint conflated the two.)
    pub cache_rows: i32,
    /// `c.H: I` (jadx `H`) — the cache's current top tile column origin; `-1` forces
    /// a full refresh. Updated by `refresh_tile_cache` (`c.E`).
    pub cache_col_origin: i32,
    /// `c.af: I` (jadx `af`) — the cache's current top tile row origin; `-1` forces a
    /// full refresh. Updated by `refresh_tile_cache` (`c.E`).
    pub cache_row_origin: i32,
    /// `c.a: Z` (jadx `f135a`) — the cache "full redraw" flag; `alloc_camera_tile_buffer`
    /// sets it `true`, `refresh_tile_cache` clears it after the first full paint.
    pub cache_dirty_full: bool,
    /// `c.b: Ljavax/microedition/lcdui/Image;` — the splash/intro slide image the
    /// boot/intro slide-shows load from `/sNN.png` (batch 9: a real [`gothic_me::Image`];
    /// the former `Unmodeled` handle).
    pub splash_image: Option<gothic_me::Image>,
    /// `c.as: I` — `slide_index`, the boot/intro slide cursor (also the splash
    /// wash-palette selector `F[27 + as - 1]`). Batch 9 gives it its Rust home
    /// (formerly a java-unpaired boot field).
    pub slide_index: i32,
    /// `c.f: J` — `slide_timer_ms`: the 3-second slide-advance stamp (0 = fire now).
    pub slide_timer_ms: i64,
    /// `c.c: J` — `boot_menu_at`: the 1-second post-load menu-handoff deadline
    /// (-1 = unarmed).
    pub boot_menu_at: i64,
    /// `c.x: Z` — `slide_fallback_used`: the intro's one-shot sprite-159 fallback latch.
    pub slide_fallback_used: bool,
    /// `c.b: [S` — 11 shorts per sprite.
    pub sprite_meta: Vec<i16>,
    /// `c.c: [[S` (jadx `f176c`) — the per-sprite frame-region table: 7 shorts per
    /// frame `[srcSprite, x, y, w, h, anchorDx, anchorDy]`. `None` row = Java
    /// `null` (not yet loaded); filled by `load_sprite_frame` from the `.off`
    /// resource or a synthesized cols×rows grid.
    pub sprite_regions: Vec<Option<Vec<i16>>>,
    /// `c.a: [[Ljavax/microedition/lcdui/Image;` (jadx `f177a`) — decoded frame
    /// images, one row per sprite id (`[i2][0]` is the page image; extra columns
    /// hold scaled M3G variants the 2D build never fills). `None` outer = Java
    /// `null` row (unallocated); `Some(vec![None; n])` once sized. Populated by
    /// `load_sprite_frame` via `Image.createImage(image_read_buffer, 0,
    /// image_read_len)`.
    pub sprite_frames: Vec<Option<Vec<Option<gothic_me::Image>>>>,
    /// `c.j: [I` — per-sprite load-request bitmask.
    pub sprite_load_flags: Vec<i32>,
    /// `c.a: Ljava/io/DataInputStream;` (jadx `f182a`) — the forward cursor over
    /// the packed `/i` index, modeled as a [`ByteSource`] (a resource stream is a
    /// cursor over its bytes; `read_packed_sprite`'s `u()` re-seek repositions it
    /// past the directory header, the observable of the mark/reset-or-reopen).
    pub sprite_index_stream: Option<ByteSource>,
    /// `c.g: [B` (jadx `f181g`) — scratch buffer for the current packed image
    /// bytes, sized once by `init_sprite_atlas` from the `/i` header.
    pub image_read_buffer: Vec<i8>,
    /// `c.E: I` (jadx `f180E`) — the byte length of the PNG currently staged in
    /// `image_read_buffer` (set by `read_packed_sprite`, consumed by the
    /// `createImage(buf, 0, len)` decode).
    pub image_read_len: i32,
    /// `c.U: I` — the sprite id whose page image last landed in
    /// `image_read_buffer` (`read_packed_sprite` sets it; `load_sprite_frame`
    /// skips a re-read when `last_loaded_sprite == i2`). `init_sprite_atlas` sets
    /// it to -1.
    pub last_loaded_sprite: i32,
    /// `c.f: [B` (jadx `f183f`) — a packed or standalone `/NNN.png` staged for
    /// `load_png_asset`/`load_model` when `read_packed_sprite` is called with
    /// destination `-1`. An empty zero-capacity Vec is Java `null`; an allocated
    /// zero-length byte array retains positive capacity.
    pub loose_png_bytes: Vec<i8>,
    /// `c.b: [B` (jadx `f184b`) — the matching loose `.off` payload, excluding
    /// its leading frame-count byte. An empty zero-capacity Vec is Java `null`;
    /// an allocated zero-length byte array retains positive capacity.
    pub loose_off_bytes: Vec<i8>,

    /// The 8 composed-character model slots (`f188b`/`f189a`/`f190c`/`f192a`/
    /// `f193b`/`f194a`/`f195c`/`f196a` collapsed into one owner per slot, R4). A
    /// `None` slot is Java's `f188b[i] == null` (unloaded); [`crate::model::load_model`]
    /// (`c.c:(I)V`/`m97c`) decodes an `.mdl` into it and [`crate::model::render_model`]
    /// (`c.d:([I,Graphics)V`) composes the paper-doll figure from it. Allocated to
    /// 8 slots by `class_init_c` (Java `f188b = new byte[8][][][]`).
    pub models: Vec<Option<Model>>,

    /// `c.k: [[I` — active script-action slots.
    pub active_scripts: Vec<Vec<i32>>,
    // NOTE (increment 29, R4): the trigger/event table `c.t: [[I` is owned solely by
    // [`Self::trigger_table`] (`c.f200t`, filled by `read_placement_triggers`/`a.k`).
    // A former `triggers` mirror here was never populated by the map load, so
    // real-map triggers never reached `run_scripts`/`dispatch_trigger`; it is
    // removed and those consumers now read `trigger_table` — the single Java `c.t`.

    // --- input ---
    /// `c.d: [[B` — action→keys table (41 actions).
    pub action_key_map: Vec<Vec<i8>>,
    /// `c.d: [B` — per-button key-down state.
    pub key_down_state: Vec<i8>,
    /// `c.c: [B` — per-button key-up state.
    pub key_up_state: Vec<i8>,
    /// `c.e: [B` — per-action input state.
    pub action_state: Vec<i8>,
    /// `c.f: J` (jadx `f101f`, init 0) — the splash/intro **attract timer** (ms of
    /// the last slide advance). `update_by_state` cases 1/2 advance the boot slide
    /// show against it, and `keyPressed` resets it to 0 in the boot/intro states so
    /// a keypress restarts the dwell. Distinct field from `c.f: [I` (font_metrics)
    /// and `c.f: [S` (scroll_region_table), same obfuscated letter. Behavioral name
    /// (low; not in symbols.toml).
    pub attract_timer_ms: i64,

    // --- input dispatch guard flags (process_input_actions / Y) ---
    // The `Y` controller nests these modal locks around the menu/world input arm.
    // All are `false` at `<clinit>`, so the top-level menu (hud_overlay_active) arm
    // runs by default. Identities resolved batch 6 (finding N-3): the "quick-item /
    // info / map" behavioral labels were mislabels — c.j is the LOCKPICK modal and
    // c.r/c.h are the quickslot ASSIGN/USE overlays.
    /// `c.j: Z` (jadx `f242j`) — `lockpick_open`: the LOCKPICK minigame modal
    /// (raised by [`crate::input::open_lockpick`], consumed by
    /// [`crate::input::lockpick_input`]; the overlay PAINT is the one remaining
    /// lockpick boundary).
    pub lockpick_open: bool,
    /// `c.k: I` (jadx `f240k`) — `lockpick_count`: the live pick count during
    /// the minigame (a wrong step that breaks a pick decrements it).
    pub lockpick_count: i32,
    /// `c.J: I` (jadx `f241J`) — `lockpick_start_count`: the count latched at
    /// open; `commit_lockpick_use` derives the used picks, and the door arm
    /// reads it as the opened-at-all signal (STALE on a 0-pick open — retail;
    /// nee the placeholder interact_result_j).
    pub lockpick_start_count: i32,
    /// `c.D: I` (jadx `f239D`) — `lockpick_pattern_len`: the pattern length
    /// (the door's col-8 byte 3).
    pub lockpick_pattern_len: i32,
    /// `c.P: I` — `lockpick_progress`: the current pin index (a wrong step
    /// resets it to 0).
    pub lockpick_progress: i32,
    /// `c.ap: I` — `lockpick_pattern`: LOW = the door's pattern bits (col-9
    /// HIGH short), HIGH = the door's master index.
    pub lockpick_pattern: i32,
    /// `c.f: Ljava/lang/String;` (jadx `f243f`) — `lockpick_caption`: the
    /// " x N" remaining-picks caption the overlay paints. `None` until built
    /// (the Java null).
    pub lockpick_caption: Option<String>,
    /// `c.r: Z` (jadx `f137r`) — `quickslot_assign_open`: the quickslot ASSIGN
    /// overlay (raised by `menu_action(15)`, consumed by
    /// [`crate::input::quickslot_assign_input`], `c.y:()V`).
    pub quickslot_assign_open: bool,
    /// `c.a: Ljava/lang/String;` (jadx `f145a`, init null) — the ACTIVE-QUICKSLOT info
    /// text: the display name (optional affix prefix + item name + affix suffix, or the
    /// localized `429` "empty" line) built by [`crate::canvas::build_quickslot_name`]
    /// (`c.f:()V`) when `menu_action(15)` opens the quickslot info overlay
    /// (`quickslot_assign_open`). `None` until first built (the boundaried `c.i` info painter
    /// is its only reader). Distinct from the many other `c.a` homes — same obf letter,
    /// resolved by descriptor. New owner (inc-40-A).
    pub quickslot_info_text: Option<String>,
    /// `c.h: Z` (jadx `f136h`) — `quickslot_use_open`: the quickslot USE overlay
    /// (raised by the world `a(95)` arm, consumed by
    /// [`crate::input::quickslot_use_input`], `c.ae:()V`).
    pub quickslot_use_open: bool,
    /// `c.e: [S` (jadx `f140e`) — `quickslot_slot_pos`: the eight (x,y)
    /// quickslot cell positions [`crate::world::build_quickslot_layout`]
    /// rebuilds (empty until the level build's `init_quickslot_layout`).
    pub quickslot_slot_pos: Vec<i16>,
    /// `c.S: I` (jadx `f138S`, `<clinit>` 4) — `quickslot_gap_x`: the
    /// horizontal cell gap (min 4).
    pub quickslot_gap_x: i32,
    /// `c.x: I` (jadx `f139x`) — `quickslot_gap_y`: the vertical row gap (min 4).
    pub quickslot_gap_y: i32,
    /// `c.d: S` (jadx `f141d`) — `quickslot_caption_x`: the caption box left.
    pub quickslot_caption_x: i16,
    /// `c.b: S` (jadx `f142b`) — `quickslot_caption_y`: the caption box top.
    pub quickslot_caption_y: i16,
    /// `c.c: S` (jadx `f143c`) — `quickslot_caption_w`: the caption box width.
    pub quickslot_caption_w: i16,
    /// `c.a: S` (jadx `f144a`) — `quickslot_caption_h`: the caption box height.
    pub quickslot_caption_h: i16,
    /// `c.z: Z` (jadx `z`, `<clinit>` false) — `quickslot_digit_pick`: a digit
    /// action (101..108) picked a quickslot directly in
    /// [`crate::input::navigate_selection`]; the overlay handlers treat it as an
    /// activation edge.
    pub quickslot_digit_pick: bool,
    /// `c.A: Z` (jadx `f207A`) — the pause-key arming guard read by `Y`'s
    /// `is_action(90)` pause-toggle condition.
    pub pause_key_armed: bool,
    /// `c.p: Z` (jadx `p`) — a scripted-sequence input override; when set it
    /// bypasses the modal locks (`!lock || scripted_input_lock`). Distinct field
    /// from `c.p: [I`/`c.p: [[I`, same obfuscated letter.
    pub scripted_input_lock: bool,

    // --- movement intent + player-sim state (process_input_actions case 6 / Z) ---
    // `Y`'s world case-6 arm maps the per-tick action edges to these directional
    // **movement-intent flags**; the player-movement sim `Z` consumes them (moving
    // `player_state` on the tile grid, respecting the tile-map walkability), then
    // clears them at the end of the tick. All `false` at `<clinit>`. The four
    // directions are unambiguous from the consumer (each sets a `player_state[30]`
    // facing and a fixed-point step); `move_intent_walk`/`_action` are the walk/step
    // activation and the action-100 toggle.
    /// `c.d: Z` (jadx `f154d`) — move UP this tick (`player_state[5] -= step`,
    /// facing 0). Distinct field from `c.d` (font/map/save homes), same obf letter.
    pub move_intent_up: bool,
    /// `c.u: Z` (jadx `f155u`) — move DOWN (`player_state[5] += step`, facing 2).
    /// Distinct from `c.u: [[I` (`def_u`).
    pub move_intent_down: bool,
    /// `c.l: Z` (jadx `f152l`) — move LEFT (`player_state[4] -= step`, facing 3).
    /// Distinct from `c.l: I` (`screen_height`) and `c.l:(I)Z`.
    pub move_intent_left: bool,
    /// `c.b: Z` (jadx `f153b`) — move RIGHT (`player_state[4] += step`, facing 1).
    /// Distinct from the other `c.b` homes, same obf letter.
    pub move_intent_right: bool,
    /// `c.f: Z` (jadx `f156f`) — the walk/step activation (action 35). Gates the
    /// entity step commit and the walk animation in `Z`. Distinct from the other
    /// `c.f` homes (font_metrics, scroll_region_table, attract_timer_ms).
    pub move_intent_walk: bool,
    /// `c.c: Z` (jadx `f157c`) — the action-100 toggle intent, consumed by `Z`'s
    /// `Q()` target-cycle (a boundary). Distinct from the other `c.c` homes.
    pub move_intent_action: bool,
    /// `c.s: Z` (jadx `f246s`, init false) — a scripted/frozen-frame lock read by
    /// `Z`: while set, the movement + animation blocks are skipped. Behavioral home
    /// (low). Distinct from `c.s: [[I`/`c.s: [I` (persistent/killed-mask tables).
    pub sim_frozen: bool,
    /// `c.aA: I` (init -1) — the walk-animation frame cadence counter `Z` decrements
    /// each moving tick (`aA--; if aA <= 0 { aA = 4 }`). Behavioral home (low).
    pub walk_anim_counter: i32,
    // The interaction probe key `c.b:I` (jadx `f148b`) and style `c.V:I` — the
    // `<clinit>` -1 sentinels the marker/prompt gate and the probe reset consume — are
    // owned by `pick_object_kind` / `pick_object_style` (below), NOT split off as a
    // second mirror here (R4, increment 39-B; retires the former `interact_substate` /
    // `sim_scratch_v` copies).
    /// `c.C: I` (init -1) — the combat-lock target `Z` records for the current melee
    /// swing (`C = combat_target` on commit; read after the melee boundary).
    /// Behavioral home (low). Distinct from the method `c.C:()V`
    /// (`clear_action_state`).
    pub melee_lock_target: i32,
    /// `c.f158g: Z` (init false) — "has an acquired combat target" flag `Z`'s
    /// targeting block (a boundary) maintains. Behavioral home (low).
    pub has_combat_target: bool,
    /// `c.f159i: Z` (init false) — a melee-swing-in-progress flag paired with
    /// `melee_lock_target`. Behavioral home (low).
    pub melee_in_progress: bool,
    /// `c.f160m: Z` (init false) — an auto-target suppression flag read by `Z`'s
    /// targeting block (a boundary). Behavioral home (low).
    pub auto_target_suppressed: bool,
    /// `c.f161d: I` (init -1) — the melee/attack cooldown counter `Z` decrements each
    /// tick; `< 0` re-arms the step commit. Behavioral home (low).
    pub attack_cooldown: i32,

    // --- HUD / dialogue / target / audio ---
    /// `c.ai: I` — world-object id under the interaction probe. Set to the running
    /// index of the last object [`pick_object_at_tile`](crate::world::pick_object_at_tile)
    /// resolved, and — with [`pick_object_kind`](Self::pick_object_kind) — the
    /// `(ai, b)` probe-identity key [`probe_interaction`](crate::world::probe_interaction)
    /// change-detects (increment 38-B).
    pub interaction_target_id: i32,
    /// `c.b: I` / jadx `f148b` (init -1 at `<clinit>`) — the KIND code of the object
    /// `pick_object_at_tile` last resolved (a small `0..7` selector chosen per the
    /// object's flag bits; part of the `(ai, b)` probe-identity key). Read by the
    /// interaction marker render `c.o:(Graphics)V` and the prompt `c.j` (both gate
    /// `>= 0`, dormant at `-1`), and by `Y`'s `a(65)` use/interact arm (a boundary).
    /// New owner (increment 38-B); consolidates the former `interact_substate` mirror —
    /// jadx declares `f148b` "renamed from: b" of type `int`, the SAME `c.b:I` owner
    /// (R4, increment 39-B). Distinct from the many same-letter `c.b` methods and the
    /// `c.b:[[I` tables.
    pub pick_object_kind: i32,
    /// `c.V: I` (init -1 at `<clinit>`, also reset in `Z`'s level-clear branch) — the
    /// STYLE code of the object `pick_object_at_tile` last resolved (render-only; not
    /// part of the probe-change key). Read by the interaction marker render
    /// `c.o:(Graphics)V` as the sprite-137 frame index. New owner (increment 38-B);
    /// consolidates the former `sim_scratch_v` mirror (the same `c.V:I` owner — R4,
    /// increment 39-B). Distinct from the method `c.V:()V` (`build_vertical_runs`).
    pub pick_object_style: i32,
    /// `c.o: I` — the per-cell priority high-water mark of the
    /// [`probe_interaction`](crate::world::probe_interaction) 3×3 scan (reset to -1 at
    /// entry). New owner (increment 38-B); distinct from `c.o:[[I`
    /// (`placement_objects`) and the `c.o` methods.
    pub probe_scan_priority: i32,
    /// `c.ae: I` — locked combat target index.
    pub combat_target: i32,
    /// `c.Q: I` — context action id for the HUD prompt. Also the quest-objective
    /// marker's DESTINATION AREA and pending-teleport target: trigger-script opcode
    /// 75 writes it (`Q = n4`), the `Y` handler's `a(45)`/`a(65)` arms and `Z`'s
    /// post-move exit scan consult it, `build_level`'s tail and `<clinit>` reset it
    /// to -1 — ONE scalar (jadx `f253Q`; a split second owner `pending_teleport`
    /// was crosswalk finding G-6, R4), and the
    /// `HG.a(315 + Q)` action-bar label render reads it, and the objective map load
    /// `a.a(HG.a, Q, Y, aw, false)` teleports to it — one obf-collided scalar `c.Q: I`
    /// (distinct from `c.Q: [[I`, `container_contents`). See [`quest_marker_icon`].
    pub hud_action_id: i32,
    /// `c.ax: I` (`<clinit>` -1) — the active QUEST-OBJECTIVE marker icon/sprite id.
    /// Set by trigger-script opcode 75 (`ax = n5`) alongside the destination area
    /// ([`hud_action_id`] = `Q`) and the objective teleport spawn
    /// ([`quest_marker_spawn_x`]/[`quest_marker_spawn_y`]); read by the HUD action-bar
    /// paint (`c.l(ax)` + `c.a(graphics, ax, HG.a(315 + Q))`, the `Q >= 0` arm). New
    /// owner (increment 41-A), obf `ax`.
    pub quest_marker_icon: i32,
    /// `c.Y: I` (`<clinit>` -1) — the active QUEST-OBJECTIVE teleport spawn X. Set by
    /// opcode 75 (`Y = n6`); consumed by the objective "travel there" map load
    /// (`a.a(HG.a, Q, Y, aw, false)`). New owner (increment 41-A), obf `Y` (the scalar
    /// field, distinct from the `c.Y` input-handler methods).
    pub quest_marker_spawn_x: i32,
    /// `c.aw: I` (`<clinit>` -1) — the active QUEST-OBJECTIVE teleport spawn Y. Set by
    /// opcode 75 (`aw = n7`); consumed with [`quest_marker_spawn_x`] by the objective
    /// map load `a.a(HG.a, Q, Y, aw, false)`. New owner (increment 41-A), obf `aw`.
    pub quest_marker_spawn_y: i32,
    /// `c.am: I` (`<clinit>` 0) — the current screen's HEADER sprite id: the frame
    /// `paint_menu` hands `paint_screen_chrome` as `n` (`126` = the character
    /// portrait header). Set to `126` by [`crate::shell_menu::build_inventory_menu`]
    /// when the inventory/character list (menu 19) is built. Behavioral home (low);
    /// the full paint_menu chrome arm that reads it is still a boundary. Distinct
    /// from the other `c.am` uses, obf `am`.
    pub screen_header_sprite: i32,
    /// `c.q: Z` — conversation UI open.
    pub in_conversation: bool,
    /// `c.t: Z` — modal message box up.
    pub in_message_box: bool,

    // --- message box (c.g / c.l paint, c.a(String,String,II) open, c.af input) ---
    // The modal message-box screen: a bevelled panel with a header + word-wrapped
    // body, dismissed by a soft key. `show_message_box` populates these + regions
    // 7/8, sets `in_message_box`; the paint (`paint_message_box`) reads them; the
    // input handler (`message_box_input`, `af`) dismisses via the soft keys. New
    // owner homes this increment (28), behavioral names recorded in
    // PORT_PROGRESS.md (D-note) until their `symbols.toml` review.
    /// `c.c: [Ljava/lang/String;` (jadx `f208c`, init null) — the word-wrapped body
    /// lines (`word_wrap` output). Distinct from the other `c.c` homes, same obf
    /// letter. Empty until a box is shown (never painted before then).
    pub message_box_body: Vec<String>,
    /// `c.h: Ljava/lang/String;` (jadx `f209h`, init "") — the header/title line.
    /// Distinct from `c.h: Z` (`quickslot_use_open`), same obf letter.
    pub message_box_header: String,
    /// `c.a: I` (jadx `f213a`, init 0) — the panel total height (px). Distinct from
    /// the other `c.a` homes, same obf letter.
    pub message_box_height: i32,
    /// `c.j: I` (jadx `f214j`, init 0) — the panel top y (vertically centred).
    /// Distinct from `c.j: Z` (`lockpick_open`), same obf letter.
    pub message_box_top: i32,
    /// `c.L: I` (init -1) — the LEFT soft-key `menu_action` id for the box (`106`
    /// = no action). Distinct from the method `c.L:()V` (`run_scripts`), same obf
    /// letter. Behavioral home (low).
    pub soft_key_left_action: i32,
    /// `c.aB: I` (init -1) — the RIGHT soft-key `menu_action` id (`106` = none).
    /// Behavioral home (low).
    pub soft_key_right_action: i32,
    /// `c.O: I` (jadx `f216O`, init 0) — the message-box QUANTITY-SPINNER value: the
    /// count the shop/drop quantity prompt currently shows. Seeded to the spinner
    /// minimum (`ar`) by [`crate::canvas::show_quantity_box`], stepped by the
    /// (boundaried) numeric `+`/`-` entry, and read by the confirm arms
    /// `menu_action(26|29)` + the give-transfer ([`crate::canvas::give_transfer`]).
    /// Distinct from `c.O: [I` (the per-level `level_bitmask`) — SAME obf letter,
    /// resolved by descriptor (`I` vs `[I`, R10).
    pub spinner_value: i32,
    /// `c.ar: I` (jadx `ar`, init 0) — the QUANTITY-SPINNER range MINIMUM. Latched by
    /// [`crate::canvas::show_quantity_box`] (`= i4`); the `+`/`-` entry
    /// ([`crate::input::message_box_input`], `af`) wraps `spinner_value` UP past
    /// `spinner_max` back to this, and a typed value below it clamps to it. New owner
    /// (inc-40-A).
    pub spinner_min: i32,
    /// `c.K: I` (jadx `f215K`, init 0) — the QUANTITY-SPINNER range MAXIMUM. The `+`
    /// entry wraps `spinner_value` back to `spinner_min` once it exceeds this; a `-`
    /// below `spinner_min` wraps to this; a typed value above it clamps to it.
    /// Distinct from `c.K: [I` (`level_bitmask_k`) — SAME obf letter, resolved by
    /// descriptor (`I` vs `[I`, R10). New owner (inc-40-A).
    pub spinner_max: i32,
    /// `c.W: I` (jadx `f217W`, init 0) — the QUANTITY-SPINNER per-unit BASE VALUE. The
    /// `paint_message_box` `f207A` `@1` (price) placeholder renders `spinner_base_value
    /// × spinner_value`. Set by [`crate::canvas::show_quantity_box`] (`= i6`, the sell
    /// value on a TRADE, 0 on a plain drop). New owner (inc-40-A).
    pub spinner_base_value: i32,
    /// `c.b: Ljava/lang/String;` (jadx `f210b`, init "") — the QUANTITY-SPINNER digit
    /// INPUT buffer. The `af` numeric entry appends digits (`0`..`9`) here and
    /// `Integer.parseInt`s it into `spinner_value`; the `+`/`-` step and the clear
    /// (`a(95)`) reset it to "". Distinct from `c.b: [Ljava/lang/String;` and the other
    /// `c.b` homes — same obf letter, resolved by descriptor. New owner (inc-40-A).
    pub spinner_input_buffer: String,
    /// `c.T: I` (jadx `f218T`, init -1) — the body line index carrying the `@1` (price)
    /// placeholder, scanned by [`crate::canvas::show_quantity_box`]; `paint_message_box`
    /// substitutes `spinner_base_value * spinner_value` there. `-1` = no `@1` line.
    /// Distinct from `c.T: [I`, same obf letter. New owner (inc-40-A).
    pub spinner_price_line: i32,
    /// `c.ay: I` (jadx `ay`, init -1) — the body line index carrying the `@x` (count)
    /// placeholder; `paint_message_box` substitutes `spinner_value` there. `-1` = no
    /// `@x` line. New owner (inc-40-A).
    pub spinner_count_line: i32,
    /// `c.M: I` — the message-box dialogue RESUME slot: the active-script slot that a
    /// dialogue message box (opcode 2/41) blocked, so its `menu_action` soft-key arms
    /// (103/104/105) can push the answer onto that slot's eval stack and re-arm it.
    /// Set by `set_dialog_context` (`c.c:(III)V`). Distinct from `c.M: [I` (the story
    /// flags read by the boundaried entity-spawn opcode 39), same obf letter — verified
    /// two fields by `javap` descriptor. Behavioral home (low).
    pub dialog_resume_slot: i32,
    /// `c.R: I` / `c.ag: I` — the message-box RESUME context. For the travel-confirm
    /// box (opcode 41) these are the teleport SPAWN `(x, y)` (with `dialog_resume_slot`
    /// = `M` the dest map): its OK arm (`menu_action` 100) hands them to
    /// `configure_map_load(M, R, ag, false)` — the same map-teleport as opcode 45.
    /// Opcode 2 sets both to 0. Distinct from `c.R: [I`, same obf letter. Behavioral
    /// homes (low).
    pub dialog_resume_r: i32,
    pub dialog_resume_ag: i32,
    /// `c.e: J` (jadx `e`, init 0) — the paused cheat-code accumulator
    /// (`e = (e << 4) + button` in the paused input arm, a boundary). `resume`
    /// (`m135a`) resets it to 0. Behavioral home (low). Distinct from the other
    /// `c.e` homes, same obf letter.
    pub cheat_code_accum: i64,

    /// `c.i: Ljava/lang/String;` — interaction tooltip.
    pub tooltip_text: Option<String>,
    /// `c.c: Ljava/lang/String;` (jadx `f146c`, init null) — `target_plate_text`:
    /// the target plate's label; [`crate::world_paint`]'s `paint_target_plate`
    /// early-returns while `None`.
    pub target_plate_text: Option<String>,
    /// `c.Z: I` — `target_plate_fill`: the HP-fraction fill width.
    pub target_plate_fill: i32,
    /// `c.p: I` (jadx `f147p`) — `target_plate_x`: the plate left.
    pub target_plate_x: i32,
    /// `c.aa: I` — `target_plate_w`: the plate width.
    pub target_plate_w: i32,
    /// `c.ao: I` — `target_plate_h`: the plate height.
    pub target_plate_h: i32,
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
    /// `c.e: Ljava/lang/String;` (jadx `f130e`) — a localized line built at boot
    /// (`boot_engine`) from `localized_text(396)`. Behavioral name (low).
    pub boot_version_text: Option<String>,
    /// `c.g: Ljava/lang/String;` (jadx `f131g`) — a multi-line localized block
    /// built at boot from `localized_text(407) + "\n" + (408) + " " + (298)`.
    /// Behavioral name (low). Distinct from the `c.g:[[I` def table and the
    /// `c.g:(…)` methods.
    pub boot_about_text: Option<String>,

    // --- trigger-script interpreter (run_script_action / c.g:([II)V) ---
    // The five script-accessible global variables the interpreter's read/set/add
    // opcodes (33/34/35) select by index 0..4, plus the `o` gate. Each is a real,
    // distinct `c` int/bool static (`<clinit>` default 0/false); their exact roles
    // are unresolved (they are read/written only by the byte-scripts + the paint /
    // conversation layer), so — per the D21/D24/D26 precedent — they get behavioral
    // homes here (low confidence, NOT symbols.toml) until a broader review pins them.
    /// `c.h: I` — script global variable 0. Distinct from `c.h: Z` (quickslot_use_open)
    /// and the boot text `c.g`, same obf letter family.
    pub script_global_h: i32,
    /// `c.B: I` — script global variable 1. Distinct from `c.B: Z`.
    pub script_global_b: i32,
    /// `c.N: I` — script global variable 2.
    pub script_global_n: i32,
    /// `c.ak: I` — script global variable 3.
    pub script_global_ak: i32,
    /// `c.A: I` — script global variable 4. Distinct from `c.A: Z`
    /// ([`Self::pause_key_armed`], jadx `f207A`), same obf letter.
    pub script_global_a: i32,
    /// `c.o: Z` — a script gate the interpreter raises on a wait (opcode 1) and at
    /// script end, and the conversation setup (opcode 50) consults / lowers. Behavioral
    /// home (low). Distinct from `c.o: I`/`c.o: [I`/`c.o:()V`, same obf letter.
    pub script_gate_o: bool,
    /// `c.n: I` — the current conversation speaker's name text id (`localized_text`
    /// argument), reset to -1 at script end. Distinct from the D36 boolean `c.n`
    /// (force-flee, modeled as the constant false) and `c.n: [[I`, same obf letter.
    pub conversation_name_id: i32,
    /// `c.e: Z` (jadx `f236e`) — `dialogue_from_world_e`: the current dialogue
    /// line was opened from the WORLD talk interaction (not a script);
    /// `conversation_advance` then resets the speaker name id and clears it.
    pub dialogue_from_world_e: bool,
    /// `c.ah: I` — a script scratch the interpreter's operand-decode writes for the
    /// LP-training opcode 54 (`ah = pc - 1`, the restart address opcode 55 jumps to).
    pub script_scratch_ah: i32,
    /// `c.at: I` — training-menu outcome: -1 pending, 0 repeat/done, 1 no LP,
    /// or 2 no cost item.
    pub training_outcome_at: i32,
    /// `c.av: I` — stat selector being trained.
    pub training_stat_av: i32,
    /// `c.aq: I` — per-tier item/gold cost factor.
    pub training_item_factor_aq: i32,
    /// `c.ac: I` — current training tier (1 through 4).
    pub training_tier_ac: i32,
    /// `c.m: I` — number of affordable training choices appended by opcode 54.
    pub training_option_count_m: i32,
    /// `c.v: I` — cost item id; a non-positive id selects the gold pool.
    pub training_cost_item_v: i32,
    /// `c.w: Z` — whether opcode 55 just charged a step, selecting prompt 472
    /// when opcode 54 immediately reopens the trainer conversation.
    pub training_just_paid_w: bool,

    // --- the CONVERSATION screen (the scrolling dialogue: c.a(II[I) start /
    //     c.u/c.t paint / the c.Y `U` handler / c.H advance, increment 29). The
    //     conversation shows a speaker portrait + word-wrapped dialogue line and,
    //     when the script has offered choices, a selectable list. Opcode 50 opens it
    //     (blocking its script slot); advancing re-arms the slot so the script runs
    //     the next line. New owner homes (behavioral, D-note, NOT symbols.toml). ---
    /// `c.b: [Ljava/lang/String;` — the current dialogue line, `word_wrap`ped to the
    /// region width. Distinct from `c.b: [[B` (the script pool / placement_blobs),
    /// `c.b: [[I`, `c.b: I`, `c.b: J`, same obf letter.
    pub conversation_text: Vec<String>,
    /// The `String[]` elements of the Java Object-Vector `HG.a`/`c.a` — the dialogue
    /// CHOICES (each a word-wrapped line block). Java stores heterogeneous objects in
    /// one `Vector` (a `String` per menu label, a `String[]` per dialogue choice);
    /// Rust cannot, so this typed view holds the `String[]` elements and
    /// [`Self::info_lines`](GameShell::info_lines) the `String` ones. The two are
    /// never live at once (a conversation vs a menu screen). Empty for a choiceless
    /// narration line — the increment-29 headline path.
    pub conversation_choices: Vec<Vec<String>>,
    /// `c.B: Z` — the choice-list mode (`false` = read the line, `true` = pick a
    /// choice). Distinct from `c.B: I` (script global 1), same obf letter.
    pub conversation_choice_mode: bool,
    /// `c.az: I` — the selected choice / scroll line index. `0` for a narration line.
    /// A SINGLE `int` field (verified by `javap`): the ONE owner the choice nav (`c.U`)
    /// writes, the choice paint (`c.s`) highlights, and opcode 51 (`if az==n4 goto n5`,
    /// the choice branch) reads — R4, no mirror. Opcode 55 (LP-training) shares it too
    /// (a boundary).
    pub conversation_choice_index: i32,
    /// `c.i: I` — the vertical sub-pixel scroll offset of the text window. Distinct
    /// from `c.i: Ljava/lang/String;`/`c.i:(…)` methods, same obf letter.
    pub conversation_scroll_i: i32,
    /// `c.G: I` — the total pixel height of the scrolled content. Distinct from
    /// `c.G:()V` (`unload_transient_sprites`), same obf letter.
    pub conversation_content_height: i32,
    /// `c.an: I` — the speaker portrait sprite id (opcode 50's first operand).
    pub conversation_speaker: i32,
    /// `c.aj: I` / `c.au: I` — the text region's top-left (`compute_conversation_region`,
    /// `c.r`). `au` distinct from `c.au`(?)/methods.
    pub conversation_region_x: i32,
    pub conversation_region_y: i32,
    /// `c.r: I` — the text region width. Distinct from `c.r: Z` (`quickslot_assign_open`)
    /// and `c.r: [[I` (`def_r`), same obf letter.
    pub conversation_region_w: i32,
    /// `c.z: I` — the text region (window) height. Distinct from `c.z: [I` (the
    /// message-box resume slot) and `c.z:()V`, same obf letter.
    pub conversation_region_h: i32,
    /// `c.c: [I` — a reference to the owning active-script slot (Java `c = nArray`),
    /// modeled as the slot index (the row lives in [`Self::active_scripts`], one
    /// owner, R4). `None` = no conversation. Distinct from the many other `c.c`.
    pub conversation_slot: Option<usize>,
    /// `c.b: J` — the earliest wall-clock ms at which a fire press may advance
    /// (`now + 500`, or `-1` for no delay). Distinct from the other `c.b` members.
    pub conversation_advance_after: i64,
    /// `c.b: I` — the interaction mode the conversation setup consults (`== 1` +
    /// an interaction target derives the speaker name). `0` on the script path.
    /// Behavioral home (low). Distinct from the other `c.b` members.
    pub interaction_mode_b: i32,

    /// `c.g: I` (init -1) — the TRAVEL-CONFIRM RESUME slot: the active-script slot
    /// that the travel-confirm box (opcode 41) blocked while the player decides. The
    /// OK arm (`menu_action` 100) re-arms this slot (`[0]=1`) and resumes it
    /// ([`crate::canvas::run_script_action`], Java `c.g(c.z, c.g)`); the Cancel arm
    /// (`menu_action` 101) frees it (`[0]=0`) with no resume. `-1` = no pending
    /// confirm.
    ///
    /// **R4 — one owner covering both `c.z:[I` and `c.g:I`.** Java carries the pending
    /// resume as two statics: `c.z:[I`, a reference to the blocked slot's register
    /// array, and `c.g:I`, the slot index. They are always set together
    /// (`z = nArray; g = n;`, where `nArray == active_scripts[n]`) and cleared together
    /// (`z = null; g = -1;`), so `z` is a pure alias of `active_scripts[g]` — never
    /// independent state. This single `i32` is that one datum: `>= 0` is the slot
    /// (with `z` derived as `active_scripts[travel_resume_slot]`), `-1` encodes both
    /// `z == null` and the cleared `g` (Java's `c.g` default 0 is never read while
    /// `z == null`, so -1 is a safe "no pending" sentinel, like `door_facing`).
    /// TRANSIENT session/UI state — NOT save-wire (a pending confirm dies with the
    /// session). Behavioral home (low). Distinct from the many other `c.g`/`c.z`
    /// members (the `c.g:([II)V` interpreter, `c.g:[S` font slots, `c.z:()V`
    /// alloc_core_arrays, `c.z:I` conversation region height), same obf letters.
    pub travel_resume_slot: i32,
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
