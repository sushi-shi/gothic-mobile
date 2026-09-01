# Transliteration port progress — `gothic-game-xlat`

The per-method ledger for the strict transliteration (implementation #1, the
executable spec). One row per method: source `(class.obf: descriptor)`, semantic
name (from `java/reconstruction/symbols.toml`), status, and any recorded
deviation. Порядок: HG leaf primitives → HG sound → b/d → a → c (Phase-2 order).

Legend — status: **ported** (faithful transliteration present + tested),
**stubbed** (recorded placeholder; panics if executed; a home for the callee
until its increment). Every deviation from the recovered behavior is recorded in
the table below and in the source's provenance comments.

## Increment 1 (Phase 3)

Backbone: the `Game` ownership struct (R4 — one owner per Java static, grouped
into per-class sub-structs `shell`/`world`/`level_load_task`/`canvas`/
`background_ticker`), the `<clinit>` initializers, and the leaf HG primitives +
classes `b`/`d`.

### HG — GameShell

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `HG.<clinit>` | `class_init_hg` | ported | Static tables, RNG, -1 sentinels (`class_init.rs`). |
| `HG.b:(II)I` | `random_in_range` | ported | shape `[isub,iadd,iand,irem,iadd]`. Faithful temp-swap. |
| `HG.e:(I)I` | `random_below` | ported | shape `[iand,irem]`. |
| `HG.c:()I` | `random_nonnegative` | ported | shape `[iand]`. |
| `HG.a:(Ljava/lang/String;)Ljava/io/DataInputStream;` | `open_resource_stream` | ported | D1: `getResourceAsStream` = `Game.resources` map. Missing → NPE. |
| `HG.b:()[I` | `read_int_array` | ported | shape `[iinc]`. EOF → `JavaError::Io`. |
| `HG.a:([I)V` | `write_int_array` | ported | shape `[iinc]`. D8: returns `()` — a `ByteArrayOutputStream` can't `IOException`. |
| `HG.m:()V` | `begin_save_buffer` | ported | Some-first branch order (behaviorally identical to the null-check). |
| `HG.e:(I)V` | `flush_save_buffer` | ported | |
| `HG.h:(I)V` | `begin_load_buffer` | ported | |
| `HG.c:(I)Z` | `save_slot_openable` | ported | D2: in-memory RMS model. |
| `HG.d:(I)V` | `delete_save_slot` | ported | |
| `HG.a:(I)[B` | `read_save_record` | ported | sets `rms_status` 0/-1. |
| `HG.a:(I[B)I` | `write_save_record` | ported | shape `[imul]` (`len*2`); addRecord/setRecord + cleanup preserved. |
| `HG.b:()I` | `load_language_descriptor` | ported | shape `[i2b×5, iinc]`. Reads `/ldf`. |
| `HG.a:(Ljava/lang/String;)I` | `select_language` | ported | shape `[iinc]`. |
| `HG.a:()I` | `refresh_language_tables` | ported | shape `[iinc]`. |
| `HG.a:(I)I` | `load_language_table` | ported | D3: `f11c==null` guard inert. Outer catch → 0 (faithful). |
| `HG.c:(I)Ljava/lang/String;` | `decode_lng_string` | ported | **The `.lng` oracle target.** shape `[iinc,imul,iadd,iand,ishl,…,iushr,i2b,i2b]`. D4: CR→LF; D5: `from_utf16_lossy`. |
| `HG.a:(I)Ljava/lang/String;` | `localized_text` | ported | shape `[iand,iand,ishr]`. |
| `HG.a:(SS)Ljava/lang/String;` | `localized_text_by_parts` | ported | shape `[ishl,iadd,ior]`. Needs `menus` (populated by `c`). |

### b — LevelLoadTask

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `b.<clinit>`/`<init>` | `class_init_b` | ported | `PROGRESS_PERCENT=0`, -1 sentinels. |
| `b.a:(Lc;IIIZ)V` | `configure_map_load` | ported | D6: `canvas` handle collapsed. |
| `b.a:(Lc;I)V` | `configure_deferred_op` | ported | |
| `b.run:()V` | `run` | ported | Faithful control flow; callees stubbed. R8 saved-spawn unpack shape `[iand,i2s,iand,ishr,i2s]`. D6/D7: canvas + `synchronized`/`gc`/`yield` no-ops. |

### d — BackgroundTicker

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `d.<clinit>` | `class_init_d` | ported | |
| `d.a:(I)V` | `enqueue_command` | ported | Lazily creates the queue; clears abort when idle. |
| `d.b:(I)V` | `stop_track` | ported | Guards `id>=0` before the (stubbed) `stop_player`. |
| `d.run:()V` | `run` | ported | shape `[iadd,lcmp,lcmp,iinc,iinc]`. Infinite loop; callees stubbed. D9: `currentTimeMillis` → `gothic_jvm::Clock`; D10: `sleep` → host stub. |

### Recorded stubs (callees pending their own increment)

Each panics if executed. After increment 2 the sound engine is fully ported, so
`d.run` runs end-to-end; what remains blocks only a *full* `b.run` (its map-load
callees). They pull in the big `c` simulation or the `a` world loader.

| Source | Semantic | Pulls in | Status |
| --- | --- | --- | --- |
| `c.g:(I)V` | `set_state` | c state machine | RETIRED inc 3 (`canvas.rs`) |
| `c.i:(I)V` | `boot_engine` | c engine boot | RETIRED inc 4 (`canvas.rs`, prefix + boundary) |
| `a.a:(III)Z` | `try_load_map` | a procedural generator | RETIRED inc 3 (`world.rs`, boundary) |
| `a.c:(III)V` | `load_map` | a world loader | RETIRED inc 3 (`world.rs`, guard ported) |
| `Thread.sleep` | `host_sleep_ms` | host capability | stubbed |

The MMAPI sound stubs (`sound_state`, `stop_all_sounds`, `request_sound`,
`stop_sound`, `advance_sound_chain`, `play_or_defer_sound`, `pause_all_sounds`,
`stop_player`) were RETIRED in increment 2; `set_state`/`try_load_map`/`load_map`
were RETIRED in increment 3; `boot_engine` in increment 4 (`canvas.rs`, prefix +
boundary) — see the ledgers below. Only the host capability `host_sleep_ms`
remains in `stubs.rs` (no game logic left there).

## Increment 2 (Phase 3)

The `HG` **MMAPI sound engine** onto a new `gothic-me` `Player`/`Manager` state
model (`shell_sound.rs`), retiring every SOUND stub. `gothic-me` grew a `media`
module: the `Player` lifecycle (`UNREALIZED/REALIZED/PREFETCHED/STARTED/CLOSED`
projected to the `getState()` integers `100/200/300/400/0`, R10), `Manager`,
`setMediaTime`/`setLoopCount`/`start`/`stop`/`deallocate`/`close`, and — instead
of samples — an ordered **host-operation** sink with ONE owner (R9/R4):
`Create/Realize/Prefetch/SetLoopCount/SetMediaTime/Start/Stop/Deallocate/Close`.
The transliteration emits these; the host renders them. `Player` references are
handles into the `MediaRuntime` arena (R10).

**Single-channel semantics (found, not guessed).** The engine is not one channel;
it is a per-sound `Player[]` funneled through priority arbitration that yields
one audible sound. `start_sound` takes the max priority among *playing* channels;
the request starts only if it beats that (`>=` when `sound_priority_ties_win`,
else `>`). A winner runs `stop_lower_priority_sounds` (and `stop_all_sounds` when
a player is not yet ready) first; a loser is **ignored** (incumbent keeps
playing). Rewind is `setMediaTime(0)` before/after `start()` per the
`rewind_before/after_start` flags — one buffer, never a second stream.

### HG — sound engine (jadx name in parens)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `HG.h:()V` (`h`) | `build_sound_bank` | ported | Hard-coded 34-row table; keeps rows whose file exists. shape `[iinc×4]`. |
| `HG.l:()V` (`l`) | `init_audio` | ported | Allocates channel arrays, preloads bit0-flagged players (none in the shipped bank), starts the ticker. shape `[iinc,ishr,iand,ishr,iand,imul,idiv,iadd,iinc]`. |
| `HG.r:(I)V` (`r`) | `allocate_audio_player` | ported | Reuse-or-createPlayer+realize+prefetch(+listener); retry `w<=2`. shape `[iinc,iinc,iadd]` (`w++` static → iadd). |
| `HG.l:(I)V` (`l int`) | `start_sound` | ported | Priority-arbitrated start + expiry. shape `[iinc,iadd,i2l,ladd,ldiv,ladd]`. `f23k` readiness retry. |
| `HG.t:(I)V` (`t`) | `stop_player` | ported | stop()+deallocate/close per keep bit1; nulls `f13a[channel]` not `[i3]` (quirk). shape `[ishr,iand]`. |
| `HG.s:(I)V` (`s`) | `stop_sound` | ported | Route via ticker (bit2/in-game) or direct. shape `[ishr,iand]`. |
| `HG.k:()V` (`k`) | `stop_all_sounds` | ported | shape `[iinc]`. |
| `HG.c:(I)V` (`m10c`) | `stop_lower_priority_sounds` | ported | Music-context match on flags bits 3/4. shape `[ishr,iand,ishr,iand,ishr,iand,iinc]`. |
| `HG.b:(II)V` (`m11b`) | `stop_sound_for` | ported | Channel guard is `> 0` (channel 0 never stopped — quirk). shape `[]`. |
| `HG.a:(I)Z` (`m12a`) | `advance_sound_chain` | ported | chainNext (col 6) or random group member; reads `f14a[i2][0]` before the `i2>=0` guard (quirk). shape `[ishr,iand,iinc]`. |
| `HG.m:(I)V` (`m`) | `request_sound` | ported | Context/flag gate; random group pick; ticker vs direct. shape `[ishr,iand,ishr,iand,ishr,iand,iinc]`. |
| `HG.u:(I)V` (`u`) | `play_or_defer_sound` | ported | Direct start or defer highest-priority via `x`. shape `[]`. |
| `HG.a:()V` (`m13a`) | `flush_deferred_sound` | ported | shape `[]`. |
| `HG.p:()V` (`p`) | `pause_all_sounds` | ported | Records `f25a`, stops playing/pending, marks paused. shape `[iinc]`. |
| `HG.f:()V` (`f`) | `resume_all_sounds` | ported | Shifts expiry by the pause gap, re-requests. shape `[lsub,lcmp,ladd,iinc]`. |
| `HG.h:(I)I` (`m14h`) | `channel_for_sound` | ported | Match allocation then bank row. shape `[iinc,iinc]`. |
| `HG.b:(I)I` (`b int`) | `sound_state` | ported | `sound_channel_state` or -1. shape `[]`. |
| `HG.playerUpdate` | `playerUpdate` | ported | PlayerListener: "stopped"/"endOfMedia" → stop + advance chain. shape `[iinc,iinc]`. |
| `HG.a:(II)V` (`m29a`) | `set_context` | ported | Radio slots 1/2/5. shape `[i2b]`. |
| `HG.b:(I)Z` (`m30b`) | `test_context` | ported | Slot 0 = "none of 1/2/5". shape `[]`. |

### b/d re-pointed at the real engine

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `d.b:(I)V` | `stop_track` | ported | Now calls the real `stop_player` (was a stub). |
| `d.run:()V` | `run` | ported | Split into `run_tick` (one pass) + `run` (the `loop`) — a faithful structural decomposition, so a test drives one tick under a `VirtualClock`. Callees are the real sound engine; runs **end-to-end**. |
| `b.run:()V` | `run` | ported | Music tail (`sound_state`/`stop_all_sounds`/`request_sound`) is the real engine now; a full `run` still stops at the `a`/`c` loader stubs. `run` now takes a `&dyn Clock` (D9, reached via `request_sound`). |

### New owner fields (not in symbols.toml — behavioral names, D14)

Homes were added to `GameShell` for sound statics not named in the ledger, each
a real `(obf, descriptor)` HG member. Candidates for `symbols.toml` review:
`audio_dealloc_mode` (`a:Z`, jadx `f21a`), `audio_no_restart_playing` (`k:Z`),
`audio_category_stop_rule` (`m:Z`), `audio_alloc_retry` (`w:I`),
`audio_ready_retry` (`k:I`, jadx `f23k`), `ticker_thread_started` (the `f20a`
presence bool; the `d` thread itself is collapsed, D6).

## Increment 3 (Phase 3)

Class **`a` (World)** — the `"d"`-pack loader's parse surface, onto the `Game`
(new module `world.rs`), plus `c.set_state` (`canvas.rs`). The nine header
definition parsers + the map-directory walk + the tile-table decoder are ported
and cross-checked against the INDEPENDENT `gothic_formats::dpack` parser over the
real `"d"` (the headline oracle). This retires the `load_map`/`try_load_map`
(and `set_state`) stubs, so a full `b.run` executes the load path end-to-end.

**One truth, two implementations.** The `d`-pack was decoded twice from the same
consumer: once as the bounded format parser `gothic_formats::dpack` (lane
`formats-dpack`), once here as the strict transliteration of class `a`. The
oracle (`tests/dpack_oracle.rs`) runs both over the real 97 550-byte `"d"` and
asserts they agree on the map count (144), the nine header section counts
(`[97,17,18,35,14,81,13,7,14]`), and every sampled map's decoded tile grid —
cell for cell. Because the parsers self-frame (each section reads `count` rows of
fixed fields, tiling the file to the last byte), that agreement transitively
proves byte-exact consumption of all nine sections + the directory (R3-proven
red by a one-byte count perturbation and by a distinct-map mismatch control).

### a — World (`"d"`-pack loader)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `a.o:(DIS)V` | `read_pack_header` | ported | Sequences the nine section parsers. |
| `a.i:(DIS)V` | `read_entity_defs` | ported | 30-col `c.a`; scaled bbox `/ a.i`. shape has `idiv,i2s,ishl,…`; R8 `scaled_coord`. |
| `a.q:(DIS)V` | `read_def_r` | ported | 7-col `c.r`. |
| `a.d:(DIS)V` | `read_def_c` | ported | 5-col `c.c` (two packed ids). |
| `a.c:(DIS)V` | `read_def_e` | ported | 17-col `c.e`; affix list; `readByte*4096/10` (`imul,idiv`). |
| `a.l:(DIS)V` | `read_def_p` | ported | 14-col `c.p`; affix list. |
| `a.p:(DIS)V` | `read_sprite_defs` | ported | 6-col `c.w` graphics; `readInt` scaled coords `/ a.i`. |
| `a.r:(DIS)V` | `read_def_h` | ported | 12-col `c.h`; affix list. |
| `a.e:(DIS)V` | `read_def_u` | ported | 11-col `c.u`. |
| `a.m:(DIS)V` | `read_def_g` | ported | 5-col `c.g`; static-field tallies `c.t`/`c.ab` (`iadd`, not `iinc`). |
| `a.a:(DIS,Z)[[I` | `read_int_table` | ported | Tile-table header `[dim0][dim1][plane_count]`; sets `a.r`/`a.F`. |
| `a.a:(DIS,I,[[I,Z)[[I` | `read_packed_int_table` | ported | **The R8 per-operand-widening site.** Cell `(b\|b<<8)<<16*n` & mask `65535<<16*n`; encodings `{0 raw, 1 RLE}` closed (default throws, R10). shape `[iand,i2s,iand,ior,…,imul,ishl,imul,ishl,iand,ior,…]`. |
| `a.a:(I,DIS)[[I` | `read_map_section` | ported | Walks the directory to map `n`, reads its tile table; the `a.b` placement call is a no-op boundary (D16). |
| `c.g:(I)V` | `set_state` | ported | `game_state = n; dispatch_state()`. States 3/6 (the load-task transitions) have no dispatch case → pure write. |
| `c.g:()V` | `dispatch_state` | ported | `switch(I)`; only 1/2/5 have bodies (D17 boundaries); the rest (3/6/…) no-op. |

### a — World (recorded boundaries this increment, D16/D17)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `a.b:(DIS)V` | `read_placement_tables` | no-op (D16) | Sequences ten placement sub-parsers (`a.f/g/a/h/n/k/j`); needs the `c` sim + collapsed `c`-field identities. `read_map_section` returns its tile table immediately after, so the no-op leaves the grid unchanged. |
| `a.c:(III)V` | `load_map` | guard ported (D17) | `(short)(c.w[12] & 0xFFFF) <= 0` early-return is faithful; the `a.q`/`build_level`/`c.o` tail is the `c` boundary. |
| `a.a:(III)Z` | `try_load_map` | boundary (D17) | The PROCEDURAL MAP GENERATOR (never opens `"d"`); reached only by `b.run`'s saved-spawn branch. |
| `a.a:(I)Z` | `map_exists` | boundary (D17) | Preloads maps ≥ 53; calls `a.q()` (resets a dozen `c.*` tables). |
| `a.o:()V` | `build_entity_table` | boundary (D17) | Assembles `a.d` from the placement tables + combat helpers (`a.b:([I)I`). |
| `a.c:(II)V` | `build_level` | boundary (D17) | ~20 `c.*` level builders. |

Placement sub-parsers `a.f` (`read_placement_creatures`), `a.g`
(`read_placement_objects`), `a.a:(DIS)V` (`read_placement_items`), `a.a:(DIS,I)V`
(`read_placement_category`), `a.h` (`read_placement_exits`), `a.n`
(`read_placement_markers`), `a.k` (`read_placement_triggers`), `a.j`
(`read_placement_blobs`) are named in `symbols.toml` (roles inferred, low/medium
confidence) but not yet transliterated — increment 4.

### New owner fields (R4)

`World` gained the `"d"`-pack geometry statics (`a.r`/`F` = `dim0`/`dim1`,
`a.i`/`p` = `tile_w`/`tile_h`, `a.N` = `level_origin`) plus the placement tallies
and the `map_category` selector; the tile-geometry five are now in `symbols.toml`.
`GameCanvas` gained the eight header definition tables (`def_r/c/e/p/w/h/u/g`,
reusing `npc_defs` for `c.a`), the two `read_def_g` counters (`c.t`/`c.ab`), and
the seven per-level bitmask tables (`level_bitmask_n/o/k/t/m/j/p`, reusing
`enemies_killed_mask` for `c.s`) — each keyed to its `(obf, descriptor)`. Their
per-column game semantics are a `c`-increment concern; the parsers write them
faithfully by column index.

### D14 sound statics promoted

The five behavioral sound statics flagged in D14 (`audio_dealloc_mode` `a:Z`,
`audio_no_restart_playing` `k:Z`, `audio_category_stop_rule` `m:Z`,
`audio_alloc_retry` `w:I`, `audio_ready_retry` `k:I`) are now in `symbols.toml`
(`[classes.HG.field]`, medium confidence). `validate_symbols --check` confirms all
resolve in bytecode (301 named members).

### Increment 3 verification

- **`"d"`-pack loader oracle** (`tests/dpack_oracle.rs`, needs `_originals`):
  the transliteration's `read_pack_header` + `read_map_section` +
  `read_int_table`/`read_packed_int_table` agree with `gothic_formats::dpack` on
  the real `"d"` — map count 144, the nine section counts, and the sampled tile
  grids (maps 0/1/71/143) cell for cell (> 1000 nonzero cells). Map 143 present,
  map 144 `None` (pins `map_count = 144` from the transliteration side too).
  Can-fail: a distinct-map mismatch control and a one-byte header-count
  perturbation, both proven red.
- **Full `b.run` end-to-end** (`level_load_task.rs`): with the loader stubs
  retired, `run` executes `set_state(3)` → `load_map` (guard returns) → the real
  sound-engine music tail → `set_state(6)`, reaching `progress = 100` and
  `game_state = 6` without panicking. Can-fail: a positive slot-12 makes
  `load_map` proceed into the recorded `c` boundary (proves the loader is reached).
- **Synthetic loader unit tests** (`world.rs`): directory walk to a target tile
  table, unknown-encoding rejection (R10), and the `load_map` guard (with a
  should-panic control past the guard).
- **`set_state` dispatch** (`canvas.rs`): states 3/6 write `game_state`; a
  should-panic control proves state 1 reaches its boundary (the fall-through is
  real, not a blanket no-op).

## Increment 4 (Phase 3)

Class **`c`'s state machine**: retire the state-enter dispatch boundary arms
(1/2/5) `set_state` left, and the `boot_engine` stub. This is the state +
loop-skeleton chunk (NAMING.md order 4a) — deliberately NOT `build_level` or its
~20 builders (a dedicated later increment).

`set_state`/`enter_state` now thread a `&dyn Clock` (D9): state 2's menu-music
`request_sound(0)` reaches `System.currentTimeMillis()` through the same injected
clock `b.run`/`d.run` already use; states 3/6 (the load-task path) still have no
dispatch case, so `b.run` still runs end-to-end. Both methods have an EMPTY
numeric shape (R8): pure control flow + array stores.

### c — GameCanvas (state machine)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.g:(I)V` | `set_state` | ported | `game_state = n; enter_state()`. Now takes `&dyn Clock`. shape `[]`. |
| `c.g:()V` | `enter_state` | ported | `switch(I)`; arm 2 fully ported, arms 1/5 precise boundaries (below). shape `[]`. |
| `c.A:()V` | `reset_key_release_state` | ported | `for i in 0..20 { key_up_state[i] = 10 }`. shape `[iinc]` (loop counter only). Called by `enter_state(2)` + `keyPressed`. |
| `c.b:()Z` | `load_master_data` | ported | `enter_state(1)`. Reads the `/a` pack into `sprite_meta` (`c.b:[S`), `menus` (`HG.a:[[S`), `magnitude_lut` (`c.B:[I`). Returns true on any exception (swallowed). shape `[iinc×4]`. |
| `c.i:(I)V` (jadx `m136i`) | `boot_engine` | ported (prefix) + boundary | The deferred boot op (`b.run`'s `deferred_op > 0` branch). Prefix transliterated: `load_language_descriptor`, `language_table_wanted[4] = true`, host-locale `select_language`, and the two boot strings `boot_version_text`/`boot_about_text` (`localized_text` 396 / 407+408+298). Then `HG.g()` onward is the menu/engine-build boundary. shape `[]`. Retires the last `stubs.rs` game-logic stub. |

**`enter_state` arm 2 (menu reset) — fully transliterated.** `splash_image = null`
(`c.b`), `hud_overlay_active = false` (`HG.l`), `menu_flags = 0` (`HG.v`),
`menu_selected_index = -1` (`HG.j`), `reset_key_release_state()` (`c.A`), then
`request_sound(0)` (the real sound engine since inc 2).

**`enter_state` arm 1 (load master data) — fully transliterated.** Faithful
`try { ... } catch (Exception) { z2 = true }` over the `/a` `DataInputStream`: a
missing resource (`getResourceAsStream` null → first read NPE) or a truncated pack
(EOF) is swallowed and returns true, leaving the partially-read tables (R10: no
panic on malformed input, verified by a missing-`/a` and a truncated-pack test).

### c — recorded boundaries this increment (D17)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `HG.m27g` + `c.l:(I)Z` | `set_menu_state` + `load_sprite_frame` | `enter_state(5)` arm | State 5 sets the menu screen — which BUILDS the menu strings via `HG.m24a` (menu localization + `f38a`) — then loads loading-screen sprite frame 159 (the sprite atlas). Both later increments. |
| `HG.g:()V` + `c.ac:()V` + `c.S:()V` + `c.s:()V` + `c.l:(I)Z` | `HG.g` menu setup / `load_save_times` / engine build | `boot_engine`'s tail | `HG.g()` loads the `/mi` promo string but ALSO does menu setup (`HG.a:(II)I` / `HG.a:(IIIIII)V` over `menus`), so it is a menu-subsystem boundary; the tail behind it (`c.ac` save-times, then switch case 1 `S()`/`s()`/`init_audio`/`load_sprite_frame`) is the engine build. All are reachable ONLY from `boot_engine` behind this boundary, so porting them now would orphan them — deferred to the menu/engine-build increment. |

### New owner fields (R4)

`GameShell` gained the three menu/HUD statics `enter_state(2)` resets, each a real
`(obf, descriptor)` HG member now in `symbols.toml`: `hud_overlay_active`
(`HG.l:Z`, init true), `menu_flags` (`HG.v:I`), `menu_selected_index` (`HG.j:I`).
`GameCanvas` gained `magnitude_lut` (`c.B:[I`, a `/a` int LUT) and the two boot
strings `boot_version_text` (`c.e:String`) / `boot_about_text` (`c.g:String`), all
in `symbols.toml`. `GameShell` also gained a host field `system_locale`
(`System.getProperty("microedition.locale")`, not a Java static; default `None`).
`class_init_hg` sets `hud_overlay_active = true` (the `<clinit>` value); the two
ints default 0. `class_init_c` now allocates `key_up_state = byte[20]` (the
`c.c:[B` = jadx `f106c = new byte[20]` `<clinit>` allocation that
`reset_key_release_state` writes). Arm 1 reuses `sprite_meta` (`c.b:[S`) and
`menus` (`HG.a:[[S`); arm 2 reuses `splash_image` (`c.b:Image`); `boot_engine`
reuses `language_table_wanted` (`HG.a:[Z`).

### Increment 4 verification

- **`enter_state(2)` menu reset** (`canvas.rs`): perturb all five reset targets +
  the 20 key-release slots, `set_state(2)`, assert every one reset (`splash_image`
  cleared, `hud_overlay_active` false, `menu_flags` 0, `menu_selected_index` -1,
  all 20 `key_up_state` == 10). R3: proven red by neutering one reset; a
  state-6 control proves the reset is the state-2 arm, not a blanket side effect.
- **`enter_state(1)` master-data load** (`canvas.rs`): `set_state(1)` over a
  synthetic `/a` fills `sprite_meta`, `menus`, and `magnitude_lut` exactly (R3:
  proven red by a `+1` perturbation on the LUT read). Controls: a missing `/a`
  reports failure and leaves the tables empty; a truncated `/a` is swallowed
  (returns true) without panicking, leaving the faithful partial state (R10).
- **Arm-5 boundary** (`canvas.rs`): `set_state(5)` reaches its recorded boundary
  (should-panic) — proof the fall-through arms (3/4/6) are genuinely case-less and
  arm 5 is transliterated to its precise deep callees.
- **`boot_engine` prefix + boundary** (`canvas.rs`): `boot_engine(1)` runs its
  full language/version-string prefix on a bare game without panicking, then
  reaches the `HG.g()` menu/engine-build boundary (should-panic, message
  `"boundary"` — proof no earlier panic). `level_load_task::deferred_op_runs_boot_engine`
  proves `b.run`'s `deferred_op > 0` branch dispatches to it (not the map path).
- **Clock threading** (`level_load_task.rs`): the existing full-`b.run`
  end-to-end test still passes with `set_state(g, 3/6, clock)`.

## Increment 5 (Phase 3)

The **MENU subsystem** (`shell_menu.rs`, new) — retire the two menu boundaries
increment 4 recorded: `enter_state(5)`'s arm and `boot_engine`'s tail. The game
now reaches a CONSTRUCTED main-menu STATE: `set_menu_state(0)` builds the row
model (item labels via the already-ported `localized_text_by_parts`, the row
count, the default selection, and the layout rectangle). Pixel rendering is
DEFERRED — three deep callees stay precise boundaries. Also ports `c.ac`
(`load_save_times`) + `ByteSource::read_long` (inc-5a, committed first).

### HG — GameShell (menu construction, `shell_menu.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `HG.g:(I)V` (m27g) | `set_menu_state` | ported | `clear_menu; current_menu_id = (short)i2; build_menu_strings`. shape `[i2s]`. |
| `HG.j:(I)V` (m25j) | `clear_menu` | ported | Nulls `menu_item_strings`/`menu_list_content`, zeroes `menu_row_count`. Int arg unused. shape `[]`. |
| `HG.a:(S)V` (m24a) | `build_menu_strings` | ported (+1 boundary) | Runs `menu_layout`, builds each row's label (`localized_text_by_parts`), tallies list/102 rows, fills the 102 context flags, then `measure_menu_height` + default-selection validation. The list-content word-wrap (`f44c`) is a boundary (`i2 > 0`). |
| `HG.a:(S)Z` (a(short)) | `menu_layout` | ported (+per-id boundaries) | Three layout branches (type-6 framed / main-menu 0 / titled) write `menu_layout_x/y/w/h` into the scroll regions; the per-menu-id content switch is boundaries (case 18 `menu_flags=0` ported). Big shape (ledger in source). |
| `HG.g:(I)I` (g(int)) | `measure_menu_height` | ported (+boundary) | Refreshes `menu_row_count`; font-measured rows (`50/100..=105/108/109`) are a text-metrics boundary; simple rows contribute 0. |
| `HG.j:(I)I` (j(int)) | `count_menu_rows` | ported | `menus[i2].len()/4`. shape `[idiv,iadd,i2s,iinc]`. (Rust fn `menu_row_count`; symbols name `count_menu_rows` to avoid the `menu_row_count` FIELD clash, D20.) |
| `HG.d:(I)I` (m22d) | `default_menu_index` | ported | First selectable row (type 100..=199), else -1. shape `[ishl,iadd,iinc]`. |
| `HG.a:(I)B` (m20a) | `context_byte_for_row` | ported | Toggle-row on/off via `test_context`. shape `[]`. |
| `HG.a:(II)I` | `find_menu_row_by_arg0` | ported | Row whose field-0 == arg, else -1. shape `[iadd,idiv,iinc]`. |
| `HG.a:(IIIIII)V` | `insert_menu_row` | ported | Splice a 4-short row (3 arraycopy cases). shape `[imul,iadd,iadd,isub,iadd,i2s×4…]`. |
| `HG.j:()V` (j()) | `reset_font_offsets` | ported | `set_font_slot(0,0,0)/(1,-2,0)/(2,-2,0)`. shape `[]`. |
| `HG.g:()V` | `load_promo_url` | ported | `/mi` promo (u16 len + Latin-1) into `promo_url`, then the `find_menu_row_by_arg0`/`insert_menu_row` main-menu patch. shape `[iand,ishl,iand,ior,idiv,isub,iadd]`. |

### c — GameCanvas (layout writers + boot tail, `canvas.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.ac:()V` | `load_save_times` | ported | Reads the slot-3/2 save timestamp longs (`begin_load_buffer` + `read_long`) under a per-slot try/catch; `c.o` = `save_slot_openable`. shape `[]`. (inc-5a) |
| `c.a:(IIIII)V` | `set_scroll_region` | ported | Store region content rect into `scroll_region_table[i*11+6..9]`. |
| `c.c:(IIIIII)V` | `set_scroll_region_bounds` | ported | Region outer rect + `set_scroll_active`. |
| `c.c:(IZ)V` | `set_scroll_active` | ported | `scroll_region_table[i*11+5] = 1/0`. |
| `c.f:(III)V` | `set_font_slot` | ported | `font_offset_table[i*3+0..2]`. |
| `c.a:(Z)I` (m70a) | `menu_header_height` | ported | Header/content-top height from `sprite_meta[1629]` + font-2 glyph height. shape `[ishr,iand,i2b,iadd,iadd,iadd]`. |

### c — recorded boundaries this increment

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.l:(I)Z` (m85c) | `load_sprite_frame` | sprite atlas / pixel | `Image.createImage`, `.off` offset tables, per-frame region math. Reached by `enter_state(5)`'s `l(159)` and boot case 1. Deferred to a render increment. |
| `c.S:()V` | `engine_build` | c simulation | `boot_engine` case 1's first call (then `c.s()` / ported `init_audio` / `load_sprite_frame(159)`). Renderer/world init — a later engine increment. |

### Retired boundaries

- **`enter_state(5)` arm** (inc-4 D17): now runs `set_menu_state(0)` (builds the
  full menu model) then reaches only the `load_sprite_frame(159)` sprite boundary.
- **`boot_engine` tail** (inc-4 D17): `HG.g()` (`load_promo_url` + menu patch) and
  `c.ac()` (`load_save_times`) are ported; only the case-1 engine build (`c.S`
  first) remains a boundary.

### New owner fields (R4)

`GameShell` gained the menu-construction statics — `current_menu_id` (`a:S`),
`menu_item_strings` (`b:[Ljava/lang/String;`), `menu_list_content`
(`c:[[Ljava/lang/String;`), `menu_row_count` (`p:I`), `menu_option_count`
(`e:I`), `menu_context_flags` (`a:[B`), `menu_scroll_baseline` (`l:I`, distinct
from the `l:Z` overlay flag), `menu_total_height` (`q:I`), and the layout rect
`menu_layout_x/y/w/h` (`F:I`/`A:I`/`n:I`/`f:I`, the last distinct from the `f:Z`
audio flag) — all now in `symbols.toml`. `GameCanvas` gained `scroll_region_table`
(`f:[S`), `font_offset_table` (`g:[S`), `screen_width` (`aC:I`), `screen_height`
(`l:I`), also in `symbols.toml`; `save_time_slot3/2` (`c.d:J`/`c.a:J`) already
had homes. The six decorative-row cursors `menu_row2_f0/1/3` + `menu_row3_f0/1/3`
(`HG.t/s/r:I` and `HG.y/E/z:I`) are behavioral homes recorded here (D21), not yet
`symbols.toml` (very low confidence — write-only layout scratch consumed by the
unported paint). `class_init` sets `current_menu_id = -1` + the six cursors -1,
and allocates `scroll_region_table[165]` / `font_offset_table[45]`.

### Increment 5 verification

- **Main-menu model** (`shell_menu.rs`): a synthetic id-0 menu of three type-107
  rows over a localized MAIN table — `set_menu_state(0)` yields `current_menu_id
  = 0`, `menu_row_count = 3`, the three item labels (cross-checked against
  `localized_text` directly), and `menu_selected_index = 0`; the layout ran
  (branch-B `menu_layout_x = 17`, `menu_scroll_baseline == menu_layout_y`). R3:
  proven RED by a `default_menu_index` scan-start perturbation and by a label
  store-index perturbation.
- **Decorative-row control** (`shell_menu.rs`): a leading type-4 row has no label
  and the default selection is the first SELECTABLE row (index 1) — R3 control
  proving `default_menu_index` scans (proven red by the same perturbation).
- **Promo patch** (`shell_menu.rs`): `/mi` read into `promo_url` + one appended
  promo row `[388,5,101,-1]`; control: no `/mi` leaves the menu untouched (NPE
  swallowed). `insert_menu_row` front/middle/end + out-of-range no-op.
- **`enter_state(5)`** (`canvas.rs`): builds the menu then hits the
  `load_sprite_frame(159)` boundary (should-panic `"boundary"` proves the build
  did not panic).
- **`boot_engine`** (`canvas.rs`): now runs `load_promo_url` + `load_save_times`
  before reaching the case-1 `engine_build` boundary (should-panic `"boundary"`).
- **`load_save_times`** (`canvas.rs`): reads known slot-3/2 timestamps; control —
  a missing slot skipped and a truncated record swallowed leave the -1 sentinels.
- **`read_long`** (`jio.rs`): big-endian round-trip incl. `-1` / `i64::MIN`
  (sign-extended top byte); a short buffer raises EOF.

## Increment 6 (Phase 3)

The **RENDER** increment — the first runnable frame. `Image.createImage(byte[])`
lands in `gothic-me`, the packed `/i` sprite atlas decodes into device images,
and the main-menu `paint_menu` (`HG.m26a`) paints them into a framebuffer. Boot →
build menu → paint now yields a non-blank frame (42 distinct colours, all 114
flagged sprites decoded from `_originals`). Retires the D22 `load_sprite_frame`
sprite-atlas boundary, the `measure_menu_height` label-row (100/101) boundary, and
the `c.S` `init_sprite_atlas` half of the engine-build boundary.

### gothic-me — `Image.createImage` PNG decode (`image.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `Image.createImage([B)` | `create_image` | implemented | PNG → ARGB via `EXPAND \| STRIP_16` exactly as `gothic-content::decode` (paletted/`tRNS` corpus shape); malformed → `IllegalArgument` (R10). |
| `Image.createImage([BII)` | `create_image_region` | implemented | The offset/length overload the sprite loader calls; out-of-range bounds → `ArrayIndexOutOfBounds`. |
| `Graphics.drawRect`/`getClip*` | — | implemented | `graphics.rs`: `draw_rect` (inclusive-edge 4-line outline) and `clip_x/y/width/height` (user-space), needed by the sprite blit's clip save/restore. |

### c — GameCanvas sprite atlas (`sprite.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.S:()V` | `init_sprite_atlas` | ported | Opens `/i`, sizes `image_read_buffer`, flags present pages (`\|= 4`), schedules persistent preloads. Retires the `c.S` init boundary. |
| `c.b:(II)Z` | `read_packed_sprite` | ported | The stateful forward-seek over the `/i` cursor (`ByteSource` on `Game`); copies a page's PNG into the buffer. The `dest == -1` packed PNG/`.off` staging path is also ported and strictly crosswalked (G-194). shape `[isub,imul,iadd,i2s,imul,imul,i2s,iinc,i2l,iadd,i2l]`. |
| `c.c:(II)Z` | `load_sprite_frame` | ported | `createImage(buf,0,len)` decode + `.off`/synthesized-grid region table. Retires D22's sprite-atlas boundary. |
| `c.l:(I)Z` | `load_sprite_frame_default` | ported | Thin `load_sprite_frame(i2,0)`. |
| `c.g:(II)V` | `mark_sprite_request` | ported | Sets `sprite_load_flags` bits (preload bookkeeping). |
| `c.a:(ZII)V` | `schedule_preloads` | ported | Compacts + insertion-sorts the requested sprites by page id. |
| `c.a:(IIII…Graphics)V` | `draw_sprite_frame` (+ `_transformed`/`_impl`) | ported (identity) + boundary | Identity transform paints via clip + `drawImage`; flip/rotate/scale are reference-gated (D23). |

### HG — GameShell menu paint (`shell_paint.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `HG.a:(Graphics)V` (m26a) | `paint_menu` | ported (main-menu arms) | Background + 100/101 label rows + footer; list/measured/submenu/icon arms (1/5/6/50/102/103/104/105/106/107/108/109) are recorded boundaries. |
| `HG.b:(Graphics)V` | `paint_menu_background` | ported | Full fill (F[8]) + frame rects + corner/title/divider sprites; the titled-submenu header (id ≠ 0) is a boundary. |
| `HG.a:(Graphics,String,I,Z)I` | `paint_menu_item` | ported | Highlight bar (selected) / scroll region + deferred label; the null-graphics measure path feeds `measure_menu_height`. Retires that 100/101 boundary. |
| `HG.a:(Graphics)I` | `paint_menu_footer` | ported | Selection-indicator (135) + scroll arrows (149). |
| `HG.a:(III)V` | `scroll_to_selected` | ported | Nudges `menu_scroll_baseline` to keep the selected row visible. |
| `HG.a:()[I` (m1a) | `load_palette` | ported | Reads the `/c` palette pack into `color_palette`. |

### c — recorded boundaries this increment

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.a:(…)V` transforms 1–7 / scale | sprite flip/rotate/scale | reference-gated (D23) | Nokia `DirectGraphics` manipulated blit — pixel order pinned against the reference before implementation, never guessed. Omitted (menu-frame mirrored dividers). |
| `c.a:(String,…)` / `c.r` | atlas text | text-metrics (D22/D25) | The word-wrap/glyph-atlas renderer; label positions computed, glyphs deferred (same discipline as system-font `drawString`). |
| `c.n:(I)Z` (`load_png_asset`) | standalone `.png` | **ported** | Packed-first `/NNN.png` + optional `.off` staging is now a strict per-node crosswalk, including catch/return and zero-length-array semantics (G-195). |

### New owner fields (R4)

`GameCanvas` gained `image_read_len` (`c.E:I`) and `last_loaded_sprite`
(`c.U:I`), both in `symbols.toml`; `sprite_frames` (`c.a:[[Image`),
`sprite_regions` (`c.c:[[S`), and `sprite_index_stream` (`c.a:DataInputStream`)
were retyped from `Unmodeled` placeholders to concrete `Image`/`ByteSource`;
`fonts` (`c.a:[Font`) now holds a real device `Font`. `GameShell` gained the six
`paint_menu` scroll-state fields `paint_can_scroll_down/up` (`HG.i/n:Z`),
`paint_row_emitted` (`HG.g:Z`), `paint_first_hidden_row` (`HG.o:I`),
`paint_last_drawn_row` (`HG.d:I`), and `paint_scroll_marker_row` (`HG.D:I`) —
behavioral homes (D24, not yet `symbols.toml`: written by the paint, consumed only
by the unported scroll nav).

### Increment 6 verification

- **`createImage`** (`gothic-me/image.rs`): RGBA + paletted/`tRNS` decode, an
  embedded/offset region slice, and each rejection control (malformed →
  `IllegalArgument`, bad bounds → `ArrayIndexOutOfBounds`), never a panic.
- **Sprite-atlas oracle** (`tests/sprite_oracle.rs`, `_originals`): the stateful
  `/i` seek extracts byte-identical PNGs to the independent
  `gothic_formats::pack::ImagePack` for every flagged page (114 sprites), images
  decode with their sizes written back, grid region tables are `count*7` shorts.
  R3: extracted bytes are page-specific (a wrong page mismatches); a load without
  `init_sprite_atlas` fails cleanly.
- **First rendered frame** (`tests/first_frame.rs`, `_originals`): boot (real
  `/a`+`/i`+`/c`) → `set_menu_state(0)` → preload → `paint_menu` into a `gothic-me`
  framebuffer yields 42 distinct colours over a background fill (F[8]) with the
  selected row's highlight bar (F[10]) as a foreground region inside the menu
  content rectangle. R3 can-fail: the SAME assertions FAIL on an unpainted (blank
  white) framebuffer — proving the gate rejects a blank frame.

## Increment 7 (Phase 3)

The **INPUT** increment — the paint→input→paint loop. Class `c`'s event-driven
**key-edge machine** and the `HG` **menu-navigation** methods are ported, so a key
event fed through the `gothic-me` MIDP serial queue moves the menu selection and
repaints. The main menu is now interactive.

### c — GameCanvas input (`input.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.keyPressed:(I)V` | `key_pressed` | ported | `A(); P();` then a device-code→logical-button (0..18) switch; outside states 1/2/3 stamps `key_down_state=20`, `key_up_state=0` (a fresh press); states 1/2 reset `slide_timer_ms`, state 3 ignores. shape `[]`. |
| `c.keyReleased:(I)V` | `key_released` | ported | button switch stamping `key_up_state=10`. shape `[]`. |
| `c.keyRepeated:(I)V` | `key_repeated` | ported | empty (auto-repeat is synthesized by the edge machine, not device events). |
| `c.P:()V` | `process_key_edges` | ported | reconciles the 20 button edges into `action_state` via `action_key_map` (retire consumed press→release, fold to 5/10/0, promote 20→30); run at the END of `process_input_actions`. The two-tick latency is faithful. shape `[iinc]`. |
| `c.b:(I)I` | `action_row_index` | ported | last-match row search of `action_key_map` by action id. shape `[iinc]`. |
| `c.a:(I)Z` | `is_action` | ported | true on a fresh edge (5) or, for a `row[1]==15` auto-repeat action, while held (10). shape `[]`. |
| `c.C:()V` | `clear_action_state` | ported | zero every `action_state` entry. shape `[iinc]`. |
| `c.Y:()V` | `process_input_actions` | ported (menu arm) + boundary | the per-tick controller: pause probe + modal-lock nest + `process_key_edges`. The top-level menu arm (`hud_overlay_active`) is ported; the world case-6, the dialogue/message/conversation/quick-menu handlers (`af`/`U`/`B`/`y()`/`ae`), the paused cheat-code entry, the pause lifecycle, and the per-screen inventory/settings menu arms (`current_menu_id` 19/21/23/24/25) are boundaries (D26). |

### HG — GameShell menu navigation (`shell_menu.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `HG.e:()V` | `navigate_down` | ported | advance `menu_selected_index` to the next selectable row (wrap→0 + baseline reset), recursing past decorative rows; scroll-row (103/104/108) path consumes `paint_can_scroll_down`/`paint_first_hidden_row` (D24). |
| `HG.o:()V` | `navigate_up` | ported | step to the previous selectable row (wrap→`last_selectable_row`), recursing past decorative rows; consumes `paint_can_scroll_up`/`paint_scroll_marker_row` (D24). |
| `HG.i:()V` | `select_menu_row` | ported (submenu arm) + boundary | 100/107 push `screen_stack` + `set_menu_state(target)`; the 101/105/106/109 (→`menu_action`) and 102 (settings-radio) arms are boundaries. |
| `HG.n:()V` | `menu_back` | ported | pop `screen_stack` (saved selection + menu id) and re-enter via `set_menu_state`. |
| `HG.i:(I)I` (m21i) | `count_selectable_rows` | ported | count of rows with type in 100..=199; the nav guard. shape `[idiv,iadd,iadd,i2s,iinc]`. |
| `HG.c:(I)I` (m23c) | `last_selectable_row` | ported | index of the last selectable row (or -1). shape `[idiv,isub,ishl,iadd,iinc]`. |
| `HG.q:(I)V` (q(int)) | `menu_action` | boundary | the New Game / Continue / settings / inventory action dispatch — nearly every arm spawns the level-load thread or transitions `game_state` into the unported `c` sim. Deferred to increment 8. |

### New owner fields (R4)

`GameCanvas` gained `slide_timer_ms` (`c.f:J`, `f101f` — the splash slide-show
timer; behavioral, not symbols.toml) and the five `process_input_actions` modal-
lock booleans `quick_menu_open` (`c.j:Z`), `info_overlay_open` (`c.r:Z`),
`map_overlay_open` (`c.h:Z`), `pause_key_armed` (`c.A:Z`), `scripted_input_lock`
(`c.p:Z`) — all `false` at `<clinit>`, behavioral homes (D26). `class_init_c` now
allocates the real 40-row `action_key_map` `<clinit>` literal plus
`key_down_state`/`action_state`; `al` is DERIVED from `action_key_map.len()`
(R4 — never a stored mirror). The D24 paint scroll cursors `paint_can_scroll_down`
(`HG.i:Z`), `paint_can_scroll_up` (`HG.n:Z`), `paint_first_hidden_row` (`HG.o:I`),
and `paint_scroll_marker_row` (`HG.D:I`) are **promoted to `symbols.toml`** now that
`navigate_down`/`navigate_up` consume them (medium); `paint_row_emitted` (`HG.g:Z`)
and `paint_last_drawn_row` (`HG.d:I`) stay behavioral (no nav consumer yet).
`validate_symbols --check` = **366** named members.

### Increment 7 verification

- **Edge machine** (`input.rs`, 6 unit tests, hermetic): a fresh press becomes a
  fresh action edge only after the first `process_key_edges` (the two-tick
  latency); a `row[1]==15` action keeps firing while held while a `row[1]==0`
  action does not; release retires the button and clears the action; the
  boot/intro/map-load states record nothing; an unmapped code records no press;
  `is_action` rejects unmapped actions and `clear_action_state` zeroes state.
- **paint→input→paint** (`tests/menu_input.rs`, `_originals`): boot to the real
  main menu → show the `gothic-me` canvas (owed paint) → paint frame 0 → feed a
  DOWN key; assert the owed paint services BEFORE the routed key (R9) and that
  recording the press alone does not move the selection → two controller ticks
  (the latency) → repaint; assert `menu_selected_index` advanced one row AND the
  F[10] highlight bar moved DOWN in the framebuffer. UP then returns the selection
  and the bar to their originals. R3 can-fail: the queue rejects an unknown Nokia
  code and a non-nav key leaves the selection put; and the same two ticks with NO
  routed key do not move it — so the "moved" assertion is proven caused by the key.

## Increment 8 (Phase 3)

The **level build — placement decode (D16), ported in part.** `read_placement_tables`
(`a.b`) sequences ten per-map sub-parsers over the map body after the tile table,
in the fixed order `f, g, a(DIS), a(DIS,0), a(DIS,1), h, a(DIS,2), n, k, j`. This
increment ports the SIX whose reach stops at the parse surface + owned def/bitmask
tables (no spatial grid, no def-lookup helper); the four interleaved category/exit
parsers stay precise boundaries.

### a — placement sub-parsers ported (D16 partial retirement)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `a.f:(DIS)V` | `read_placement_creatures` | ported | 32-col `c.q` (`npc_entities`) + jagged `c.f123b` (`creature_aux`). Variable-width record: def idx, spawn tile (`b*4096+{2048,4095}`), packed def size (`pack_lo_hi`), AI/state idxs, flag bits, two opcode-selected 2-slot operands (R10 closed switch {2,3,5,default}), the seeded init stat, a class byte; bumps `a.B/J/l/K/n`/`f57c`; applies `c.f125s` (`enemies_killed_mask`) killed-spawn fixups. Calls `creature_init`. |
| `c.c:(I)I` | `creature_init` (jadx `m84c`) | ported | col-19 initial stat: 0 without def flag `0x800` else base + six `HG.e` draws scaled by def col 12; bumps `a.J`. Divisors 5/20 constant → plain `/`. shape `[iand,idiv,idiv,ishr,iadd,…]`. |
| `a.g:(DIS)V` | `read_placement_objects` | ported | 7-col `c.f115l` (`placement_objects`), sized `count + tally_j + 15`; `c.O` (`level_bitmask_o`) flag. |
| `a.a:(DIS)V` | `read_placement_items` | ported | 6-col `c.f116d` (`placement_items`), sized `count + tally_n`; stamps `a.j` (`placement_item_count`); `c.K` flag. |
| `a.n:(DIS)V` | `read_placement_markers` | ported | 6-col `c.f122f` (`placement_markers`), sized exactly `count`; `c.f126p` (`level_bitmask_p`) flag. |
| `a.k:(DIS)V` | `read_placement_triggers` | ported | 7-col `c.f200t` (`trigger_table`); opcode byte selects a closed-set variable-width operand read (R10). Pure. |
| `a.j:(DIS)V` | `read_placement_blobs` | ported | `c.f199b` (`placement_blobs`), `count` length-prefixed `byte[]` (`Vec<i8>`). Pure. |
| `c.a:([[I)V` | `clear_placement_table` (jadx `m55a`) | ported | seeds cols 0/4 = -1 across the object/item/marker tables. |

### a — placement sub-parsers still boundary (increment 9)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `a.a:(DIS,I)V` | `read_placement_category` | boundary | thrice (n=0/1/2 → `c.i`/`c.n`/`c.f121y`); the per-record helper `a.a:(IZ[I)V` reaches `c.a:([I)[I` (def lookup) + `c.m49c`. |
| `a.h:(DIS)V` | `read_placement_exits` | boundary | 11-col `c.f118x`; per-record byte framing is fixed (9 B) but derives values via `HG.e` (RNG), `c.m98a`/`c.m114h`, and the `sprite_meta` (`c.f175b`) / `def_w` lookups. shape has `idiv`/`irem`/`i2b`. |

`read_placement_tables` (`a.b`) stays the **D16 no-op** — its 4th–7th callees
(category ×2, exits, category) interleave before `n/k/j`, so the ten-parser
sequence cannot be wired byte-exactly until category + exits land. `read_map_section`
returns its tile table on the next line, so the grid is unchanged and the oracle
drives the ported prefix directly from the post-tile cursor.

### New owner fields (R4)

`GameCanvas` gained the six per-map placement tables — `placement_objects` (`c.f115l`),
`placement_items` (`c.f116d`), `placement_markers` (`c.f122f`), `trigger_table`
(`c.f200t`), `placement_blobs` (`c.f199b`), `creature_aux` (`c.f123b`) — each keyed
to its `(obf, descriptor)` and **promoted to `symbols.toml`** (`creatures` reuse
`npc_entities` = `c.q`). `creature_init` (`c.c:(I)I`) is a new named `c` method.
`World` gained `placement_item_count` (`a.j:I`, init 0) — a behavioral home like
the placement tallies (write-here, read by the not-yet-ported HUD), recorded here
rather than in `symbols.toml`. `validate_symbols --check` = **373** named members.

### Field-home resolutions (R8, one owner each)

The collapsed `c` letters resolve by descriptor: `c.t` is three fields — the def-`g`
tally (`I` = `def_g_count_type0`), the level bitmask (`[I` = `level_bitmask_t`), and
the trigger table (`[[I` = `trigger_table`); `c.b` is `placement_blobs` (`[[B`) vs
`creature_aux` (`[[I`) vs `splash_image` (`Image`); `c.f`/`c.l`/`c.d` likewise split
the placement table (`[[I`) from the font/map-id/def-`c` homes. The read_map_section
bitmask allocation order pins `c.f124n/O/f125s/K/t/M/J/f126p` →
`level_bitmask_n/o` + `enemies_killed_mask` + `level_bitmask_k/t/m/j/p`.

### Increment 8 verification

- **Constructed-world oracle** (`tests/level_build.rs`, needs `_originals`): loads
  the real `"d"`, runs `read_pack_header` + `read_map_section` (which leaves the
  cursor at the placement start — `a.b` is the no-op), then drives the ported
  prefix creatures→objects→items over the REAL placement bytes of four sampled maps
  (0/1/71/143). Cross-checks vs `gothic_formats::dpack`: the tile grid cell-for-cell
  and the creature count == dpack's raw first placement byte (map-body boundary
  agreement). dpack decodes no section, so internal framing is checked structurally
  — every decoded creature's def index (col 11, the first byte of each variable-width
  record) is a valid `npc_defs` row across all four maps. **Proven red** by a
  one-extra-byte-per-record misframe; the negative control perturbs the count byte
  and asserts the built creature count changes. Fails loudly if `_originals` absent.
- **Unit tests** (`world.rs`, hermetic synthetic blobs): each sub-parser's field
  packing + sizing; the trigger opcode-width switch (the default-arm no-operand row
  is the framing control); signed-byte blob preservation; the bitmask-driven
  `0x10000` flag (set vs clear bit control); `creature_init` gates on `0x800` and
  bumps `tally_j` (a control asserts no bump without the flag).

## Increment 9 (Phase 3)

**The level build — placement decode is COMPLETE; D16 RETIRED.** The two
interleaved sub-parsers landed, so `read_placement_tables` (`a.b`) is wired to run
all ten in the fixed stream order `f, g, a(DIS), a(DIS,0), a(DIS,1), h, a(DIS,2),
n, k, j`, and `read_map_section` now consumes the ENTIRE placement body to the
section boundary.

### a — placement sub-parsers ported (retiring D16 in full)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `a.a:(DIS,I)V` | `read_placement_category` | ported | Generic reader run thrice (`i2`=0/1/2 → `c.i`/`c.n`/`c.f121y`, 9/9/8 cols; sized `count + {tally_b,tally_l,tally_k} + 15`). FIXED 6-byte record: id (col 4), two `pack_lo_hi` byte-pairs (cols 0/5), a generate byte (`0x20000`). Stamps the category bit `1<<{6,7,13}`, applies `apply_placement_category_def`, then the per-level bitmask `0x10000` (`c.t`/`c.M`/`c.J`). Rows detached (`mem::take`) so the def/loot helpers borrow `g`. |
| `a.a:(IZ[I)V` | `apply_placement_category_def` | ported | Per-record tail: col 4=id, cols 6/7=-1; for bit-64/128 rows copies `entity_descriptor(row)[10]` into col 8; if generate flag → `roll_placement_loot`. |
| `c.a:([I)[I` | `entity_descriptor` (was boundary) | ported | Flag-bit def dispatch, homes resolved (R4): 32 `npc_defs[row[11]]`, 64 `def_e`, 128 `def_p`, 256 `def_r`, 512 `def_c`, 4096 `def_w`, 8192 `def_h`, 1024 `def_u`, else `None`. |
| `a.c:([I)V` (m49c) | `roll_placement_loot` | ported | Fills a category row's loot slots (cols 6/7) from `def_g` via `combat_roll`, weighted by `HG.b(0,100)`; budget `player_state[18]` floored at 5; stamps `0x20000`. |
| `a.b:([IIIII)I` | `combat_roll` | ported | One weighted `def_g` pick into `row[i5]` (`pack_lo_hi(mag, idx)`), residual budget returned; `HG.b` for the pick + magnitude. shape `[iand,ishl,iand,imul,ior,isub]`. |
| `a.h:(DIS)V` | `read_placement_exits` | ported | 11-col `c.f118x`, sized exactly `count`. FIXED 9-byte record; a closed `b6` switch derives runtime state WITHOUT more reads: `b6<=0` seeds a phase from `sprite_meta[def_w[id][1]*11+5]` via `HG.e` + `m98a` (`row[10]|=0x30000`); `b6==4/5` packs `random_door_mask` + a `tally_e` instance id (stepped by 2), `b6==5` under the level bitmask sets `world_flag_n`; `b6==8` bumps `tally_c`. Coords: each `byte<<12`, `java_div` by `tile_w`, `java_rem` 4096, `pack_lo_hi` narrows. |
| `c.h:(I)I` (m114h) | `random_door_mask` | ported | `i2` coin flips (`HG.e(2)==1`) accumulated into a mask. Pure RNG. |
| `c.a:([IZ)V` (m98a) | inlined into `read_placement_exits` | ported | `row[10]|=0x10000`; `if z2 row[10]|=0x20000`. Trivial; not a standalone fn. |

`read_placement_tables` (`a.b`) is now a plain ten-call sequence returning
`Result`; `read_map_section` calls it with `?`. The synthetic `read_map_section`
unit test gained an empty (ten zero-count) placement body so the wired decode runs.

### Field-home resolutions (R8, one owner each)

The two collapsed exit/category letters resolve by descriptor + the def-parser
write targets: `c.a:([I)[I`'s dispatch pins `c.f112a`=`npc_defs`, `c.f113e`=`def_e`,
`c.f114p`=`def_p`, `c.r`=`def_r`, `c.f117c`=`def_c`, `c.f119w`=`def_w`, `c.h`=`def_h`,
`c.u`=`def_u` (each confirmed against `a.i/c/l/q/d/p/r/e`). `c.n` now carries THREE
descriptors — `level_bitmask_n` (`[I`), `placement_category_1` (`[[I`), and the new
bool `world_flag_n` (`Z`). The exits use `a.i`=`tile_w` as the coord divisor (set by
`read_packed_int_table` from `player_state[11]`).

### New owner fields (R4)

`GameCanvas` gained `placement_exits` (`c.f118x`), `placement_category_0/1/2`
(`c.i`/`c.n`/`c.f121y`), and the bool `world_flag_n` (`c.f174n`) — each keyed to its
`(obf, descriptor)` and promoted to `symbols.toml` (low confidence; game roles
inferred). `entity_descriptor` reuses the existing `symbols.toml` name (`c.a:([I)[I`,
high). New named `a`/`c` methods: `apply_placement_category_def`,
`roll_placement_loot`, `combat_roll`, `random_door_mask`. `validate_symbols --check`
= **382** named members (+9).

### Increment 9 verification

- **Whole-body byte-exact oracle** (`tests/level_build.rs`, needs `_originals`):
  loads `/a` (so `sprite_meta` is populated for exits) then the real `"d"`, sets
  `player_state[11]=map` (as `load_map` does), and runs `read_pack_header` +
  `read_map_section` for all four sampled maps (0/1/71/143). Asserts (1) the tile
  grid still equals `dpack`'s cell-for-cell AND (2) the stream cursor lands EXACTLY
  on the map-body EOF `dpack` reports (`dis.pos == placement_start + placement.len()`,
  the placement slice's absolute offset in `d`) — the whole placement body consumed
  to the last byte by the wired `read_placement_tables`. **Proven red** by a
  one-extra-byte-per-record misframe injected in `read_placement_exits` (the cursor
  lands off EOF). Negative control: perturbing the leading creature-count byte breaks
  the exact-EOF landing (a `catch_unwind` treats a shifted-frame error/OOB as broken
  too). Fails loudly if `_originals` absent.
- **Unit tests** (`world.rs`, hermetic): `read_placement_category` 6-byte framing +
  9/8 cols + `tally`-sized tail + `entity_descriptor` col-8 copy + bitmask `0x10000`;
  `roll_placement_loot` stamps `0x20000` and writes a loot slot from `def_g`;
  `read_placement_exits` 9-byte framing + coord derivation (`i6/i7` maths) + the
  `b6<=0` phase branch (`0x30000`) + the `def_w[2]==[3]` `0x8000` flag; and a
  `read_placement_tables` wiring test proving all ten run in order and consume the
  body (per-parser reserved-tail fingerprint from the shared tallies).

### Still boundary after increment 9

`build_level` (`a.c:(II)V`), `build_entity_table` (`a.o:()V`), `map_exists`, and
`try_load_map` (the procedural generator) still call deep into the `c` sim (the
`c.b` spatial grid + the ~20 `c.*` builders); recorded D17 boundaries. The
placement DECODE is done — the level BUILD is increment 10.

## Increment 10 (Phase 3)

**The level-build DRIVER — a loaded map becomes a spatially-indexed world.** With
the placement decode complete, `build_entity_table` (`a.o`) assembles the master
entity table `a.d` and registers every entity into the entity spatial grid
`f59a`, and the driver `build_level` (`a.c:(II)V`) / `load_map` (`a.c:(III)V`) are
ported to their parse/allocation surface with the deep `c.*` builders recorded as
precise boundaries. A real map now constructs a full world (entity table + spatial
grid), verified over `_originals`.

**`a.d` is a reference view, not a copy (R4).** In Java `build_entity_table` sets
`d[k] = c.q[i]` etc — the master table rows ALIAS the placement tables, so a stamp
through `d` mutates the one owning row. Modeled faithfully with an `EntityRef`
(`{source, row}`) view: the placement tables (`c.q`/`c.f118x`/`c.i`/`c.n`/`c.f115l`/
`c.f116d`/`c.f121y`/`c.f122f`, plus the three level tables and `c.w`) are the single
owners; `a.d` is the ordered reference list. Copying rows into `a.d` would create
an unsynchronized mirror (R4 violation) — the ref view keeps one owner.

### a — level-build driver (`world.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `a.o:()V` | `build_entity_table` | ported | Allocates `a.d` = `1 + Σ` (player + 8 placement + 3 level tables), appends each row by reference, stamps col 2 = `pack_lo_hi(run, src_row)`, col 1 = -1, per-source flags into col 3, then registers every non-`0x10000` row into `f59a`. shape `[iand,ior,iand,ior,ishl,iand,…]` (the col-2/3 pack/mask). |
| `a.f:()V` | `alloc_entity_spatial_grid` | ported | `f59a = new int[dim1][dim0]`, every cell -1. shape `[iinc×2]`. |
| `a.b:([I)I` | `combat_position` | ported | Non-movable rows use col 0; movable (`0x8`) resolve `entity_point`, floor negatives (`-4096`), `>>12`, pack. shape `[iand,ishr,ishl,iand,ior,isub]`. |
| `a.c:([I[I)V` | `entity_point` | ported | Blob (`0x800`) bbox midpoint / movable (`0x8`) anchor / else projected packed tile position + sprite/half-cell offset. shape `[iadd,ishr,ishl,iand,…]`. |
| `a.a:([III)V` | `place_entity` | ported | Unlink if `0x2`, write packed pos to col 0, link if in bounds (`< dim0`/`dim1`). shape `[iand,ishl,iand,ior]`. |
| `a.a:([I)V` | `link_entity` | ported | Splice into `f59a[y][x]` head (col-1 low = old head, `f59a[y][x]` = run index), mark `0x2`, then `register_in_occupancy_grid`. shape `[iand,ishr,ior,iand]`. |
| `a.c:(II)V` | `build_level` | ported (prefix) + boundary | `progress=25`, `c.S` allocation (under `rebuild_tiles`), `a.f()`, `a.o()` ported; the terrain builders `c.V/K/n/T/j` before `a.o` and the tail after it are boundaries. shape `[imul×3,iand,ior,iinc]`. |
| `a.c:(III)V` | `load_map` | ported (prefix) + boundary | Guard + the `w[11] != map` transition (`w[0]=2031633` when map 14, `c.m133e(3)` boundary) + `progress=0`/`w[11]=map` ported; `a.a`/`a.q` resets, the pack read, and the two enqueue ops are boundaries. Wires the `build_level` driver call. shape `[iand,i2s]`. |

### a/c — recorded boundaries this increment

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.b:([IZ)V` | `register_in_occupancy_grid` | guarded prefix + boundary | Faithful `if (S == null) return;` — `c.S` is allocated only under `rebuild_tiles` and filled by the (boundary) terrain builders, so on the tested New-Game path `c.S` is empty and `f59a` registration completes without it. The deep occupancy/collision stamping (reaches `c.b:([I)I`, reads `a.b`/def tables) is the boundary. |
| `a.b:([I)V` (m34b) | `unlink_entity` | boundary | Unlink-from-`f59a` before re-placing; reached only on re-registration (movement/AI), never in the fresh build (each row placed once, `0x2` set only by `link_entity`). |
| `c.V/K/n/T/j` | `build_terrain_and_collision` | boundary | `build_level`’s 5 terrain/collision builders that run before `a.f()`/`a.o()`; fill `c.S`/`c.j`/`c.o`/`c.f244v`. |
| `c.m71f`/`c.m75e`/`a.l`/… | `finish_build_level` | boundary | `build_level`’s tail after `a.o()`: ~12 more `c.*` builders + region track. |
| `c.m133e`, `a.a`+`a.q`, pack read, `c.a(2/18,…)` | `load_map_*` | boundary | `load_map`’s enter-loading state, the world/table resets (9 `c.*` clears), the `"d"` read + `c.o()`, and the two post-build enqueues. |

### Field-home resolutions (R4)

`a.d` retyped `Vec<Vec<i32>>` → `Vec<EntityRef>` (the reference view). `a.f59a` (jadx;
bytecode `a.a:[[I`) → `entity_spatial_grid`, resolved by descriptor against the
`a.a:Z` `rebuild_tiles` flag. The three level tables `c.j`/`c.o`/`c.f244v` resolve by
descriptor (`[[I`) against the `c.j:Z` input flag; `c.S:[I` (`tile_render`) is the
field companion of the method `c.S:()V` (`init_sprite_atlas`). `a.o`’s size sum pins
the append order and the per-source flag bits (`32|8|4` creatures, `4096` exits,
`64/128/8192` categories, `256` objects, `512` items, `1024` markers, `2048|8|0x10000`
`c.j`, `0x40000|8|0x8000|0x10000` `c.o`, `0x4000|8` `c.f244v`).

### New owner fields (R4)

`World` gained `entity_spatial_grid` (`a.a:[[I`, jadx `f59a`) and retyped `entities`
(`a.d`) to `Vec<EntityRef>`. `GameCanvas` gained `table_j` (`c.j:[[I`), `table_o`
(`c.o:[[I`), `table_v` (`c.v:[[I`, jadx `f244v`), and `tile_render` (`c.S:[I`) — all
promoted to `symbols.toml` (low/medium confidence; game roles inferred). New named
`a`/`c` methods: `build_entity_table` reuse + `alloc_entity_spatial_grid`,
`combat_position`, `entity_point`, `place_entity`, `link_entity`, `unlink_entity`
(`a`), `register_in_occupancy_grid` (`c`). `validate_symbols --check` = **394** named
members (+12).

### What the New-Game path now reaches

The driver is wired (`b.run` → … → `load_map` → `build_level` → `a.f()`/`a.o()`), so
`build_level`/`build_entity_table` have production callers (reachability). A **live**
`load_map` still reaches its `a.a`/`a.q` reset boundary before the read, and a live
`build_level` reaches its terrain boundary before `a.o`, so the full New-Game →
constructed-world path is not yet runtime-live end-to-end — it unblocks in increment
11 once those `c.*` resets/builders land. The entity build itself is exercised
DIRECTLY over the real `d` (its headline oracle), the path the plan sanctions.

### Increment 10 verification

- **Constructed-world oracle** (`tests/level_build.rs`, needs `_originals`): over
  the real `d`, `read_map_section` → `alloc_entity_spatial_grid` → `build_entity_table`
  for maps 0/1/71/143 constructs `a.d` (player + eight placement tables + three empty
  level tables, in build order), the creature count cross-checks
  `gothic_formats::dpack`’s leading placement byte, `f59a` is `[dim1][dim0]`, and the
  spatial-grid registration is walked: every col-3 link-bit (`0x2`) entity is reached
  by traversing every `f59a` tile linked list exactly once (no cycles, valid run
  indices). **Proven red**: a negative control perturbs the creature-count byte (the
  `a.d` length changes / frame shifts); and neutering the registration guard makes
  the walk find nothing (demonstrated). Fails loudly if `_originals` absent.
- **Unit tests** (`world.rs`, hermetic 4×4 world): `a.d` composes in build order and
  stamps cols 1/2/3; each entity registers as its tile’s `f59a` head; two entities in
  one cell thread a linked list (second is head, col-1 low → first); an out-of-bounds
  entity is composed but not linked (no `0x2`, `f59a` untouched); a `c.o` row (flag
  `0x10000`) is skipped by the registration. R3 proven red by a col-2 stamp
  perturbation.
- **`load_map` guard** (`world.rs`): the existing early-return / past-guard boundary
  controls still hold (the past-guard control now reaches the `load_map` reset
  boundary).

## Increment 11 (Phase 3)

**New-Game → world is RUNTIME-LIVE.** A live `b.run` (the New-Game load task) over a
real map now runs `set_state(3)` → `load_map` → the `a.a`/`a.q` resets → the live
pack read → `build_level` end-to-end, constructing the FULL world (tile grid, the
`c.V` vertical-run/occlusion pass, the `c.n/T/j` build tables, the master entity
table with every entity registered into BOTH the `f59a` spatial grid and — the deep
stamp this increment adds — the `c.S` occupancy/collision grid). Only the
`finish_build_level` tail (the ~15 deep-sim builders after `a.o`) remains a boundary.
Increment 10 wired the driver but stopped at the reset/terrain/occupancy boundaries;
this increment retires all three, so the constructed world is now proven from a LIVE
`b.run`, not just the direct entity build.

### c — the occupancy stamp (`world.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.b:([IZ)V` | `register_in_occupancy_grid` | ported | Past its faithful `S==null` guard: three flag-selected footprints into `c.S` — bit `0x10` sprite (2×2 anchor cell), bit `0x20` movable (def-bbox-scaled cell), bit `0x1000` blocker (projected bbox, stronger `0x8000`). The `0x10`/`0x20` writes skip fully-blocked cells (`col2 & 0xC000 == 0x8000`); the `0x1000` write does not. `z2`/the row's `0x8000` pick the flag value. R8: `wrapping_*` + `as i16 as i32` narrows. The `<= dim1*2` cell guard is a preserved off-by-one quirk (AIOOBE-equivalent, never reached on a real map). |
| `c.b:([I)I` | `occupancy_tile` | ported | The occupancy anchor tile, packed `lo\|hi<<16`; bit-`0x10` fixed `(-1024,-2048)` offset else the `entity_descriptor` bbox origin, `(iArr[4]+off)>>11` into grid units. shape `[iand,iand,i2s,iand,ishr,i2s,iadd,iadd,ishr,i2s,iand,ishr,i2s,ishl,iand,ior]`. Self-contained (only `entity_descriptor`). |

### a — `load_map` resets + live pack read (`world.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `a.a:()V` | `reset_world_nav_caches` | ported | All nine targets are unmodeled nav/collision caches → collapsed no-op (D28). |
| `a.q:()V` | `reset_level_tables` | ported | Clears every MODELED world-construction table field-by-field (the `c.F`/`c.W`/`a.i`/`a.e` sub-clears + the direct nulls: dims, tile_map, tile_render, the eight placement + three level tables, tallies, player map slot, `region_music_track=3`, `scripted_input_lock`). The unmodeled clears collapse (D28). |
| `c.G:()V` | `reset_sprite_caches` | ported (modeled part) | Evicts non-persistent `sprite_frames`/`sprite_regions` (keep bit `sprite_meta[i*11+9] & 2`); the `f178j`/`f183f`/`f184b` scratch collapses (D28). |
| `a.c:(III)V` (try body) | `load_map_read_and_build` | ported (RUNTIME-LIVE) | The `try { … } catch (Exception) { close }` body: open `"d"` from the resources map (D1), the oracle-verified `read_pack_header` + `read_map_section` → `tile_map`, `prefetch_dialogue_texts`, and `build_level`. Any `JavaError` (missing `"d"` NPE, EOF, map-not-found) is swallowed leaving the partial state (R10). |
| `c.o:()V` | `prefetch_dialogue_texts` | **ported (RUNTIME-LIVE, G-198)** | Scans every placement-script opcode with retail widths, collects the 2/49/50/53 packed text ids, stable-sorts by low-16 index, then ordinary-reads and caches only their raw slices from dialogue `.lng` tables 1–3. The 969 Java nodes are exhaustively paired with the Rust method and its two helpers; malformed-unreferenced-string regression included. |

### a/c — `build_level` terrain builders (`world.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.V:()V` | `build_vertical_runs` | ported | The 3-pass tile vertical-run/occlusion builder over `a.b` (`tile_map`): clear run bits, accumulate the upward run of matching floor tiles into bits 12–14/28–30 (window 7), cap untagged cells. Pure `a.b` bit-manipulation — shape all `iand/ior/ishl/ishr/isub`; the Java `\| 0` identity dropped. |
| `c.K:()V` | `alloc_camera_tile_buffer` | ported (collapsed, D28) | The camera tile-cache Image + dims (`X`/`f134s`/`f132a`/`f133a`/`H`/`af`/`f135a`) are unmodeled render state (gothic-me has no mutable `Image.createImage(w,h)`); no-op, no effect on the constructed world. |
| `c.n:()V` | `build_table_j` | ported | Allocate `table_j` = `new int[1 + npc.len][15]`, all -1 except col 3 = `0x10000` (skip flag). shape `[iadd,iinc,iinc]`. |
| `c.T:()V` | `build_table_o` | ported | Allocate `table_o` = `new int[8][13]`, all -1, col 3 = 0; `f127b`/`f250w` unmodeled (D28). shape `[iinc,iinc]`. |
| `c.j:()V` | `build_table_v` | ported | (Re)init `table_v` = `new int[10][11]` on first build, re-seed cols 6/0/4/5 = -1, col 3 = 0; `f245m` unmodeled (D28). shape `[iinc]`. |

### a/c — surviving boundaries after increment 11

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.m71f`/`c.m75e`/`a.l`/… | `finish_build_level` | boundary | `build_level`'s tail after `a.o` — ~15 deep-sim builders + the region track. The ONE boundary a live world build now reaches (after the world is fully constructed). (Ported as the modeled scalar tail + D29 collapses in increment 12; the terrain staging `c.a:(IIIIZ)V` ported in increment 40-B.) |
| `c.m133e` | `load_map_enter_loading_state` | boundary | `load_map`'s `w[11] != map` enter-loading state transition (a `c` state-machine step orthogonal to world construction). |
| `c.a:(IIIIIZ)Z` | `load_map_enqueue` | boundary | The two post-build trigger-fire scans (`c.a(2,…)`/`c.a(18,…)`); reach `f201k`/`c.m101g` (sim). Downstream of `finish_build_level`, so unreached on the live path. |
| `a.b:([I)V` (m34b) | `unlink_entity` | boundary | Unlink-from-`f59a` on re-registration (movement/AI); never in the fresh build. |
| `a.a:(III)Z` / `a.a:(I)Z` | `try_load_map` / `map_exists` | boundary | The procedural generator + the map preloader. Their own later increments. |

### New named members (R4)

New `c` methods promoted to `symbols.toml`: `occupancy_tile` (`c.b:([I)I`),
`build_vertical_runs` (`c.V`), `alloc_camera_tile_buffer` (`c.K`), `build_table_j`
(`c.n`, distinct from the field `c.n`), `build_table_o` (`c.T`), `build_table_v`
(`c.j`, distinct from the field `c.j`). No new owner FIELDS — the resets/builders
write the existing homes (`table_j/o/v`, `tile_render`, `tile_map`, `sprite_frames`/
`sprite_regions`, the placement tables, `region_music_track`, `scripted_input_lock`).
`validate_symbols --check` = **400** named members (+6). No numeric-shape change (the
JSON is bytecode-derived; all new methods' shapes already resolve).

### Increment 11 verification

- **Live constructed-world headline** (`tests/level_build.rs`, needs `_originals`):
  `live_b_run_constructs_the_world_over_the_real_pack` drives the actual New-Game load
  task (`configure_map_load` + `b.run`) over the real `"d"` for map 71. `b.run` runs
  `set_state(3)` → `load_map` → resets → live pack read → `build_level`, fully
  constructing the world, then reaches the `finish_build_level` tail boundary
  (caught). Asserts valid dims + tile grid, `table_o/v/j` allocated, creature count
  == `dpack`'s leading placement byte, the `f59a` grid walked (every link-bit entity
  reached once, no cycles), AND the `c.S` occupancy grid stamped (the per-cell `+2`
  slots carry `0xC000` bits). **R3 proven red** by neutering
  `register_in_occupancy_grid` (the `+2` occupancy assertion fails); the `+0`-slot
  check would be vacuous (`0xFFFF` from the `c.S` alloc) and was avoided.
- **Occupancy stamp** (`world.rs`, hermetic): the `S==null` early-return; the movable
  bbox 2×2 footprint with a pre-blocked cell preserved; the blocker's stronger
  `0x8000`. R3: both stamping tests proven red by an XOR perturbation of the flag.
- **Resets** (`world.rs`, hermetic): `reset_level_tables` clears all 20+ modeled
  fields (R3 proven red by neutering one clear); `reset_sprite_caches` keeps
  persistent, evicts the rest (keep-bit control); `load_map` past the guard runs the
  resets then swallows a missing pack, returning cleanly.
- **Terrain builders** (`world.rs`, hermetic): `build_vertical_runs` caps an
  all-floor grid (R3 proven red by a pass-3 mask perturbation); the three table
  builders' allocation/seeding; `build_level` over a small world constructs
  tiles+tables+entities+`f59a` and reaches the tail boundary (`catch_unwind` proves
  it is the last step).

## Increment 12 (Phase 3)

**The load COMPLETES and the player WALKS.** Two fronts land: (1) the New-Game load
task now runs to `set_state(6)` — `build_level`'s tail (`finish_build_level`) is
retired so a live `b.run` reaches the music tail + `set_state(6)` instead of
stopping at a boundary; and (2) the **gameplay tick** — `c.Y`'s world case-6 arm maps
the per-tick action edges to the movement-intent flags, and the player-movement sim
`c.Z` consumes them to walk the player on the tile grid, respecting the tile-map
walkability. The ~6k-line AI switch (`update_npcs`), the script/dialogue interpreter,
and combat are recorded boundaries (increment 13).

### c — the input→movement path (`input.rs`, `world.rs`, `canvas.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.Y:()V` case 6 | `process_input_actions` world arm | ported (movement mapping) + boundaries | The `!a(65)` no-fire arm folds the directional/diagonal/walk action edges into the write-only movement-intent flags. The `a(45)` menu-open, `f253Q` teleport, and `a(65)` use/interact (`f148b` switch) arms are precise boundaries (D26). shape `[]`. |
| `c.Z:()V` | `player_move_tick` | ported (movement slice) + boundaries | Consumes the intent flags, steps `player_state` via `move_entity`. Pre-move branches (level-clear, HP regen, level-up, world-object interaction) keep their guards with deep bodies as boundaries; the deep tail after the move (`m72a` combat, `m95f` animation, camera) and the post-tile-cross trigger scan (`c.a(IIIIIZ)Z`) are boundaries. shape has `isub/iadd/ishr/imul` (the step + speed math). |
| `c.ag:()V` | `update_by_state` | ported | Run-loop state update: cases 3/5/default no-op, 1/2/4 boundaries, **case 6 → `world_step`**. shape `[]`. |
| `c.run:()V` (one tick) | `main_loop_tick` | ported | The frame body: `process_input_actions` (Y) then `update_by_state` (ag); the deferred-sound flush + repaint + 110ms pacing is a host boundary (the `d.run` split pattern). Connects the intent producer to the movement consumer. |

`world_step` (c.ag case 6) statically calls `player_move_tick` after the `L()`/`w()`
(update_npcs) boundaries, giving the movement consumer a production caller
(reachable-caller); the full case-6 frame is wired but not yet runtime-live (the
headline drives the movement tick directly, as inc-10/11 drove the build).

### a — the collision move chain (`world.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `a.a:([III)I` | `move_entity` (pending symbols.toml, D30) | ported | The move driver: `unlink_entity`, single-axis entity sweep + wall-slide (`edge_slide`) or diagonal split, per-axis `axis_move`, then `link_entity` + packed-tile update. -2 clear / -1 blocked / entity index. shape all `iand/ior/ishl/ishr/i2s` + `wrapping_abs`. |
| `a.a:([IIII)I` | `axis_move` | ported | Per-axis tile move: set the coord, check `tile_walkable` over the new box's tiles + a blocking-entity scan; restore + -1 on a wall. `scratch_h` reads the STALE `scratch_f62p` (a preserved cross-call quirk, R4). |
| `a.a:([II)I` | `scan_entities` | ported | `f59a` scan (±6-tile margin), threading matching+overlapping entities onto a temp list (col-1 high half). |
| `a.a:([IZZ)I` | `edge_slide` | ported | The wall-slide probe over a box's leading edge; pure `tile_walkable` reads. |
| `a.a:([I[I)Z` | `bbox_intersect` (m33a) | ported | Inclusive AABB overlap. |
| `a.d:([I[I)V` | `entity_bbox` | ported | Fixed-point bbox: `entity_point` centre + flag-selected half-extents (`0x10` fixed / `0x20` npc_defs / `0x1000` def_w). Value-returning; assigned into the World scratch at the call site. |
| `a.b:([I[I)V` | `bbox_center` | ported | Centre of `entity_bbox`. |
| `a.b:([I)V` (m34b) | `unlink_entity` | ported | Retires its inc-10/11 boundary: splice out of the `f59a` tile list, clear `0x2`, re-stamp occupancy. |
| `c.f:(II)Z` | `tile_walkable` | ported | The tile-map (`a.b`) walkability read: bit `0x8000` set AND low byte `!= 0xFF`. The occupancy the movement respects. |
| `c.g:(I)I` (m58g) | `msqrt` | ported | Integer sqrt via `magnitude_lut`; diagonal-move speed (unreached on single-direction moves). |
| `c.f:(I)I` | `level_xp_threshold` | ported | `i>=30 ? -1 : i*i*60`. |
| `c.p:([I)I` | `p_field` | ported | World-object state id (col 6) for a `0x4` flagged entity in `0..=17`, else -1. |

### a — `finish_build_level` (the `build_level` tail, `world.rs`)

`a.c:(II)` after `a.o()` — ported as the modeled scalar tail (the progress steps to
100, the level-origin→region-music/camera zone, `pending_teleport=-1`, `paused=false`)
with the ~13 deep builders collapsed to documented no-ops (D29). Also collapses
`load_map_enqueue` (the two post-build map-entry trigger scans `c.a(2/18,…)`). With
these, `build_level`/`load_map` RETURN, so a live `b.run` completes the load task.

### New owner fields (R4)

`GameCanvas` gained the six directional/walk **movement-intent flags**
`move_intent_up/down/left/right` (`c.d/u/l/b:Z`, jadx `f154d/f155u/f152l/f153b`),
`move_intent_walk` (`c.f:Z`, `f156f`), `move_intent_action` (`c.c:Z`, `f157c`) — all
**promoted to `symbols.toml`** (the four directions high confidence, walk medium,
action low; the consumer proves each). Also the player-sim state `sim_frozen`
(`c.s:Z`, `f246s`), `walk_anim_counter` (`c.aA:I`), `interact_substate` (`c.f148b:I`)
and `sim_scratch_v` (`c.V:I`) — **both removed in increment 39-B as unsynchronized
mirrors of the `pick_object_kind` (`c.b:I`) / `pick_object_style` (`c.V:I`) probe owners
(jadx: `f148b` is renamed-from `b:I`)** —, `melee_lock_target` (`c.C:I`), `has_combat_target`
(`c.f158g:Z`), `melee_in_progress` (`c.f159i:Z`), `auto_target_suppressed`
(`c.f160m:Z`), `attack_cooldown` (`c.f161d:I`), `pending_teleport` (`c.f253Q:I`) —
behavioral homes (low; not `symbols.toml`), the -1 sentinels initialized in
`class_init_c`. `World` gained the eight class-`a` collision scratch buffers
`scratch_s/x/o/h/f60a/f61b/f62p/f63d` (`a.s/x/o/h/f60a/f61b/f62p/f63d:[I`) — persistent
owners (R4: `f62p` is read stale across calls), fixed-size arrays. New named methods
promoted to `symbols.toml`: `axis_move`, `scan_entities`, `edge_slide`,
`bbox_intersect`, `entity_bbox`, `bbox_center` (`a`); `player_move_tick`,
`tile_walkable`, `level_xp_threshold`, `p_field`, `msqrt` (`c`). `unlink_entity`
(`a.b:([I)V`) was already named. `validate_symbols --check` = **417** named members
(+17).

### Increment 12 verification

- **Live player-walk headline** (`tests/level_build.rs`, needs `_originals`):
  `live_player_walks_on_the_real_world` builds the real map 71 via `b.run` (the load
  now completes), then over the REAL tile map feeds a RIGHT key through the inc-7
  input path (`key_pressed` → edge machine → `process_input_actions`, which sets the
  intent in `Y`'s case-6 arm) and runs the movement tick (`player_move_tick`): the
  player advances one step onto the walkable neighbour; with that neighbour walled,
  the same key leaves it put. Fails loudly without `_originals`.
- **Live load-complete** (`tests/level_build.rs`): `live_b_run_constructs_the_world_and_completes_the_load`
  asserts `game_state == 6` and `progress == 100` after a live `b.run` over map 71
  (was: reached the `finish_build_level` boundary).
- **Movement collision** (`world.rs`, hermetic 8×8 world): RIGHT/DOWN intents advance
  the player one step over walkable tiles (staying in-tile, no trigger); a walled
  column blocks the move with no wall-slide. **R3 proven red** by an always-walkable
  `tile_walkable` perturbation (the blocked test then moves). The full input path
  (`key_pressed` → `Y` → `Z`) walks the player.
- **Y case-6 mapping** (`input.rs`, hermetic): DOWN/UP keys set the matching intent
  and no other after the two-tick edge latency; a no-key control leaves intent clear.
  R3 proven red by an `a(20)` action-id perturbation.
- **`finish_build_level`** (`world.rs`): `build_level_constructs_world_and_completes`
  asserts progress 100 + the region-music zone from the level origin (was: the tail
  boundary).

## Increment 13 (Phase 3)

**The AI/NPC sim BEGINS — the `update_npcs` dispatch skeleton + one behavior slice.**
`update_npcs` (`c.w:()V`, the single largest `c` method, ~6000 lines / bytecode lines
5035–11312) runs every in-world frame — `update_by_state` case 6 (`world_step`) calls
it *before* `player_move_tick`, which is why the in-world frame was wired-but-not-live.
This increment ports its **iteration + guard skeleton** and ONE self-contained
behavior slice (the per-entity AI timer advance), recording the deep behavior tree as
a counted boundary and the dead-despawn path as a should-panic boundary. New module
`npc.rs`; retires `world_step`'s `w()` (`update_npcs`) boundary in `canvas.rs`.

### `c.w` top-level structure map (mapped from bytecode + jadx, NOT ported whole)

`update_npcs` is **not a `switch`** (the AI dispatch is a nested flag-gated if/else
tree, no `switch` opcode in 5035–11312). It is a per-entity loop over the runtime
creature table `npc_entities` (`c.q`, the jagged `[[I` filled by
`read_placement_creatures`) — NOT `a.d`/`f59a`, and NOT the player (`c.w:[I`
`player_state`, moved by `player_move_tick`). Each iteration:

```text
for i6 in 0..q.length {
    iArr  = q[i6];                             // the 32-col entity row
    iArr2 = f112a[iArr[11]];                   // f112a = c.a = npc_defs; col 11 = def id
    i7    = q[i6][13];                          // col 13 = per-entity flag bits
    if (q[i6][3] & 0x10000) == 0 && !c(i6) {    // active (not hidden) AND not dead-despawning
        zJ = j(i6);                             // pure def-type test (col27 in {6..9})
        z6..z14 = <flag / HP-ratio predicates>  // col13, npc_defs[13], HP <50%/<20% → flee, …
        // -- per-entity AI timer advance (THIS INCREMENT'S PORTED SLICE) --
        if q[i6][21] >= 0 { q[i6][21]-- }                     // col 21: countdown to -1
        s4 = hi16(q[26]); i8 = lo16(q[26]);                   // col 26: packed anim timer
        if s4 >= 0 && z8 { i9=s4-1; if i9<0 {i9=20; i8++} q[26]=pack(lo=i8,hi=i9) }
        // -- flag-gated per-entity behavior tree (BOUNDARY) --
        if (z6) { combat / target-acquire (a(i6,a.d[link]) / range via msqrt) / attack (m(i6)) }
        else    { patrol / move-toward-target (reuses move_entity/tile_walkable) / flee } // ~6k lines
    }
}
```

The entity-state field homes (R4): the per-entity **state lives in `npc_entities`
columns**, not a separate state field — col 3 (bit `0x10000` = hidden/culled spawn,
the skip flag), col 11 (def id → `npc_defs` row), col 12 (packed `cur|max` HP, the
alive test), col 13 (per-entity behavior flags), col 20 (AI link, the `z8` gate), col
21 (a cooldown countdown), col 26 (the packed animation timer). No new field homes
were needed — the skeleton reads/writes existing `npc_entities` columns.

### c — `update_npcs` skeleton + timer slice (`npc.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.w:()V` | `update_npcs` | ported (skeleton + one slice) + boundary | Per-entity loop over `npc_entities`; hidden-skip guard (`col3 & 0x10000`) + alive guard (`!handle_entity_death`); the ported timer slice; then the deferred behavior tree. Returns per-tick `UpdateNpcsStats {active, deferred}` — a faithful `void`→stats decomposition (the `d.run` split pattern) for the test. Slice shape `[isub, iand, ishr, i2s, iand, i2s, iinc, iinc, i2s, iand, i2s, ishl, iand, ior]` (a prefix of `c.w`'s full bytecode shape after the deferred z-predicate block). All `int`; no widening past `i32`. |
| `c.c:(I)Z` | `handle_entity_death` | ported (alive fast-path) + boundary | The `!c(i6)` guard. **Alive fast-path ported:** `(short)(col12 & 0xFFFF) > 0 ⇒ return false` (no side effects). shape prefix `[iand, i2s]`. **Dead path a should-panic boundary** (below). NEW name (distinct from `creature_init` `c.c:(I)I`). |

**The ported behavior arm — the per-entity AI timer advance.** Two independent timers
on the entity's own row, run every frame for every alive entity before the behavior
tree: **col 21** a plain countdown `if (col21 >= 0) col21--` (floors at -1 — a spent
cooldown; a fresh spawn keeps col 21 = -1 from `read_placement_creatures`, so it does
not advance until the behavior tree arms it); **col 26** a packed `(hi16 = countdown,
lo16 = wrap counter)` animation timer gated by `z8 = (short)(col20 & 0xFFFF) >= 0` (a
valid col-20 AI link — 0 by default ⇒ z8 true). Each tick the high half counts down;
on underflow it wraps to 20 and bumps the low half. A fresh entity (col 20 = 0, col 26
= 0) advances `0 → 0x0014_0001` (hi=20, lo=1) on frame 1, then `0x0013_0001`, … The
repack reuses the recurring `pack_lo_hi` shape (`i2s, iand, i2s, ishl, iand, ior`).

### c — `update_npcs` recorded boundaries this increment (increment 14)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.w` per-entity behavior tree | `dispatch_entity_behavior` (the `if(z6){…}else{…}` tail) | skip-with-count | The whole flag-gated aggro / target-acquisition (`a(i6, a.d[link])`, combat-position `b(.)`, range via `msqrt`) / line-of-sight / flee / patrol / **straight-line move-toward-target** (reuses the ported `move_entity`/`tile_walkable`) / melee attack (`m(i6)`) / dialogue+trigger / spawn dispatch. Every alive entity reaches it and is **counted** (`UpdateNpcsStats::deferred`), never silently dropped, so the loop completes over a real map. Increment 14 slices it — the move-toward-target arm first (fewest unported deps). |
| `c.c:(I)Z` dead path | `handle_entity_death` despawn | should-panic | HP ≤ 0: the ONE-TIME despawn — death anim (`m95f`), sound stop, occupancy re-stamp (`b(.,true)`), `enemies_killed_mask` (`f125s`) bit, loot spawn (`m82a`), death sound (`HG.m`), **`active_enemy_count` (`c.f129e`) decrement** with its zero-count music/event, and trigger event 4. This is where `active_enemy_count` is driven — DEFERRED, so the skeleton does not drive it (the `b.run` music tail already reads it). Unreached on a fresh new-game (every spawn is alive); a hermetic dead-entity control proves it precise. |

**Entity-state field resolutions (R4).** Confirmed against the descriptors + the parser
(`read_placement_creatures`): the per-entity AI state is carried in `npc_entities`
columns (no separate state field). `handle_entity_death`'s HP read pins col 12 = packed
`cur|max` (low short = current HP). The timer slice pins col 21 = a cooldown countdown
and col 26 = a packed `(countdown, wrap)` animation timer, and col 20's low short = the
`z8` AI-link gate. `active_enemy_count` (`c.e:I`, jadx `f129e`) is driven ONLY by
`handle_entity_death`'s (deferred) despawn — the skeleton itself does not touch it.

### Deviations this increment

- **D31 — the eager def-row load + z-predicate block are deferred.** Java computes
  `iArr2 = f112a[iArr[11]]` and the `z6..z14`/`zJ` predicate block at the top of every
  iteration, but they are consumed ONLY by the deferred behavior tree (except `z8`,
  which the ported timer slice needs and does compute). The skeleton therefore does
  not index `npc_defs` at all — an R10-favorable change (a corrupt col-11 def id can no
  longer AIOOBE the tick; on a valid map the observable result is identical). The full
  predicate block moves into `dispatch_entity_behavior` when it is ported.
- **D32 — `handle_entity_death`'s despawn is a should-panic boundary.** The alive
  fast-path is faithful; the dead path (which mutates `npc_entities`/`a.d`/`f125s`,
  drives `active_enemy_count`, and spawns loot/triggers) panics rather than half-run.
  Unreached on the live fresh-spawn path (all HP > 0), so the loop over a real map
  runs the alive path for every entity.

### Increment 13 verification

- **Live NPC-behavior headline** (`tests/level_build.rs`, needs `_originals`):
  `live_npc_timers_advance_on_the_real_world` scans the real `d` for the first
  creature-bearing map, builds its world (`read_pack_header`→`read_map_section`→
  `build_entity_table`, the inc-10 direct-build path), asserts every non-hidden spawn
  is alive, then runs `update_npcs`: every alive NPC's col-26 animation timer advances
  `0 → 0x0014_0001` (and `→ 0x0013_0001` on the second tick), `stats.deferred ==
  stats.active` (every alive NPC reached the counted behavior boundary). **R3 proven
  red** by neutering the col-26 arm (`if false && …`), which breaks both this and the
  hermetic test; an identically-built world with NO tick leaves the timer at 0 (the
  caused-by control). Fails loudly without `_originals`.
- **Hermetic unit tests** (`npc.rs`, 6): one tick advances col-26 (and counts col-21
  down), the second ticks it down; a spent col-21 (-1) does not advance; the **z8 gate**
  (col-20 low short < 0) suppresses the col-26 timer (R3 control — an always-advance
  perturbation fails it); a **hidden** entity (`col3 & 0x10000`) is skipped whole;
  every alive entity reaches the deferred boundary (skip-with-count, none dropped); a
  **dead** entity (HP 0) reaches the `handle_entity_death` despawn boundary
  (`#[should_panic]` — proof the alive/dead split is real and the despawn is a precise,
  reachable boundary).

## Increment 14 (Phase 3)

**The AI/NPC sim CONTINUES — the predicate block (D31 restored) + the move-toward-target
arm.** Increment 13 ported `update_npcs` (`c.w`)'s per-entity iteration + guard skeleton
and the AI-timer slice, leaving the eager def load + `z6..z14`/`zJ` predicate block
deferred (D31) and the ~6k-line behavior tree a counted boundary. This increment
restores the predicate block faithfully and ports the first behavior arm — the
straight-line move-toward-target (`c.m77e`) — so NPCs actually MOVE on the real tile
grid. The remaining arm SELECTION stays a boundary (R10): it reaches unported LOS/attack
(`a(i6,·)`, `m78a`, `m(i6)`) and a garbled decompiled `z5` loop.

### The predicate block (D31 restored) — `npc.rs`

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.w` lines 5061–5070 | `entity_predicates` → `EntityPredicates` | ported | The eager `iArr2 = f112a[iArr[11]]` def load + `zJ`/`z6`/`z7`/`z8`/`z9`/`z10`/`z11`/`z12`/`z14` (flag bits on col13 + `npc_defs[col11][13]`; the HP-ratio predicates `< 50%`/`< 20%`). `z13` omitted — a working flag the deferred arms set, not an input. HP-ratio: `int *100` (wrap) `/` positive maxHP via `java_div`, guarded by `maxHP > 0` (short-circuit ⇒ no div-by-zero). A faithful decomposition returned for the routed arm + the tests. |
| `c.j:(I)Z` | `entity_def_type_is_hostile` | ported | `npc_defs[q[i2][11]][27] ∈ {6,7,8,9}`; the counted-enemy test `handle_entity_death` runs `!j` on before the `active_enemy_count` (`c.f129e`) decrement. Faithful order: the def col-27 read precedes the col-11 sign guard (a negative col 11 AIOOBEs the def load, as in Java). NEW name. |

### The move-toward-target arm — `world.rs` (the collision chain, `c.m77e`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.m77e:(I)V` | `move_toward_target` | ported (near/direct move) + boundary | The `col13 & 64 == 0` no-patrol path: the col-22 waypoint → fixed-point centre (`(short<<11)+2048`, double-resolution tile), the [`los_clear`] path-clearance gate, the speed `entity_descriptor(row)[9]`, the [`dist_sq`] near/far split, and — target within one step — the direct `move_entity(er, i10, i11, 0)` through the collision chain, then the `col 22` clear. `i12*i12` is an `int` product (wrap) widened for the `long` compare. |
| `a.a:(IIIII[IZ)I` | `los_clear` | ported | The path-clearance raycast: four axis sweeps to the first unwalkable tile (`tile_walkable`, setting the wall flag) + the swept-box entity scan (`scan_entities` + `segment_clip`, skipping wall-entities `0x8000` / passable object-defs). Returns -2 clear, -1 tile-walled, else the blocking index. R8: the interpolation widens to `i64` before the multiply. |
| `a.a:(IIII[I[I)Z` | `segment_clip` | ported | Segment-vs-AABB near-edge clip, writing the entry point. Pure geometry; R8 `i64` interpolation. |
| `c.a:([I[I)J` | `dist_sq` | ported | Squared distance of two fixed-point points (cols 0/1); `int` subtractions widened to `long` for the non-overflowing square-sum. |

**Routing.** `dispatch_entity_behavior` computes the predicate block, then routes the
move arm under its **fully-visible immediate guard** `p.z9 && (col13 & 0x4000)` — the
committed-move flag that skips `c.m77e`'s deferred target re-evaluation (the `c.w`
`if (z9) { if ((col13 & 16384) == 0) { …re-eval… } m77e(i6); }` shape). Every other arm
is the counted boundary.

### Recorded boundaries this increment (increment 15)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.w` arm SELECTION | the aggro / target-acquire / LOS / flee / attack tree | skip-with-count | Sets the committed-move state (`col22`, `col13 & 0x4000`) `move_toward_target` consumes. Its guards reach unported LOS `a(i6,a.d[link])`, attack `m78a`/`m(i6)`, and a **garbled decompiled `z5` loop** (uninitialized `i5`, empty `while`) — not fully visible, so deferred whole (R10). Counted, never dropped. |
| `c.m77e` patrol branch | `col13 & 64` path | boundary | Reads `f123b[i2][col24]` patrol-waypoint arrays (unmodeled). |
| `c.m77e` far step | normalize + trigger + facing + anim | boundary | The clamped `a(f171y,i12,f172q)` step, the tile-cross trigger scan `c.a(IIIIZZ)`, facing `c.m87b`, walk anim `c.m95f`. |
| `c.m80g` | pathfinding divert | boundary | Taken when `los_clear != -2` (a clipped line to target). |
| `c.m77e` reached target | trigger 14 | boundary | `c.a(14,…)` when `col13 & 0x10000`. |

### Deviations this increment

- **D31 RESOLVED (increment 14).** The eager def load + `z6..z14`/`zJ` predicate block
  are restored in the live loop (`entity_predicates`, called by `dispatch_entity_behavior`),
  faithful to `c.w` — a corrupt col-11 def id AIOOBEs the tick exactly as Java does.
- **D33 — the move arm is wired under its immediate guard, ahead of the aggro arm that
  arms it.** `dispatch_entity_behavior` routes `z9 && (col13 & 0x4000) ⇒ move_toward_target`
  — the exact, visible guard on `c.m77e`'s call sites. The garbled/unported PREFIX guards
  (the `8252`/`z5`/`z13`/LOS aggro-selection chain) that would SET `col13 & 0x4000` remain
  deferred, so on a fresh real map NO ported code sets that flag and NO entity routes to the
  move (identical observable result — fresh NPCs do not move until aggro fires). The move
  path is proven by seeding the committed-move state directly.

### Increment 14 verification

- **Live NPC-move headline** (`tests/level_build.rs`, needs `_originals`):
  `live_npc_moves_toward_its_target_on_the_real_world` builds real map 71 (full `b.run`),
  places a lone movable NPC with a committed move target one tile east over the real tile
  map, runs `update_npcs` — the dispatch routes `move_toward_target`, which steps the NPC
  east onto the real walkable neighbour through the collision chain
  (`los_clear → move_entity → tile_walkable`). With that neighbour walled, the SAME setup
  leaves the NPC put (it diverts to the `c.m80g` boundary). **R3 proven red** by neutering
  the move (skipping `move_entity`); the caused-by control is the identical no-tick build.
- **Hermetic unit tests** (`npc.rs`, +5): the predicate block's flag / def-type reads and
  the `z11`/`z12` HP-ratio thresholds (a strict-`<` control at exactly 50%); the move arm
  steps a synthetic NPC one tile toward its target and clears its waypoint; a walled direct
  line reaches the `c.m80g` boundary (caught, no move); and — R3 control — clearing
  `col13 & 0x4000` routes the entity to the counted boundary instead of the move (no move).

## Increment 15 (Phase 3)

**The AI/NPC sim ACQUIRES + PURSUES — the target-acquisition arm (D33 CLOSED).** Increment
14 wired `move_toward_target` under a narrowed guard (`z9 && col13 & 0x4000`) with nothing
setting the committed-move state, so fresh NPCs never pursued (the old D33). This increment
ports the aggro/target-**selection** arm and corrects the move gate, so an idle creature
acquires the player and steps toward it on the real tile grid. The `c.w` control flow here
is taken from the **CFR bytecode decompiler** (`cfr/c.java` 4784–5044): jadx renders this
tail garbled — duplicated `iArr1111…` copies of the factored tail and the flagged empty
`z5` loop (jadx `c.w:5110`) — so per R10/R8 the shape was read from the bytecode-based CFR
output, not transliterated from the garbled jadx. (The `z5` loop CFR resolves cleanly as
the def-flag-`0x200` flee/drop-item loop — a deferred boundary, not on the pursue path.)

### Ported this increment — `npc.rs` + `world.rs`

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.b:(IZ)V` | `acquire_target` (`npc.rs`) | ported + boundary | The `b(i6, z10)` target scan the `!bl5` arm runs. Aggro range `def[11] * 4096` (int product, widened to `long` for the squared compare via `dist_sq`); the player scan (a non-hostile `!j` creature targets `c.w` when in range + alive) and the allied/hostile creature sweeps (gated by `can_target`); stores `entity_combat_tile` in `col 22` + the id in `col 20` low half. The weapon-range `k(i[col14])` read on a link change is a boundary (col14 ≥ 0). |
| `c.a:(I[I)Z` | `can_target` (`world.rs`) | ported | `a(i6, a.d[link])`: player (`col3 & 16`) engageable when the aggressor lacks the combat flag and the player is alive; creature (`col3 & 32`, not passive/culled) when either side lacks the combat flag. Reads `npc_entities`/`player_state` only. |
| `c.b:([I)I` | `entity_combat_tile` (`world.rs`) | ported | The double-resolution (`>> 11`) tile waypoint: player uses a fixed sprite anchor (`-1024,-2048`), others `entity_descriptor(row)[2]`. `row[4]+off` is an int add (wrap) before `>> 11`. Distinct from `combat_position` (`a.b`, `>> 12`). |
| `c.w` move arm | `dispatch_entity_behavior` rewire (`npc.rs`) | ported | The real gate `z9 && (col13 & 0x200) == 0` fires `move_toward_target`; the `!bl5` arm calls `acquire_target` under `(def[13] & 8) == 0 && (col13 & 0x20000) == 0`; `z7` (`col13 & 8`) short-circuits the iteration. |

### Recorded boundaries this increment (increment 16)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.w` `if (bl5)` tree | the `z8` target/combat arm | skip-with-count | Reaches combat (`c.m(i6)`, `c.a:(IIZ)I` = `m78a`), facing (`c.f`), the reachability probe `a.a([I[II)Z`, and `c.b(i6)` = `m81b`; it also SETS `col13 & 0x4000` + refines `col22`. Combat-saturated ⇒ deferred whole (R10). Skipped, so the committed-move flag is not set by ported code — the move fires on `z9` regardless (D34). |
| `c.w` inner re-eval | `(col13 & 0x4000)==0 && y % q.len == i6` waypoint refresh | skip-with-count | `c.b(i6)` = `m81b` over the unmodeled `f123b`/occupancy `S`, and `a.d` distance tracking. A committed pursuer steps toward its acquired `col22` instead (D34). |
| `c.w` idle-wander | `!bl6 && col20 low == -1` random walk | skip-with-count | `a(I,I,I,I,Z,Z)` picks a nearby walkable tile. |
| `c.w` trailing anim | `c.a(q[i6], true)` = `a([IZ)Z` | skip-with-count | The per-frame animation advance every alive entity ends on. |
| `c.b:(IZ)` weapon range | `q[29] = k(i[col14])` | boundary | The `c.i`/`f113e` weapon-def tables are unmodeled; reached only for an armed creature on a link change (col14 ≥ 0). |
| `c.m77e` far/patrol/`m80g` | (inc-14 boundaries, now live-reachable) | boundary | With the move gate corrected, a waypointed/patrol NPC reaches these on the real map — the next increment must port them for the whole-map loop. |

### Deviations this increment

- **D33 — RESOLVED (increment 15).** `acquire_target` (`c.b(IZ)`) sets the `col22`
  waypoint + `col20` AI link, and the corrected move gate `z9 && (col13 & 0x200) == 0`
  fires `move_toward_target` — so an idle creature acquires the player and pursues it. The
  headline tests (hermetic `aggro_acquires_then_pursues_the_player`; live
  `live_npc_aggroes_and_pursues_the_player_on_the_real_world`) drive acquire-then-step on
  synthetic and real map-71 grids, blocked where walled. Supersedes increment 14's narrowed
  `z9 && col13 & 0x4000` routing (the old D33), which never fired on a fresh map.
- **D34 — the committed-move flag `col13 & 0x4000` is set only in the deferred `bl5` tree.**
  The move gate is `z9`, not `0x4000`; the `0x4000` set (and the `col22` refinement) live in
  the combat-saturated `z8` target tree, a skip-with-count boundary (R10 — it reaches
  `c.m`/`c.a(IIZ)`/`c.f`). A pursuer therefore steps toward its `acquire_target` waypoint
  without the (deferred) per-frame refinement; on the tested paths (out of attack range) the
  observable result is pursuit. Closed when the `z8` tree is ported (with combat).
- **D29 dependency (whole-map loop).** The corrected move gate exposes that the un-ported
  `c.e:()V` spawn-init (D29, a collapsed-build boundary) leaves `col22 = 0` /`col20 = 0`
  (should be `-1`) on real NPCs, spuriously satisfying `z9` and routing them into the
  still-boundary `c.m77e` far/patrol/`m80g` cases. The live aggro headline and the hermetic
  tests set the proper init state explicitly; the inc-13 whole-map timer headline now idles
  each NPC (`col22 = -1`, clear patrol, suppress acquire) to stay a focused timer-slice
  probe. Porting `c.e` + the `c.m77e` movement cases is the next increment's whole-map
  prerequisite.

### Increment 15 verification

- **Live aggro headline** (`tests/level_build.rs`, needs `_originals`):
  `live_npc_aggroes_and_pursues_the_player_on_the_real_world` builds real map 71, stands an
  idle unlinked creature one tile west of the player, and runs `update_npcs`: tick 1
  ACQUIRES (`col20` low = the player id, `col22` set; no move — `z9` false at entry), tick 2
  PURSUES one tile east onto the real walkable neighbour through the collision chain; with
  that neighbour walled the pursue tick diverts to the `c.m80g` boundary (caught, no move).
  **R3 proven red** by neutering the acquire player-scan; caused-by the identical no-tick build.
- **Hermetic unit tests** (`npc.rs`, +4): `acquire_target_selects_the_player` (+ a range-0
  no-acquire control); the D33 headline `aggro_acquires_then_pursues_the_player`;
  `pursuit_is_blocked_by_a_wall`. The move-gate correction retired the `0x4000` not-routed
  test in favour of `move_arm_not_routed_without_a_waypoint` (z9-false) and
  `stun_flag_suppresses_the_move_arm` (`0x200`). **R3 proven red** by neutering the acquire
  player-scan (both aggro tests fail).

## Increment 16 (Phase 3)

**NPC pursuit COMPLETED over real maps (before combat) — `c.e` spawn-init (D29 resolved),
the `c.m77e` far normalize-step, and the full `c.m80g` A\* divert.** Increment 15 closed D33
(aggro + pursue) but left the pursuit incomplete: the far normalize-step and the pathfinding
divert were boundaries, and the un-ported spawn-init left real NPCs `col22 = 0` instead of
`-1`. This increment ports all three, so a spawned NPC initializes idle, aggroes, pursues
over multiple tiles, and diverts around a blocked path — all on the real tile/occupancy grid.

### `c.e` NPC spawn-init — `npc.rs` (D29 resolved for the init columns)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.e:()V` (jadx `m75e`) | `init_entities_after_load` | ported (init) + collapsed tail | The per-creature spawn-init `finish_build_level` runs (wired into `build_npc_states`, replacing the D29 no-op). The idle columns (`col20/22/16/21 = -1`, `col26 = 0x150000`, `col31 = HG.b(20,50)`, `col29 = def[29]`, `col23 = entity_combat_tile`), the killed-spawn quest logic (`c.K` = `level_bitmask_k`, `a.j` = `placement_item_count`, `c.f125s` = `enemies_killed_mask`, `unlink_entity`), and the `active_enemy_count` (`c.f129e`) tally. The per-creature MODEL/EQUIPMENT/ANIM tail (`c.d/e/i/h/b/a` model setters over the unmodeled `f187a/f188b/…` metadata, the equipment roll `a.b(i)` over `f113e`/`c.i`, the weapon range `k`, and `m95f`) is collapsed to a no-op, extending D29. All ops `int` (`ishl` shifts, `i2s` HP short). |

### The far normalize-step + the A\* divert — `world.rs`

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.m77e` FAR branch | `move_toward_target` (rewrite) | ported | The `dist_sq > speed²` branch: `normalize_step` the delta to one speed-length step, advance `col4/5`, update `col0`, gate the tile on `can_occupy_tile`; on success re-`link_entity`, latch `facing` (`m87b`) into `col27`, `set_anim` (`m95f`) the walk frame; keeps `col22` (pursues on). On a blocked step: revert, re-`acquire_target`, `m80g`. |
| `c.r:([I)I` / `c.m56a` / `c.a:([II[I)V` | `vec_magnitude`/`normalize_vec`/`normalize_step` | ported | The step-clamp chain via `msqrt` (`c.m58g`); `java_div` by the non-negative magnitude; `wrapping_mul`/`>>8` scale. |
| `c.a:(IIIIZZ)Z` | `can_occupy_tile` | ported, per-node | The occupancy move-check over `c.S`: bounds + wall/blocker bits, the def-bbox footprint recursion, and the `z3` blocker-priority tail. The result of `a.c(q[i2], a.q)` remains inert, but the call itself is now evaluated to preserve retail's complete read/evaluation sequence (D6); 309 Java nodes are crosswalked against the Rust body, `occupancy_index`, and `MASK_HI`. |
| `c.m87b`/`c.m57a` | `facing`/`iabs` | ported | Four-way facing from the move delta. |
| `c.m95f`/`c.p` | `set_anim`/`anim_frame` | ported | `col6/col7` frame counters only (no model-page table); a no-op for a model-less row. |
| `c.g:(I)Z` (jadx `m80g`) | `pathfind_divert` | ported (A\* + clean give-ups) + boundary | Manhattan-heuristic A\* over `c.S` from the mover's combat tile to the `col22` target: `write_node`/`mark_node`/`node_parent` (`c.a(IIIIIIII)`/`c.e(III)`/`a.b(II)`), the `m79f` flee/reposition, and every clean give-up (unlinked `col20<0`, m79f-fail, already-at-target, exhaustion/250-cap → flee flags `col13` `0x100`→`0x200`, `col30=20`). Wired into both `move_toward_target` divert sites. |

### Recorded boundaries this increment (increment 17)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.w` `if (bl5)` tree | the `z8` target/combat arm | skip-with-count | Sets `col13 & 0x4000`, reaches combat (`c.m`, `c.a:(IIZ)` = `m78a`), facing `c.f`, reachability probe `a.a([I[II)Z`, and `c.b(i6)` = `m81b`. Combat-saturated ⇒ deferred whole (R10). |
| `c.w` inner re-eval | `(col13 & 0x4000)==0` waypoint refresh | skip-with-count | `c.b(i6)` = `m81b` over `f123b`/occupancy `S`. |
| `c.w` idle-wander / trailing anim | `a(I,I,I,I,Z,Z)` / `c.a([IZ)Z` | skip-with-count | Random walk + the per-frame animation advance. |
| `c.m80g` SUCCESS path-commit | `a.b(II)` follow + `m81b` + `f123b` build | boundary | A found A\* path turns the creature into a `col13 & 64` patrol follower — reaches the unported waypoint re-eval `m81b`. |
| `c.m80g`/`c.m77e` give-up | trigger 14 (`c.a(14,…)`) | boundary | The reached-target/give-up trigger scan. |
| `c.m77e` patrol branch | `col13 & 64` path | boundary | Reads `f123b[i2][col24]` patrol-waypoint arrays. |
| `c.c` dead-despawn (D32) | `handle_entity_death` | should-panic | Drives `active_enemy_count`, `m82a` loot, triggers. Unreached on a fresh new-game. |
| `c.e` model/equipment tail | `init_entities_after_load` | historical D29 boundary; later resolved | The later strict sweep ports and crosswalks `c.d/e/i/h/a.b(i)/k/m95f` over the model/equipment tables. |

### Deviations this increment

- **D29 — PARTIALLY RESOLVED at increment 16; fully resolved by the later strict sweep.** `init_entities_after_load` (`c.e`)
  is wired into `build_npc_states`, so every `b.run` load runs it: real NPCs now start idle
  (`col20/col22 = -1`) with a correct `active_enemy_count` — the whole-map tests no longer need
  the `col22 = -1` init workaround. At this historical point the per-creature
  model/equipment/anim tail remained deferred; it was subsequently restored after its
  renderer, equipment, and AI consumers made the state observable. **One new
  observable consequence:** the ported `c.f129e` tally now correctly steers the `b.run` music
  branch (a hostile-bearing map takes the combat-music branch instead of always region-music).
  The skipped equipment-roll RNG draws leave the post-init RNG sequence divergent — unobserved.
- **D34 — still open.** The committed-move flag `col13 & 0x4000` is set only in the deferred
  `z8` combat tree; a pursuer steps toward its `acquire_target`/`m79f` waypoint without the
  deferred per-frame refinement. Closed when the `z8` tree lands (increment 17, with combat).

### Increment 16 verification

- **Whole-map headline** (`tests/level_build.rs`, needs `_originals`):
  `live_npc_inits_via_ce_then_far_pursues_and_diverts_on_the_real_world` builds real map 71, then
  (A) runs `init_entities_after_load` — a dirtied `col22` resets to `-1` (D29, no workaround);
  (B) ACQUIRES the player; (C) takes the `c.m77e` FAR normalize-step over the real tile/`c.S`
  data (a clamped half-step, distinct from a near full-step); (D) a blocked, unlinked creature
  diverts to the ported `c.m80g` and gives up cleanly (`col20<0`, no boundary panic). Map 71 has
  no straight run > 2 tiles, so the strict MULTI-tile far-step is covered hermetically. **R3
  proven red** by perturbing the `c.e` `col22` reset.
- **Hermetic unit tests** (`npc.rs`, +6): `init_entities_resets_the_idle_columns` (+ the
  `active_enemy_count` count and the `build_npc_states` wiring); `move_arm_far_steps_toward_a_
  distant_target` and `move_arm_far_steps_over_multiple_tiles` (the multi-tile far-step, on a
  synthetic sqrt table + `c.S`); `blocked_far_target_diverts_to_m80g_and_gives_up_when_unlinked`
  (the `col20<0` clean give-up). The two existing wall tests + the two live blocked tests now
  assert no-step-into-wall (tolerating the clean give-up or the `m81b` success boundary). **R3
  proven red** by neutering `normalize_step` and the `c.m80g` waypoint clear.

## Increment 17 (Phase 3)

**COMBAT BEGINS — the `z8` in-range MELEE attack + the despawn (D32 resolved).** Increments
13–16 built the AI loop up through acquire + pursuit; this increment ports the `z8`
target/combat arm (`c.w`'s `if (bl5)`, CFR 4840–4990) far enough to make an NPC **attack**,
and the dead-path despawn, so **attack → HP → death → despawn** is one complete tested loop.

### Ported this increment — `npc.rs` + `world.rs`

| Source | Semantic (Rust) | Status | Notes |
| --- | --- | --- | --- |
| `c.w` `if (bl5)` | `combat_target_arm` (`npc.rs`) | ported (melee slice) + boundary | Resolves the linked target in `a.d` (`g.world.entities[col20 low]`), gates it through `can_target` (`c.a:(I[I)Z`), computes the double-resolution combat positions (`c.v`/`c.y`) + the base attack range (`def[29]`) + the in-range predicate `bl13`. In range ⇒ the melee attack; the `!bl14` approach/give-up/`0x4000`-reposition sub-tree and the armed weapon-range (`col14/col15 >= 0`) are boundaries; the else-if re-acquire + the else link-clear arms are ported. |
| `c.a:(IIZ)I` (jadx `m78a`) | `attack_decision` | ported (unarmed) + boundary | Writes the target link into `col20` high, then (unarmed, both weapon slots -1) restores `col29 = def[29]` and returns weapon-type 5. Armed/ranged/projectile is a boundary. |
| `c.m:(I)Z` | `apply_melee_attack` | ported | The per-tick contact application: when `col13 & 0x10` (attacking) is armed, run the damage method against the linked target, store its cooldown in `col21`, clear the flag. The sprite anim gate (`c.a:([IZ)Z`) is **collapsed to connects-immediately (D35)**. |
| `c.a:([I[I[I)I` | `compute_and_apply_damage` | ported (unarmed) + boundary | The melee damage method; unarmed reach `def[29]`/1024, type 5, gated by `reachable_within`, applies `roll_melee_damage` to the target `col12` HP via `apply_hp_damage`, plus the creature-target aggro-back. Armed/ranged reads (`c.k/n/o/v`) are boundaries; the `n9>0` status-effect spawns are collapsed. |
| `c.a:(I[I[I)Z` | `apply_hp_damage` | ported | Subtracts the damage from the target's `col12` current HP (packed low short), returns died. `0x10` player target guarded by the constant-`false` godmode `v`; `0x20` creature always takes it + clears `col13 & 8`. The player-attacker kill XP/quest grant is a boundary. |
| `c.a:(IIIIIIIZ)I` | `roll_melee_damage` = `attack_damage_value` | ported (creature attacker) + boundary | `hit_roll` gate; base `HG.b(damage_min, damage_max)` minus armour, floored at 1. The player-attacker `w[48..50]`/crit/vibra tail is a boundary (every z8 attacker is a creature, `bl == false`). |
| `c.f/m/i:([I)I`, `c.a:(I[I)I`, `c.b:(I[I)I` | `attacker_attack_stat1/2/3`, `offense_by_type`, `armor_by_type` | ported | The attacker/target stat reads over `player_state`/`npc_defs` (col reads; the worn-equipment armour bonus `col16 != -1` is a boundary). |
| `c.b:(III)I`, `c.a:(II)Z`, `c.c:(II)I`, `c.a`/`c.c:(III)I`, `c.b:(II)I`, `c.a:(I)I` | `attack_cooldown`, `hit_roll`, `hit_chance`, `damage_min`/`damage_max`, `facing`, `iabs` | ported | The damage/cooldown/hit arithmetic (R8-exact); `damage_min/max`/`facing`/`iabs` were pre-named — confirmed HIGH. |
| `a.a:([I[II)Z` | `reachable_within` (`world.rs`) | ported | The attacker bbox expanded by `n`, intersected with the target bbox (`entity_bbox` + `bbox_intersect`). The melee reach gate. |
| `c.c:(I)Z` | `handle_entity_death` (D32) | ported (dead path) | The dead-path despawn: mark dead (`col13 & 2`) + hidden (`col3 & 0x8000`), occupancy re-stamp (`c.b(.,true)`), the persistent `enemies_killed_mask` kill-bit, and `active_enemy_count` (`c.f129e`) decrement for a non-`j` creature. Loot (`m82a`)/sounds/triggers collapsed. |

### Recorded boundaries this increment (increment 18)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.w` `!bl14` chain | the `z8` approach/give-up/reposition arm | boundary | The `a.a` reach probe is portable, but the anim-driven approach (`c.a([IZ)`) and `c.b(i)`=`m81b` waypoint re-eval are unmodeled; **this is where `col13 & 0x4000` is set (D34)** — reached only when the target is present but out of melee range. |
| `c.a:(IIZ)` / `c.a:([I[I[I)` armed | ranged/projectile attack | boundary | `col14/col15 >= 0`: `c.k/c.l` weapon range/type, the projectile spawn `c.b(n, c.a(i[n5]))`, the `col28` ammo. The `c.i`/`c.e` weapon tables are unmodeled. |
| `c.w` pre-z8 blocks (4784–4839) | `bl3` combat-flag countdown, `col30` flee, def-flag-`0x200` flee/drop | boundary | Gated off (col13 `0x80`/`0x200`, def[13]&0x200 clear) for the acquire/pursue/melee paths; not executed. |
| `c.a:([I[I[I)` player-attacker | crit/vibra/XP + `w[47..51]` | boundary | Reached only when the attacker is the player (`bl`) — player combat is a later increment. |

### Deviations this increment

- **D32 — RESOLVED (increment 17).** `handle_entity_death`'s dead path is ported (was a
  should-panic boundary): `active_enemy_count` decrement, the kill-bit, the occupancy
  re-stamp, mark-dead/hidden. Loot (`m82a`), death sounds, and the trigger fires are
  collapsed no-ops (unmodeled subsystems; the skipped loot RNG draws are a recorded
  consequence, as in D29).
- **D34 — still OPEN, with a corrected reading.** The increment-16 note attributed the
  `col13 & 0x4000` committed-move flag to "the attack decision"; the bytecode sets it in the
  `z8` **reposition** arm (CFR 4964), reached when a target is present but out of melee range
  and unreachable (`a.a` false). That arm needs the anim approach + `c.b(i)`=`m81b` and stays
  a boundary, so D34 remains open. The ported melee attack path never sets `0x4000`.
- **D35 — NEW: the sprite attack-anim step is collapsed.** `c.a:([IZ)Z` (the attack-frame
  advance over the unmodeled sprite-animation table `c.b`) is collapsed to "connects
  immediately" — so a melee hit lands the tick after it is armed, rather than after the
  animation plays out. Consistent with the D25/D28/D29 anim-subsystem collapse; the exact
  inter-hit frame timing (but not the cooldown, damage, or death) diverges. Unobserved by any
  ported observable.
- **Pursuit routing shift.** Adding the faithful `z8` tree means a target-linked (bl5) NPC
  now runs the combat/approach tree, not the bottom `move_toward_target` block; a linked
  pursuer's tile movement is the (boundary) `z8` approach arm. `move_toward_target` (the
  `c.m77e` near/far step + `c.m80g`) stays reachable via bl5-false waypoint/patrol entities —
  the inc-15/16 hermetic + real-map pursuit tests were re-pointed to that route (bl5-false),
  and the real-map aggro headline now ATTACKS the player instead of tile-pursuing it.

### Increment 17 verification

- **Headline (hermetic)** `npc_attack_kills_and_despawns_a_target_npc`: a hostile NPC
  melee-attacks an adjacent low-HP target creature across ticks — its `col12` HP falls, then
  once lethal the D32 despawn marks it dead (`col13 & 2`, `col3 & 0x8000`), decrements
  `active_enemy_count`, and sets the kill-bit. **R3** no-tick control.
- **Headline (hermetic)** `aggro_acquires_then_attacks_and_lowers_player_hp`: an NPC acquires
  the adjacent player, arms, and lands one melee hit removing the unarmed curve's `8..=10` HP
  (seeded RNG; R3 no-tick control). **Real-map headline** (`tests/level_build.rs`, needs
  `_originals`) `live_npc_aggroes_and_attacks_the_player_on_the_real_world`.
- The `a_dead_entity_despawns` unit test now asserts the ported despawn (was a should-panic).
  `just numeric-shape`, `just symbols` (452 named), `python3 tools/originals/verify.py`,
  `cargo test --workspace`, clippy `-D warnings`, and `cargo fmt --check` all pass.

## Increment 18 (Phase 3)

**The rest of the `z8` combat arm — approach/reposition (closes D34) + the pre-z8 flee
blocks.** Increment 17 ported the in-range melee slice and left the out-of-range approach,
the reposition (the `col13 & 0x4000` set), and the pre-z8 flag blocks as boundaries. This
increment ports the `!bl14` approach/reposition chain and the pre-z8 `bl3`/flee blocks, so a
linked NPC now PURSUES a reachable target, LEASHES (committed-move) toward home when it
cannot reach one, DISENGAGES when it gives up, and expires its flee timer — all through the
faithful `c.w` control flow.

### Ported this increment — `npc.rs`

| Source | Semantic (Rust) | Status | Notes |
| --- | --- | --- | --- |
| `c.w` `!bl14` chain (CFR 4906–4980) | `combat_target_arm` reposition tail | ported (closes D34) + boundary | The `a.a` reachability probe (`reachable_within`) then the four arms: **reachable** ⇒ `if (!bl6) col22 = c.b(a.d[n4]); bl6 = true` (pursue the target tile); **unreachable + mobile + col26 lo ≤ 3** ⇒ give up (unlink, `col22 = col23` home, `col26 = 0x150000`); **unreachable + col22 == -1** ⇒ head for the target tile (clear `0x40`/`0x200`); **unreachable + leashed** ⇒ **set `col13 & 0x4000`**, reposition to home if strayed past `def[11]*4096` (scaled by def mobility flags 2/4/8), and re-stamp `col20` (low `0xFFFF`, high `n4`). `bl` = `p.z14` (def[13] & 0x80); `bl2` = `p.z_j` (`c.j(i)`). |
| `c.w` block 1 (CFR 4784–4799) | `dispatch_entity_behavior` bl3 block | ported | The combat-flag (`col25`) engagement countdown: on timeout, drop `col13 & 0x80` and unlink BOTH sides (self + `a.d[n4]`), else tick down. The signed-short link cast `(short)(col20 & 0xFFFF)` restored from jadx 5089 (CFR dropped it). |
| `c.w` block 2 (CFR 4800–4811) | `dispatch_entity_behavior` flee-timer block | ported (D36) | The `col30` timed-flee (`col13 & 0x200`) countdown: tick down and, at zero, clear the flee flag, unlink, floor `col30`. `c.n` modeled as constant false (D36). |
| `c.w` block 4 RNG gate (CFR 4813–4818) | `dispatch_entity_behavior` panic-roll | ported (gate) + boundary | The low-HP panic roll: `z12` (<20%) ⇒ 60%, `z11` (<50%) ⇒ 25% (`||` short-circuit matching the Java draw order). A hit reaches the item-drop loop (a boundary). |

### Recorded boundaries this increment (increment 19)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.w` `!bl14` reachable arm | the anim-driven approach sub-branch | boundary | `c.a([IZ)` attack-frame gate + `c.f` facing over the unmodeled sprite-anim table; the Java sub-branch always `continue`s. Reached when NONE of def[13]&1/&2, `col13 & 0x80`, `bl2`, col20 lo==hi, or col26 lo ≥ 3 hold. |
| `c.w` `!bl14` leash arm | the patrol re-eval `c.b(i)`=`m81b` | boundary | Reached only when a leashing creature still carries the patrol flag (`col13 & 0x40`) — the `f123b`/occupancy tables are unmodeled. |
| `c.w` block 4 drop loop (CFR 4819–4838) | the def-flag-0x200 panic item-drop | boundary | The `c.l` item-def lookup (`c.a`) + the dropped-item entity spawn read the unmodeled item tables. |
| `c.w` `if (nArray[14/15] >= 0)` armed range | ranged/projectile attack (inc-17) | boundary | Still deferred — the `c.i`/`c.k`/`c.l` weapon-def tables and the projectile-entity sim are unmodeled; no fully-visible slice exists to port. Proven reachable by `armed_npc_reaches_the_ranged_weapon_boundary`. |

### Deviations this increment

- **D34 — RESOLVED.** The reposition arm sets `col13 & 0x4000` (see the D-note). The ported
  melee/approach paths are unchanged for the in-range case.
- **D36 — NEW: `c.n` modeled as constant false** (see the D-note). The flee-timer block is the
  pure expiry; the `c.n`-forced immediate flee-clear is deferred with its event handlers.
- **Pursuit routing restored.** A linked out-of-range creature now pursues through the `z8`
  approach arm (reachable ⇒ steps toward the target tile) rather than the inc-17 boundary — the
  real-map and hermetic approach headlines exercise it. The `!bl5` (waypoint/patrol) route
  through `move_toward_target` is unchanged.

### Increment 18 verification

- **Hermetic headlines** (`npc.rs`): `linked_out_of_range_npc_approaches_then_attacks` (branch
  A — a 4-tile-away NPC sets its pursue waypoint, steps in, and lands a hit; R3 = an adjacent
  NPC attacks in place with no pursue waypoint); `unreachable_leashed_npc_sets_the_committed_
  move_flag` (branch D — sets `0x4000`; R3 = home at the current tile leaves it clear);
  `unreachable_npc_disengages_and_flees_toward_home` (headline (c) — drops the link and flees
  toward home, away from the westward player; R3 = a reachable target flips it to a westward
  pursuit); `combat_flag_countdown_times_out_and_unlinks`; `timed_flee_expires_and_clears_the_
  flee_state`; plus should-panic proofs `low_hp_panic_drop_reaches_the_item_boundary` and
  `armed_npc_reaches_the_ranged_weapon_boundary`.
- **Real-map headline** (`tests/level_build.rs`, needs `_originals`):
  `live_npc_sets_the_committed_move_flag_on_the_real_world` — a linked NPC on a map-71 walkable
  tile with an unreachable target + strayed home sets `col13 & 0x4000` on the real constructed
  world; R3 = home at the NPC's own tile leaves it clear.
- `cargo test --workspace`, clippy `-D warnings`, `cargo fmt --check`, `just numeric-shape`,
  `just symbols`, and `python3 tools/originals/verify.py` all pass.

## Increment 19 (Phase 3)

**The first IN-GAME rendered frame — the in-world paint (state 6).** The menu painted
(increment 6) and gameplay ran (New Game → world → walk → NPC AI), but the in-world frame did
not paint. This increment ports `c`'s state-6 render: `paint`'s first call `c.f`
(`render_frame`) clears to black and dispatches on the player map-column `w[11]`
(`player_state[11]`, which `load_map` sets to the map id) — a real gameplay map (`w[11] != 0`)
renders through `c.d` (`render_world`), a `w[11] == 0` map through `c.q` (`render_overworld`).
Both share the tile-map background `c.p` (`blit_tile_buffer`). The offscreen tile cache — a
mutable `gothic-me` Image — is now realized (was D28-collapsed). So a real map's tile world is
VISIBLE through the true `paint` entry, and the player draws on the `c.q` path.

### Ported this increment — `world_paint.rs` (new), `world.rs`, `sprite.rs`

| Source | Semantic (Rust) | Status | Notes |
| --- | --- | --- | --- |
| `c.f:(Graphics)V` | `render_frame` | ported; per-node crosswalk | Complete pause/black-clear/state dispatch. States 1/3 paint the boot version + progress, state 2 the splash, and state 6 uses the erased `synchronized(load_task.load_lock)` monitor then `w[11] != 0 ? c.d : c.q`. |
| `c.h:(Graphics)V` | `render_splash` | ported; per-node crosswalk | Guarded `F[27+slide_index-1]` wash (bad index → white), full-screen fill, optional centered splash image. |
| `c.d:(Graphics)V` | `render_world` | ported (guard + tile bg) + boundary | The entry guard `((HG.f39l && HG.f40a>17) \|\| !HG.f39l) && !f221q && HG.v==0` (jadx-exact) then the shared `c.p` tile background. The viewport-culled depth-sorted entity render (`a.f59a`/`a.d` + `c.a([IZ)`) + the interleaved elevated-tile pass (`c.a(III)`) are the D37 boundary. |
| `c.q:(Graphics)V` | `render_overworld` | ported; per-node crosswalk | `c.p` tile background, player projection + sprite 134, info plate, and under `!hud_overlay_active` the status/quickslot modal plus message-box tail (G-184). |
| `c.p:(Graphics)V` | `blit_tile_buffer` | ported; per-node crosswalk | `c.E` refresh, then the tile cache Image blitted toroidally (4 placements) at the camera-fraction offset, each an identity `DirectGraphics.drawImage(f132a, x, y, TOP\|LEFT, 0)`. An absent cache preserves retail's dereference failure instead of silently skipping the frame (G-186). |
| `c.E:()V` | `scroll_tile_cache` | ported | Floor-divides the camera into the cache tile origin (`H`/`af`), then the full-redraw (`f135a`) or the incremental exposed-strip repaint via `c.c`. |
| `c.c:(IIII)V` | `render_tiles_to_buffer` | ported (identity) + boundary | Paints tile cells into the cache (a transient Graphics over `f132a`): black the cell, then per layer (2 when `w[11]==0`, else 1) blit the tile atlas page. Identity orientation `b3==0` only; the seven flip/rotate orientations (`b3` 1–7) are the D38 reference-gated boundary. |
| `c.K:()V` | `alloc_camera_tile_buffer` | ported (was D28) | `X`/`s` = `screen/tile + 2` (`java_div`), a mutable `gothic-me` Image `X*tile_w × s*tile_h`, `H`/`af`=-1, `f135a`=true. |
| `c.b:(IIIIIILGraphics)V` | `draw_sprite_frame_world` | ported | The world-space blit: translate `(x,y)` by the camera then `draw_sprite_frame_transformed` (the ported `c.a` blit). |
| `a.c:([I[I)V` | `entity_point` | reused | Made `pub`; `c.q` projects the player through it. |

### Recorded boundaries this increment (increment 19)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.d` visible-entity block | the depth-sorted per-entity render + elevated tiles | **D37** | The `a.f59a`/`a.d` z-sort + `c.a([IZ)` (`render_entity`) select frames from the unmodeled per-type sprite-descriptor/animation tables (`f119w`/`f113e`/…); the elevated-tile pass `c.a(III)` (`render_tile`) draws raised terrain. Collapsed to a no-op inside the guard (D6/D28 pattern) — the tile background paints, the foreground entities do not yet. Increment 20. |
| `c.c` `b3` 1–7 | the DirectGraphics flip/rotate tile blit | **D38** | The seven Nokia manipulations (8372/8192/180/16474/270/90/16654). Reference-gated (R10/D23) — omitted, not guessed. Only identity tiles paint. |
| `c.q`/`c.d` HUD tail | `c.a(Graphics)` HUD + `c.o`/`c.e`/`c.c(G)`/`c.u`/`c.b(G,I)`/`c.i`/`c.l(G)` | RETIRED in later increments | The gameplay HUD, info plate, conversation, quickslot, lockpick, and message-box routes are now live. G-184 restored `c.q`'s final status/quickslot and message-box calls. |
| `a.f56b` | animated-tile page-column selector | boundary | An unmodeled season/environment global; modeled as its dormant init `0` (D36 pattern) — animated tiles use base variant 0. |

### Deviations this increment

- **D37 / D38 — NEW** (see the D-notes). The map-71 headline paints the tile background (the
  shared `c.p`); the depth-sorted entities/elevated tiles (D37) and the flip/rotate tile
  orientations (D38) are deferred.
- **The tile cache is realized (retires the D28 `c.K`/`f132a`/`f133a` collapse for the render
  path).** `alloc_camera_tile_buffer` now allocates a real mutable `gothic-me` Image; the D28
  note's "gothic-me has no mutable `Image.createImage(w,h)`" is superseded (it does).
- **Player-render path split.** Map 71 (`w[11] = 71`) routes to `c.d`, whose per-entity render
  is D37, so the map-71 headline proves the tile WORLD; the PLAYER sprite is proven on the `c.q`
  path (the `w[11] == 0` render), which draws sprite 134 unconditionally.

### Increment 19 verification

- **Headline gate** (`tests/first_ingame_frame.rs`, needs `_originals`, fails loud):
  `first_ingame_frame_paints_the_tile_world` — map 71 built live over the real `d`/`a`/`i`/`c`
  packs, painted through the true `c.f` entry (→ `c.d` → `c.p`) into a `gothic-me` framebuffer;
  asserts the black clear is covered by real tiles (23 distinct colours; ~53% of the 6×6-tile
  map region painted; 0 white ⇒ the clear ran). Proven RED by an all-white (skipped-paint) and
  an all-black (clear-only) control. `simple_render_path_paints_the_player` — the `c.q` path
  draws the player (sprite 134) as a foreground region, diffed against the tiles-only frame (R3).
- `cargo test --workspace` (124 xlat unit + all integration incl. the menu `first_frame`),
  clippy `-D warnings`, `cargo fmt --check`, `just numeric-shape`, `just symbols` (457 members),
  and `python3 tools/originals/verify.py` all pass.

## Increment 20 (Phase 3)

**The sprite-animation entity render — a gameplay map paints its foreground creatures/objects.**
Increment 19 rendered the tile world + player but left the depth-sorted per-entity render as D37.
This increment ports `c.d`'s visible-entity block: the viewport cull, the `a.f59a` spatial-grid
walk, the `c.b`/`c.d` z-sort into two depth lists, the two render passes, and the interleaved
elevated-tile pass. `render_entity` (`c.a([IZ)`) resolves an entity's per-type sprite descriptor
from the EXISTING `def_*` caches, projects it, and blits the animated frame through
`draw_sprite_frame_world`; `anim_advance` (`c.g`/`m99g`) steps a creature's frame. So a real
gameplay map now paints its foreground SPRITE entities (exit-class/object/category rows) over the
tiles. **D37 is retired for the sprite path.**

### Ported this increment — `world_paint.rs`, `world.rs`

| Source | Semantic (Rust) | Status | Notes |
| --- | --- | --- | --- |
| `c.d:(Graphics)V` | `render_world` | ported (full visible block) + boundary | Retires the D37 collapse: the cull (`n6..n13`), the `a.f59a` grid walk threading two depth lists, pass 1 (behind), pass 2 (main entities interleaved with the elevated-tile pass by depth `<= (n3+1)*4096`), and the elevated list. The MODEL-path arm (`render_model`) is D39; the HUD tail stays a no-op. |
| `c.a:([IZLGraphics)V` | `render_entity` | ported + remaining overlay boundaries | Flag-dispatch to the `def_*` cache (`0x40/0x80/0x100/0x2000/0x400/0x1000/0x200`), project (`a.a`), pick sprite `desc[1]&0xFFFF` (or 112 for `0x80000`), and blit via `draw_sprite_frame_world`. `bl` = the behind pass (creature shadow `id-8+185`, else early return). `0x1000` reads/advances the anim (`c.g`); the model arm was subsequently restored. The `0x800` endpoint overlay and both leaves are restored in G-190; `0x4000`/`0x40000` remain pending. The `n5==-1` dev label remains the documented dead-by-mask adaptation. |
| `c.a:(IIILGraphics)V` | `render_tile` | ported (identity) + boundary | The elevated identity-tile blit (`by2==0`); the seven flip/rotate orientations (`by2` 1–7) are the D38 reference-gated boundary. |
| `c.b:(III)Z` | `zsort_try_insert` | ported | The depth-list insert with a prev-hint; dispatches to `zsort_link`. Numeric shape `[]`. |
| `c.d:(II)Z` | `zsort_link` | ported | The sorted insert keyed by `entity_depth_key`, threading the next link in the high 16 bits of `a.d[node][1]`. `[iand,ishr,i2s,…]`. |
| `c.g:([I)V` | `anim_advance` | ported | The packed-`col10` frame stepper (start-up phase, frame advance vs `sprite_meta[def_w[col4][1]*11+5]`, loop/stop, redraw stamp). `m99g`. |
| `a.a:([I[I)V` | `entity_project` | ported | `[x,y,z]` render point: `entity_point` + elevation (`col6*4096` for `0x1000`). `[iand,imul]`. |
| `a.c:([I)I` | `entity_depth_key` | ported | The z-sort key: `entity_point[1]+desc[4]` (`0x1000`) or `entity_bbox[3]`. `[iand,iadd]`. |

### Recorded boundaries this increment (increment 21)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.d:([I,Graphics)V` | `render_model` (composed character) | **D39** | The player (`0x10`) + creatures/NPCs (`0x20`) render through the composed M3G/Mascot paper-doll character; unmodeled — collapsed to a no-op in `render_entity`. So on a `c.d` map the model characters do not paint yet (every SPRITE-path entity does). The `n5==-1` dev name-label (`drawString(HG.a(desc[0]))`) shares this boundary. **The walk animation `set_anim` (`c.f:([II)V`, `m95f`) belongs here:** it writes the model frame counters (`col6/col7`) gated on the MODEL flag (`col3 & 4`) and is consumed by `render_model`, so it stays deferred with D39. The SPRITE-path animation is a SEPARATE state (`col10` + `anim_advance`/`c.g`), which IS wired this increment — `render_entity` reads `col10` and advances it per render for a `0x1000` row. |
| `c.a:(III)` `by2` 1–7 | the DirectGraphics flip/rotate tile blit | **D38** | Unchanged from inc-19: the seven Nokia manipulations, reference-gated (R10/D23). `render_tile` paints only identity. |
| raised-terrain elevation (tile bits 12–14/28–30) | the elevated-tile chain input | boundary | Written by `build_vertical_runs` (`c.V`), which these headlines BYPASS (they build via `read_map_section` + `a.f`/`a.o`, not `build_level`); unbuilt here, so the chain can loop and the headline neutralizes it to the terminator (7) — the elevated pass is inert. `render_tile` itself is proven hermetically. **Increment 40-B renders the live-built world with NO neutralization** (`live_b_run_builds_real_terrain_and_the_game_enters` — the true `build_level` path runs `c.V`, real terminated chains). |

### Deviations this increment

- **A faithfulness FIX, not a new deviation:** the grid walk's `(flags & 0x1000) != 0 && a.d[n][6] != 0`
  now short-circuits `col6` exactly as Java does — item/marker rows are `int[6]`, so the earlier
  eager read indexed out of bounds on every map with a placed item/marker. Every scanned gameplay
  map now renders without panicking.
- **D37 — RESOLVED (sprite path); D39 — NEW** (see the D-notes). The foreground sprite entities
  render; the composed-character model render is the split-off boundary D39.
- **Elevation neutralized in the headline** (see the boundary table) — the raised-terrain data is
  a collapsed-builder boundary, so the headline renders with the elevated pass inert.

### Increment 20 verification

- **Headline gate** (`tests/first_ingame_creatures.rs`, needs `_originals`, fails loud):
  `gameplay_map_paints_its_foreground_sprite_entities` — map 8 (27 exit-class + 16 object rows)
  built live over the real `d`/`a`/`i`/`c` packs, painted through the true `c.f` → `c.d` entry;
  the foreground entity render adds 7605 px over the tiles-only frame (153 vs 48 distinct colours,
  0 white). Proven RED two ways: the tiles-only frame, and clearing the spatial grid so the block
  walks nothing (reproduces the tiles-only frame exactly, Δ=0).
- **Hermetic proofs** (`world_paint` unit tests, R3): `zsort_orders_entities_by_ascending_depth`
  (the z-sort order), `render_entity_paints_the_sprite_and_gates_hidden_and_flipped` (paints the
  identity frame; a `0x100000` hidden row and a non-identity transform paint nothing — the flip
  boundary), `render_tile_paints_identity_and_gates_flips`.
- `cargo test --workspace` (127 xlat unit + all integration incl. the inc-19 tile-world headline),
  clippy `-D warnings`, `cargo fmt --check`, `just numeric-shape`, `just symbols` (462 members),
  and `python3 tools/originals/verify.py` all pass.

## Increment 21 (Phase 3)

**The composed-character MODEL render — the player/creature paper-doll paints (retires D39).**
Increment 20 painted the foreground SPRITE entities but left the composed character
(`c.d:([I,Graphics)V`, `render_model`) as the D39 no-op, so the player (`0x10`) and creatures/NPCs
(`0x20`) did not paint. This increment ports `render_model` and its whole supporting layer — the
`.mdl` model decoder `load_model` (`c.c:(I)V`/`m97c`), the entity model-state accessors, the
per-part animation channels, and the walk-animation selector `set_anim` (`c.f:([II)V`/`m95f`) — so a
gameplay map now paints EVERY entity (sprites + composed characters). New module `model.rs`; the
eight `.mdl` body sections collapse into one owner per model slot (`Model`, R4).

### Ported this increment — `model.rs`, `world_paint.rs`, `game.rs`, `class_init.rs`

| Source | Semantic (Rust) | Status | Notes |
| --- | --- | --- | --- |
| `c.d:([I,Graphics)V` | `render_model` | **ported, strict per-node** | Up to four layered parts: the attach row (`col8` state) names each part's sprite `b3`, the frame-meta table routes it through `chan_a`/`chan_b`/`chan_c`, and the region table supplies clip geometry and anchors. Identity and Nokia `8192`/FLIP_HORIZONTAL orientations both paint. The final 915-node audit restored the over-high image-variant clamp, null-slot group-A stamp, and caught malformed-row failures (G-202/G-203); focused tests pin each behavior. |
| `c.c:(I)V` (`m97c`) | `load_model` | **ported, strict per-node** | The complete `DataInputStream` `.mdl` decoder (NOT the `gothic_formats::mdl` oracle parser): all structural tables, cross-model page reuse, packed-first `load_png_asset` fallback for zero-length payloads, image decode, region clamp, full `f191a` anchor derivation, same-file slot propagation, and caught/finally failure surfaces. G-196/G-197 pin strict bound-table EOF and non-positive shared-payload skip behavior. |
| `c.d:([II)V` | `set_model` | ported | Bind an entity to a model slot (lazy-loading the `.mdl`), stamping `iQ` into `col7` high. Gated on `col3 & 4`. |
| `c.f:([II)V` (`m95f`) | `set_anim` / `set_anim_entity` | ported | The walk/idle animation selector: reset the anim time (`col6` high) + stream index (`col7` low), set the part (`col6` low). Consumed by `render_model`. The MODEL animation state — separate from the SPRITE-path `col10`/`anim_advance` wired in inc-20. |
| `c.{p,u,q,e,s}:([I)I`, `c.{a,b,c}:([II)V`, `c.m89d`, `c.{h,j,m93a,m90e,f,m94a}`, `c.{m91c,m92b,g}:([II)I` | the model-state accessors + channel readers | ported | The `col6`/`col7`/`col8` packed model fields (part/time/stream-index/model/frame/state) and the `col9`/`col10` packed channel bytes; the three bounded channel groups feed `render_model`. |

### Recorded boundaries this increment (increment 21)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.d`/`c.a` `b4 < 0` part | the mirrored (FLIP_HORIZONTAL `8192`) model part | **D23/D38** | The reference-gated Nokia flip family; the identity part paints, the mirrored one is skipped (never guessed). |
| `m97c` `f191a` derive | the per-frame model bounding boxes (`m96a`) | **ported** | The full frame/state/part/run table is derived from attachment and 7-byte region rows, including mirrored anchors and Java failure boundaries. |
| `m97c` `e(i2,i24)`/`f197a` share + same-file-id slot copy | cross-model image sharing | **ported (R4 adaptation)** | The eight-slot/page probe reuses the immutable Image handle; same-file slots receive cloned immutable Model values where Java aliases ten parallel arrays. |
| the model anim STEPPER (`c.a:([IZ)Z`, `g(iArr)`, the channel writers) | per-frame walk-cycle advance | boundary | `set_anim` selects the pose; the per-tick advance of `iU`/the channels lands with the player-sim/AI tick (shares the `c` setters). |

### Deviations this increment

- **D39 and D40 are resolved.** `render_model` paints the composed character, and an unresolved
  zero-length model payload now fails `load_png_asset`/decode into the same caught whole-model null
  result as Java.
- **The model image is decoded independently of the sprite cache** — `load_png_asset` stages the
  packed-first PNG bytes and `create_image_region` decodes them (mirroring `n(meta0)` → `f183f` →
  `createImage`), because model sprites are not flagged loadable in the normal sprite-frame path.

### Increment 21 verification

- **Headline gate** (`tests/first_ingame_player.rs`, needs `_originals`, fails loud):
  `player_paints_as_a_composed_character` — New Game → map 8 → the player set up as a MODEL
  character (model flag + a real `100.mdl` via `set_model`, its idle pose via `set_anim`), painted
  through the true `c.f` → `c.d` → `render_entity` → `render_model` entry. The composed figure is a
  ~300px paper-doll; through the full frame it adds 265 distinct foreground pixels over the
  no-character frame. Proven RED two ways (identical no-character frames): clearing the player's
  model flag, and dropping the loaded model.
- **`.mdl` loader oracle** (`tests/model_oracle.rs`, needs `_originals`): `load_model` agrees with
  the INDEPENDENT `gothic_formats::mdl` parser on all 8 real `.mdl` blobs — section counts, per-part
  stream bytes, frame-meta shorts (with the loader's forced slot-1 `-1`), the blob/matrix/trailing
  tables, 7-byte region records — and real `/i` atlas part images resolve. Can-fail: a corrupt magic
  leaves the slot `None`.
- **Hermetic proofs** (`model` unit tests, R3): a synthetic one-part model paints its part frame;
  the model flag (`col3 & 4`) gates the whole render (proven red); the mirrored part is
  reference-gated (no guessed flip pixels); `set_anim` selects the part and resets the anim counters.
- `cargo test --workspace`, clippy `-D warnings`, `cargo fmt --check`, `just numeric-shape`,
  `just symbols`, and `python3 tools/originals/verify.py` all pass.

## Increment 22 (Phase 3)

The **model WALK CYCLE + the model-entity INIT on the real build path.** Increment 21
painted a character's CURRENT pose but nothing stepped it over time, and model entities
were set up by hand in tests. This increment lands the per-tick animation STEPPER and the
`c.e` (`m75e`) spawn-init model tail, so a live New-Game build sets creatures up as model
entities and a moving character advances its walk animation each tick — the headline paints
a real creature straight off `b.run` and cycles its pose.

### c — the model animation stepper + accessors (`model.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.a:([IZ)Z` | `advance_model_anim` | ported | The per-tick walk-cycle stepper: bump the anim time `g` (col6 high), walk the current part's frame stream `streams[iE][iP]` (5 bytes/entry, byte 0 = duration) accumulating durations until they pass the new time, re-stamp the stream index `iU` (col7 low) that [`render_model`] reads; returns end-of-cycle (wraps to 0 with `z2`). Wired at the faithful call site — the trailing per-frame advance `a(q[i6], true)` at the end of `dispatch_entity_behavior` (jadx 5560/…), retiring that boundary. shape `[iadd, iadd, iadd]` (widen the stream bytes, R8). |
| `c.g:([I)I` | `model_anim_time` | ported | col6-high getter (the `g` counter), -1 off-model. |
| `c.c:([III)V` | `model_channel_set` | ported | Raw channel-byte writer (col9/col10, 4-per-int); the primitive the group setters call. shape `[ishr, iand, iadd, ishl, ishl, iand, ishl]`. |
| `c.e:([II)V` | `set_model_frame` | ported | Set `iE` (col8 low) + reset `iS`/`g`/`iU`. |
| `c.i:([II)V` | `set_model_state` | ported | Set `iS` (col8 high). |
| `c.b:([III)V`/`c.d:([III)V`/`c.a:([III)V` | `set_model_channel_a/b/c` | ported | Group-A/B/C channel writers (bounded by `h`/`j`,`f`/`m93a`,`m94a`); phased borrow (read model counts, then write the row). |

### c — the `c.e` spawn-init model tail (`model.rs` + `npc.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.e` (m75e) model tail | `init_model_entity` | ported (visible) + boundary | Per creature: `set_model((1+def[1].lo)-134)` binds the `.mdl` slot, `set_model_frame(f187a[0][0]=0)`/`set_model_state(0)` seed the frame/state, the group-A/B/C variant channels are written from `def[1].hi`/`def[4]`, then `set_anim(0 + lo16(col27))` sets the initial pose. Wired into [`init_entities_after_load`], so a live `b.run` sets real creatures up as model entities (retires the D29 model-tail collapse for the visible part). |
| `c.b:(I[I)V` (m76b) | `weapon_anim_select` | boundary (D29) | The armed-creature (`col14 >= 0`) weapon-derived frame/state via `f187a[iQ]` over the unmodeled `c.i` weapon instances. |
| `a.b:(I)V` | equipment roll | boundary (D29) | The `def[27] not in {7,8}` worn-equipment draw over the unmodeled `f113e`/`c.i` tables (RNG-affecting). |

### R4 consolidation

`set_anim` (`c.f:([II)V`/m95f) and `c.p:([I)I` had a **placeholder duplicate** in `world.rs`
(the inc-15/16 sprite-path stand-in) alongside the real model owners in `model.rs` (inc-21).
Retired the `world.rs` mirrors; `move_toward_target` now calls `crate::model::set_anim`
directly — one owner for the composed-model animation state (R4).

### New owner fields / constants (R4)

`model.rs` gained the `c.f187a` `<clinit>` constant `F187A` (`byte[8][7]`, the per-model-slot
direction/state → frame map), now in `symbols.toml` (`model_anim_state_map`). No new `Game`
fields — the stepper and channel setters write the existing entity model columns (col6–col10).
Newly-named `symbols.toml` methods (10): `advance_model_anim`, `model_anim_time`,
`model_channel_set`, `set_model_frame`, `set_model_state`, `set_model_channel_a/b/c`,
`weapon_anim_select` (m76b, boundary), plus the `model_anim_state_map` field.
`validate_symbols --check` = **477** named members (+10).

### Increment 22 verification

- **Headline (real build, `_originals`)** `tests/level_build.rs`
  `live_creature_is_a_model_entity_and_walks_on_the_real_world`: boot the full renderable
  stack (`/a`+`/i`+`/c`+the eight `1NN.mdl`) → `b.run` builds map 1 → all 19 creatures are
  MODEL entities via the real build path (bound to a loaded `102.mdl`, no by-hand setup) →
  the composed character paints (> 0 px) → set the walk pose and advance the anim: `iU`
  steps forward across the cycle and the rendered pose CHANGES. R3 proven RED by neutering
  `set_model`'s slot.
- **Hermetic walk cycle** (`model.rs` `walking_character_animates_the_walk_cycle`): a
  two-frame model steps `iU` 0 → 1 across ticks and the render changes (64 px → 16 px); R3
  proven red by freezing `iU`. A no-step control paints the same frame.
- **Hermetic spawn-init** (`model.rs` `init_model_entity_binds_the_slot_and_writes_channels`):
  a synthetic def binds slot 0, seeds `iE`/`iS = 0`, and writes the group-A channels; an
  off-model creature binds nothing.
- `cargo test --workspace`, clippy `-D warnings`, `cargo fmt --check`, `just numeric-shape`,
  `just symbols`, and `python3 tools/originals/verify.py` all pass.

## Increment 23 (Phase 3)

**THE PLAYER FIGHTS — the player-sim tail of `c.Z` (player firing/combat + the player
walk anim).** Increments 12–18 built player movement + the NPC combat sim; increments
21–22 built the composed model character + the walk-cycle stepper. This increment ports
the tail of `player_move_tick` (`c.Z`, CFR 4437–4662) far enough that the PLAYER animates
its own walk and lands a MELEE swing on an NPC — reusing the inc-17 damage machinery and
the inc-21/22 model owners. Retires the `player_move_tick` deep-sim tail boundary.

### `c.Z` tail structure (CFR 4437–4662, mapped then ported)

`Z()` = the player-sim (distinct from `w()` = `update_npcs`). The move slice (4442–4587)
was inc-12; this increment ports the tail:

| Source | Semantic (Rust) | Status | Notes |
| --- | --- | --- | --- |
| `c.Z` 4522–4531 | the melee CONTACT | ported | `if p(w) in 8..11` (the player's ATTACK anim part, valid because the player is a MODEL entity `col3 & 4`): step the swing (`advance_model_anim(w,true)`); on completion apply it to the locked target `q[C]` via [`compute_and_apply_damage`] (`c.a(w,q[C],c.a())`), storing the cooldown in `attack_cooldown` (`d`) and clearing `melee_lock_target`/`melee_in_progress` (`C`/`i`). Unarmed only (`w[42] == -1`); armed (`c.a()` weapon descriptor) is a boundary. |
| `c.Z` 4588–4617 | the auto-target acquire/validate arm | boundary (**D41**) | The `if (c.a())` block maintaining `combat_target`/`has_combat_target`/`auto_target_suppressed` via the unseen `c.b()` (acquire), `c.Q()`, `c.b(ae)`/`c.p(ae)` (validate), `c.l()` — the jadx `m72a`/`m73b`/`m74b` combat-targeting sub-arms. Collapsed to a no-op: no self-driven auto-target (the fire path swings at whatever `combat_target` already holds). |
| `c.Z` 4618–4621 | `--attack_cooldown`; `if w[45]==-1 { sim_frozen=false }` | ported | Fully-visible scalars. |
| `c.Z` 4622–4643 | the fire/attack INITIATION | ported + boundary | `if (f && d<0)` (the fire flag `f` = `move_intent_walk`, input action 35, + an elapsed cooldown): face the target (`direction_from_delta`), set the attack anim (`set_anim(8+facing)`), lock `C=ae`/`i=g`, hold `d = i32::MAX` for the swing. The spell/ranged cast arm (`w[45] >= 0`: `c.j(w[45])` + `set_anim(12+facing)`) is a boundary (unmodeled spell tables). |
| `c.Z` 4644–4652 | the walk/idle anim slice | ported | `if (!bl2) { if (!s) set_anim(bl ? 4+facing : 0+facing); advance_model_anim(w,true) }` — the player counterpart of the NPC trailing advance. The player model animates its walk/idle. |
| `c.Z` 4654 `c.X()` | equipment/anim-page selector | boundary | The `a[0]` item-model page selector — collapsed (unmodeled equipment tables, extends D29/D40). |
| `c.Z` 4655 `c.c(x,y)` | 3×3 interaction probe | boundary | The HUD object-under-cursor scan (`ai`/`b`/`o`) — collapsed (HUD/interaction is increment 24). |
| `c.Z` 4656–4661 | movement-intent reset | ported | Clears `d/u/l/b/f/c` for the next frame. |

### Combat machinery — the player-attacker branches (`npc.rs`, retiring inc-17 boundaries)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.a:([I[I[I)I` | `compute_and_apply_damage` | rewritten (array-based) | Now takes the attacker row + target ref directly (the Java `int[]` args), so the creature swing (`apply_melee_attack`) and the player swing (`player_move_tick`) share one owner (R4). Ported the player-attacker cooldown reduction `n7 -= w[47]` (min 10, CFR 8800), the inc-17 boundary. |
| `c.a:(IIIIIIIZ)I` | `attack_damage_value` | ported (player branch) | The `bl` (player) tail (CFR 8725–8744): the flat bonus `w[48]+w[49]+w[50]`, and on a crit ([`crit_roll`]) the doubling (floored at 10). The `DeviceControl` vibra is a host effect (collapsed). Retires the inc-17 boundary. |
| `c.a:(IIII)Z` / `c.a:(IIII)I` | `crit_roll` / `crit_chance` | ported (NEW) | `crit_chance = (30·n + 2·n2 + 2·n3 + 3·n4)/30`; `crit_roll = crit_chance > HG.e(100)`. shape `[imul, imul, imul, imul]` + the `/30`. |
| `c.a:(I[I[I)Z` | `apply_hp_damage` | player-kill grant collapsed (**D42**) | The `died && attacker==player && target==creature` XP/quest grant (CFR 8695–8698: reward `c.a([I)[I` + stat-grant `c.a(25,…)`) is COLLAPSED (those callees are the unmodeled HP-regen/level-up front). The observable kill + `update_npcs` despawn proceed; the skipped grant is a recorded consequence (as D29/D32). |

### New owner reads (R4)

`combat_target` (`c.ae`), `has_combat_target` (`c.f158g`), `melee_lock_target` (`c.C`),
`melee_in_progress` (`c.f159i`), `attack_cooldown` (`c.f161d`) — all the inc-12 behavioral
homes — now have their producer/consumer (the attack init/contact). `move_intent_walk`
(`c.f`, input action 35) is confirmed the FIRE flag (`c.Z` gates the swing on it). No new
fields. `direction_from_delta` (`facing`, `c.b:(II)I`) promoted to `pub(crate)` for the
player facing; `compute_and_apply_damage` promoted to `pub(crate)`. New `symbols.toml`
methods: `crit_roll`, `crit_chance` (479 named).

### Increment 23 verification

- **THE HEADLINE (hermetic)** `world.rs` `player_attacks_an_npc_and_it_dies`: hold the fire
  key (`move_intent_walk`) through `player_move_tick` on an unarmed model player adjacent to
  a 20-HP creature (`combat_target` pre-acquired — the auto-target arm is D41); the target's
  `col12` HP falls, and once lethal the next `update_npcs` despawns it (`col13 & 2`,
  `col3 & 0x8000`, `active_enemy_count` → 0, the kill-bit). **R3**: the identical run with
  fire never pressed leaves the target at 20 HP and alive.
- **THE HEADLINE (real build, `_originals`)** `tests/level_build.rs`
  `live_player_attacks_and_kills_an_npc_on_the_real_world`: the same swing → HP → kill →
  despawn over the REAL map-71 tile world; R3 no-fire control.
- **Player walk-anim (hermetic)** `world.rs` `player_model_animates_across_a_walk`: walking
  the player through `player_move_tick` advances its own model pose index `iU` (`col7` low);
  **R3** the off-model (`col3 & 4` cleared) perturbation freezes it.
- The inc-17 NPC melee headline (`npc_attack_kills_and_despawns_a_target_npc`) still passes
  through the refactored `compute_and_apply_damage`. `cargo test --workspace`, clippy
  `-D warnings`, `cargo fmt --check`, `just numeric-shape`, `just symbols` (479 named), and
  `python3 tools/originals/verify.py` all pass.

## Increment 24 (Phase 3)

**THE GAME LOOP IS RUNTIME-LIVE — New Game → walk/fight through `main_loop_tick`.**
The frame-drive entry `main_loop_tick` (`c.run`, one tick) now services input, updates
the world, flushes deferred sound, and paints — end-to-end, with no `boundary!()` on the
common walk/fight path. Selecting New Game from the real main menu spawns the load task,
the loop pumps it (the New-Game `b.run` over the real `d`), and the constructed map-13
world runs live frames: the player walks, a creature acquires + attacks, and the composed
canvas paints a non-blank world each frame. This retires the `main_loop_tick` tail, the
state-6 `world_step` builder boundaries (`c.L/k/x/i/p`), the player-tick HP-regen +
post-move-trigger boundaries, and wires the New-Game menu arm.

### Loop live? YES — the common path is boundary-free

| Piece | Source | Status | Notes |
| --- | --- | --- | --- |
| `main_loop_tick` | `c.run` (one tick) | ported | **Signature changed (D40): `main_loop_tick(g, gfx, clock)`.** Pumps the spawned load thread (D6), `process_input_actions`, `update_by_state`, `if (HG.b) flush_deferred_sound`, then the owed paint (`crate::world_paint::paint`). Pacing + frame-counter wrap = host no-ops (the `d.run` pattern), not a boundary. |
| `paint` | `c.paint:(Graphics)V` | ported | The composed canvas paint: `render_frame` (`c.f`) then, under `hud_overlay_active`, `paint_menu` (`HG.a`) + the quick-menu / message-box overlay boundaries. Paints the state-5 menu and the state-6 world uniformly. |
| `run_scripts` | `c.L:()V` | ported | The active-trigger driver: for each armed `active_scripts` slot run `run_script_action` (`c.g`, the interpreter — a boundary reached only when a slot is armed). A fresh world arms none. |
| `update_projectiles` | `c.x:()V` | ported | Driver over `table_j`; skips spent rows. The per-projectile body is a boundary reached only for a live projectile (fresh: all spent). |
| `update_particles` | `c.i:()V` | ported | Driver over `table_o`; decrements each dwell timer and, at 0, flags spent + unplaces (`place_entity(-1,-1)`). A fresh world expires all inactive slots on frame 1. The active per-kind switch is a boundary. |
| `update_spells` | `c.p:()V` | ported | Driver over `table_v`; skips inactive (`col6 == -1`). The per-spell body is a boundary reached only for a live spell (fresh: all inactive). |
| `update_camera` | `c.k:()V` | collapsed no-op (D40) | The 78-line fixed-point camera-follow (+ its `c.F`/`c.f` target pair). Pure render-camera state; `render_world` paints from wherever the camera stands, so the frame is non-blank either way. A recorded deviation (not a boundary) — the faithful camera-follow is increment 25. |
| `apply_stat_delta` | `c.a:(IIZZ[I)V` | ported | The stat-apply switch + shared apply body (pure arithmetic). Wires the player-tick periodic HP regen (`a(1, hpStep, true, false, w)`), retiring that boundary. |
| `dispatch_trigger` | `c.a:(IIIIIZ)Z` | ported | The tile-cross trigger scan: arms matching `active_scripts` slots (`bl=false` from the post-move scan never runs the interpreter). Wires the player-tick post-move scan (`a(8/13/18,..)`). |
| `overworld_random_encounter` | `c.e:()Z` | ported (guard) + boundary | `if (w[11] != 0) return false;` — inert on any real level map; the overworld encounter body is a boundary. |
| `teleport_player` | `c.f:(II)V` (jadx `m71f`) | ported (position slice) + collapse | Position the player at the spawn tile + `place_entity`, resetting the combat targets. The composed-character model init + the `a.e` facing override collapse (D28). Fixes the New-Game spawn (the player lands on the real start tile). |

### New Game done vs boundary

| Piece | Source | Status | Notes |
| --- | --- | --- | --- |
| `menu_action` New Game | `HG.q:(I)V` case 1 | ported | Clear the menu overlay (`game_in_progress = true`, `hud_overlay_active = false`, `menu_flags = 0`, `menu_selected_index = -1`), `reset_key_release_state`, `alloc_core_arrays` (`c.z`) + `init_new_game_player` (`c.l`, start map 13 / HP `0x320032` / spawn (7,3)), `configure_map_load(13,7,3,false)`, and arm `load_task_active` (Java `new Thread(c.a).start()`, pumped by `main_loop_tick`). |
| `menu_action` Play row | `HG.q:(I)V` case 31 | ported | Resume-or-New-Game: a save opens the load submenu; no save delegates to case 1. The default-selected main-menu row. |
| `menu_action` back/close | `HG.q:(I)V` case 6/11 | ported | `menu_back` / clear the overlay. |
| `alloc_core_arrays` | `c.z:()V` | ported | Reallocate `player_state` (`w = new int[55]`), the six-category inventory, `progress_mask_d`, and null the per-level bitmask tables. The `s = new int[19][4]` quest/dialogue table collapses (D28, unmodeled). |
| `init_new_game_player` | `c.l:()V` | ported | Fill `w` with -1 then the starting-character constants (position, HP, stats, level 1, start map 13); clear the inventory. |
| `engine_build` | `c.S:()V` | still a boundary | The **boot-time** renderer/audio engine build, reached only from `boot_engine`'s case 1 (`c.S/s/init_audio/load_sprite_frame(159)`). NOT on the New-Game path — New Game is `menu_action → b.run → load_map → build_level`, all live — so this stays the boot-render increment's boundary (it is the sprite-atlas / renderer init the host already supplies to drive the paint). |
| `menu_action` other arms | `HG.q:(I)V` 30/39/2/… | boundary | Continue / map-change (saved-spawn), settings / inventory / container / dialogue, exit — reach the unported `c` sim / unmodeled screens. |

### Surviving boundaries on non-common paths (all precise, off the walk)

`run_script_action` (`c.g`, the trigger interpreter, run only for an armed slot); the
per-projectile / per-particle-kind / per-spell active bodies; the player-tick level-clear
(`(short)w[12] <= 0`), level-up (`f(w[18]) <= w[17]`), and interaction (`p(w) ∈ 8..=11`)
branches; the world-step `L`-armed script + the menu-open / pause / dialogue / message /
inventory input sub-arms; the `Y` fire (`a(65)`) use/interact arm; `engine_build`.

### New owner fields (R4) + names

`GameShell` gained `game_in_progress` (`HG.e:Z`) — **promoted to `symbols.toml`** (medium).
`GameCanvas` gained the host field `load_task_active` (models the load `Thread`; behavioral,
not a Java static). `class_init_c` allocates `active_scripts` (`c.k = new int[4][20]`).
Newly named in `symbols.toml`: `apply_stat_delta` (`c.a:(IIZZ[I)V`), `overworld_random_encounter`
(`c.e:()Z`); the rest of the increment's methods (`run_scripts`/`update_projectiles`/
`update_particles`/`update_spells`/`update_camera`/`dispatch_trigger`/`teleport_player`/
`alloc_core_arrays`/`init_new_game_player`/`run_script_action`) reuse the Phase-2
pre-mapped semantic names. `place_entity` is now `pub(crate)`. `validate_symbols --check`
= **482** named members.

### Increment 24 verification

- **THE HEADLINE (real build, `_originals`)** `tests/game_loop_live.rs`
  `new_game_walks_live_through_main_loop_tick`: boot to the real main menu (state 5) →
  feed New Game through the real input path (`keyPressed(FIRE)` → `process_input_actions`
  → `select_menu_row` → `menu_action(31 → 1)`) → the loop pumps `b.run` and enters map 13
  → hold `KEY_RIGHT`: the player WALKS (`player_state[4]` advances) and the composed paint
  is a non-blank world (≥ 3 colours) — all through `main_loop_tick`, no boundary.
- **THE HEADLINE (creature, `_originals`)** `a_creature_updates_live_through_main_loop_tick`:
  over a real-world build, an idle unarmed creature adjacent to the player ACQUIRES it (its
  AI link/waypoint advance) and the melee sim lowers the player's HP across the loop frames,
  no boundary. **R3**: an identical no-tick world neither acquires nor damages.
- **Builder + New-Game units** (`canvas.rs`): `update_particles` expires a fresh `table_o`;
  `update_projectiles`/`update_spells`/`run_scripts` no-op on inactive tables and **R3**
  reach their boundary on an active row (should-panic controls); `alloc_core_arrays` +
  `init_new_game_player` build the start character (map 13, HP > 0). `menu_action` case 1
  arms the load task; case 30 is still a boundary.
- `cargo test --workspace`, clippy `-D warnings`, `cargo fmt --check`, `just symbols`
  (**482** named), `just numeric-shape`, `python3 tools/originals/verify.py`, and
  `just native-smoke` all pass.

### Deviations recorded this increment

- **D40** — `main_loop_tick` takes `(g, gfx, clock)` (the single frame-drive entry; the
  native host adopts it); the load thread is host-pumped to completion within the spawning
  frame (the state-3 loading frames are not separately painted); `update_camera` (`c.k`) is
  a collapsed no-op (camera-follow deferred to increment 25).

## Increment 25 (Phase 3)

**THE VIEWPORT FOLLOWS THE PLAYER + the in-world HUD paints.** Increment 24 made the loop
live but left `update_camera` (`c.k`) a collapsed no-op (D40): the camera stayed at its
build origin and the world never scrolled, and the HUD had been a collapsed no-op since
inc-20. This increment ports the faithful camera-follow (`c.k`, the `c.F`/`c.f` target
pair + the `c.a`/`m57a` abs) and the fully-visible in-world HUD (the overworld info-plate
`c.a:(Graphics)V` and the gameplay health/mana fill-bars `c.m`/`c.a:(Graphics,I)V`),
recording the atlas-text / flip-sprite / equipment-icon overlay parts as boundaries.

### Camera-follow — ported (`canvas.rs`)

| Source | Semantic (Rust) | Status | Notes |
| --- | --- | --- | --- |
| `c.k:()V` | `update_camera` | ported (retires D40) | Recomputes the target origin (`camera_target_x`/`camera_target_y` = `c.F`/`c.f`) centred on the player — or the player↔lock midpoint when `combat_target` (`ae`) is set and both fit on screen — biased one tile by facing (`w[30]`); low-pass filters `camera_x`/`camera_y` toward it (`(cam*100 + target*28) >> 7`); then clamps to the map (in-level top margin 3 tiles; overworld top margin the HUD plate height `hud_top_margin`), recentring a sub-screen map. `render_world`/`blit_tile_buffer`/the sprite blit already read `camera_x`/`camera_y`, so the viewport now tracks. `m57a` reuses `world::iabs` (made `pub(crate)`). The `0 *`/`+ 0`/`1 *` factors are kept literally via `wrapping_*` (mirror the bytecode; clippy's identity/erasing lints only fire on the `*`/`+` operators, not method calls). Numeric shape `just numeric-shape --show c.k:()V` (R8). |

New owner fields (R4), all promoted to `symbols.toml` (high): `camera_target_x` (`c.F:I`),
`camera_target_y` (`c.f:I`), `hud_top_margin` (`c.u:I`). `update_camera` (`c.k:()V`),
`iabs` (`c.a:(I)I`), `camera_x`/`camera_y`, `combat_target` were already named. `update_camera`
is now `pub(crate)` (unchanged caller: `world_step`). `validate_symbols --check` = **485**.

### Camera verification

- **THE HEADLINE (real build, `_originals`)** `tests/camera_follow_live.rs`
  `camera_follows_the_player_and_scrolls_the_world`: build the real large map 8 (20×20
  tiles = 320 px wide > the 240 px screen, so x is free to track), reduce the entity set
  to the player alone (map 8's placed creatures are armed → the AI weapon-range boundary,
  as the inc-20 gate does), then drive `main_loop_tick` holding `KEY_RIGHT`: the player
  WALKS east and `camera_x` TRACKS it, and the painted world SCROLLS (> ¼ of the screen's
  pixels change vs the un-scrolled frame). **R3**: an identically-built world driven the
  same frames with NO key keeps its camera at the clamped origin and paints the un-scrolled
  frame; the moving run's camera and frame both differ. Proven RED by neutering
  `update_camera` to an early return (the camera stays at 0 in both runs → every assertion
  fails).
- **Hermetic units** (`canvas.rs`): `update_camera_follows_the_player_and_tracks_movement`
  (the target centres on the player, the live camera eases toward it, and it tracks a moved
  player — R3), `update_camera_centres_a_sub_screen_map` (a map smaller than the screen is
  force-centred).

### The in-world HUD — ported (`world_paint.rs`)

The `render_world` HUD tail (`c.d`'s `if (!HG.f39l) { … }`) is wired (retires the inc-20
collapse): on the common in-world frame it reduces to the health/mana bar frame, since the
other sub-plates early-return on their dormant guards.

| Source | Semantic (Rust) | Status | Notes |
| --- | --- | --- | --- |
| `c.m:(Graphics)V` | `paint_health_bar` | ported | The HEALTH bar: a 5-px red (`0xFF0000`) `fillRect` whose height is the player's HP (`w[12]` low/high shorts) over a 32-px track, positioned by the frame sprite heights (`f176c[146][4]`/`[139][4]`). Numeric shape exact (R8). |
| `c.a:(Graphics,I)V` | `paint_mana_bar` | ported | The MANA bar: a 5-px blue (`0x8080FF`) `fillRect` scaled from `w[13]`, offset by the arg, positioned by the frame sprite dims. Numeric shape exact. |
| `c.b:(Graphics,I)V` | `paint_status_bars` | **ported; per-node crosswalk** | The complete left/right frame, health/mana calls, mirrored panels, and right-side equipment selector: melee sprite 140; ranged ammo sprites 143/142/141; fallback 139; spell sprites 145/144. Direct frame draws preserve retail's load/request ordering (G-189). |
| `c.c:(Graphics)V` | `paint_gameplay_hud` | **ported; per-node crosswalk** | `paint_status_bars(0)`, quickslot/interaction dispatch, `paint_target_plate`, and the two transformed sprite-136 bottom caps. |
| `c.o:(Graphics)V` | `hud_target_marker` | **ported; per-node crosswalk** | The sprite-137 probe pointer; reads the probe key `pick_object_kind`/`pick_object_style` (dormant at `f148b < 0`, init -1). Exhaustive review confirmed the live body faithful. |
| `c.e:(Graphics)V` | `hud_target_reticle` | **ported; per-node crosswalk** | The four transformed sprite-151 corner brackets around the locked target's Mascot frame bounds; early-returns when `ae == -1`. Retires the former guarded no-op boundary (G-187). |
| `c.j:(Graphics)V` | `hud_interaction_prompt` | **ported; per-node crosswalk** | The bottom-clamped palette-8 tooltip panel, palette-5/6/7 bevel, and region-6/font-1 text. It gates on the SAME `pick_object_kind` owner as the marker and preserves null-String failure (G-188). |
| `c.k:(Graphics)V` | `paint_target_plate` | **ported; per-node crosswalk** | Early-return with no target label; otherwise paints the double border, background, proportional HP fill, and target name in scroll region 4. The earlier channel/cast-readout guess is retired. |

`f175b` (the HUD layout table) is the already-modeled `sprite_meta`; `f176c` is `sprite_regions`;
the screen-space HUD blits reuse `draw_sprite_frame` (`c.a:(IIIILGraphics)V`) and
`draw_sprite_frame_t` (`c.a:(IIIIIILGraphics)V`, flips → D38). The OVERWORLD info-plate
(`c.a:(Graphics)V`, `render_overworld`'s former `hud_render` no-op) was subsequently
ported with its layout/text state and action bar; `c.q` now also carries the
no-menu quickslot/message tail (G-184).

Eight HUD methods promoted to `symbols.toml` (`paint_health_bar`/`paint_mana_bar`/
`paint_status_bars`/`paint_gameplay_hud`/`hud_target_marker`/`hud_target_reticle`/
`hud_interaction_prompt`/`hud_status_plate`). `validate_symbols --check` = **493**.

### HUD verification

- **THE HEADLINE (real build, `_originals`)** `tests/hud_live.rs`:
  `the_hud_frame_sprites_paint_over_the_world` — over the real map 8 through the true
  `render_frame` → `render_world`, the HUD status-frame sprites (146/138/126, real atlas)
  paint: the HUD frame carries more distinct colours than, and > 200 changed pixels vs, the
  same world with the HUD suppressed. `the_health_bar_scales_with_player_hp` — the ported
  health bar paints red and its red-pixel count grows with HP (full > partial > 0), zero in
  the no-HUD control. **R3**: the no-HUD control is the SAME world with the game's overlay flag
  set (menu id > 17: the world still renders, the `!hud_overlay_active` HUD tail is skipped);
  proven RED by neutering `paint_status_bars` (both assertions fail).
- **A recorded limit (R10):** the bars gate on the HUD frame sprite **139** (a flag-2 sprite),
  which the boot renderer build (`engine_build`, a boundary) provides but this port's
  `&4`-gated atlas loader leaves unloaded; the health-bar gate injects that one frame to
  exercise the ported bar logic. On the LIVE New-Game path (`game_loop_live`, map 13) the
  panels paint but the bars stay unpainted until 139 is available — a precise boundary, not a
  guess.

### Deviations this increment (25)

- **The camera-follow (`c.k`) retires D40** — no new deviation; the faithful follow replaces the
  inc-24 collapse.
- **HUD weapon-icon collapse (D29): RETIRED (G-189).** `paint_status_bars` now
  carries the complete weapon/ammo/spell selector and its retail draw ordering.
- **HUD sprite 139 (engine_build boundary):** the health/mana bars gate on a flag-2 HUD frame
  sprite the collapsed boot renderer build would load; unloaded in the ported state (the panels
  still paint). Recorded, not guessed (R10).
- **The overworld info-plate (`c.a:(Graphics)V`) stays a no-op** — its plate height needs the
  `c.m:()V` font-metrics layout + the level-name text (D22/D25); the ported HUD is the gameplay
  health/mana bars.

## Increment 26 (Phase 3)

**THE MENU LABEL TEXT RENDERS — the bitmap-TEXT layer, retiring D25.** Every menu label,
HUD number, and tooltip was a positioned-but-empty box: the game draws its text with MIDP
`Graphics.drawString` over the system fonts, whose device-ROM glyph bitmaps are unrecoverable,
so the ported `draw_string` computed the pen origin but painted no glyphs. This increment (a)
gives `gothic-me` a **substitute 5×7 bitmap glyph face** so `drawString` paints, and (b) ports
the `c.a(String,…)` text-draw chain and wires it into the menu label paint. A decoded EN.MAIN
label now renders a real glyph run in the menu.

**Correction of a premise (evidence).** There is NO `.lng` glyph-index atlas — the `.lng` files
are plain string tables (`docs/FORMATS.md`), and the text-draw code calls `graphics.drawString`
over `Font.getFont` system fonts (`c.java:915/1010/1024`, `HG.m2a`). The stale "text is drawn
from the bitmap glyph atlas" notes in `font.rs` / `DEVICE_RUNTIME.md` / `NAMING.md` are corrected.

### gothic-me — the substitute glyph face (`font_glyphs.rs`, `graphics.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `Graphics.drawString` | `draw_string` | implemented (glyphs) | Paints each char's 5×7 cell in the current colour, clipped, advancing by `Font::char_width` (the pen stays `= stringWidth`). The device font is unrecoverable, so this is a deterministic substitute bitmap (the same documented-placeholder discipline as the `Font` metric VALUES), NOT the device's pixels. |
| `font_glyphs::glyph` | char→glyph map (R11) | implemented | Printable ASCII `0x20..=0x7E` → a defined cell; every other code point → `None`, so the caller **skips** the blit (Latin-1 / Cyrillic accents leave a blank cell — no guessed pixels, a recorded text boundary). |
| `Graphics.getColor` | `get_color` | implemented | The `0x00RRGGBB` int the shadow pass saves/restores. |

### c — the text-draw chain (`text.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.a:(String,II,Graphics)V` (c.java:1010) | `draw_text_line` | ported, per-node | The active-region entry takes either the already-ported `HG.word_wrap` arm (flag 32) or a one-line local array, then calls `draw_text_lines`; all nodes are crosswalked. |
| `c.a:([String,II,Graphics)V` (c.java:1024) | `draw_text_lines` | ported, per-node | Complete alignment plus horizontal/vertical marquee behavior: setup and clamping of `font_offset_table[region*3+2]`, write-only direction cursor `marquee_direction`/`f109c`, per-row clipped drawing, repeat drawing, and final horizontal offset advancement. All 758 Java nodes are crosswalked against 870 Rust body nodes plus the 18/21-node `fo`/`set_fo` helpers. |
| `c.a:(String,IIII,Graphics)V` (c.java:915) | `draw_string_clipped` | ported | The primitive: per-font pen offset (`font_metrics[i5]` bytes 0/1), clip to the region rect (contracted when flag 256 set), `drawString` (plus the flag-128/512 shadow/outline passes — not taken by the menu). Shape `[ishr,iand,i2b,iadd,iadd]`. |

**Wired consumer.** `paint_menu_item` (`shell_paint.rs`) now calls `draw_text_line(str, region, 2)`
for the 100/101 label rows (was the deferred no-op). The main menu takes the single-line,
no-shadow, centre-aligned path (region flags `284`). Word wrapping and both marquee modes are
also now ported; HUD numbers, the interaction tooltip, and the overworld info-plate draw through
the same `drawString` primitive.

### D25 retired (menu labels)

The **D25 bitmap-atlas text boundary** (inc-6) is RETIRED: labels, word wrapping,
multi-line layout, and both marquee modes are ported. The remaining presentation deviation is
the substitute device-font face and its deliberately blank non-ASCII cells (R11).

### New owner fields (R4)

None. The chain reuses `scroll_region_table` (`c.f:[S`, f107f), `font_offset_table` (`c.g:[S`,
f108g), `font_metrics` (`c.f:[I`), and `fonts` (`c.a:[Font`). `f110a` (the 1-slot line scratch)
is a call-local; `f109c` is modeled as `marquee_direction` and retains retail's write-only
0/1/2 clamp-direction behavior.

### symbols.toml

The three text methods were already named (`draw_string_clipped`, `draw_text_line`,
`draw_text_lines`); the two medium-confidence entries are promoted to **high** with the ported
evidence. The later strict audit expands the marquee evidence without changing those names.

### Increment 26 verification

- **THE HEADLINE (real build, `_originals`)** `tests/menu_text.rs`
  `main_menu_label_glyphs_render_in_the_text_colour`: boot the real menu, paint, and assert a
  decoded EN.MAIN label renders a non-empty glyph run in the text colour F[5] INSIDE the menu
  content rectangle (`>= printable_glyphs*3` glyph pixels there). **R3**: a control paints the
  SAME menu with the labels blanked to equal-length spaces (identical layout, zero glyph ink) and
  gets strictly fewer F[5] pixels — the delta IS the glyphs. Proven RED by neutering the glyph
  blit (`blit_glyph` early-return → real collapses to the control, the assertion fails).
- **gothic-me glyph unit tests** (`graphics.rs`): a string paints red ink while a spaces-only
  control paints none (R3); an unmapped-only string paints nothing yet keeps the pen origin; a
  narrow clip cuts the ink. `font_glyphs.rs`: every printable ASCII maps, control/DEL/Latin-1/
  Cyrillic are refused.
- **Regression** — `first_frame`, `menu_input`, `native-smoke`, `first-ingame-frame` stay green
  (the menu now carries label pixels on top of the inc-6 chrome).

## Increment 27 (Phase 3)

**THE TEXT LAYER IS COMPLETE — word-wrap, measured font-metrics, and HUD/info-plate
text.** Increment 26 made `drawString` paint glyphs and wired the menu labels. This
increment finishes the text infrastructure so the inc-28 screens can be built: the
multi-line **word-wrap** (the list/settings/dialogue unblock), the **font-metrics
builder** (measured, not a placeholder), and the overworld **info-plate** HUD text +
the HUD **number** (int→string→glyph) rendering over the world frame.

### HG — the text-layout helpers (`shell_text.rs`, new module)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `HG.a:(String,Font,I,I)[String` (HG.java:154) | `word_wrap` | ported | The greedy multi-line line-breaker: cut at the earliest separator in `[C a = {\n, space, ,?-:;/.!}`, hard-break a token wider than the width, assemble `new String[n7+1]` via `\n`-split + `trim`; the `n2>0` indent path is ported (unused by the region draw, which passes 0). Faithful over a `Vec<char>` UTF-16-unit proxy with Java `trim` (`<= 0x20`). Retires the `draw_text_line` `& 32` boundary. |
| `HG.d:()V` (HG.java:415) | `build_font_metrics` | ported | Allocate `font_metrics = new int[3]`; per font render `"(Fg)"` at `(7,7)` over `F[0]` in `F[3]`, `getRGB` the frame, scan for the ink bbox (`n7`/`n8`/`n9`), pad a short ink to the line (`n5`), pack `[7-n7, 7-n8+n5, n9-n8(+2n5)]` into bytes 0/1/2. `(byte)` truncation preserved. Shape uses `idiv` (`% n2` via `n6 - n2*(n6/n2)`) + the mask writes. |

**Wired.** `draw_text_line`'s `& 32` arm now calls `word_wrap(str, fonts[i3], f107f[i2*11+2], 0)`
then `draw_text_lines` (retires the inc-26 word-wrap boundary). The host/native boot and the
text/HUD tests call `build_font_metrics` in place of the `[0,0,12<<16]` placeholder, so text
layout uses **measured** metrics; because the builder and `drawString` share the substitute
face, the measured `y_off` vertically centres the TOP-anchored ink in the line (aligning the
inc-26 TOP-anchored placement).

### c — the overworld info-plate HUD (`world_paint.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.a:(Graphics)V` (c.java:10927) | info-plate paint (`hud_render`) | ported (+2 boundaries) | The plate bevel/fill rects (`F[21]/F[20]/F[19]`) + the level-name TEXT `draw_text_line(location_banner, region 11, font 2)` render; the identity corner sprites (`152`@`(1,1)`, `155`) paint, the two mirrored corners (transforms 2/3) are D38 flips (skipped). Replaces the inc-25 `hud_render` no-op in `render_overworld`. Boundaries: the `Q>=0 && !r && !h` action bar (`hud_action_id` init -1), and the plate LAYOUT builder `c.m:()V` (below). Degenerate on the common frame (`hud_top_margin==0`, region 11 inactive) — no regression. |
| `c.m:()V` (c.java:10889) | `build_info_plate` | boundary | Sets `location_banner = localized_text(315)` and computes `hud_top_margin` (`c.u`) + activates region 11 (`set_scroll_region_bounds`/`set_font_slot`) from the plate sprite dims + `font_metrics[2]`. One of `finish_build_level`'s ~12 collapsed builders (called from `a.m` @ a.java:422) — recorded, wired when that boundary lands. The headline test drives its ported primitives directly. |
| `c.j:(Graphics)V` | interaction tooltip | **RETIRED (G-188)** | The interaction-probe state, full bevel box, and tooltip text are now live and exhaustively crosswalked. |

### HUD number (int→string)

The in-world HUD number is `graphics.drawString("" + w[46], …)` — a raw `drawString` of the
Java decimal string, inside the deep panel `c.a:(Graphics,ZZZI)V` (c.java:3835, a menu-chrome
boundary), so no reachable common-frame number exists to wire yet. The int→string is the
standard decimal (`format!`, identical to Java `"" + n`), and the substitute face maps digits
`0..9`; the headline proves the full int→string→glyph path renders over the world frame through
the ported region-text chain. The `w[46]` panel stays a recorded boundary.

### `class_init` (R4)

`c.<clinit>: Q = -1` (`hud_action_id`) added — the info-plate action-bar guard reads it; it was
defaulting `0` and would have falsely fired the (boundary) action bar. Sits with the sibling
`-1` sentinels (`f148b`/`V`/`f161d`/`f253Q`).

### symbols.toml

`word_wrap` (`HG.a:(LString;LFont;II)[LString;`) and `build_font_metrics` (`HG.d:()V`) added,
both **high** confidence with the ported evidence. `validate_symbols --check` = **495**.

### Increment 27 verification

- **THE WORD-WRAP HEADLINE (real `_originals`)** `tests/menu_text.rs`
  `word_wrap_breaks_the_real_menu_text_at_the_width`: boot the real EN.MAIN menu, join the
  decoded labels, and assert `word_wrap` breaks the string into lines that each FIT the target
  width (the expected-break invariant) with width-sensitivity (a wide width = one line). **R3**:
  the same wrap at 3× the width overruns the target, so the break math is load-bearing on the
  width. Unit tests (`shell_text.rs`) pin the break to expected lines (proven RED by a
  wrong-width perturbation), the hard-break of an over-wide token, and a newline break.
- **THE HUD-NUMBER HEADLINE (real `_originals`)** `tests/first_ingame_frame.rs`
  `a_hud_number_renders_its_digits_over_the_world_frame`: over the constructed map-71 world, the
  info-plate renders a decimal number (via the ported region-text path + measured
  `build_font_metrics`) whose digit glyphs land in the top banner strip. **R3**: a control blanks
  the digits to equal-length spaces (identical layout, zero ink) and gets strictly fewer F[18]
  pixels — the delta IS the digits; and the frame under the banner is the real world.
- **`build_font_metrics` unit tests** (`shell_text.rs`): the measured shape for the substitute
  face (x_off 0, centred y_off within the line, padded height), proven against a perturbation.
- **Regression** — the full workspace test suite, `native-smoke`, `first-frame`,
  `first-ingame-frame`, `hud_live`, `numeric-shape`, `symbols`, `originals-verify` all green (the
  info-plate is inert/degenerate on the common frame; measured metrics keep the menu/HUD pixels).

## Increment 28 (Phase 3)

**THE PAUSE + MESSAGE-BOX SCREENS — the first overlay screens.** The text layer
(inc 26/27) unblocked the word-wrapped overlay panels. This increment builds the two
simplest ones and retires their `render_frame` / `c.paint` overlay boundaries, so the
composed paint reaches them and the pause key no longer panics. Recorded (later
increments): the quick-menu (`c.u`) / quick-item (`c.b(Graphics)`) overlays, dialogue
(`c.g` `run_script_action`), and the inventory/character/settings screens.

### The MESSAGE BOX — ported (`world_paint.rs` paint, `canvas.rs` open, `input.rs` dismiss)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.l:(Graphics)V` | `paint_message_box` | ported | Full-screen clip, `paint_dialog_frame`, the header (`f209h`, region 8, font 2), and — for a plain box (`!f207A`) — the word-wrapped body (`f208c`, region 7, font 2). The `f207A` `@1`/`@x` numeric substitution (price/count) is ported (inc-40-A). |
| `c.g:(Graphics)V` | `paint_dialog_frame` | ported | The bevelled panel: dark backing (`F[6]`), header band (`F[8]`) + body well (`F[3]`) inset fills, `F[5]` outlines, corner sprites (152, one transform-2 mirrored → D23 no-op), `f207A` chevrons (149), soft-key indicators (135) when `L`/`aB` ≠ 106. Shape has the two `idiv` sprite gaps + `>>16 & 255` (byte) glyph height. |
| `c.a:(String,String,II)V` | `show_message_box` | ported | Word-wraps body (font 2) to `f208c`, keeps `f209h`, computes the panel geometry (`f213a` height clamped `[l/4, 2l/3]`; `f214j` top centred), activates regions 8 (header) + 7 (body), sets soft-key ids `L`/`aB`, clears `f207A`, raises `f206t`. |
| `c.b:(IIII)V` | `show_message_box_localized` | ported | The by-id variant: resolve body/header via `localized_text` (`m9a`) then `show_message_box`. |
| `c.af:()V` | `message_box_input` | ported | The `Y` arm while `f206t`: the LEFT (`a(80)`, `soft_key_left_action`) / RIGHT (`a(85)`, `soft_key_right_action`) soft keys clear `f206t`/`f207A` and run `menu_action(action)` when action ≠ 106; then `reset_key_release_state`. The `f207A` numeric-quantity entry (`+`/`-` wrap + digit parse/clamp) is ported (inc-40-A). |

Retires the two `c.l` PAINT boundaries (`c.paint` + the `render_world` HUD tail) and
the `af` INPUT boundary.

### The PAUSE screen — ported (`world_paint.rs`, `canvas.rs`, `input.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.n:(Graphics)V` | `paint_pause_overlay` | ported | The paused screen `render_frame` shows: a full-screen `F[3]` fill + the about block (`boot_about_text`, region 3, word-wrapped, font 1). Retires the `render_frame` pause boundary (`c.f` now paints it + returns). Shape `[]`. |
| `c.I:()V` | `enter_pause` | ported | `if (game_state > 3) paused = true`; then `pause_all_sounds` (`test_context(1)`) else `stop_all_sounds`. Takes a `&dyn Clock`. |
| `c.a:()V` (m135a) | `resume` | ported | `paused = false`; `resume_all_sounds`; `cheat_code_accum = 0`. Takes a `&dyn Clock`. |
| `c.Y:()V` pause arm | `process_input_actions` | ported | `a(90)` toggles `paused` → `enter_pause`/`resume`. Now takes a `&dyn Clock` (D40). Retires the pause-toggle input boundary. |
| `c.Y:()V` paused arm | cheat accumulator | ported (+ `c.d` boundary) | The paused tick accumulates `cheat_code_accum = (e << 4) + button` from fresh presses; `check_cheat_code` (`c.d`) is collapsed to no-match. Retires the paused-input boundary so pause runs. |
| `c.d:()Z` | `check_cheat_code` | boundary (collapsed no-op) | The cheat matcher's effects (god-mode `v` toggle, HP/stat grants via `apply_stat_delta`, Nokia `startVibra`) — collapsed to `false` (no cheat applied); the paused input still accumulates the code. Consistent with D36 (god-mode dormant-false). |

### New owner fields (R4) + symbols

`GameCanvas` gained the message-box + pause homes (behavioral, D-note, not yet
`symbols.toml`): `message_box_body` (`c.c:[String`), `message_box_header`
(`c.h:String`), `message_box_height` (`c.a:I`), `message_box_top` (`c.j:I`),
`soft_key_left_action` (`c.L:I`) / `soft_key_right_action` (`c.aB:I`, init -1),
`cheat_code_accum` (`c.e:J`). `class_init_c` sets `L = aB = -1`. Newly in
`symbols.toml` (**503** members): `paint_message_box`/`paint_dialog_frame`/
`paint_pause_overlay`, `show_message_box`/`show_message_box_localized`,
`message_box_input`, `resume`, `check_cheat_code` (`enter_pause` was already mapped).

### Increment 28 verification

- **THE MESSAGE-BOX HEADLINE (real `_originals`)** `tests/message_box.rs`: a box opened
  over the constructed map-71 world paints — through the true `c.f → c.d → l(graphics)`
  entry — its bevelled panel (a big block of the panel rect differs from the no-box world
  frame) and its word-wrapped body glyphs (F[5] ink > the same box blanked to spaces).
  **R3** proven red by neutering `paint_message_box`.
- **THE PAUSE HEADLINE (real `_originals`, live loop)** `tests/game_loop_live.rs`
  `the_pause_key_opens_the_pause_overlay_and_resumes`: New Game → in-world, then the PAUSE
  key (device 48 → action 90) through `main_loop_tick` paints the UNIFORM pause overlay
  (≤ 2 colours vs the ≥ 3-colour world) with no boundary panic; a second press resumes to
  a varied world frame. **R3** proven red by neutering `paint_pause_overlay`.
- **Message-box dismiss + pause toggle** (`input.rs`, hermetic): the LEFT soft key
  (device -6 → action 80) dismisses an open box after the two-tick edge latency (R3
  control: `L = 106` leaves it open); the pause key (device 48 → action 90) enters pause
  and a second press resumes, no panic.
- **Native host pause smoke** (`apps/gothic-linux/tests/headless_smoke.rs`): the
  windowless `GameHost` presses the pause key in-world → the uniform pause overlay paints,
  a second press resumes to a real frame, no panic. (`Digit0` already maps to 48 — no
  keymap change.)
- **Regression** — `cargo test --workspace`, `clippy -D warnings`, `fmt --check`,
  `numeric-shape`, `symbols` (503), `originals-verify`, `native-smoke`,
  `first-ingame-frame` all green.

## Increment 29 (Phase 3)

**THE TRIGGER-SCRIPT INTERPRETER + the CONVERSATION screen — the story beats.** The
overlay-screen work (inc 28) unblocked the modal panels. This increment ports
`run_script_action` (`c.g:([II)V`), the per-trigger byte-script stack machine that
`run_scripts` (`c.L`) already dispatches to for an armed slot, and the scrolling
conversation UI it opens. So an armed trigger now EXECUTES its script — setting flags,
toggling triggers, and starting dialogue — and the conversation screen paints a real
`.lng` dialogue line that the player advances through.

### `run_script_action` — the interpreter (`canvas.rs`)

A tiny stack machine over the byte-script `placement_blobs[slot[2]]` (`c.b[k[n][2]]`).
The slot's own cells are its registers: `[3]` PC, `[4]` the pending opcode, `[5..8]` the
decoded operands, `[9]` the eval-stack pointer (base 16; the stack lives in `[16..20]`).
Each step DECODES the opcode's operands (a fully-visible pure byte read, ported in
FULL — R10) then EXECUTES it, looping until it yields (a wait / a dialogue blocks the
slot) or runs off the end. `[0] == 2` at the top = the slot is blocked on a modal the
player must dismiss (the dialogue re-arms it via `c.H`).

**The opcode map** (from CFR `c.java` 7792–8540):

| Opcodes | Action | Status |
| --- | --- | --- |
| 1 | wait N frames (raise the input gate `o`) | **ported** |
| 17 | unconditional jump | **ported** |
| 18/19 | pop; jump if nonzero / zero | **ported** |
| 20/21/22/23 | pop; jump if `< / > / == / !=` n4 | **ported** |
| 26/27 | pop/pop; push the sign compare | **ported** |
| 33/34/35 | read / set / add script global (`c.h/B/N/ak/A:I`, selector 0..4) | **ported** |
| 36/37/38 | test / set / clear a story flag bit (`progress_mask_d` = `c.D:[I`) | **ported** |
| 3/4/5 | disarm self / disable / enable a trigger (`trigger_table` = `c.t`) | **ported** |
| 53 | set the speaker name id (`conversation_name_id` = `c.n:I`) | **ported** |
| 50 | start a scrolling conversation line (`start_conversation`, blocks the slot) | **ported** |
| 2/41 | show a message-box dialogue line (needs the `menu_action` resume) | boundary |
| 39/40/42/43/44/47/48/74 | entity spawn/despawn/move/link over the `q`/`a.d` sim | boundary |
| 45 | map teleport (`configure_map_load` + arm the load task; needs the clock) | boundary |
| 46 | set the player facing (`w[30]`) + the door-facing global `a.e` | boundary |
| 49 | append a dialogue choice line (`c.f`, the choice subsystem) | boundary |
| 51/55 | the `az` compare / the LP-training reposition | boundary |
| 52/76 | open a container menu (`HG.g(21)`) / end the conversation menu | boundary |
| 54 | LP (learning-point) training (reward + item tables) | boundary |
| 64/65 | reward / stat grant (`c.a(IIZZ[I)`, the unmodeled reward table, D42) | boundary |
| 66/67/68/69/70/71/72 | inventory / item queries (unmodeled inventory) | boundary |
| 73 | play a sound (`HG.m`) | boundary |
| 75 | set the quest objective + HUD marker (`Q/ax/Y/aw`) | boundary |
| 80/81 | quest table (`s = new int[19][4]`, unmodeled) updates | boundary |

Every boundary opcode is a precise `script_opcode_boundary(opcode)` (R10) — it panics
naming the opcode if a real script executes it, so nothing is silently dropped. The
whole operand-DECODE switch is ported regardless (fully visible), so a boundaried opcode
decodes correctly before the panic.

### The CONVERSATION screen — ported

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.a:(II[I)V` | `start_conversation` | ported (+1 boundary) | Word-wraps `dialogue_text(n2)` into `conversation_text` (`c.b:[String`), configures the text region (9), opens `in_conversation` (`c.q`), blocks the slot (`[0]=2`), sets the speaker (`an`), arms the grace timer. The interaction-initiated speaker-name branch (`c.a(a.d[ai])[0]`, `b==1`) is a boundary — never on the script path (opcode 53 presets the name). |
| `c.a:(I)Ljava/lang/String;` | `dialogue_text` | **ported (G-198)** | Exact packed-id raw-cache lookup and 0/1/2 encoding decode; out-of-dialogue ids fall back to `localized_text`, and a missing cached slot returns `"lol :D"`. The former D46 eager-table fold is retired. |
| `c.r:()V` | `compute_conversation_region` | ported | The text region from the portrait-frame sprites + margins. |
| `c.H:()V` | `conversation_advance` | ported | Re-arm the slot (`[0]=1`), close the conversation, clear the choices. The `if(e)` interaction tail is dormant (`e` constant-false). |
| `c.u:(Graphics)V` | `paint_conversation` | **ported, per-node crosswalk** | Reading mode: `c.t` + speaker name bar + scroll chevrons; choice mode: the fully ported `c.s`; backdrop: the fully ported shared `paint_screen_chrome`. The complete caller was promoted on 2026-08-31, verifying the portrait alias fix through both branches. |
| `c.t:(Graphics)V` | `paint_conversation_reading` | ported | The wrapped line in region 9 (font 2) + the continuation chevron (154). |
| `c.a:(Graphics,ILjava/lang/String;)V` | `paint_conversation_header` | ported | The speaker name bar (F[8]/F[6]/F[5], corners 152, name in region 10). |
| `c.U:()V` | `conversation_input` | ported (+2 boundaries) | FIRE/soft → `c.H`; UP/DOWN scroll `g[29]`; RIGHT enters the (boundaried) choice list. The choice-mode scroll arms are boundaries. |
| `c.a:(IIIII)V` / `c.b:(II)V` | `set_scroll_region_view` / `set_scroll_region_pad` | ported | The region view-bounds (cols 6..9) / pad (col 10) setters the paint uses. |

The `c.paint` (`c.f → HG.a → if(q) c.u`) and the `render_world` HUD tail
(`if(q) c.u else if(j) c.b`) both had the `q` (`in_conversation`) guard **mismapped to
`quick_menu_open`** in the port — the conversation overlay was gated by the wrong flag.
Fixed: both tails now paint the conversation under `in_conversation` and keep the
quick-item (`c.b`) arm a boundary.

### R4 fix — the one trigger table

`c.t:[[I` (the trigger/event table) had been split into an **unpopulated `triggers`
mirror** (read by `run_scripts`/`dispatch_trigger`/the interpreter) and the map-load-filled
`trigger_table` (`c.f200t`). So real-map triggers never reached the interpreter. The
`triggers` mirror is REMOVED; the consumers now read the single `trigger_table` owner
(the Java `c.t`). Confirmed against the bytecode: `a.k` (`read_placement_triggers`) writes
`c.t`, and `c.a(IIIIIZ)Z` (`dispatch_trigger`) scans `c.t` — one field.

### New owner fields (behavioral homes, D-note, NOT `symbols.toml`)

Script interpreter: `script_global_h/b/n/ak/a` (`c.h/B/N/ak/A:I`, the 5 globals),
`script_gate_o` (`c.o:Z`), `conversation_name_id` (`c.n:I`), `script_scratch_ah`
(`c.ah:I`). Conversation: `conversation_text` (`c.b:[String`), `conversation_choices`
(the `String[]` view of the `HG.a` Object-Vector — D45), `conversation_choice_mode`
(`c.B:Z`), `conversation_scroll_i` (`c.i:I`), `conversation_content_height` (`c.G:I`),
`conversation_speaker` (`c.an:I`), `conversation_region_x/y/w/h` (`c.aj/au/r/z:I`),
`conversation_slot` (`c.c:[I`), `conversation_advance_after` (`c.b:J`),
`conversation_choice_index` (`c.az:I`), `pick_object_kind` (`c.b:I`). Their obf letters
are heavily shared; promote once a broader review pins them. The 10 conversation/interpreter
METHODS (high confidence) are in `symbols.toml` (**513** members).

### Increment 29 verification

- **THE CONVERSATION HEADLINE (real `_originals`)** `tests/conversation.rs`: a trigger
  byte-script `[53 set-name, 50 line-1, 50 line-2]` run through the true dispatch
  (`run_scripts` → `run_script_action`) opens the conversation, blocks its slot, and
  word-wraps a real `DIALOGUE_MISC.lng` line to **12 lines**; the line paints glyphs
  through the true `c.f → c.d → c.u` entry (F[5] ink **4351 vs 718** blanked, **R3**);
  the FIRE key advances through the real `c.Y → c.U → c.H` input path (re-arming the
  slot) and the driver then shows a DIFFERENT next line. Fails loudly if `_originals`
  is absent.
- **The interpreter unit tests** (`canvas.rs`, hermetic): a set-flag script sets and
  (control) clears a `progress_mask_d` bit; a global/flag-test/branch script exercises
  the PC + eval stack end to end with an **R3** jump-taken control; the trigger-toggle
  opcodes flip a row over the one `trigger_table` owner; and opcode 64 reaches a precise
  boundary.
- **Regression** — `cargo test --workspace`, `clippy --workspace -D warnings`,
  `fmt --check`, `numeric-shape`, `symbols` (513), `originals-verify`, `native-smoke`,
  `first-ingame-frame` all green.

## Increment 30 (Phase 3)

**THE INVENTORY — the item-table opcodes over the ONE owner + the character-screen
chrome.** Two self-contained slices of the inventory subsystem land: (1) the pure
item-table QUERY/TAKE **script opcodes** over the single inventory owner
([`Game::inventory`] = `c.a:[[[I`, R4/R6), and (2) `paint_screen_chrome`
(`c.a:(Graphics,ZZZI)V`), the shared inventory/character/settings frame — **retiring the
increment-27 `w[46]` gold-count boundary**. The item LIST render + navigation (routed
through the still-boundary menu subsystem) is recorded as a precise boundary for
increment 31.

### `run_script_action` — the inventory opcodes (`canvas.rs`)

| Opcodes | Action | Status |
| --- | --- | --- |
| 68 | push whether `item_count(cat,id) >= threshold` (`c.a:(II)I`) | **ported** |
| 69 | take N of a packed item (`take_item`, `c.a:(II)V`) | **ported** (partial-stack path) |
| 70/71 | push whether the weapon (`w[42]`) / off-hand (`w[41]`) slot is equipped | **ported** |
| 72 | push a player stat (`player_stat`, `c.a:(IZ)I`) | **ported** |
| 64/65 | reward / stat grant (`c.a:(IIZZ[I)`, the unmodeled reward table, D42) | boundary |
| 66/67 | give / has-item (`c.b:(II)[I` resolve + `c.b:(I[I)Z` add over the per-category runtime instance tables + the `a.d` world link) | boundary |

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.a:(II)I` | `item_count` | ported | Held count over the one owner: stackable category `2` sums the stack col (6), else counts matching rows (key col 4). shape `[iadd]`/`[iinc]`. |
| `c.a:(IZ)I` | `player_stat` | ported | The `player_state` attribute getter (0..=25); the boolean picks the high short of a two-value pack. Default 0. shape `[i2s,iand,ishr]`. |
| `c.a:(II)V` | `take_item` | ported (+deep boundary) | Removes N of a packed item over the one owner. The stackable PARTIAL take (`count > N`) decrements the stack col in place; the exact / non-stackable take drops via the deep [`remove_item_slot`]. shape `[i2s,iand,ishr,isub]`. |
| `c.a:(IIIZZ)I` | `remove_item_slot` | **ported, per-node** | The deep item-drop / unequip — materializes the slot as a world entity in `a.d` (the per-category instance tables `c.i/n/l/y` = `Cat0/Cat1/Object/Cat2` + [`alloc_master_slot`] `c.e:(I)I` + [`free_instance_row`] `c.a:([[I)I` + [`place_entity`] `a.a`). `bl=true` (take_item) is the pure-removal path; retail's category-3 case uniquely skips its equip cleanup on that path. The final `c.c:(II)V` interaction reprobe is live (G-199/G-200/G-201). |

### c — the SCREEN chrome (`world_paint.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.a:(Graphics,ZZZI)V` | `paint_screen_chrome` | **ported, per-node crosswalk (D50 retired)** | The shared inventory/character/settings/container FRAME: border/corner sprites (146/138/147), bevelled panel/content well, scroll arrows/tabs/region/title, gold panel (`w[46]`), the `n==126` portrait-adjacent health call, and the active character-menu `7×34` item-slot outline + shifted mana bar. |

The former D50 collapse is fully retired. The supposed portrait call
`c.m(Graphics)` was a misidentification: descriptor/body resolution proves it is
the already-ported health bar (G-181). The title and character item-slot/mana tail
are now live too, and the entire 883-node caller is exhaustively crosswalked.

### Recorded boundaries (the item LIST render + nav — increment 31)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `c.Y:()V` menu arm | `process_input_actions` inventory nav | R10 ambiguity | The `current_menu_id` 19/21/23/24/25 arms mutate an obfuscation-COLLIDED category scalar (`HG.a`, shared in CFR with the `menus:[[S` array + `current_menu_id:S`) and call the boundary `menu_action` (`HG.q`) use/drop/examine/equip dispatch (14/15/27/13/22). Needs bytecode field disambiguation. |
| `HG.a:(S)Z` id 19/20 | `menu_layout` item-row builder | menu subsystem | The inventory item-ROW model (icons + names via `localized_text` + counts) is built by `build_menu_strings`/`menu_layout` for menu id 19/20 — a boundary since inc-5. The item list PAINTS through `paint_menu`'s measured/icon arms (boundaries since inc-6). |
| `HG.q:(I)V` inventory arms | `menu_action` | `c` sim | The New-Game/open-inventory/container/use/drop/equip dispatch — deferred since inc-7. |

### New owner field (R4) + symbols

`GameShell` gained `screen_tabs_visible` (`HG.d:Z`, **D49** — a DISTINCT boolean field
from the `HG.d:I` paint cursor `paint_last_drawn_row`; Java `if (HG.d)` forces the boolean
identity). Behavioral home (not `symbols.toml`); `false` at `<clinit>`, so the base chrome
renders untabbed. Newly in `symbols.toml` (**518** members): `item_count`, `player_stat`,
`take_item`, `remove_item_slot`, `paint_screen_chrome`.

### Increment 30 verification

- **Inventory opcodes over the one owner** (`canvas.rs`, hermetic): give a stackable item
  into the single `inventory` table; opcode 68 queries `count >= threshold` (R3 threshold
  control); opcode 69 takes N — the stack count DECREMENTS over the one owner and
  `item_count` reflects it (HUD/screen read the same owner, no mirror); the full-stack take
  VACATES the slot over the one owner through the deep `remove_item_slot` pure-removal path
  (`bl=true`; ported inc-38-A — was a should-panic boundary through inc-37); opcodes 70/71/72
  read `player_state`.
- **The gold-count chrome** (`world_paint.rs`, hermetic): `paint_screen_chrome` paints a
  non-blank frame and the `"" + w[46]` gold count through the substitute face; **R3** — more
  gold digits paint strictly more F[5] ink (the render is load-bearing on `player_state[46]`,
  retiring the inc-27 boundary).
- **Regression** — `cargo test --workspace`, `clippy --workspace -D warnings`,
  `fmt --check`, `numeric-shape`, `symbols` (518), `originals-verify`, `native-smoke`,
  `first-ingame-frame` all green.

## Increment 31 (Phase 3)

**THE INVENTORY ITEM LIST — the item-row render + navigation over the ONE owner.**
Increment 30 landed the inventory data path + screen chrome but left the item LIST
render/nav a boundary (it routes through the menu subsystem). This increment retires that
boundary: the full "open inventory → the list paints → navigate → use updates the one
owner" path works through the real `c.Y` controller.

### The R10 disambiguation (the flagged blocker) — RESOLVED

The `c.Y` inventory arm and `build_inventory_menu` (`HG.b:()V`) read an obfuscation-collided
`HG.a` scalar. In the CFR/jadx decompile three `HG.a` members collide by obfuscated letter;
`javap -c -p` on the baseline jar (sha `284d5a…`, `builds.toml` `handygames_en_v10`)
disambiguates them by JVM **descriptor** at each `getstatic`/`putstatic`:

| Field | Descriptor | Semantic |
| --- | --- | --- |
| `HG.a:S` | `S` | `current_menu_id` (already named) |
| `HG.a:[[S` | `[[S` | `menus` (already named) |
| **`HG.a:I`** | **`I`** | **`inventory_category`** — the collided owner the inventory arm reads (18× in `c.Y`), cycled 0..=5 by the category LEFT/RIGHT keys, selecting which `inventory[cat]` table + per-category def table are walked |

So the `c.Y` inventory arm's category scalar is `HG.a:I` (the `int`), NOT `menus`/`current_menu_id`. Recorded in `symbols.toml` (MEDIUM) + `NAMING.md`.

### The item-row builder + name (`shell_menu.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `HG.b:()V` | `build_inventory_menu` | **ported** | The menu-19 content builder wired into `menu_layout` case 19 (keep-selection = true). Each occupied `inventory[category]` slot (`col 4 != -1`) becomes a type-105 item row `[def[0], 12, 105, itemRef]` (the `itemRef` OR-ed with `0x8000` in categories 0/1 when `item_requirement_met` is false); each empty slot a blank type-4 row. Sets `info_title` = `localized_text(232+cat)`, `screen_tabs_visible`, `screen_header_sprite` (`c.am` = 126); category 2 first runs `reconcile_category2_stacks`. |
| `a.a:([I)String` | `entity_display_name` | **ported** | `localized_text(entity_descriptor(slot)[0])` + the `def_g` prefix/suffix (the `0x20000` modifier flag). `entity_descriptor` (`c.a:([I)[I`) made `pub(crate)`. |
| `c.a:([I)Z` | `item_requirement_met` | **ported** | The col-8 attribute-requirement check (`player_stat(4|5) >= required`). |
| `c.t:()V` | `reconcile_category2_stacks` | **ported** | Clamp the category-2 stacks against the `player_state[53]` ammo budget via `take_item`. |

### The item-row paint (`shell_paint.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `HG.a:(Graphics;String;ZII)I` | `paint_item_row` | **ported (+1 boundary)** | The type-105 row: icon (sprite 150 frame `entity_descriptor(slot)[2]`) + name (`entity_display_name`, recomputed from the one owner) + a stackable `"<n>x"` count + the equip-highlight colours. Wired into `paint_menu` case 105 and `measure_menu_height`. The menu-21 (`a.d` master-list) arm is a boundary. |
| `HG.a:(Graphics)V` case 6 | `paint_menu` framed-overlay arm | **ported** | The inventory/character screen CHROME row: `paint_screen_chrome` (retired inc-30) + the footer hint. Retires the inc-6 paint-menu case-6 boundary for this screen. |

### The `c.Y` category-nav + `menu_action` USE (`input.rs`, `shell_menu.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.Y` id-19 arm | `inventory_input_arm` | **ported** | LEFT/RIGHT (`a(61)`/`a(62)`) cycle `inventory_category` + rebuild; the four soft actions (USE 110 / EQUIP 111 / EXAMINE 112 / DROP 114), gated on `test_context(6)` (`HG.b(6)`), resolve the row's item (`selected_item_ref` = `HG.c:I`, `info_subject_item` = `HG.b:[I`) and dispatch `menu_action`. |
| `HG.q:(I)V` case 14 | `menu_action` USE | **ported** | `use_inventory_item(category, ref)` + rebuild. A clock is threaded through `menu_action`/`select_menu_row`/`menu_input_arm`/`message_box_input` (D40 — the consumable effect reaches `request_sound`). |
| `c.d:(II)V` | `use_inventory_item` | **ported, per-node** | Complete category dispatch: weapon/off-hand toggle with effects/sounds, consumable effect plus stack/quickslot cleanup, standalone/packed spell slots, ammo toggle, and the post-use requirement revalidation/warning loop. All 787 Java nodes are crosswalked against the 1,027-node Rust body; no production omission was found. |

### Recorded boundaries (increment 32)

| Source | Semantic | Boundary | Notes |
| --- | --- | --- | --- |
| `HG.q:(I)V` 13/15/22/27 | DROP / TRADE / EXAMINE dispatch | **all ported** | 27 (`build_item_detail_page`, inc-37), **13** (DROP → `remove_item_slot`, inc-38-A + the stackable spinner, inc-39-A), **22** (TRADE/sell/give, inc-39-A), and **15** (`c.f()` active-quickslot USE → `build_quickslot_name`, inc-40-A) are all ported — the inventory-action dispatch is closed. |
| `c.a:(IIZ)Z`, `c.a:(IIZ)V` | can-equip / apply-equip | equip sim | The weapon/off-hand/spell/ammo equip effect. |
| `c.Y` menu 21/23/24/25 | container/shop + settings-page nav | menu subsystem | The container/shop (21) and settings pages (23 `stats_page`, 25 `HG.h`) still reach unported content builders. |

### New owner fields (R4) + symbols

`GameShell` gained `inventory_category` (`HG.a:I`) + `selected_item_ref` (`HG.c:I`); `GameCanvas`
gained `screen_header_sprite` (`c.am:I`, a behavioral home — low). Newly in `symbols.toml`
(**524** members): `inventory_category`, `selected_item_ref`, `paint_item_row`,
`apply_consumable_effect`, `item_requirement_met`, `reconcile_category2_stacks`. The
pre-mapped `build_inventory_menu`/`entity_display_name`/`use_inventory_item` are now ported
(Rust names aligned to the ledger).

### Increment 31 verification

- **The headline** (`tests/inventory_list.rs`, real `_originals`): boot in-game over the real
  `/a`/`/i`/`/c`/`/d` + `EN.*.lng`, give the player real items in the one owner, open the
  inventory (`set_menu_state(19)` → `build_inventory_menu`). Asserts (R3): the type-105 rows
  build with `field0 == def[0]` (perturb: a slot's def index); `entity_display_name` resolves
  via `localized_text` (string equality); the list paints row-fill + name ink and MORE items
  paint strictly MORE (perturb: the empty inventory / blanking the language slots drops the
  ink); `navigate_down`/`up` move the selection; and `use_inventory_item(2, 0)` DECREMENTS the
  stack over the one owner.
- **The input path** (same file): through the real `c.Y` controller — inject the resolved
  action edge (`action_state[row] = 5`) — RIGHT/LEFT cycle `inventory_category`, and USE (110)
  on a category-2 consumable decrements the stack via `c.Y → menu_input_arm →
  inventory_input_arm → menu_action(14) → use_inventory_item`.
- **Regression** — `cargo test --workspace`, `clippy --workspace -D warnings`,
  `fmt --check`, `numeric-shape`, `symbols` (524), `originals-verify`, `native-smoke`,
  `first-ingame-frame` all green.

## Increment 32 (Phase 3)

**THE DIALOGUE CHOICE LIST + the message-box dialogue opcode 2 — the branching
conversation.** Increment 29 landed the conversation display + advance but left the
CHOICE list a boundary (D48). This increment retires it: a script appends choice
options (opcode 49), the choice list PAINTS (`c.s`) over the conversation, the player
navigates it (`c.U` choice-mode arms), and FIRE selects → the interpreter takes the
chosen branch (opcode 51). The message-box dialogue opcode 2 pops a box mid-dialogue
and the `menu_action` soft-key arms resume the blocked slot with the player's answer.

### `run_script_action` — the choice + message-box opcodes (`canvas.rs`)

| Opcodes | Action | Status |
| --- | --- | --- |
| 49 | append a dialogue choice option (`choice_append` / `c.f`) | **ported** |
| 51 | choice branch: `if az == n4 goto n5` (`conversation_choice_index`) | **ported** |
| 2 | pop a message-box dialogue line (yes/no 103/104 or ack 105) + block the slot | **ported** |
| 41 | the equip/travel-confirm box → `menu_action` 100/102 map-teleport | boundary |
| 55 | the LP-training reposition (also reads `az`) | boundary |

The whole operand-DECODE switch was already ported (inc-29), so a boundaried opcode
still decodes correctly before the panic.

### The CHOICE list — model, paint, input

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.f:(I)V` | `choice_append` | **ported** | opcode 49: `choice_append_string(dialogue_text(n))`. |
| `c.a:(String)V` | `choice_append_string` | **ported** | word-wrap (font 2, `r - (b[1683]+16)`) into a `String[]` block, `addElement` to `conversation_choices` (D45). |
| `c.s:(Graphics)V` | `paint_conversation_choices` | **ported, per-node crosswalk** | each block's bullet (153) + text (region 10, font 2), the `F[13]` highlight on `az`, the trailing 154 chevrons. Wired into `paint_conversation` (`c.u`) B branch (portrait 126 header + `localized_text(174)` + scroll indicators). |
| `c.U:()V` choice arms | `conversation_choice_up`/`_down` | **ported** | the `a(55)`/`a(60)` B-mode arms: move `az` with the faithful scroll bookkeeping (`i`, `G`, `z`, `au`), wrap at the ends. Retires the two `c.U` choice-scroll boundaries. |

### The message-box dialogue resume (`canvas.rs`, `shell_menu.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.c:(III)V` | `set_dialog_context` | **ported** | stash the resume `M`/`R`/`ag`. |
| opcode 2 | message-box dialogue line | **ported** | `set_dialog_context(n,0,0)` + block `[0]=2` + `show_message_box_localized(n4,n5, 103/104 or 105/105)`, yield. |
| `HG.q:(I)V` 103/104/105 | `menu_action` dialogue resume | **ported** | push the yes(1)/no(0) answer onto slot `M`'s eval stack (`k[M][k[M][9]++]`), re-arm `k[M][0]=1`; 105 = re-arm only. |
| `HG.q:(I)V` 100/102 | `menu_action` travel-confirm | boundary | opcode 41's OK arm — `c.g(z,g)` resume + `a.a(...)` map-teleport (same subsystem as opcode 45). |

### R4 — the one `az` owner (D45/D48 findings)

`c.az:I` is a SINGLE `int` field (verified by `javap` — the inc-29 "distinct static"
hedge in the `conversation_choice_index` doc was over-conservative). It is the ONE
owner the choice nav (`c.U`) writes, the choice paint (`c.s`) highlights, and opcode 51
reads to take the branch — no mirror (R4). Opcode 51 (choice compare) is ported, SPLIT
from opcode 55 (LP-training) which shares `az` but reaches the reward/item tables.

### New owner fields (R4) + symbols

`GameCanvas` gained the message-box RESUME homes (behavioral, D-note, not
`symbols.toml`): `dialog_resume_slot` (`c.M:I`, DISTINCT by `javap` descriptor from
`c.M:[I` the story flags), `dialog_resume_r` (`c.R:I`), `dialog_resume_ag` (`c.ag:I`).
Newly in `symbols.toml` (**528** members): `choice_append`, `choice_append_string`,
`paint_conversation_choices`, `set_dialog_context`.

### Increment 32 verification

- **THE BRANCHING-CONVERSATION HEADLINE (real `_originals`)** `tests/dialogue_choice.rs`
  `a_branching_conversation_paints_choices_navigates_and_takes_the_branch`: a script
  `[49 choiceA, 49 choiceB, 50 prompt, 51 az==1→branch, 34/17/34]` opens a conversation
  with two real `.lng` choices; RIGHT (`c.Y`→`c.U`) enters choice mode; the choice list
  PAINTS through the true `c.f → c.d → c.u → c.s` entry (F[5] ink **1325 vs 1079**
  blanked, **R3**); DOWN through `c.U` moves the selection 0→1; FIRE → `c.H` re-arms the
  slot and the interpreter runs opcode 51 → the az==1 branch (global **77**), while the
  control selecting az=0 takes the other branch (global **33**). Each assertion proven
  red by a perturbation (the text draw, opcode 51, the DOWN nav).
- **THE MESSAGE-BOX DIALOGUE (real `_originals`)** same file
  `a_scripted_message_box_resumes_the_slot_with_the_players_answer`: a script
  `[2 yes/no, 18 pop-jump-nonzero, 34/17/34]` pops a box that blocks the slot; the LEFT
  soft key (`a(80)`→`menu_action(103)`) pushes YES→the nonzero branch (global **77**),
  the RIGHT soft key (`a(85)`→`menu_action(104)`) pushes NO→the zero branch (global
  **33**). **R3** proven red by neutering the pushed answer.
- **Regression** — `cargo test --workspace`, `clippy --workspace -D warnings`,
  `fmt --check`, `numeric-shape`, `symbols` (528), `originals-verify`, `native-smoke`,
  `first-ingame-frame` all green.

## Increment 33 (Phase 3)

**THE CAMPAIGN-TRIGGER OPCODES — a scripted trigger advances the story.** Increments
29/30/32 built the interpreter's control flow, globals, flags, trigger toggles,
dialogue, inventory queries, and choices. This increment ports the CAMPAIGN-DRIVING
opcodes — the ones that change the level, grant rewards, and flag quests — over the
already-ported subsystems, retiring each `script_opcode_boundary` as its subsystem
lands.

### `run_script_action` — the campaign opcodes (`canvas.rs`)

| Opcodes | Action | Status |
| --- | --- | --- |
| 45 | MAP TELEPORT — `dispatch_trigger(10,…,true)` leave-triggers + `configure_map_load` + arm the load task, end the script | **ported** |
| 46 | player FACING — `w[30] = n4` + the `a.e` door-facing override the next map's spawn consumes | **ported** |
| 48 | entity col-12 low-short reset (`q[n4][12] &= 0xFFFF0000 \| 0xFFFF`) | **ported** |
| 64/65 | REWARD / debit a player stat over the one `player_state` owner (`apply_stat_delta`) | **ported** |
| 80/81 | QUEST objective start/advance / complete over the one `quest_table` owner (`c.s:[[I`, R6) | **ported** |
| 39/40/42/43/44/47/74 | entity SPAWN/despawn/move sim | boundary |
| 66/67 | give / has-item (deep `c.b:(I[I)Z` add over the instance tables + `a.d` link) | boundary |
| 54 | LP-training (deep reward/item tables) | boundary |
| 75 | quest-objective HUD marker (`c.f`/`c.g` region + the obf-collided `Q`) | boundary |
| 41 | travel-confirm box (String message-box variant + `menu_action` 100/102 resume — UNBLOCKED by 45's subsystem, still a boundary) | boundary |

The whole operand-DECODE switch was already ported (inc-29), so every boundaried
opcode still decodes correctly before its precise panic.

### The clock threaded through `dispatch_trigger`

Opcode 45 fires the type-10 map-leave triggers with `bl = true` — the immediate inline
`run_script_action`, which needs the injected `Clock` (the conversation grace timer).
[`dispatch_trigger`] gained a `clock` parameter (retiring its inc-24 `bl=true`
boundary); the parameter is threaded through `player_move_tick` (`c.Z`) and the
`world_step` (`c.ag` case 6) call site. The movement post-move scans still pass
`bl = false`, so the clock is unused on that path, but the signature must carry it (a
strict-transliteration shape — the `#[allow(clippy::too_many_arguments)]` documents
the 8-arg arity as `c.a:(IIIIIZ)Z` + the injected clock).

### New owner fields (behavioral homes, D-note, not `symbols.toml`)

- `World::door_facing` (`a.e: I`, `<clinit>` init -1) — the DOOR-FACING override.
  Opcode 46 is its writer; `teleport_player` (`c.m71f`) is its ONE reader
  (`if (a.e >= 0) { w[30] = a.e; a.e = -1; }`) — the inc-23 **D28 collapse of that
  read is retired** so the owner is not a write-only mirror (R4). DISTINCT static from
  the method `a.e` and the `a.e: [[I` def table (obf collision).
- `GameCanvas::quest_table` (`c.s: [[I`, `new int[19][4]`) — the QUEST/journal state,
  now allocated in `alloc_core_arrays` (`c.z`, retiring its inc-24 "unmodeled" note).
  Opcodes 80/81 are its ONE writer (R6, no runtime overlay). Row cols: `[0]` low-short
  status (0 none / 1 active / 2 done), high-short objective id; `[1]` current value;
  `[2]` span. DISTINCT `int[][]` static from `c.s:[I` (`enemies_killed_mask`) and the
  `c.s:I`/`c.s:Z` scalars — the 2-D access pins it.

### Increment 33 verification

- **THE CAMPAIGN-TRIGGER HEADLINE (real `_originals`)** `tests/campaign_trigger.rs`
  `a_trigger_script_rewards_flags_a_quest_and_changes_the_map`: a real New-Game
  character standing on the real map-71 build runs the script `[64 reward+25,
  80 quest-3-start, 45 teleport→map 5]` through the TRUE dispatch (`run_scripts` →
  `run_script_action`). Observed: gold **50→75** (reward over the one `player_state`
  owner), quest 3 status **0→1** active (over the one `quest_table` owner), and the
  load task armed for **map 5 ≠ 71** (the level genuinely changes) with spawn (4,6)
  configured over the ported `configure_map_load`. **R3**: an in-test control over a
  NEUTERED script (reward 0 / no quest / no teleport) leaves every owner untouched
  (gold 50, quest clear, load task idle, pending map at -1); a demonstrated
  perturbation (opcode 45 not arming the task) turns the gate red.
- **The interpreter unit tests** (`canvas.rs`, hermetic): opcode 45 arms the task for
  the new map + retires the slot; opcode 46 sets `w[30]` and the `a.e` override; 64/65
  raise/lower gold over the one owner (R3 pair); 80 starts and 81 completes quest 3
  over the one owner; the boundary test now targets opcode 39 (still an unseen spawn
  boundary — proof nothing is silently dropped).
- **Regression** — `cargo test --workspace`, `clippy --workspace -D warnings`,
  `fmt --check`, `numeric-shape`, `symbols`, `originals-verify`, `native-smoke`,
  `first-ingame-frame` all green.

## Increment 34 (Phase 3)

**THE TRAVEL-CONFIRM BOX — the door/travel flow end to end.** Increment 33 landed
opcode 45 (the map-teleport subsystem) and left opcode **41** a precise boundary. This
increment retires it: a script hits 41 → a travel-confirm message box opens and blocks
the slot → **OK** resumes the deferred script and fires the same map-teleport as 45 →
**Cancel** dismisses with no teleport. The `menu_action` (`HG.q`) OK/Cancel arms 100/101
are ported alongside, retiring the last `menu_action` boundary those two arms crossed.

### `run_script_action` — opcode 41 (`canvas.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| opcode 41 (`c.g:([II)V` case 41) | travel-confirm box | **ported** | `set_dialog_context(n4,n5,n6)` (M/R/ag = dest map / spawn x / spawn y); build the confirm prompt from the localized destination name (`w[11]` selects `HG.a(84)`/`(85)`/`(85)+" "+(86)`, header `315+n4` / `315+w[11]` / `a.s==2?435:436`); `show_message_box(string, HG.a(n10), 100, 101)` (the String variant `c.a:(Ljava/lang/String;Ljava/lang/String;II)V`); block the slot (`[0]=2`); record the pending resume slot (`z=nArray; g=n`); yield. |

The operand DECODE for 41 (short + byte + byte, shared with 45) was already ported
(inc-29), so the arm decoded correctly before this increment's panic.

### `menu_action` — the travel-confirm resume (`shell_menu.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `HG.q:(I)V` case 100 | travel-confirm **OK** | **ported** | `z[0]=1` (re-arm) → `run_script_action(z,g)` (RESUME the deferred script) → clear `z/g` → `dispatch_trigger(10,…,true)` + `configure_map_load(M,R,ag,false)` + arm the load task — the same map-teleport as opcode 45. |
| `HG.q:(I)V` case 101 | travel-confirm **Cancel** | **ported** | `if z!=null { z[0]=0; z=null; g=-1; }` (free the slot, NO resume) + `t=false` (dismiss). No teleport. |
| `HG.q:(I)V` case 102 | sibling-confirm OK | boundary | a DISTINCT confirm's OK arm (`configure_map_load(M,R,ag,true)`, no resume). A different, still-unported box arms it; not opcode 41's box. |

**The soft-key numbers (bytecode, R10).** Opcode 41's box arms soft keys **100 (OK,
LEFT) / 101 (Cancel, RIGHT)** — `c.a(string, header, 100, 101)`. The inc-33
recommendation's "100/102" was imprecise: case 102 is a separate sibling confirm's OK
arm (it teleports with the `use_saved_spawn=true` flag), NOT opcode 41's Cancel. The
real Cancel is case **101** (dismiss, free the slot, no teleport). Ported per the
bytecode, not the doc name.

### R4 — one owner for the `z`/`g` resume statics

Java carries the pending confirm as two `c` statics: `c.z:[I` (a reference to the
blocked slot's register array) and `c.g:I` (the slot index). They are always set
together (`z=nArray; g=n`, where `nArray == active_scripts[n]`) and cleared together
(`z=null; g=-1`), so `z` is a pure ALIAS of `active_scripts[g]` — never independent
state. The transliteration folds them into ONE new owner `GameCanvas::travel_resume_slot:
i32` (init -1 = no pending; `z==null` is `slot==-1`, `z` derives as
`active_scripts[travel_resume_slot]`). TRANSIENT session/UI state — NOT save-wire (lane-b
owns the save wire). Both obf identities are now in `symbols.toml` (`c.g:I` →
`travel_resume_slot`, `c.z:[I` → `travel_resume_regs`, the derived alias), disambiguated
by descriptor from the many collided `c.g`/`c.z` members. The M/R/ag teleport context
reuses the one `dialog_resume_slot`/`_r`/`_ag` owner (shared with opcode 2's dialogue
resume — one owner, dual purpose, R4).

### Increment 34 verification

- **THE TRAVEL-CONFIRM HEADLINE (real `_originals`)** `tests/travel_confirm.rs`
  `a_travel_confirm_ok_teleports_and_resumes_while_cancel_does_not`: a real New-Game
  character on the real map-71 build runs `[41 dest=5 spawn(4,6), 34 global0=77]` through
  the TRUE dispatch. Opcode 41 opens the box (`in_message_box`, soft keys 100/101, slot
  blocked `[0]=2`, `travel_resume_slot=0`, M/R/ag = 5/4/6) with NO teleport yet.
  **OK** (LEFT soft key `a(80)` → `message_box_input` → `menu_action(100)`): the box
  dismisses, the deferred opcode 34 RUNS (global **0→77**, proving the resume), the slot
  retires, and the load task arms for **map 5 ≠ 71** (a genuine level change) with spawn
  (4,6). **Cancel** (RIGHT soft key `a(85)` → `menu_action(101)`): the box dismisses, the
  global stays **0** (no resume), the slot frees, and the load task stays **idle** (no
  teleport, pending map at -1). **R3**: the OK-vs-Cancel contrast `assert_ne!`s both the
  resume (global) and the teleport (load task); two demonstrated perturbations — OK not
  resuming (global stays 0) and Cancel teleporting (load task armed) — each turn the gate
  red, then reverted.
- **Regression** — `cargo test --workspace`, `clippy --workspace -D warnings`,
  `fmt --check`, `numeric-shape` (incl. `--check`), `symbols`, `originals-verify`,
  `native-smoke`, `first-ingame-frame` all green.

## Increment 34-B (Phase 3)

**THE SAVE-GAME ROUND TRIP — a whole campaign persists to, and restores from, one
MIDP RMS slot.** Increment 2 ported the `HG` RMS transport (the record layer +
the `DataOutput`/`DataInput`-over-`ByteArray` primitives) and `c.ac`
(`load_save_times`). This increment ports the `c` methods that DRIVE that
transport with the campaign's real owner tables, closing the save/load loop.

Note: the task framing named a `RMSBackup` class and `c` save/restore methods.
Per `CLASS_MAP.md`, `RMSBackup.class` exists in no official build — save/load
lives in `HG` (the RMS transport, already ported) plus these three `c` methods.

### `campaign_save.rs` — the save/load orchestration (`c`)

| Method | Obf | jadx | Ported fn | Shape (R8) |
| --- | --- | --- | --- | --- |
| serialize campaign → slot | `c.e:(I)Z` | `m133e` | `save_game` | `[i2s,iand,i2s,ishl,iand,ior,iinc,iinc,iinc]` |
| restore campaign ← slot | `c.d:(I)Z` | `m134d` | `load_game` | `[iinc,iinc,iinc]` |
| slot store exists? | `c.o:(I)Z` | — | `save_slot_exists` | `[]` |

The exact save wire, resolved from the `c.e`/`c.d` **bytecode** (`javap -c c`,
reading each `getstatic`/`putstatic` descriptor — the CFR/jadx single letters
collide heavily per descriptor and are NOT trusted): an 8-byte `writeLong`
timestamp (`c.d:J` for the autosave slot 3 / `c.a:J` otherwise), then ten
`int[]` tables via `HG.write_int_array` — `w`=`player_state`, `D`=`progress_mask_d`,
`n`/`O`/`K`=`level_bitmask_{n,o,k}`, `s`=`enemies_killed_mask`,
`t`/`M`/`J`/`p`=`level_bitmask_{t,m,j,p}` — then the `a:[[[I` `inventory[6][15]`
rows and the `s:[[I` `quest_table[19]` rows. `load_game` reads them back in the
same order (reallocating `inventory` = `new int[6][15][]` and `quest_table` =
`new int[19][]`) after discarding the leading `readLong` timestamp; the timestamp
is write-only from the restore's view (only `c.ac` reads it, for the load menu).

**R5 (one owner rides the wire whole):** every field on the wire is an EXISTING
`Game` owner — no new struct fields were added. The wire carries the full
persistent surface (player record, per-level progress/kill bitmasks, six-category
inventory, quest table) and nothing transient (message-box resume, camera, input
flags are reconstructed on load, never written — the original does not write
them).

**R10 (reject malformed persisted data):** `load_game` reads through the
`Result`-returning `HG.read_int_array`; a truncated/corrupt record (EOF mid-array,
or a negative/oversized length short) or a null load stream fails cleanly to
`false` (the caught Java `Exception`) — never a clamp, never a panic. Faithful to
the original, a partial record leaves the already-read owners overwritten before
the `false` (the reads assign as they go); this is the Java behavior, not a
coercion.

The `w[11] == -1` spawn fix-up (`w[0]` packed from `placement_blobs[0][3..4]`) is
ported with checked access so its (guarded, `try/catch`-caught) array-index
exception maps to `false` rather than a Rust panic; it is dormant on the New-Game
path (`w[11] != -1`). `clear_serialization_streams` (the four-handle null shared
with `c.ac`) is now `pub(crate)` and reused by both save and load arms.

### Increment 34-B verification

- **THE SAVE/LOAD HEADLINE (real `_originals`)** `tests/save_load.rs`
  `a_real_campaign_round_trips_through_an_rms_slot`: a real New-Game character on
  the real map-71 build is mutated through THREE true paths — a WALK
  (`player_move_tick`, from a walkable interior tile: pos **12288→18935** east),
  a REWARD (opcode 64: gold **50→75**), and a QUEST start (opcode 80: quest 3
  status **0→1**) — then SAVED to slot 2, and LOADED into a FRESHLY constructed
  game (the device RMS carried across, as real storage persists across a
  quit/relaunch). EVERY save-wire owner matches the saved game **byte-for-byte**
  (an 8170-byte record). Two extra proofs on the same record: a
  **reference-layout** check (two-implementation flavor) asserts the saved bytes
  equal an INDEPENDENT big-endian re-serialization of the owners; the **R3**
  negative control perturbs each owner family and confirms the comparator goes
  RED — verified live that dropping a single writer field also turns the gate red
  (the reference-layout assert fires), then reverted.
- **MALFORMED REJECTION (R10)** `a_truncated_record_is_rejected_without_panicking`:
  a truncated record, a corrupt length short (32767 elements), and a never-written
  (missing) slot each make `load_game` return `false` without panicking.
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets
  -D warnings`, `fmt --check`, `numeric-shape` (+`--check`), `symbols`,
  `originals-verify`, `native-smoke`, `first-ingame-frame` all green.

### Finding for a follow-up (not this increment)

`GameCanvas::persistent_state` (`game.rs`, annotated `c.s:[[I`) is **dead** (only
its declaration exists — no reader/writer) and its descriptor DUPLICATES
`quest_table`'s real `c.s:[[I`. The save wire correctly uses the live
`quest_table`; `persistent_state` is a latent R4/R14 hazard (a mislabeled mirror
of a wire owner) that should be removed. Left untouched here to keep the `Game`
struct off lane-a's merge path. **RESOLVED in Increment 35-B (below).**

## Increment 35-B (Phase 3)

Two independent hygiene items, both OFF `canvas.rs` (lane-a's merge path).

### Part 1 — the dead `c.s:[[I` mirror `persistent_state` removed (R4/R14)

Proven dead before removal: a whole-`transliteration/` grep for `persistent_state`
found ONLY its declaration at `game.rs` — no reader, no writer, and no allocation
(`GameCanvas` derives `Default`, so the field defaulted to an empty `Vec`;
`alloc_core_arrays` (`c.z`) allocates only `quest_table = new int[19][4]`, and the
save/load wire (`campaign_save.rs`) serializes only `quest_table`). Its descriptor
`c.s:[[I` DUPLICATED the live `quest_table`'s real `c.s:[[I` — a mislabeled mirror
of a wire owner (the old `symbols.toml` evidence even wrongly claimed it was
"serialized in the save payload").

Removed: the `GameCanvas::persistent_state` field (`game.rs`) and its
`symbols.toml` `[[classes.c.field]] s:[[I persistent_state` entry (confidence
medium). The live `quest_table` (`c.s:[[I`, the 19-row opcode-80/81 table) and
`enemies_killed_mask` (`c.s:[I`) were left untouched. `canvas.rs`/`class_init.rs`
needed no change (neither referenced the field). `validate_symbols --check` drops
**532 → 531** named members (one removed member; the gate stays green, and its
`--self-test` still goes red).

### Part 2 — the sprite MIRROR blits ported (retires the mirror half of D23)

The `c.a` private sprite draw (`draw_sprite`) painted only the identity transform;
every non-zero transform was skipped. Verified against the `c.a`
(`IIIIIIIILjavax/microedition/lcdui/Graphics;`) bytecode switch (R8), the MIRROR
family is now ported:

- **transform 0** identity (Nokia manip 0) — unchanged;
- **transform 2** horizontal flip (manip `8192` = `FLIP_HORIZONTAL`) — and the
  destination is MIRRORED about the anchor to `x - frame_w - off_x` (the `n6==2`
  block; the other cases keep `x + off_x`);
- **transform 1** vertical flip (manip `8372` = `FLIP_HORIZONTAL | ROTATE_180`);
- **transform 3** both (manip `180` = `ROTATE_180`).

The mirror is implemented in the shared 2D blit primitive
(`gothic_me::graphics::Graphics::blit_transformed`, one owner reused by
`draw_image` and the new `draw_image_flipped`; native and WASM share it, R14): a
flip reads the source columns (`flip_h`) and/or rows (`flip_v`) from the far end.
`draw_sprite` computes the per-orientation destination anchor and whole-atlas
drawImage offset exactly as the `clipRect` / `drawImage` / `setClip` sequence in
`c.a`, then blits the atlas mirrored under a clip that exposes only the frame.

**Still gated (a precise, written boundary):** the ROTATION transforms (`4..7`,
manip `90/270/16654/16474`) transpose the frame (an `s`/`s7` swap) and the scale
block (`i8|i9 != 0`) — their transpose/anchor is pinned against the reference
before implementation, never guessed. The TILE flip/rotate orientations
(`render_tile` / `render_tiles_to_buffer`, D38) and the model-part flip
(`model.rs`, `b4 < 0`) are a DIFFERENT draw method and were NOT touched — they
stay reference-gated.

**Pixel gate (R3 + a two-implementation flavor)** `tests/sprite_flip.rs`: an
asymmetric reference atlas is blitted with each mirror transform; the painted
frame is located by scanning its target for painted pixels (NOT by trusting the
port's placement formula) and asserted pixel-exact against an INDEPENDENT in-test
column/row reversal of the identity blit. Proven RED two ways: an in-file
`red_proof_*` test perturbs one expected column and confirms the comparator
catches it, and — verified live — perturbing one cell of the identity reference
turns the main gate's hflip assertion RED (then reverted).

**Coverage gap (named):** the pixel gate synthesizes the atlas and region row, so
it isolates the blit ARITHMETIC; it does not drive the live frame-region loader,
and it cannot see the rotation transforms (still gated). A solid-colour frame
cannot reveal a mirror, so `world_paint`'s `render_entity` test only proves the
render path REACHES the ported flip (paints on-screen) — the exact reversal lives
in `sprite_flip.rs`.

## Increment 35-A (Phase 3)

**THE EQUIP (wear/wield) ITEM ACTION — completing `use_inventory_item`.** Increment 31
ported the inventory item LIST and the USE action's CONSUMABLE arm (`c.d:(II)V` case 2),
leaving the weapon/off-hand/spell/ammo EQUIP effect a recorded boundary. This increment
ports that boundary end to end over the ONE inventory/`player_state` owner: pressing USE
(device action 110) on an equippable item WEARS/wields it.

### `canvas.rs` — the equip subsystem (`c`)

| Method | Obf | jadx | Ported fn | Shape (R8) |
| --- | --- | --- | --- | --- |
| use/equip an item by category | `c.d:(II)V` | `m65d` | `use_inventory_item` (completed) | `[i2s,iand,i2s,ishl,iand,ior,isub,ior]` |
| meets the equip requirement? | `c.a:(IIZ)Z` | `a` | `can_equip` | `[i2s,iand,i2s,ishr]` |
| apply/remove the equip effect | `c.a:(IIZ)V` | `m69a` | `apply_equip_effect` | `[]` |
| the item's stat contributions | `c.c:([IZ)V` | `c` | `apply_item_stat_effect` | `[iand,i2s,ishr,i2s,ishl,iand,ior]` |

**The equip toggles (all over the one `c.w` = `player_state` owner):** category 0 wields a
weapon into `w[42]` (clearing the ammo slot `w[45]`), 1 wears an off-hand into `w[41]`, 3
binds a spell into the two-half `w[43]` pack or the toggle `w[44]` (chosen by
`def_h[slot[4]][10]`), 4 loads ammo into `w[45]` (first unequipping any weapon). An
already-equipped ref clears its slot; otherwise the equip is GATED by `can_equip`
(`c.a:(IIZ)Z` — the col-8 attribute-kind/value requirement vs `player_stat`, with the R9
requirement message box on failure), the previous item's effect is removed, and the new
item is worn with `apply_equip_effect` applying its stat effect. Weapon/off-hand play the
equip sound (`request_sound(12)`/`(11)`). After the switch — for EVERY category — a
re-validation loop drops any worn weapon/off-hand the stat change left below its
requirement and warns once through the R9 message box (`show_message_box`).

**The stat effect (`apply_item_stat_effect`, `c.c:([IZ)V`):** the flat armour bonus
(`entity_descriptor` cols 11..=13 → `w[27..=29]` when flag `0x80`) and the item's
socketed-rune (slot cols 6/7 via `def_g`) + inherent (def cols 5..=9) stat effects, each
through the ported `apply_stat_delta` (`c.a:(IIZZ[I)V`) with the magnitude negated on
removal — so taking an item off exactly reverses wearing it.

**R4 (one owner, no new mirror):** every mutation is on an EXISTING owner — the equip
slots and stats live in `player_state` (`c.w`), the worn ref indexes the one `inventory`
(`c.a:[[[I`). **No struct field was added** (kept `game.rs` off lane-a's merge path). The
effect scratch (the `c` static `int[7]`, cleared before every use and read only within
`apply_item_stat_effect`) carries no cross-call state and is modelled call-local — a
faithful representation of a reused scratch buffer, not a split of a semantic global.

**R8 (faithful arithmetic):** the two-half `w[43]` spell pack and the col-8 requirement
unpack use `i16`-narrowing (`as i16 as i32`) + `ishl`/`ishr` (arithmetic) + explicit
`0xFFFF`/`0xFFFF_0000` masks; the armour add/subtract and the negated magnitude use
`wrapping_*`. Verified against the CFR `d(int,int)`/`a(int,int,boolean)`/`c(int[],boolean)`
bytecode (the jadx `m65d`/`m69a` renames are collision artifacts; CFR preserves the real
`a`/`c` names — the two `c.a:(IIZ)` methods are kept apart by return descriptor `Z` vs `V`).

### Increment 35-A verification

- **THE EQUIP HEADLINE (real `_originals`)** `tests/inventory_list.rs`
  `equipping_armour_through_the_c_y_controller_mutates_the_one_owner_and_stats`: a real
  New-Game character is given a real armour item (a `def_p` row with an observable
  cols-11..=13 bonus and empty effect cols 5..=9). Pressing USE (device action 110) drives
  the true `c.Y` controller → `process_input_actions` → `menu_action(14)` →
  `use_inventory_item`, which wears it: `w[41]` takes the ref AND `w[27..=29]` gains exactly
  the armour bonus, over the one owner. Pressing USE again takes it off, reverting the whole
  `player_state` **exactly**. **R3** negative control proven RED by neutering the case-1
  mutation (`w[41]` unchanged) — the `w[41] == 0` assert fires — then reverted, tree clean.
- **The weapon arm** `equipping_a_weapon_toggles_the_weapon_slot_over_the_one_owner`: USE on
  a category-0 weapon wields it into `w[42]` and clears a stray ammo ref in `w[45]`, then
  un-wields it — through `use_inventory_item` directly.
- **No regression** to the inc-31 list/nav/consumable-USE gates (the post-equip loop is a
  safe no-op when the equip slots are empty/valid, as after the New-Game reset).
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets -D warnings`,
  `fmt --check`, `numeric-shape` (+`--check`), `symbols` (all 535 members resolve to real
  `(obf, descriptor)` pairs, incl. the three new ones), `originals-verify`, `native-smoke`,
  `first-ingame-frame` all green.

### Left as a boundary (EXAMINE) — recommended inc-36

EXAMINE (device action 112 → `menu_action(27)`) is NOT a message box: the bytecode pushes
the screen stack and opens **menu 24, the item-DETAIL screen** (`set_menu_state(24)` →
`build_menu_strings` → the `HG.f` content builder). Porting it faithfully needs three
things this increment cannot land: (1) two new `GameShell` fields — `f31b` (the detail
value-line cursor) and `f27d` (the detail/container nav flag) — which live in `game.rs`,
lane-b's file this cycle; (2) the item-detail line builders `append_info_line`
(`HG.a:(String,String,Z)V`, which reaches the still-boundaried list-content word-wrap
`HG.a:(String,Font,II)[String`) and `append_info_lines` (`HG.a:([I[I)V` — the deep
weapon/armour stat-delta-vs-equipped comparison, pulling in the unported combat-stat
cluster `m102a`/`c(III)`/`m104a`/`v`/`m107c`/`o`/`n`/`k`); and (3) the menu-24 paint. Each
is a proper standalone piece. **Inc-36 recommendation:** once `game.rs` is free, port the
menu-24 EXAMINE detail screen — `menu_action(27)` (push + `set_menu_state(24)`), the
`HG.f` builder, `append_info_line`, and enough of `append_info_lines` for the tested item
— asserting the detail screen opens with the item's localized name (`a.m50a`) and lines,
with the stat-delta comparison and word-wrap as sub-boundaries if still deep. (The soft
EQUIP-key `menu_action(13)` world-entity drop/materialize `c.a:(IIIZZ)I` was ported in
inc-38-A; `menu_action(22)` TRADE and the DROP-key `menu_action(15)` `c.f()` quickslot use
remain boundaries — separate future work.)

## Increment 36-B (Phase 3)

**THE REMAINING SPRITE/TILE/MODEL TRANSFORMS — rotations, tile flips, the model-part
flip.** inc-35-B ported the MIRROR family into the shared `gothic_me` blit primitive and
left three documented boundaries: the sprite ROTATIONS (`c.a` transforms 4..7), the TILE
flip/rotate orientations (D38, `render_tile` + `render_tiles_to_buffer`), and the
model-part flip (`c.d` `b4 < 0`). This increment lands all three; only the sprite
scale/shear block stays a (now-precise) boundary.

### The pin — resolving the rotation ANCHOR from the bytecode (no guess)

The reason inc-35-B deferred the rotations: the transpose needs the destination anchor
pinned. The `c.a` 8-int common block (CFR 6247–6309), `c.a(III)` `render_tile` (CFR
1762–1824), and `c.c` `render_tiles_to_buffer` (CFR 2052–2114) are the SAME eight-case
switch. For each rotation it computes a `drawImage` offset (`n30`/`n31`) and SWAPS the
clip dims (`s`/`s7` → `frame_h × frame_w`). Treating the clip rect as the frame's landing
box, exactly ONE source→destination transpose map lands the frame inside it — so the map
is *derived*, not guessed:

| case | manip | `n30`,`n31` (sprite) | pinned map `T[u][v]=A[..]` | `(rev_u,rev_v)` |
| --- | --- | --- | --- | --- |
| 4 | 16474 (`FLIP_V\|ROT_90`) | `-src_y`, `-src_x` | `A[v][u]` (transpose) | `(f,f)` |
| 5 | 270 (`ROT_270`) | `-(H-src_y-fh)`, `-src_x` | `A[v][H-1-u]` | `(t,f)` |
| 6 | 90 (`ROT_90`) | `-src_y`, `-(W-src_x-fw)` | `A[W-1-v][u]` | `(f,t)` |
| 7 | 16654 (`FLIP_V\|ROT_270`) | `-(H-src_y-fh)`, `-(W-src_x-fw)` | `A[W-1-v][H-1-u]` | `(t,t)` |

### Ported

| Method | Ported change | Notes |
| --- | --- | --- |
| `c.a:(IIIIIIIILGraphics)V` `draw_sprite` transforms 4–7 | rotations (was boundary) | New `Xform::Transpose` arm → `Graphics::draw_image_transposed`; clip dims swapped. Retires the D23/D38 sprite-rotation boundary. |
| `c.a:(IIILGraphics)V` `render_tile` `by2` 1–7 | tile flip/rotate (was **D38**) | Now routed through the shared `blit_tile_oriented`. |
| `c.c:(IIII)V` `render_tiles_to_buffer` / `paint_tile_cell` `b3` 1–7 | tile flip/rotate (was **D38**) | Same shared `blit_tile_oriented` (the switch is byte-identical in the reference). |
| `c.d:([I,Graphics)V` `render_model` `b4 < 0` | model-part FLIP_HORIZONTAL (was D23/D38) | Index base `(-b4-1)*7`; clip mirrored about the anchor; `draw_image_flipped(flip_h)`. |
| `gothic_me::Graphics` | `blit_transposed` / `draw_image_transposed` | New shared 2D transpose primitive (native + WASM, R14), sibling of `blit_transformed`. |

### Left a precise boundary (not this increment)

- **The sprite SCALE/SHEAR block (`i8|i9 != 0`, CFR 6312–6369).** NOT a straightforward
  integer scale: `i8`/`i9` are a direction vector routed through `facing` (`c.b(i8,i9)`)
  to pick a rotated FRAME (`n9 += facing*7`), then the frame is painted with a per-line
  SHEAR (`k*i9/i8` offset), a run of 1px-wide identity blits. Its ONLY caller is the
  un-ported 7-int wrapper `c.a:(IIIIIIILGraphics)V` (forwards `i8=n6,i9=n7`); no ported
  call site passes non-zero scale. Left documented (R7 — not a dormant, non-straightforward
  branch) rather than guessed; it is fully pinnable and can be ported when a caller needs it.

### Pixel gate (R3 + two-implementation flavor)

`tests/sprite_flip.rs`: the ROTATIONS are blitted through `draw_sprite_frame_t` and the
painted frame is located AND sized by SCANNING (the swapped `frame_h × frame_w` bbox is an
independent proof the transpose happened), then asserted pixel-exact against an independent
in-test reindex of the identity blit, plus a pairwise-distinct check. `render_tile` is
driven end-to-end over a synthetic one-cell world for all eight orientations (gating the
SEPARATE `blit_tile_oriented` transliteration). `model.rs` `render_model_paints_the_mirrored_part`
uses an asymmetric (green|blue) page to prove the model flip reverses columns AND lands
mirror-about-anchor. **Proven RED** three ways (each reverted): a `red_proof_*` perturbs an
expected cell; flipping case-6 `rev_v` in the sprite port turns the rotation gate red; and
setting the model flip's `flip_h=false` turns the model gate red.

**Coverage gap (named):** the gates synthesize the atlas/region rows and tile world, so
they isolate the blit ARITHMETIC (not the live frame-region/tile loaders); the scale/shear
block is unexercised (boundary).

## Increment 36-A (Phase 3)

**THE EXAMINE ITEM-DETAIL SCREEN (menu 24) — retiring the inc-35-A EXAMINE boundary.**
Increment 35-A ported EQUIP and left EXAMINE a precise boundary: EXAMINE (device action
112 → `menu_action(27)`) opens **menu 24, the item-DETAIL screen** (`HG.f`). This
increment ports it end to end over the ONE inventory/`player_state` owner — pressing
EXAMINE on an item opens the detail screen with the item's localized name and its
stat-delta-vs-equipped lines.

### `menu_action` case 27 + the menu-24 chain (`shell_menu.rs`)

| Method | Obf | jadx | Ported fn | Notes |
| --- | --- | --- | --- | --- |
| EXAMINE dispatch | `HG.q:(I)V` case 27 | `q` | `menu_action` case 27 | push `(current_menu_id, menu_selected_index)`, `set_menu_state(24)`. Retires the inc-35-A boundary. |
| menu-24 content builder | `HG.f:(I)V` | `f` | `build_item_detail_page` | title = `entity_display_name(info_subject_item)`; per-flag lines. Wired into `menu_layout` case 24. |
| one label/value line | `HG.a:(String,String,Z)V` | `a` | `append_info_lines` | word-wraps the label (the already-ported `word_wrap`, `HG.a:(String,Font,II)[String`) into `info_lines`/`info_values`; `z2` sets `info_value_cursor`. |
| weapon/armour stat-delta | `HG.a:([I[I)V` | `a` | `build_item_compare_lines` | requirement (`item_requirement_met`, the `c.m64a` call site) + modifier + **armour** delta lines. (Weapon combat cluster ported in **inc-37**, below.) |
| signed delta suffix | `HG.b:(I)Ljava/lang/String;` | `m15b` | `format_signed_delta` | `" (+N)"` / `" (N)"`. |
| item value | `a.a:([I)I` | `m51a` | `entity_value` (`world.rs`) | base `def[4]` + affix markup. |
| detail-line paint | `HG.a:(Graphics,I)I` | `a` | `paint_detail_lines` (`shell_paint.rs`) | draws `info_lines`/`info_values` (label LEFT / value RIGHT), value in `color_palette[16]` at the `info_value_cursor` else `[5]`. Wired into `paint_menu` + `measure_menu_height` case 108. |

### The R4 field identities (resolved via `javap -p HG`)

The inc-35-A note flagged `f31b`/`f27d` as two NEW `GameShell` fields. The bytecode
descriptors resolve them to ONE new owner and one EXISTING owner (R4 — no mirrors):

| jadx | Descriptor | Owner | Status |
| --- | --- | --- | --- |
| `f31b` | `HG.b:I` | `info_value_cursor` | **NEW** — the highlighted value-line cursor (`<clinit>` -1). |
| `f27d` | `HG.d:Z` | `screen_tabs_visible` | **EXISTING** (inc-30, D49) — the tab-strip flag. `build_item_detail_page` sets it `false`. |
| `f26d` | `HG.d:String` | `info_title` | EXISTING — the panel title. |
| `f32b` | `HG.b:[I` | `info_subject_item` | EXISTING — the EXAMINE subject. |
| `f29a`/`f30b` | `HG.a`/`HG.b:Vector` | `info_lines`/`info_values` | EXISTING (reserved) — first populated this increment. |
| `f33c` | `HG.c:[I` | (call-local `[i32;7]`) | the modifier scratch, cleared before use — no cross-call state (R4). |

Note (D49 correction): `f27d`'s `<clinit>` value is `true` (jadx `= true`), not the
`false` the inc-30 owner defaults to — but the value is **unobserved**: every framed
screen (ids 18..=26) sets `screen_tabs_visible` explicitly before paint, and the main menu
(id 0) uses a different paint path (`paint_menu_background`), so the two are behaviorally
equivalent. Left as-is (out of this increment's scope; noted for a future faithfulness
pass). `f31b`/`f27d` are promoted to `symbols.toml` this increment; the four menu-24
methods and `entity_value` were pre-mapped (Rust names aligned to the symbols semantics,
the inc-31 convention).

### The WEAPON combat-stat cluster — RETIRED (increment 37, below)

`build_item_compare_lines`'s ARMOUR (`0x80`) half is ported end to end (the armour /
protection value + delta vs the worn armour, over the one owner via `apply_equip_effect` +
`apply_item_stat_effect`). The WEAPON (`0x40`) half — the combat-math cluster
(`c.l`/`m102a`/`c(III)`/`m104a`/`v`/`m107c`/`o`/`n`/`k`/`a(IIII)`) — was a `boundary!` inside
the weapon arm through inc-36-A; **increment 37 ported it end to end** (see below). (The
**title render** — `f26d` painted by `paint_screen_chrome`'s `c.a(HG.d,2,2,graphics)` — was
still on the inc-30 D50 boundary at this point; increment 39-B subsequently ported it and
the 2026-08-31 caller recovery retired D50 completely.)

### Increment 36-A verification

- **The headline** (`tests/examine_detail.rs`, real `_originals`): boot in-game, give a
  fresh character a real clean ARMOUR (`def_p`, flag `0x80`, effects 5..=9 empty, bonus
  11..=13 non-zero), open the inventory, press EXAMINE (112) through the real `c.Y`
  controller (`process_input_actions` → `menu_action(27)`). Asserts: menu state becomes
  **24**; `info_title` == the localized item name (`entity_display_name`); the armour
  (`m9a(47)`) and protection (`m9a(70)`) stat-delta values are `<value> (+<bonus>)` over the
  one owner; the temp-equip probe reverts `w[27]`/`w[28]` exactly; and the detail screen
  PAINTS value ink (`color_palette[5]`) load-bearing on `info_values` (blanking them paints
  strictly less).
- **R3 negative control** proven RED twice, then reverted (tree clean): (1) `menu_action`
  case 27 → `set_menu_state(19)` fires the `== 24` assert (`19 != 24`); (2) skipping the
  armour `apply_item_stat_effect` yields `"0 (+5)"` vs the expected `"5 (+5)"`.
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets -D warnings`,
  `fmt --all --check`, `numeric-shape` (+`--check`), `symbols` (**537** members, incl. the
  three new `paint_detail_lines`/`info_value_cursor`/`screen_tabs_visible`),
  `originals-verify`, `native-smoke`, `first-ingame-frame` all green.

## Increment 37-B (Phase 3)

**THE ENTITY SPAWN / DESPAWN / MOVE SCRIPT OPCODES — a campaign script makes an
NPC/object/item APPEAR, DISAPPEAR, or MOVE.** Increments 29/30/32/33 built the
trigger-script interpreter and its control-flow / dialogue / inventory / campaign
opcodes and left the entity-sim opcodes (`39/40/42/43/44/47/74`) a single precise
`script_opcode_boundary`. This increment ports the SPAWN / DESPAWN / MOVE family over
the ONE owning per-category instance tables + the `a.d` world link, retiring those
boundaries; opcode `47` (the entity CULL/consume) stays a precise boundary.

### `run_script_action` — the entity-sim opcodes (`canvas.rs`)

| Opcodes | Action | Status |
| --- | --- | --- |
| 39 | ENTITY SPAWN — resolve the instance (`c.b:(II)[I`), un-hide (`col3 & ~0x10000`) + `link_entity` (`a.a:([I)V`), UNLESS a story-progress mask suppresses it; then the `e++` / region-sound tail | **ported** |
| 40 | ENTITY DESPAWN — set `col3 \| 0x10000` + `unlink_entity` (`a.b:([I)V`); the `e--` / zero-count region-sound tail | **ported** |
| 42 | MOVE — the live `c.S != null` pending-waypoint order (`q[n]` col-22 target + col-13 `0x10000`); the `S == null` off-map path via `reposition_npc` + a type-14 `dispatch_trigger` | **ported** |
| 43 | reposition an NPC (`reposition_npc` = `c.b:(III)V`) | **ported** (+ the `m81b` patrol tail a boundary) |
| 44 | MOVE entity `(n4,n5)` to the packed position of entity `(n6,n7)` (`place_entity` for a linked mover, else a col-0 copy) | **ported** |
| 74 | order-flag block (`col13 \| 0x20000`, `col20` low = -1) then the `case 42:` FALL-THROUGH | **ported** |
| 47 | entity CULL/consume — the deep `a.b():I` / `a.a(I):V` area door-mask + `c.c(II):V` region recompute | boundary |

The operand DECODE for all seven was already ported (inc-29), so opcode 47 still
decodes correctly before its precise panic.

### The instance resolver + the story-mask gate (R10, resolved by descriptor)

- **`resolve_instance`** (`c.b:(II)[I`, jadx `m54b`) — the per-category instance-table
  resolver, a `0..7` switch over the ONE owning `[[I` table each (R4): `0→c.i`
  (`Cat0`), `1→c.n` (`Cat1`), `2→c.f115l` (`Object`), `3→c.f121y` (`Cat2`), `4→c.f122f`
  (`Marker`), `5→c.f116d` (`Item`), `6→c.q` (`Npc`), `7→c.f118x` (`Exit`), default
  `null`. It returns an [`EntityRef`], so the ported `link_entity`/`unlink_entity`/
  `place_entity`/`register_in_occupancy_grid` mutate the one owner. Disambiguated by the
  `(II)[I` descriptor from `c.a:(II)[I` (`pick_object_at_tile`).
- **The opcode-39 story-mask gate** reads the seven 1-D `[I` masks by descriptor —
  `0x80→M` (`level_bitmask_m`), `0x40→t` (`level_bitmask_t`), `0x20→s`
  (`enemies_killed_mask`), `0x100→O` (`level_bitmask_o`), `0x200→K` (`level_bitmask_k`),
  `0x400→p` (`level_bitmask_p`), `0x2000→J` (`level_bitmask_j`) — each distinct from the
  same-letter 2-D `[[I` instance tables and the scalar/boolean fields. **Polarity from
  the `javap -c` bytecode** (`c.g:([II)V` offsets 3000–3153): suppress iff any `(flags &
  bit) != 0 && (mask[w11] & 1<<n11) != 0` — the jadx decompile's inverted empty-body
  form (`(i13 & 128) == 0 … {}`) is wrong; CFR + the bytecode agree.

### `reposition_npc` (`c.b:(III)V`) + its `m81b` boundary

`reposition_npc` (jadx `m100b`) resolves NPC `i2` (category 6), unlinks/moves (packed
col 0 + sub-tile centres cols 4/5 = `tile*4096 + 2048`)/relinks, and for a `0x20`
movable actor clears the col-13 patrol bits + zeroes col 24, then commits the patrol
path via **`commit_patrol_path`** (`c.b:(I)V`, jadx `m81b`) — the patrol build over the
unmodeled `f123b` table, an increment-17 boundary (shared with the `c.m80g` pathfinding
success). The observable reposition is ported; only the `0x20` patrol tail panics
precisely. So opcode 43 (and the off-map `S == null` paths of 42/74) reposition a
non-`0x20` entity fully but reach the boundary for a live movable creature.

### R4/R5 — one owner, no new state

Every mutated datum is an EXISTING owner: the per-category instance rows (`entity_row`
over `a.d`, R4), the `entity_spatial_grid` link, the `tile_render` occupancy, and the
seven story masks (already on the save wire since inc-34-B — kept there, no new save
state). `active_enemy_count` (`c.e`) and `region_music_track` (`c.ad`) are the existing
runtime tally/region fields the sound tail drives. No mirrors were introduced.

### New owners (`symbols.toml`, **546** members)

`resolve_instance` (`c.b:(II)[I`), `reposition_npc` (`c.b:(III)V`), `commit_patrol_path`
(`c.b:(I)V`, boundary), and field entries for the six 1-D `level_bitmask_{m,t,o,k,p,j}`
masks (`c.M/t/O/K/p/J:[I`).

### Increment 37-B verification

- **THE ENTITY SPAWN/DESPAWN HEADLINE (real `_originals`)** `tests/entity_spawn.rs`
  `a_trigger_script_spawns_despawns_and_gates_an_entity_over_the_real_world`: a real
  New-Game character on the real map-71 build runs entity-sim scripts through the TRUE
  dispatch (`run_scripts → run_script_action`) over a controlled hidden creature in the
  ONE `npc_entities` owner. `[39 6 0]` SPAWN LINKS it (`0x2` set, `0x10000` cleared,
  back in its tile's spatial-grid list); `[40 6 0]` DESPAWN unlinks + hides it. The
  **story-mask R3 control** sets `enemies_killed_mask[71]` bit 0 and proves the spawn is
  SUPPRESSED (stays unlinked) — the mask read is load-bearing.
- **THE MOVE HEADLINE** same file `a_trigger_script_moves_an_entity_over_the_one_owner`:
  opcode 42 (S != null) writes the col-22 double-resolution target + the col-13 move
  bit over the one owner; opcode 74 proves its own `0x20000`/col-20 block PLUS the
  `case 74 → case 42` fall-through.
- **R3 negative control** (performed, reverted, tree clean): neutering opcode 39's
  `link_entity` turns the SPAWN assertion RED (`opcode 39 did not LINK`, line 208).
- **The interpreter unit tests** (`canvas.rs`, hermetic): opcode 43 repositions a
  non-`0x20` NPC (col 0/4/5); opcode 43 reaches the `m81b` patrol boundary for a `0x20`
  actor (should-panic); opcode 44 copies the target position; the interpreter boundary
  test now targets opcode 47 (the last unmodeled entity opcode).
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets
  -D warnings`, `fmt --all --check`, `numeric-shape` (+`--check`), `symbols` (**546**
  members), `originals-verify`, `native-smoke`, `first-ingame-frame` all green.

### Increment 38 recommendation

Port **opcode 47** (the entity CULL/consume) — its three deep helpers `a.b():I`
(read the area door/consumed mask), `a.a(I):V` (`m32a`, set two adjacent mask bits
`b`/`b+1`), and `c.c(II):V` (recompute the region/occupancy at the player tile `w[0]`)
— to retire the last entity-opcode boundary. It also sets `c.n:Z` (a redraw flag,
distinct from `conversation_name_id`) and re-stamps occupancy via the ported
`register_in_occupancy_grid`. Alternatively, close the `m81b` patrol-path commit
(`c.b:(I)V` over `f123b`) shared by `reposition_npc` and the `c.m80g` pathfinding
success — retiring both opcode 43's live-creature reposition tail and the inc-17
pathfinding boundary at once.

## Increment 37 (Phase 3)

**THE EXAMINE WEAPON COMBAT-STAT CLUSTER — retiring the inc-36-A weapon sub-boundary.**
Increment 36-A ported `build_item_compare_lines` (`HG.a:([I[I)V`) but left the WEAPON
(`0x40`) arm a `boundary!`. This increment ports it: the six combat-stat lines shown WITH
the examined weapon temp-equipped and their signed delta vs the currently-equipped weapon.

### The ported methods

| Method | Obf | jadx | Ported fn (`npc.rs`) | Notes |
| --- | --- | --- | --- | --- |
| weapon class | `c.l:([I)I` | `l` | `weapon_class` | `def_e[row[4]][15]`; `5` (fists) when `row` is null. The `offense_by_type` type selector + `m9a(class+73)` label. |
| weapon speed | `c.v:([I)I` | `v` | `weapon_speed` | `def_e[row[4]][12]`; `100` (fists). EXAMINE "Speed" line `m9a(287)`. |
| weapon crit | `c.o:([I)I` | `o` | `weapon_crit_bonus` | `def_e[row[4]][14]`; `0` (fists). First `crit_chance` term `o + w[26]`. |
| weapon damage | `c.n:([I)I` | `n` | `weapon_damage` | `def_e[row[4]][11]`; `2` (fists). The `n3` term of `damage_min/max`. |
| weapon range | `c.k:([I)I` | `k` | `weapon_range` | `def_e[row[4]][13]`; `1024` (fists). "Range" line `m9a(69)` as `k*10/4096`. |
| hit chance | `c.c:(II)I` | `m107c` | `hit_chance` | `(200 + (n<<1) + n2) >> 2`. Extracted from `hit_roll`; "Hit chance" line `m9a(289)`. |
| equipped weapon | `c.a:()[I` | `a` | `equipped_weapon` | `inventory[0][w[42]]` or `None` (`w[42]==-1` / vacated slot). |
| offence-by-type | `c.a:(I[I)I` | `m102a` | `offense_by_type` | REUSED (inc-17); widened to `pub(crate)`. Called `c.a(iL, c.w)`. |
| min/max damage | `c.a:(III)I` / `c.c:(III)I` | `m104a` / `c` | `damage_lo` / `damage_hi` | REUSED (inc-17); `pub(crate)`. "Minimum/Maximum damage" `m9a(291)/m9a(290)`. |
| crit chance | `c.a:(IIII)I` | — | `crit_chance` | REUSED (inc-23); `pub(crate)`. "Critical hits" line `m9a(288)`. |

The weapon arm follows the bytecode exactly: `apply_equip_effect(0, w[42], false)` +
`apply_item_stat_effect(item, true)` (temp-equip this weapon), read the six values over the
ONE `player_state` owner, then `apply_item_stat_effect(item, false)` +
`apply_equip_effect(0, w[42], true)` (revert) and read the equipped weapon's (`c.a()`)
values, emitting `value + format_signed_delta(value - equipped)` per line.

### R8 — verified against `HG.a([I[I)V` bytecode (javap on the baseline jar, sha `284d5a…`)

- **The `iL` local-slot reuse quirk (load-bearing, preserved).** In the equipped block the
  min/max-damage offence middle argument is `c.a(iL, w)` — reusing **THIS** weapon's class
  `iL` (local slot 4, `iload 4` @ offsets 656/687), NOT the equipped weapon's `l2` — while
  Hit-chance/Critical use `l2` (`c.a(l2, w)`, local 13). Both CFR and jadx agree, and the raw
  bytecode confirms it. Faithfully transliterated with `off_il` vs `off_eq`.
- Widen-before-op shorts `(w[k] & 0xFFFF) as i16 as i32`, `wrapping_*` for the deltas and
  `k*10`, arithmetic `>>`/`/` (positive divisors ⇒ Rust `/` == Java `idiv`). All five
  `c.{l,v,o,n,k}` and `c.a:()[I` verified from javap (`e[row[4]][col]` + null defaults;
  `a[0][w[42]]` with the `col-4 == -1` guard).

### Increment 37 verification

- **The headline** (`tests/examine_detail.rs`
  `examine_weapon_shows_combat_stat_deltas_vs_the_equipped_weapon`, real `_originals`): a
  fresh flagged player (`w[3] & 0x10`) with nothing worn EXAMINEs a `def_e` weapon fixture
  (controlled stat cols + one Weapon-skill inherent effect stat 16 ⇒ `w[51] += 8`, so the
  temp-equip perturbs the offence). Asserts all six lines' closed-form value + signed delta
  vs the fists baseline — Maximum `9 (+7)`, Minimum `7 (+6)`, Hit chance `54 (-1)`, Speed
  `40 (-60)`, Range `5 (+3)`, Critical `3 (+2)` — and that `w[51]` reverts to `0`.
- **R3 negative control** proven RED twice, then reverted (tree clean): (1) skip the weapon
  `apply_item_stat_effect(item, true)` ⇒ Maximum-damage value `9 → 5` (`"5 (+7)"`); (2) skip
  the revert `apply_item_stat_effect(item, false)` ⇒ delta `+7 → +3` (`"9 (+3)"`).
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets -D warnings`,
  `fmt --all --check`, `numeric-shape` (+`--check`), `symbols` (**551** members after the
  inc-37-B spawn merge, incl. the five new `weapon_speed`/`weapon_crit_bonus`/`weapon_damage`/
  `weapon_range`/`equipped_weapon`), `originals-verify`, `native-smoke`, `first-ingame-frame`
  all green.

### Inc-38 recommendation

`build_item_compare_lines` is now fully ported (armour + weapon). The nearest remaining
menu-24 boundary was then the **detail-panel title chrome** — `info_title` (`f26d`) was
resolved here but painted by `paint_screen_chrome`'s collapsed-header sub-chrome
(`c.a(HG.d,2,2,g)`, D50). Increment 39-B ported that header render; the remaining D50
health/item-slot tail was retired on 2026-08-31. The remaining `menu_layout`
content-builder boundaries were the next frontier at this historical point.

## Increment 38-A (Phase 3)

**THE INVENTORY DROP ARM — the soft EQUIP-key drops an item into the WORLD at the player.**
The inventory action set had USE (inc-31), EQUIP (inc-33) and EXAMINE (inc-37) ported and
left the DROP / TRADE arms — `menu_action(13|15|22)` dispatching the deep drop/materialize
`c.a:(IIIZZ)I` — as boundaries. This increment ports the **DROP** end to end over the ONE
inventory owner, retiring the `remove_item_slot` boundary.

### `menu_action` (`HG.q:(I)V`) — the DROP / TRADE arms (`shell_menu.rs`)

| Arm | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `q(13)` | soft EQUIP-key DROP | **ported** | Reads the row's item (`c.a[HG.a][HG.c]`). The non-stackable branch (`item[3] & 0x100 == 0`) drops it via `remove_item_slot(cat, ref, 1, false, true)` then rebuilds the list (menu 19/21) or pops back. The stackable `0x100` branch opens the quantity-spinner confirm box (arm 26) — the 7-arg opener `c.a:(String,String,IIIII)V` is unported, a precise sub-boundary. |
| `q(15)` | soft DROP-key | **ported (inc-40-A)** | `HG.l=0; HG.v=0; HG.j=-1; c.f(); c.r=1` — closes the menu overlay, rebuilds the active-quickslot info text (`build_quickslot_name`, `c.f:()V`, over the `def_e`/`def_p`/`def_r`/`def_h`/`def_u` name tables + `def_g` affixes), and raises `info_overlay_open`. |
| `q(22)` | soft EQUIP-key TRADE | boundary | The sell/give flow (`menu_flags & 1` set). Branches on the interaction target `a.d[c.ai]` — the unported 3×3 interaction probe `c.c:(II)V` — and reaches the give-transfer `c.a:(Z)V` + the value/quantity confirm boxes (arms 23/24/25/29). |

### `c.a:(IIIZZ)I` — `remove_item_slot` (`canvas.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.a:(IIIZZ)I` | `remove_item_slot` | **ported, per-node** | Materializes inventory slot `(n, n2)` as a world entity: a free row of the matching runtime instance table (under R4 the placement tables ARE the instance tables — `c.i`=`Cat0`, `c.n`=`Cat1`, `c.f115l`=`Object`, `c.f121y`=`Cat2`), a free master-list slot, the item's columns copied across (`System.arraycopy`), the category flag stamped, and — when `bl2` — placed at the player. Equipped category-0/1 drops are unequipped; category-3 cleanup occurs only inside retail's `!bl` arm. A stackable (cat 2) drop moves `n3` units and keeps the remainder; quickslots are retagged and the source slot vacated. The final `c.c:(II)V` reprobe is live. All 1,344 Java nodes are paired with the Rust body and two extracted helpers (G-199/G-200/G-201). |
| `c.e:(I)I` | `alloc_master_slot` | **ported** | The def-flag selects the partition base (the start of that category's block in `a.d`, in the `build_entity_table` append order — `0x20` npc, `0x1000` exit, `0x40` cat0, `0x80` cat1, `0x100` object, `0x200` item, `0x2000` cat2, `0x400` marker, each `1 + Σ table.length`), then the first free (`col-4 < 0`) slot from there. shape `[iadd]`. |
| `c.a:([[I)I` | `free_instance_row` | **ported** | The first row of a runtime instance table whose key `col-4` is free (`< 0`), else `-1`. |

**One owner / one entity table (R4/R5):** DROP mutates the ONE inventory owner
(`Game::inventory` = `c.a:[[[I`) and reuses the ported entity model — `place_entity`
(`a.a:([III)V`), `link_entity`, `apply_equip_effect` (`c.a:(IIZ)V`) — over the existing
`WorldState::entities` (`a.d`) master list and the placement/instance tables; no duplicate
entity table. The materialized spare row's running index is already stamped by
`build_entity_table`, so the Java `a.d[n7] = tbl[n6]` rebind is a faithful no-op in the
normal case (written explicitly for the divergent case).

### Increment 38-A verification

- **THE HEADLINE** (`tests/drop_trade.rs`, real `_originals`): a real booted character with a
  seeded category-0 weapon in the one inventory owner DROPs it through the TRUE input path —
  `fire_action(111)` (soft EQUIP-key) → `process_input_actions` (`c.Y`) → `menu_action(13)` →
  `remove_item_slot`. Asserts the item LEAVES the owner (`inventory[0][ref][4] == -1`) AND a
  Cat0 world entity appears at the player (its def id copied, `col-0 == w[0]`, LINKED `0x2`,
  heading the player tile's spatial-grid list).
- **R3 NEGATIVE CONTROL** (proven RED, reverted, tree clean): neutering the slot-vacate
  (`a[n][n2][4] = -1`) fails assertion 1 (`left 0 != right -1`); neutering `place_at_player`
  fails assertion 2 (world `col-0 == -1`, not the player's `131074`).
- **No regression** to the inc-30 opcode-69 take gates: the repurposed unit test now asserts
  the exact take VACATES the slot over the one owner (was a should-panic boundary).
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets -D warnings`,
  `fmt --all --check`, `numeric-shape` (+`--check`), `symbols` (**553** members, incl. the two
  new `alloc_master_slot`/`free_instance_row`), `originals-verify`, `native-smoke`,
  `first-ingame-frame` all green.

### Inc-38-B recommendation

The two residual DROP/TRADE boundaries are each a standalone subsystem: (1) **`menu_action(15)`
→ `c.f:()V`**, the active-quickslot USE — needs the `w[40]`/`w[39]` active-slot resolution over
the `a`/`e`/`p`/`r`/`h`/`u` item-model tables (shares the equip/effect cluster). (2)
**`menu_action(22)` TRADE** — blocked on the unported 3×3 interaction probe `c.c:(II)V` (it sets
`c.ai`, the merchant/container the sell/give branches on); port the probe first (it also lands
the HUD interaction target the world-sim tail collapses), then the give-transfer `c.a:(Z)V` and
the value/quantity confirm boxes (arms 23/24/25/29 + the stackable-DROP quantity spinner that
arm 26 shares). The stackable-DROP `0x100` branch of `menu_action(13)` lands with that spinner.

## Increment 38-B (Phase 3)

**THE ENTITY CULL/CONSUME SCRIPT OPCODE (47) — retiring the LAST entity-opcode
boundary.** Increment 37-B ported the spawn/despawn/move family (39/40/42/43/44/74)
and left opcode 47 (the entity CULL/consume) a precise `script_opcode_boundary`.
This increment ports opcode 47's arm in full, over the ONE owning instance table +
the interaction-probe state.

### `run_script_action` — opcode 47 (`canvas.rs`)

The arm resolves the instance (`c.b:(II)[I` = `resolve_instance`) and, **guarded to a
type-5 consumable "door"** (`col3 & 0x1000` set AND `(byte)(col8 & 0xFF) == 5`),
consumes it: read the area door mask (`a.b():I`), OR in the door's bit `by =
(byte)((col8>>8)&0xFF)` and its neighbour `by+1`, mark the entity anim-dirty
(`c.a:([IZ)V`, `z=false`) **before** flagging it consumed (`col3 |= 0x8000`),
re-stamp its occupancy (`c.b:([IZ)V` = `register_in_occupancy_grid`, `z=true`), raise
the world redraw flag (`c.n:Z` = `world_flag_n`), write the two-bit mask back
(`a.a:(I)V`), and re-run the interaction probe at the player tile `w[0]`
(`c.c:(II)V`). **R10 catch:** the two `[IZ` calls are DIFFERENT overloads — the CFR/jadx
decompile renders both as `c.a(row, …)`, but the bytecode (`c.g` offsets 2444/2460)
shows `#440 = c.a:([IZ)V` (the void anim-dirty setter) then `#493 = c.b:([IZ)V`
(register); resolved by descriptor.

### The interaction probe + object picker (`world.rs`)

`c.c:(II)V` was **already named `probe_interaction`** in `symbols.toml` (the inc-38
recommendation's "region recompute" is the interaction probe). It sweeps the 3×3 tile
block around `(n1, n2)`, ranks each cell by a facing-relative priority (front 2,
facing-axis sides 1, else 0), and picks the top object via **`pick_object_at_tile`**
(`c.a:(II)[I`, also pre-named). `pick_object_at_tile` walks the spatial-grid list at the
tile (skipping culled `0x100000` rows) and, per the first region/object-flagged entity,
stamps the probe key `ai/b/V` (`interaction_target_id` / `pick_object_kind` /
`pick_object_style`) and returns the entity's **def row** — `entity_descriptor` for
`0x80000`; `def_r/e/p/h/u/c[col4]` for `0x100/0x40/0x80/0x2000/0x400/0x200`; `npc_defs`
for the `0x20` hostile creature and the `col13 & 2` non-empty container; `def_w` for the
`0x1000` door (whose type-4/5 branch reads the `a.b()` door mask and type-8 the
`container_contents`). Every table is an EXISTING one-owner (R4). On an `(ai, b)` change
the probe rebuilds `tooltip_text` (optional `"Nx"` count prefix + `HG.a(obj[0])`) and
re-latches `set_font_slot(6, -2, 0)`.

### R4/R10 — owners, no mirrors

- `a.d:I` (the area-less `w[11]==-1` door-mask fallback) is the SAME static as the
  existing `departed_level` owner — reused, not duplicated. **Finding:** the
  `departed_level` name looks like a misnomer (the level-build reset `a.h()` zeroes it
  and `a.b()`/`a.a()` use it as the door-consumed mask); left un-renamed to avoid churn.
- Three NEW field owners (`symbols.toml`, resolved by descriptor apart from the
  same-letter method/table siblings): `pick_object_kind` (`c.b:I`), `pick_object_style`
  (`c.V:I`), `probe_scan_priority` (`c.o:I`). `world_flag_n` (`c.n:Z`, previously D36
  "constant false") gains its opcode-47 writer and stays the one owner.
- Three NEW methods: `door_mask_read` (`a.b:()I`), `door_mask_write` (`a.a:(I)V`),
  `mark_entity_anim_dirty` (`c.a:([IZ)V`). `pick_object_at_tile`/`probe_interaction`
  were pre-named; now ported. `validate_symbols --check` = **559** members (553 after
  inc-38-A DROP, +6 here).

### Increment 38-B verification

- **THE CULL HEADLINE (real `_originals`)** `tests/entity_spawn.rs`
  `a_trigger_script_culls_a_consumable_door_over_the_real_world`: a real New-Game
  character on map 71 runs `[47 6 0]` through the TRUE `run_scripts → run_script_action`
  dispatch over a controlled type-5 door instance. Asserts the entity is CONSUMED
  (`col3 & 0x8000`), the door mask records bits 2 AND 3 in `level_bitmask_n[71]`, the
  entity is anim-dirtied (`col10 & 0x10000`), and the redraw flag rises — while the empty
  neighbourhood makes the probe sweep clean. `opcode_47_leaves_a_non_type5_entity_untouched`
  proves the type-5 guard is load-bearing.
- **R3 negative control** (performed, reverted, tree clean): neutering the
  `col3 |= 0x8000` consume turns the CULL assertion RED (`did not FLAG the entity
  consumed`, `entity_spawn.rs:371`).
- **Hermetic units** (`world.rs`): `pick_object_at_tile_resolves_a_def_r_object_and_sets_the_probe_key`
  (positive pick sets `ai/b/V` + returns `def_r[0]`; empty/out-of-bounds tiles pick
  nothing) and `probe_interaction_targets_the_object_in_the_neighbourhood` (the 3×3 sweep
  targets the object and rebuilds the tooltip only on a key change). The interpreter
  boundary unit test now targets opcode 66 (still-unmodeled: 54/55/66/67/73/75 remain).
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets
  -D warnings`, `fmt --all --check`, `numeric-shape` (+`--check`), `symbols` (**559**),
  `originals-verify`, `native-smoke`, `first-ingame-frame` all green.

### Inc-39 recommendation

The entity-opcode family is now CLOSED (39/40/42/43/44/47/74 all ported). The
`pick_object_at_tile`/`probe_interaction` probe writes `pick_object_kind`/`_style`
(`c.b`/`c.V`) that only the unported interaction-marker render `c.o:(Graphics)V` reads —
port `c.o` to close that reader. Separately, the `m81b` patrol-path commit over `f123b`
(opcode 43's live-creature reposition tail, shared with the `c.m80g` pathfinding success)
remains the entity-sim boundary; ported in increment 38-C (below).

## Increment 38-C (Phase 3)

**THE PATROL-PATH COMMIT (`m81b`) — retiring opcode 43's live-creature reposition tail.**
Increment 37-B ported `reposition_npc` (`c.b:(III)V`) but left its `0x20`-actor tail — the
`m81b` patrol-path commit — a precise `reposition_waypoint_boundary`. This increment ports
it.

### `commit_patrol_path` (`c.b:(I)V` = `m81b`, `world.rs`)

For each waypoint in the creature's `f123b` aux row (`creature_aux`), it sweeps the
creature's def-bbox footprint (width/height from `entity_descriptor` cols 2/3, `>> 11` into
occupancy-tile units) and, for every `c.S` occupancy cell the creature ITSELF occupies
(`(S[idx] >> 16) & 0xFF == i0`), sets the cell's high 16 bits to `0xFFFF` (the patrol
marker) — two RMW writes (`&= 0xFFFF` then `|= 0xFFFF0000`) exactly as the bytecode. A
null/empty `f123b` row is a no-op. `reposition_npc`'s tail now calls it with the entity's
col-2 high short (`((row[2] & 0xFFFF0000) >> 16)`, verified from the `c.b:(III)V` bytecode
offset 145-159). The cell index reuses the existing `occupancy_index`; the footprint is
indexed unguarded exactly as the Java `S[…]` deref (AIOOBE off-grid).

### R4 — one owner, no new state

Every mutated datum is an EXISTING owner: `creature_aux` (`c.f123b`, read-only here),
`npc_entities`/`entity_descriptor` (the def bbox), and `tile_render` (`c.S`). No new state.

### Scope note — the `c.m80g` pathfinding success is NOT fully closed

The task framed closing `m81b` as also retiring the inc-17 `c.m80g` pathfinding boundary.
In fact `m80g`'s SUCCESS is a much larger A* path-MATERIALIZATION subsystem: a `node_parent`
back-trace that BUILDS the `f123b` waypoint row plus per-waypoint footprint occupancy
writes, the `col13 & 64` patrol flag, and only THEN the `commit_patrol_path` stamp. Porting
`m81b` supplies the final stamp (and fully closes `reposition_npc`'s tail), but the
surrounding `f123b` BUILD remains a boundary (`world.rs` `m80g` success, message updated to
name the remaining build). So opcode 43's live-creature tail is CLOSED; the `m80g`
pathfinding boundary is NARROWED (its `m81b` step is ported) but not yet retired.

### Increment 38-C verification

- **THE PATROL HEADLINE (real `_originals`)** `tests/entity_spawn.rs`
  `a_trigger_script_repositions_a_creature_and_commits_its_patrol_path`: a real map-71
  character runs `[43 0 3 4]` through the TRUE dispatch over a live `0x20` creature with a
  POPULATED `f123b` (one waypoint at (3,4)) and an allocated `c.S`. Asserts the reposition
  lands (col 0) AND `m81b` stamped both footprint cells with the patrol marker while a
  control cell outside the footprint stays clear.
- **R3 negative control** (performed, reverted, tree clean): neutering the
  `|= 0xFFFF0000` stamp turns the marker assertion RED (`did not stamp the first footprint
  cell`, `entity_spawn.rs:447`).
- **Hermetic units** (`world.rs`): `commit_patrol_path_stamps_the_creatures_footprint_cells`
  (the own cell is marked, a cell occupied by a DIFFERENT creature `occ != i0` is left
  untouched) and `commit_patrol_path_is_a_noop_for_a_null_patrol_row`. The opcode-43
  movable-actor interpreter unit test flips from should-panic to a positive no-op-commit
  completion.
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets -D
  warnings`, `fmt --all --check`, `numeric-shape` (+`--check`), `symbols`,
  `originals-verify`, `native-smoke`, `first-ingame-frame` all green.

### Inc-39 recommendation

Close the `c.m80g` pathfinding SUCCESS: port the `node_parent` back-trace that builds
`f123b` (+ its per-waypoint footprint occupancy) and the `col13 & 64` patrol flag, then call
the now-ported `commit_patrol_path` — retiring the last inc-17 entity-sim boundary. Then port
the interaction-marker render `c.o:(Graphics)V` to close the reader of the probe key
(`pick_object_kind`/`pick_object_style`).

## Increment 39-A (Phase 3)

**THE TRADE ARM + the stackable-DROP quantity spinner.** Increment 38-A ported the DROP
end of the inventory action set and left `menu_action(13)`'s stackable branch and the whole
`menu_action(22)` TRADE flow as boundaries (blocked on the interaction target `c.ai`, then
unported in 38-B by `probe_interaction`). This increment ports TRADE — sell / give to the
probe-resolved target — plus the stackable-DROP count prompt, over the ONE inventory owner
(`c.a:[[[I`) and the ONE container list owner (`container_contents`, `c.Q`). Both residual
`menu_action(13|22)` boundaries are RETIRED.

### `menu_action` (`HG.q:(I)V`) — the TRADE / spinner arms (`shell_menu.rs`)

| Arm | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `q(13)` stackable | STACKABLE DROP prompt | **ported** | The `item[3] & 0x100` branch now opens the quantity spinner ([`show_quantity_box`], confirm arm 26) instead of the sub-boundary. |
| `q(22)` | TRADE sell / give | **ported** | Branches on the probe target `a.d[c.ai]`: **A** a merchant (`0x20`, `col13 & 2 == 0`) shows the 40%-of-value SALE and confirms into `give_transfer(true)` (arm 23, or the value+quantity spinner for a stackable); **B** a container-drop target (`flags & 0x27C0`) GIVES by dropping AT the target (arm 29 spinner, or `spinner_value = 1; q(29)` for a single); **C** else GIVES into the target's list (`give_transfer(false)`, arm 25 spinner or straight). Shared tail: stay on menu 19/21, else pop back. |
| `q(23)` / `q(24)` | SELL confirm | **ported** | `give_transfer(true)` (`c.a(true)`). |
| `q(25)` | GIVE-into-list confirm | **ported** | `give_transfer(false)` (`c.a(false)`). |
| `q(26)` | DROP-count confirm | **ported** | `remove_item_slot(cat, ref, spinner_value, false, true)` — drop `c.O` units at the player, then rebuild / pop. |
| `q(29)` | GIVE-at-target confirm | **ported** | Temporarily moves `w[0]` to the target tile, `remove_item_slot(.., bl2 = true)` (places at the "player" = the target), restores `w[0]`, then rebuild / pop. |

### Ported helpers (`canvas.rs` / `world.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.a:(Z)V` | `give_transfer` | **ported** | Materialize `n2` units (1, or `spinner_value` for a stackable) via [`remove_item_slot`] (`bl2 = false`), resolve the target base `n4` in `Q` ([`resolve_container_slot_base`]), merge into a matching stack (`col6 += n2`) or splice to the FRONT of `Q[n4]` (low = master idx, high = count+1), and on a sell pay `entity_value × n2` rounded-up-to-even `× 40 / 100` via [`add_gold`]; rebuild the menu. shape `[imul, iadd, idiv]` + the `(short)` splice masks. |
| `c.a:(String,String,IIIII)V` | `show_quantity_box` | **ported** | Opens the plain box ([`show_message_box`], R9), raises `pause_key_armed` (`f207A`) and seeds `spinner_value = i4` (the minimum). The range/base latches (`ar`/`K:I`/`W:I`) + `@1`/`@x` placeholder scan (`T`/`ay`) have no ported reader (the `+`/`-` entry + `f207A` `@x` render stay boundaries) and are collapsed to that one write — same treatment `show_message_box` already gives its `ay`/`T` resets. shape `[]`. |
| `a.a:(I[I)I` | `resolve_container_slot_base` | **ported** | Target `n` → its `Q` base via col-2 high `s`: a door reads `placement_exits[s][9]` (`c.x`), a creature `npc_entities[s][17]` (`c.q`) + the item-category offset (`0x80` +1 / `0x100` +2 / `0x2000` +3). shape `[i2s, ishr, iand, iadd]`. |
| `c.k:(I)Z` | `add_gold` | **ported** | `w[46] += n` clamped ≥ 0 (reject → false). shape `[iadd]`. |
| `c.a:(IIIZZ)I` | `remove_item_slot` | **updated, per-node** | Returns the materialized master slot `n7` for `give_transfer`; `take_item` / DROP ignore it. The terminal interaction reprobe and exact category-3 guard are now restored (G-199/G-200/G-201). |

**One owner / one Q (R4/R5):** the transfer mutates the ONE inventory owner and the ONE
`container_contents` (`c.Q`) list; the materialized entity reuses the existing instance /
master tables (`remove_item_slot`, unchanged). `spinner_value` (`c.O:I`) is a NEW owner,
descriptor-disambiguated from the `c.O:[I` level bitmask (R10). No mirrors.

### Increment 39-A verification

- **THE TRADE HEADLINE** (`tests/drop_trade.rs`, real `_originals`)
  `trade_sells_the_weapon_to_the_merchant_over_the_one_owner`: a booted New-Game character
  installs a hostile-typed merchant at the player tile, sets the interaction target **via the
  ported `probe_interaction`**, then TRADEs a real category-0 weapon (`q(22)` → box arm 23 →
  `q(23)`). Asserts the item LEAVES the one owner (`inventory[0][0][4] == -1`), materializes
  carrying the weapon def id, LINKS into the merchant's `Q` list (head = its master index,
  count 1), and pays 40% of the value (`w[46] == 50 + sale`, sale 392 for the picked weapon).
- **THE SPINNER** `stackable_drop_spinner_drops_the_chosen_count`: a stackable object's DROP
  (`q(13)`) opens the spinner (`pause_key_armed`, `spinner_value == 1` minimum, `L == 26`)
  without touching the stack; picking count 3 and confirming (`q(26)`) drops exactly 3 at the
  player (LINKED) and keeps the remainder (`inventory[2][0][6] == 7`).
- **R3 negative controls** (performed, reverted, tree clean): neutering `give_transfer`'s Q
  splice turns the container-head assertion RED; neutering `add_gold` turns the value
  assertion RED (`50 != 442`); neutering `show_quantity_box`'s `spinner_value = i4` seed turns
  the minimum-seed assertion RED (`0 != 1`).
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets -D warnings`,
  `fmt --all --check`, `numeric-shape` (+`--check`), `symbols` (**564** members, +5:
  `give_transfer`, `show_quantity_box`, `resolve_container_slot_base`, `add_gold`,
  `spinner_value`), `originals-verify`, `native-smoke`, `first-ingame-frame` all green.

### Inc-39-B recommendation

The inventory action set is now CLOSED except `menu_action(15)` (the DROP-key `c.f:()V`
active-quickslot USE, the `a`/`e`/`p`/`r`/`h`/`u` item-model tables) — port that to retire the
last inventory-action boundary. The quantity spinner's INPUT side is still a boundary: the
`+`/`-` numeric entry in `message_box_input` (`af`, the `f216O`/`f215K`/`ar`/`f210b` step) and
the `paint_message_box` `f207A` `@1`/`@x` price/quantity render — port those together to make
the spinner fully interactive (the confirm arms already read `spinner_value`). Separately, the
TRADE arm 22 branches B/C reach `menu_action(19)`/the container-VIEW builder
(`menu_layout` case 19/22) — still a boundary.

## Increment 39-B (Phase 3)

**TWO RENDER READERS CLOSED — the interaction MARKER + the EXAMINE title chrome.** Both
were write-only state (good R7/R14 hygiene): the inc-38-B probe key stamped
`pick_object_kind`/`pick_object_style` that only the unported marker `c.o` read, and the
menu-24 detail builder resolved `info_title` that only the D50-collapsed header sub-chrome
painted.

### The interaction MARKER `c.o:(Graphics)V` — `hud_target_marker` (`world_paint.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.o:(Graphics)V` | `hud_target_marker` | **ported; per-node crosswalk** | The sprite-137 pointer over the probed object `ai` (`interaction_target_id`). Gates on `f148b >= 0` (the probe KIND `pick_object_kind`, `c.b:I`), draws frame `V` (`pick_object_style`, `c.V:I`). The common branch projects the target ([`entity_project`] = `a.a(nArray,E)`), offsets by the descriptor's sprite-meta anchor (`f175b[(c.a(nArray)[1]&0xFFFF)*11+1]+5`) and — for a non-door (`col3 & 0x1000 == 0`) — the entity's packed col-5 anchor, then world-space-blits sprite 137 (`c.b`, camera-relative). Numeric shape exact (R8); exhaustive review confirmed the implementation. |

**Gate identity (jadx-resolved R10):** CFR renders the gate `if (b >= 0)` (the `c.b:I`
scalar), which jadx confirms is `f148b` — declared `/* renamed from: b */ public static int
f148b = -1`. So the marker gate IS `pick_object_kind` (the probe writes it 0/1/4/6/7), NOT
the older `interact_substate` behavioral-home name, which was a SPLIT MIRROR of the same
`c.b:I` (see R4 below).

**Mascot-anchor branch:** the `col3 & 4` branch anchors the pointer via the now-ported
`m96a` (`c.a:([IZ)[S`) Mascot frame table. `pick_object_at_tile` does not normally
stamp a `0x4` interaction target, but the branch is implemented and its null failure
is preserved; the same anchor reader now drives the restored combat reticle (G-187).

### The EXAMINE title chrome (D50 retired) — `paint_scroll_tab_header` (`world_paint.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `c.a:(Ljava/lang/String;IILGraphics)V` | `paint_scroll_tab_header` | **ported** | The `bl2` sub-chrome CFR renders as `c.a(HG.d, 2, 2, graphics)`. The `HG.d` R10 collision resolves via jadx to `a(HG.f26d, 2, 2, graphics)`: `f26d` is `info_title` (the `HG.d:String`), NOT the `HG.d:Z` tab flag — so this draws the panel TITLE via [`draw_text_line`] into scroll region 2, font 2 (the same path the pause overlay uses). Was mis-typed `c.a:(Z,I,I,Graphics)V` (a boolean tab strip) and collapsed to a no-op. |

The remaining D50 sub-chrome was retired on 2026-08-31: `c.m(Graphics)` resolves
to the portrait-adjacent health bar (not a portrait renderer), and the
character-screen item-slot outline + shifted mana bar are now ported (G-181).

### R4 — the probe-key/style mirror consolidation (no second copy)

jadx declares `f148b` "renamed from: b" of type `int` = `c.b:I`, and `V` = `c.V:I`. The
older `GameCanvas` behavioral-home fields `interact_substate` (`c.f148b:I`) and
`sim_scratch_v` (`c.V:I`) were therefore UNSYNCHRONIZED mirrors of the inc-38-B probe owners
`pick_object_kind` (`c.b:I`) / `pick_object_style` (`c.V:I`): the `<clinit>` -1 sentinels
were stamped onto the mirrors while the probe/marker used the other copies — so
`pick_object_kind` defaulted to `0` (`>= 0`), which would have fired the marker before any
probe. **Both mirrors removed; the `<clinit>` -1 now inits `pick_object_kind` /
`pick_object_style`.** `hud_interaction_prompt` (`c.j`, `f148b < 0 || f150i empty` gate) now
reads the same `pick_object_kind` owner. Its formerly skipped bevel and tooltip text were
subsequently restored and exhaustively crosswalked in G-188, including the active-null
failure semantics. No `symbols.toml` change (`pick_object_kind`/`_style` already named
inc-38-B); `validate_symbols --check` = **559**.

### Increment 39-B verification

- **THE TITLE HEADLINE (real `_originals`)** `tests/examine_detail.rs`
  `examine_menu24_frame_paints_the_panel_title`: boot in-game, EXAMINE a real armour into
  menu 24 through the true `c.Y` controller, paint the real menu-24 frame via `paint_menu`,
  and assert the framebuffer CHANGES when `info_title` is set vs cleared (nothing else in the
  frame differs, so the diff is the title glyphs), and that restoring the title reproduces
  them identically.
- **Marker (hermetic, `world_paint.rs`)** `interaction_marker_draws_from_the_probe_key_and_is_dormant_at_minus_one`:
  a probed object (`0x100` → `def_r`) at a mid-screen tile with sprite 137 injected as a
  solid page — `hud_target_marker` paints a real, compact, on-screen 16×16 indicator; the
  negative control (`pick_object_kind = -1`) paints nothing.
- **Title (hermetic, `world_paint.rs`)** `examine_title_chrome_is_load_bearing_on_info_title`:
  `paint_scroll_tab_header` over an activated region 2 — a set title paints ink, a LONGER
  one strictly more (load-bearing), a cleared title paints nothing (negative control).
- **R3 negative control** proven RED then reverted (tree clean): neutering the marker blit
  turns `active > 0` RED (`world_paint.rs` marker test); neutering the title read (drawing
  `""`) turns `with > 0` RED (title test).
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets -D warnings`,
  `fmt --all --check`, `numeric-shape` (+`--check`), `symbols` (**564**), `originals-verify`,
  `native-smoke`, `first-ingame-frame` all green.

## Increment 40-B (Phase 3)

**THE `finish_build_level` TERRAIN STAGING — the live-built world carries REAL
terrain-collision data, and the game ENTERS it.** `build_level`'s tail had ONE
terrain-shaped collapse left from D29: the progress-95 pass
`c.a(0, 0, b[0].length*2, b.length*2, true)` (`c.a:(IIIIZ)V`, the `build_render_grid`
no-op placeholder). It is now ported as **`rebuild_occupancy_region`** (`world.rs`),
so a live `b.run` builds a `c.S` whose occupancy bits hold the TERRAIN — the data
`can_occupy_tile` (`c.a:(IIIIZZ)Z`, the NPC move/A* gate) reads. Until now the NPC
gates hand-stamped walls into `c.S` themselves (`npc.rs` tests) because the live
build never wrote them.

### Ported this increment — `world.rs`, `game.rs`

| Source | Semantic (Rust) | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.a:(IIIIZ)V` | `rebuild_occupancy_region` | **ported (RUNTIME-LIVE)** | Per half-tile cell of the window: clear occupancy bits 14–15 (`&= -49153`; the trailing `\|= 0` identity dropped as in `build_vertical_runs`); when `z2` reset the resident world-object short to −1 (`&= 65535; \|= -65536`); stamp the terrain wall `0x8000` where the base tile `a.b[i7>>1][i6>>1]` is unwalkable (bit `0x8000` clear OR low byte `0xFF` — the `tile_walkable` rule); else fill the `a.e:[I` cell bbox (`<<11`, `+2048`) and `scan_entities(mask 4144 = 0x1000\|0x20\|0x10)`: a `0x1000` row without the passable `0x8000` blocks the cell directly, a `0x20`/`0x10` row re-stamps via `register_in_occupancy_grid(row, false)` unless the cell is already fully blocked. Loop structure (outer columns, inner rows; the temp-list walk over col-1 HIGH) and the shape `[imul×8, iadd×2, iand, …, ishl×4, iadd×2, …, ishr, i2s, iinc, iinc]` pinned by `javap` (the jadx body renders the walk as a `while(true)` missing its exit — bytecode-checked, R10/R8). ONE caller in the five classes: `build_level`'s tail at progress 95 (bytecode-verified). |
| `a.e:[I` | `scratch_e` (`World`) | new owner (R4) | jadx `f58e`, `new int[4]` — the cell bbox handed to `scan_entities`. Its only writer/reader pair; never read stale. Obf-collision-distinct from the `a.e:I` `door_facing` and the `a.e:[[I` def table (all three coexist as JVM fields; resolved by descriptor). |

### Boundary status after this increment

- **`c.a:(ZII)V` at progress 50→75 (`build_render_progress`) stays a documented
  collapse** — it is the sprite-page BATCH preloader over `sprite_load_flags`
  (`f178j`): its compaction/sort half is already ported as `sprite.rs::
  schedule_preloads` (the boot call site), and the per-sprite `m85c` load loop is
  substituted by the port's lazy `load_sprite_frame` pulls (the D28 pattern). Its
  one un-modeled residual: Java zeroes `f178j` after the batch; the collapse leaves
  the boot-marked bits in place (nothing ported reads them after boot). Port the
  load loop when the loading-screen render lands.
- The remaining D29 collapses in `finish_build_level` are UNCHANGED (player-spawn
  model init tail, `a.l`, `c.m/R/v/q/r`, `c.ad`, `a.m47b`/`a.p`) — none is
  terrain; each is its subsystem's increment.
- The `npc.rs` hermetic worlds that hand-stamp `c.S` walls are now REDUNDANT with
  the live path (kept — they isolate the AI under test); the live path itself now
  produces those stamps.

### Increment 40-B verification

- **Live terrain pin** (`tests/level_build.rs`, real `_originals`, fails loud):
  `live_b_run_constructs_the_world_and_completes_the_load` extended — after the
  live `b.run` to 100%/state 6, EVERY unwalkable base tile's four `c.S` sub-cells
  carry `0x8000` in bits 14–15, the map is proven to HAVE walls (count > 0), and
  clear open ground exists (count > 0 — an always-stamp cheat dies here).
- **THE ENTER HEADLINE** (`tests/level_build.rs`):
  `live_b_run_builds_real_terrain_and_the_game_enters` — full render boot
  (`/a`,`/i`,`/c` + atlas + palette), the real `b.run` drives map 71 from 0→100%
  through the TRUE build path, then the state-6 in-world frame paints through the
  true `c.f` → `c.d` entry with **NO elevation neutralization** (the live
  `build_level` ran `build_vertical_runs`, so the elevated-tile chains are real and
  terminated — the first-ingame gates must still neutralize because they bypass
  `build_level`): 29 colours, 0 white, ~4.9k painted px on the 6×6-tile map
  (floor 3 000). Two-sided: the guard-closed control frame (menu id ≤ 17) is blank.
- **Hermetic proofs** (`world.rs`): the `S == null` guard; both unwalkability
  rules stamp walls while every open cell is CLEARED and `z2` resets the resident
  short; the `0x20` re-registration (z2 = false preserves the resident short); the
  `0x1000` blocker stamps each touched cell and the passable flag disarms it.
- **R3 proven RED then reverted (tree clean):** with the terrain fill temporarily
  skipped (an early return in `rebuild_occupancy_region`), the live gate fails on
  the wall assertion (`unwalkable tile (0,0) sub-cell (0,0) carries no terrain
  wall`) and the hermetic wall test fails likewise.
- `validate_symbols --check` = **566** named members (+2: `rebuild_occupancy_region`,
  `scratch_e`).

## Increment 40-A (Phase 3)

**THE SPINNER INPUT SIDE + `menu_action(15)` QUICKSLOT USE.** Increment 39-A wired the
quantity-spinner OUTPUT (the confirm arms read `spinner_value`) but left its INPUT
(the `+`/`-`/digit entry + the `@1`/`@x` price/quantity render) and the last inventory
action (`menu_action(15)`, the active-quickslot USE) as boundaries. Both are now PORTED —
the spinner is fully interactive and the whole inventory-action set is closed.

### The quantity-spinner INPUT/render (`input.rs` / `world_paint.rs` / `canvas.rs`)

| Source | Semantic | Status | Notes / numeric shape (R8) |
| --- | --- | --- | --- |
| `c.af:()V` | `message_box_input` | **ported (boundary retired)** | The `f207A` branch: `a(116)`/`a(117)` (`+`/`-`) step `spinner_value` WRAPPING around `[spinner_min, spinner_max]` (`+` past max → min, `-` below min → max); the digit keys (`a(118)`=0, `a(101..104)`=1..4, `a(115)`=5, `a(105..108)`=6..9) append to `spinner_input_buffer`, reparsed (`Integer.parseInt`, 0 on failure) and clamped to the range; `a(95)` clears. shape `[iadd, isub]` (the `f216O++`/`--`). |
| `c.l:(Graphics)V` | `paint_message_box` | **ported (boundary retired)** | The `f207A` branch substitutes `@1` → `spinner_base_value × spinner_value` (price) at `spinner_price_line` and `@x` → `spinner_value` (count) at `spinner_count_line`, into a TRANSIENT body clone (Java's in-place mutate-then-restore); `substitute_spinner_placeholder` mirrors the `indexOf`/`lastIndexOf('@')` splice. shape `[iadd, imul, iadd, iadd, iadd]`. |
| `c.a:(String,String,IIIII)V` | `show_quantity_box` | **updated (readers landed)** | The previously-collapsed range/base/buffer writes (`spinner_min`/`spinner_max`/`spinner_base_value`/`spinner_input_buffer`) + the `@1`/`@x` body-line scan (`spinner_price_line`/`spinner_count_line`) are now WRITTEN — the `af` entry and the `c.l` render read them. shape `[iinc]` (the scan loop). |
| `c.a:(String,String,II)V` | `show_message_box` | **updated** | Its `spinner_count_line`/`spinner_price_line` = -1 reset (was collapsed) is now a real write — a plain box clears the placeholder indices so it never substitutes. |

### `menu_action(15)` + the quickslot name (`shell_menu.rs`)

| Source | Semantic | Status | Notes |
| --- | --- | --- | --- |
| `HG.q:(I)V` case 15 | DROP-key quickslot USE | **ported (boundary retired)** | `hud_overlay_active=false; menu_flags=0; menu_selected_index=-1; c.f(); info_overlay_open=true` — the close prefix (mirrors case 11) then rebuild the info text + raise the overlay (`c.r`/`f137r`). |
| `c.f:()V` | `build_quickslot_name` | **ported (NEW method, HIGH)** | Rebuilds `quickslot_info_text` (`f145a`) from the active-quickslot binding `player_state[40]`/`[39]`/`[31+slot]`: the localized `429` line when unbound, else the display name — `localized(def_table[row[4]][0])` for the binding's category (0 `def_e`, 1 `def_p`, 2 `def_r`, 3 `def_h`, 4 `def_u`), wrapped for a weapon (category 0) with the `def_g` affix prefix/suffix (columns 6/7's high short; `def_g[gi][1]==0` ⇒ prefix, else suffix). A category outside 0..4 is a Java NPE (null def table), mirrored as a panic. shape `[ishl, iand, iadd, iand, i2s, iadd, iand, ishr, i2s, (iand ishr i2s)×3, iinc]`. |

**New owners (R4):** seven NEW field owners, each descriptor-disambiguated (R10) from
overloaded obf letters — `spinner_min` (`c.ar:I`), `spinner_max` (`c.K:I`, split from
`level_bitmask_k` `c.K:[I`), `spinner_base_value` (`c.W:I`), `spinner_input_buffer`
(`c.b:Ljava/lang/String;`), `spinner_price_line` (`c.T:I`), `spinner_count_line`
(`c.ay:I`), and `quickslot_info_text` (`c.a:Ljava/lang/String;`, `f145a`). The last is a
write-only field (its only reader is the boundaried `c.i` info painter) — the same
R7/R14 hygiene the inc-39-B render readers landed. No mirrors; `spinner_value` (inc-39-A)
is the one owner the `+`/`-` entry and the render both read.

### Increment 40-A verification

- **THE SPINNER INPUT** (`tests/drop_trade.rs`, real `_originals`)
  `spinner_plus_minus_steps_and_wraps_within_the_ported_range`: a stackable object's DROP
  opens the spinner (min 1, max 4); pressing `+` through the REAL controller
  (`process_input_actions` → `message_box_input`) climbs 1→2→3→4, `+` at the max WRAPS to
  the min, `-` at the min WRAPS to the max, `-` steps down — all without touching the
  stack. The existing `stackable_drop_spinner_drops_the_chosen_count` now drives its count
  to 3 via two real `+` presses before the DROP confirm.
- **THE QUICKSLOT USE** `menu_action_15_builds_the_active_quickslot_name_over_the_one_owner`:
  a named weapon bound to the active quickslot (`w[40]`/`w[39]`/`w[31]`) → `menu_action(15)`
  builds `quickslot_info_text` = the item's localized name over the ONE inventory owner and
  raises `info_overlay_open`; clearing the occupancy bit yields the localized `429` line.
- **THE RENDER** (`tests/message_box.rs`) `quantity_box_paints_the_running_count`: the same
  `@x@@` quantity box painted through the true `render_frame` → `paint_message_box` entry at
  `spinner_value` 1 vs 8 differs by 17 panel pixels (the count glyph) — proving the `@x`
  substitution renders.
- **R3 negative controls** (performed, RED, reverted, tree clean): neutering the `+` step
  (`wrapping_add(0)`) turns the "+ steps up" assertion RED; neutering the `@x` substitution
  in `paint_message_box` makes count 1 and 8 paint identically (`changed 0`, RED); neutering
  `build_quickslot_name`'s name write turns the quickslot-name assertion RED (`None != Some`).
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets -D warnings`,
  `fmt --all --check`, `numeric-shape` (+`--check`), `symbols` (**574** after the inc-40-B
  merge, +8: `spinner_min`, `spinner_max`, `spinner_base_value`, `spinner_input_buffer`,
  `spinner_price_line`, `spinner_count_line`, `quickslot_info_text`, `build_quickslot_name`),
  `originals-verify`, `native-smoke`, `first-ingame-frame` all green.

### Inc-40-A recommendation

The inventory-action set (`menu_action` 13/15/22/23/24/25/26/29) and the quantity-spinner
(open + `+`/`-`/digit input + `@1`/`@x` render + confirm) are now fully CLOSED. The only
residual around this surface is the `c.i` info-overlay PAINTER — the sole reader of
`quickslot_info_text` (`f145a`) — and the quick-item wheel screen (`c.B` handler / the
`f242j` quick-menu). Porting `c.i` would retire the last write-only field here; the
quick-item wheel is a larger self-contained screen for a later increment.

### Increment 41-A verification

Three `run_script_action` (`c.g:([II)V`) opcode arms landed over their ONE owners,
retiring three of the six `script_opcode_boundary` cases the inc-33/37 notes named:

- **73 — PLAY SOUND.** `HG.m(n4)` = [`request_sound`] over the one sound owner (no
  `HG.k()` stop-all, unlike the spawn/despawn music tails). Already-ported callee.
- **67 — HAS-ITEM.** Resolve the item instance (`c.b(n4,n5)` = `resolve_instance`) and
  push whether inventory category `n4` has room — a free slot (col-4 == -1) or, for the
  stackable category 2, an existing stack — over the ONE inventory owner. New callee
  `inventory_has_room` (`c.b:(I[I)Z`) is a PURE has-room read (contra the inc-33/37
  guess of an "add over the instance tables"; the actual bytecode reads only).
- **75 — QUEST-OBJECTIVE MARKER.** Set the destination area (`Q` = `hud_action_id`, the
  obf-collided scalar `c.Q:I` the `Q >= 0` action bar and `HG.a(315 + Q)` label also
  read), the marker icon (`ax`), and the objective teleport spawn (`Y`/`aw`) over their
  one owners; when the destination area CHANGES, `c.f(10,-2,0)` = `set_font_slot` resets
  text-region 10's scroll.

- **THE HEADLINE** (`tests/campaign_trigger.rs`, real `_originals`)
  `a_trigger_script_plays_a_sound_gates_an_item_and_sets_the_quest_marker`: a real
  New-Game character runs `[73, 67, 75]` through the TRUE `run_scripts`/
  `run_script_action` dispatch — the sound arm dispatches (script completes, no
  boundary), has-item pushes **1** for a free category and **0** for a filled one over
  the one inventory owner, and the marker lands on all four owners (Q/ax/Y/aw) and resets
  region 10's scroll on the `-1 -> 7` destination change.
- **R3 negative control** (in-test + performed, RED, reverted, tree clean): the in-test
  control omits opcode 75 (sound + has-item only) and proves every marker owner stays at
  its `-1` sentinel and region 10's scroll is untouched. The performed RED: neutering
  `inventory_has_room` to always return `true` turns the no-room `push 0` assertion RED,
  then reverted (tree clean).
- **Left as PRECISE documented boundaries** (deep unported subsystems; not forced):
  - **54/55 — LP (learning-point) TRAINING:** the training-menu interaction — the
    `c.a(an, 471/472, nArray)` menu open, `c.f(83)`, and the `w`/`at`/`av`/`v`/`aq`/`ac`/
    `m`/`ah`/`an` training statics (the reward/item-cost menu and its result handler).
  - **66 — GIVE-ITEM commit:** the COLLECTED path needs the unported marker-direction
    `c.c:(I[I)V` (writes the entity's col-0/1 aim vector from `m`/`v`/`d`/`b` + `c.r`);
    the inventory-FULL path drops the entity into the world (`a.a`, ported) after the
    `HG.a(227/230)` box. The `_` catch-all still names the opcode at runtime.
- **Regression** — `cargo test --workspace`, `clippy --workspace --all-targets
  -D warnings`, `fmt --all --check`, `numeric-shape` (+`--check`), `symbols`,
  `originals-verify`, `native-smoke`, `first-ingame-frame` all green. New symbols (+4):
  `quest_marker_icon` (`c.ax:I`), `quest_marker_spawn_x` (`c.Y:I`),
  `quest_marker_spawn_y` (`c.aw:I`), `inventory_has_room` (`c.b:(I[I)Z`).

### Inc-41-A recommendation

The reachable script opcodes are now ported end to end; only **54/55** (LP-training) and
**66** (give-item commit) remain as `run_script_action` boundaries. Sequence them
together in a later increment: they share the deferred item/marker subsystem — 66's
collect path and the training menu both reach the `c.c`/`c.a(an, …)` HUD-marker and
training-menu machinery. Port the marker-direction `c.c:(I[I)V` and the training-menu
open (`c.a(an, 471/472, nArray)`) first, then both arms land over the existing owners.

## Recorded deviations

Every entry is a faithful modeling choice, not a behavior change; the transliterated
observable result is unchanged for valid inputs.

- **D1 — resources.** `HG.instance.getClass().getResourceAsStream(path)` is
  modeled as a `Game.shell.resources: HashMap<String, Vec<i8>>` (the classpath as
  data). Missing resource → `NullPointerException`, as in the original.
- **D2 — RMS.** `javax.microedition.rms.RecordStore` is a minimal in-memory
  `RmsRuntime` (the device runtime `gothic-me` does not model RMS yet). Only the
  surface the game touches; `getSizeAvailable` is large by default so the normal
  path runs (the `-2` out-of-space branch is reachable and tested).
- **D3 — `load_language_table` null-guard.** `if (f11c == null) f11c = f9a;` is
  inert — `current_language_code` is `""` from `<clinit>` and never becomes null
  in this model — so the assignment is omitted (comment in source).
- **D4 — CR→LF.** `decode_lng_string` maps `'\r'`→`'\n'` in every branch (R11);
  `gothic_formats::lng` does not, so the `.lng` oracle normalizes the parser's
  output the same way before comparing. This is the ONLY transform between the two
  independent implementations, and the corpus agrees on every slot.
- **D5 — UTF-16/UTF-8 strings.** Flag-1 (UTF-16LE) and flag-2 (modified-UTF-8)
  assemble UTF-16 code units via `String::from_utf16_lossy`; a Rust `String`
  cannot hold unpaired surrogates, which Java's `String` can. No effect on valid
  corpus text (verified against the format parser).
- **D6 — R4 singleton collapse.** The cross-linked Java singleton handles
  (`HG.canvas`, `HG.instance`, `HG.ticker_thread`, `c.shell`, `c.loop_thread`,
  `c.load_task`, `b.canvas`, `b.load_lock`) collapse into the single `Game`;
  methods reach peer sub-structs directly.
- **D7 — concurrency.** `synchronized`, `Thread.yield`, `System.gc` are
  single-threaded no-ops in `b.run`.
- **D8 — `write_int_array`.** Returns `()` not `Result`: a `ByteArrayOutputStream`
  never throws `IOException`, so the original's `throws`/`catch` is inert.
- **D9 — clock.** `System.currentTimeMillis()` in `d.run` routes through an
  injected `gothic_jvm::Clock` (per gothic-jvm; deterministic in traces/tests).
- **D10 — sleep.** `Thread.sleep(110)` in `d.run` is a host capability, stubbed as
  a no-op (`host_sleep_ms`).
- **D11 — RNG seed.** `java.util.Random` is reimplemented bit-for-bit
  (`JavaRandom`); production `new Random()` seeds from wall time (unmatchable), so
  the transliteration seeds deterministically (default 0), per the oracle rule to
  seed nondeterminism (R3). Verified against the reference `Random(0)`/`Random(42)`
  sequences.
- **D12 — MMAPI as host operations (R9).** `javax.microedition.media.Player` is a
  STATE machine in `gothic-me::media`; each device-visible call records a
  `HostAudioOp` (play/stop/set-time/…) instead of producing samples. The `Player`
  lifecycle states project to the exact `getState()` integers the game compares
  (`0/100/200/300/400`). `Manager.createPlayer(stream, mime)` needs only the
  resource to EXIST (the bytes are the host's to decode); a missing file leaves
  the player null exactly as the swallowed `createPlayer` NPE would. Player refs
  are arena handles (`PlayerId`, R10). Tests assert the emitted op sequence, never
  audio.
- **D13 — collapsed ticker thread.** `HG.ticker_thread` (`f20a`) and its
  `.start()` are collapsed (D6/D7): a `ticker_thread_started` bool models
  `f20a != null`; the host drives `d.run`'s ticks. `d.run` is split into
  `run_tick` (one faithful pass) + `run` (the infinite `loop`) so a single tick is
  testable — no behavior change (the Java loop body IS one tick).
- **D14 — unnamed sound statics.** Five HG members the sound engine uses were not
  in `symbols.toml`; they got behavioral names on `GameShell`
  (`audio_dealloc_mode` `a:Z`, `audio_no_restart_playing` `k:Z`,
  `audio_category_stop_rule` `m:Z`, `audio_alloc_retry` `w:I`, `audio_ready_retry`
  `k:I`). All are real `(obf, descriptor)` HG members; each defaults to its
  `<clinit>` value (false/0) so the shipped happy path is unaffected. **Resolved
  in increment 3: promoted to `symbols.toml` (`[classes.HG.field]`, medium
  confidence); `validate_symbols --check` confirms all five resolve.**
- **D15 — `w` never resets.** `allocate_audio_player`'s retry counter `w` is
  incremented on a failed allocation but never reset (a preserved latent quirk);
  transliterated faithfully. Unreached on the shipped bank (files exist).
- **D16 — placement decode. RETIRED (increment 9).** `read_placement_tables`
  (`a.b:(DIS)V`) and its ten sub-parsers decode per-map placement into `c.*`
  runtime tables. It was modeled as a NO-OP through increment 7 (the returned tile
  grid was byte-identical to a full decode, since `read_map_section` returns the
  grid on the next line), then partially ported in increment 8 (six sub-parsers).
  **Increment 9 finished it:** the last two sub-parsers (`read_placement_category`
  `a.a:(DIS,I)V` and `read_placement_exits` `a.h`, plus the helpers
  `entity_descriptor`/`roll_placement_loot`/`combat_roll`/`random_door_mask`) are
  ported, so `read_placement_tables` is wired to run all ten in stream order and
  `read_map_section` consumes the ENTIRE placement body. Verified WHOLE-BODY
  byte-exact against the section boundary `gothic_formats::dpack` reports
  (`tests/level_build.rs`, all four sampled maps). No longer a boundary. The value
  computations that reach into the `c` sim proper (`m98a` is inlined; the loot roll
  is self-contained over `def_g` + RNG) are all local to the parse surface.
- **D17 — `c`-simulation / generator boundaries.** `set_state`'s dispatch arms for
  states 1/2/5, `load_map`'s post-guard tail, `try_load_map` (the procedural
  generator), `map_exists`, `build_entity_table`, and `build_level` call deep into
  the `c` simulation. They are transliterated only as far as this increment's
  parse surface reaches (e.g. `load_map`'s faithful early-return guard,
  `set_state`'s faithful `game_state` write); the deep callees are recorded
  boundaries that panic if executed. The tested load path (`use_saved_spawn =
  false`, slot-12 low short ≤ 0, states 3/6) never reaches them, so a full `b.run`
  executes. Deferred to increment 4+. **Increment 10 update:** `build_entity_table`
  (`a.o`) is fully ported; `build_level` (`a.c:(II)V`) and `load_map` (`a.c:(III)V`)
  are ported to their allocation/parse surface with a static call to the driver, so
  the deep `c.*` builders/resets (terrain `c.V/K/n/T/j`, `build_level`'s tail,
  `load_map`'s `a.a`/`a.q`, `c.b`'s occupancy stamp) are the surviving boundaries.
  `try_load_map`/`map_exists` remain full boundaries.
- **D18 — clock through `set_state` (increment 4).** `set_state`/`enter_state`
  gained a `&dyn Clock` parameter. Java's `c.g` takes no clock; the parameter is
  the D9 injection point for `System.currentTimeMillis()`, which `enter_state(2)`
  reaches through the menu-music `request_sound`. Same host clock `b.run`/`d.run`
  already thread; deterministic (`VirtualClock`) in tests. No behavior change.
- **D19 — host locale + null (increment 4).** `boot_engine` reads
  `System.getProperty("microedition.locale")`, modeled as a host field
  `system_locale: Option<String>` (default `None` = property null). Java passes the
  (possibly null) string to `select_language`; the ported `select_language` takes
  `&str`, so a null locale is modeled as `""`. In the shipped language modes 0/1
  the argument is unused, so this is observationally identical there; a real device
  supplies a non-null locale. Recorded rather than widening `select_language`'s
  signature (an existing Phase-3-inc-1 choice).
- **D20 — `count_menu_rows` vs the `menu_row_count` field (increment 5).** `HG`
  has both a `menu_row_count` FIELD (`p:I`, `f45p`) and the method that computes
  it (`j:(I)I`). `symbols.toml` requires unique semantic names within a class, so
  the method is named **`count_menu_rows`** there while the Rust free function
  reads naturally as `menu_row_count`. No behavior implication — a naming choice.
- **D21 — decorative-row cursors as behavioral homes (increment 5).**
  `build_menu_strings` resets six `HG` int statics to -1 and sets them from the
  first type-2 / type-3 decorative row (`t/s/r` = row-2 field 0/1/3, `y/E/z` =
  row-3 field 0/1/3). Their exact roles are unresolved and they are write-only
  scratch consumed only by the unported paint layer, so — following the D14
  precedent — they get behavioral homes on `GameShell` (`menu_row2_f0/1/3`,
  `menu_row3_f0/1/3`) recorded here rather than in `symbols.toml` yet. All six are
  real `(obf, descriptor)` `HG` int fields; promote them when the paint layer is
  ported and their semantics resolve.
- **D22 — menu-model boundaries (increment 5).** `build_menu_strings` /
  `menu_layout` / `measure_menu_height` are ported in full control flow, but three
  deep callees are precise boundaries that panic if executed: the list-content
  word-wrap (`f44c`, `build_menu_strings` when `i2 > 0`), the font-measured rows
  (`measure_menu_height`), and the per-menu-id content builders (`menu_layout`'s
  switch — save slots / settings / dialogue). All reach the text-metrics or a
  per-screen-content subsystem; the simple label-menu path (the main menu, type
  106/107 rows) never hits one, so the model builds fully. `load_sprite_frame`
  (`c.l`) and `engine_build` (`c.S`) are the sprite-atlas / engine-build
  boundaries behind `enter_state(5)` and `boot_engine`. Deferred to the
  render / engine increments. **Increment 6 update:** the `load_sprite_frame`
  sprite-atlas boundary and the `measure_menu_height` label-row (100/101) boundary
  are RETIRED (ported). The list word-wrap (`f44c`), the per-menu-id content
  builders, and the remaining measured row types stay boundaries.
- **D23 — reference-gated sprite transforms (increment 6).** The sprite blit
  `c.a(…)` reaches the Nokia `DirectGraphics.drawImage(img, x, y, anchor,
  manipulation)` for every draw. Manipulation 0 (identity, `i7 == 0` and `i8 ==
  i9 == 0`) is a plain source-over blit clipped to the frame rectangle and is
  ported faithfully. The non-identity transforms — the flip/rotate cases (`i7` 1–7,
  which pass a non-zero Nokia manipulation) and the `i8`/`i9` scale block — decide
  exact pixel row order / anchor handling that must be pinned against the reference
  before implementation (R10, the `direct.rs` discipline). They are **omitted, not
  guessed**: `draw_sprite_frame` returns without drawing for a gated transform, so
  the paintable content still renders. The only main-menu casualty is the mirrored
  divider decoration in `paint_menu_background` (two `transform = 2` draws); the
  non-mirrored twin and all other frame sprites paint. Retire when the Nokia blit
  semantics are pinned.
  - **Increment 35-B — the MIRROR family retired.** The pure-flip cases are now
    ported against the `c.a` switch (R8): `transform 2` horizontal (manip 8192),
    `1` vertical (8372 = `FLIP_HORIZONTAL | ROTATE_180`), `3` both (180), via the
    shared `Graphics::blit_transformed` mirror (native + WASM). `transform 2`
    mirrors the destination about the anchor (`x - frame_w - off_x`); 1/3 keep
    `x + off_x`. Gated by `tests/sprite_flip.rs` (pixel-exact vs an independent
    mirror).
  - **Increment 36-B — the ROTATION family retired (D23 sprite blit closed except
    the scale/shear block).** `transform 4..7` (manip 16474/270/90/16654) TRANSPOSE
    the frame; the anchor is now pinned from the `c.a` common block (the `n30`/`n31`
    offset + the `s`/`s7` clip swap uniquely determine the source→dest map — see the
    inc-36-B table), and painted through the new shared `Graphics::blit_transposed`.
    Gated in `tests/sprite_flip.rs` (scan-located swapped bbox + independent
    reindex + red proof). **Still a documented boundary:** ONLY the scale/shear
    block (`i8|i9 != 0`) — a facing-indexed per-line shear (not a plain scale) whose
    sole caller (`c.a:(IIIIIIILGraphics)V`) is un-ported, so no ported site reaches
    it. (The TILE flip/rotate D38 and the model-part flip landed the same increment
    — see D38.)
- **D24 — paint scroll-state as behavioral homes (increment 6).** `paint_menu`
  writes six `HG` statics (`f48i`/`f49n`/`f50g` bools, `f52o`/`f51d`/`D` ints)
  tracking whether the content scrolls past the window and which rows drew. They
  are written by the paint but consumed only by the not-yet-ported scroll nav, so
  — following the D21 precedent — they get behavioral homes on `GameShell`
  (`paint_can_scroll_down/up`, `paint_row_emitted`, `paint_first_hidden_row`,
  `paint_last_drawn_row`, `paint_scroll_marker_row`) rather than `symbols.toml`
  yet. Promote them when the scroll nav lands and their roles are confirmed.
- **D25 — bitmap text deferred (increment 6) — RETIRED (increment 26).** The menu
  label text draw (`c.a(String,…)`) computed the label's box (the highlight bar /
  scroll region) but painted no glyphs, because `Graphics::draw_string` had no
  glyph bitmaps (the device system font is unrecoverable). **Increment 26 retires
  this for the menu labels:** `gothic-me` now paints a substitute 5×7 face
  (`font_glyphs.rs`), and the `c.a` text chain (`draw_text_line`/`draw_text_lines`/
  `draw_string_clipped`) is ported and wired into `paint_menu_item`, so a decoded
  label renders a real glyph run. NOTE the premise correction: text is drawn with
  `Graphics.drawString` over `Font.getFont` system fonts, NOT a `.lng` glyph
  atlas (the `.lng` are plain string tables). The later increment 27 and strict
  `draw_text_lines` audit retired the word-wrap/marquee boundaries; non-ASCII
  substitute-font cells remain skipped (R11).
- **D26 — input controller guard flags as behavioral homes (increment 7).**
  `process_input_actions` (`c.Y`) nests five modal-lock booleans around the input
  arm — `quick_menu_open` (`c.j:Z`, `f242j`), `info_overlay_open` (`c.r:Z`),
  `map_overlay_open` (`c.h:Z`), `pause_key_armed` (`c.A:Z`), and
  `scripted_input_lock` (`c.p:Z`, the `|| p` override) — plus `slide_timer_ms`
  (`c.f:J`, the boot slide-show timer `keyPressed` resets). All are `false`/`0` at
  `<clinit>`, so the top-level menu arm runs by default; their sub-handlers (the
  quick-menu / info / map / conversation / message screens) are unported, so — per
  the D21/D24 precedent — the flags get behavioral homes on `GameCanvas` (low
  confidence, NOT `symbols.toml`) rather than confident semantics guessed from the
  obfuscated letter (R10). The ported `c.Y` reproduces the exact guard nest so the
  order/short-circuits match; each un-ported arm is a precise `input_boundary!`.
  Promote the flags when those screens land and their roles are confirmed.
- **D27 — `a.d` as an `EntityRef` reference view (increment 10).** Java's
  `build_entity_table` sets `d[k] = c.q[i]` (and the other placement tables) — the
  master entity table's rows are the SAME `int[]` objects as the placement tables'
  rows (aliasing), so a stamp through `d[k]` mutates the one owner and later reads
  through either handle see it. Rust `Vec<Vec<i32>>` cannot alias, so `a.d`
  (`entities`) is modeled as `Vec<EntityRef>` where an `EntityRef` names the owning
  table + row; the placement tables are the single owners (R4) and `a.d` is the
  ordered reference list. `entity_row`/`entity_row_mut` resolve a ref to its owned
  row, so every stamp lands on the owner (aliasing preserved) rather than a cloned
  mirror (which would drift — the R4 hazard). `f59a` and the registration store
  RUNNING INDICES into `a.d` (as Java does), resolved back through the ref view.
  No behavior change — the observable stamps and grid links match the aliased Java.
- **D28 — collapsed render/nav-cache resets & builders (increment 11).** The
  `load_map` resets (`a.a`/`a.q`) and the `build_level` terrain builders touch a mix
  of modeled world-construction state and UNMODELED render/model/nav subsystems. The
  modeled state is cleared/built faithfully field-by-field; the unmodeled targets are
  collapsed to documented no-ops, exactly the D6 subsystem-collapse pattern. The
  collapsed set: `a.a`'s nine tile-nav/collision scratch caches
  (`f72a/f73b/f74e/w/f75a/f76b/f91j/f92i/f93m/f94g`); `a.q`'s tooltip/scratch strings
  (`c.J`/`c.c`/`c.O` = `f251d`/`f145a`/`f146c`), the model/animation page caches
  (`c.ab`), the camera tile buffer (`c.D` = `f132a`/`f133a`), the `c.Q` table,
  and the `f221q`/`f206t`/`f201k`/`f246s` flags;
  `c.G`'s `f178j` load-request bitmask + `f183f`/`f184b` (its `sprite_frames`/
  `sprite_regions` eviction IS modeled); `c.K`'s entire camera tile-cache Image +
  dims (unmodeled — gothic-me has no mutable `Image.createImage(w,h)`); `c.T`'s
  `f127b`/`f250w`; and `c.j`'s `f245m`. The former `c.o`/packed-dialogue-cache
  collapse is retired by G-198. None affect the constructed world (tiles, occupancy, the entity
  spatial grid) the level build produces; each is restored when its subsystem (the
  render/model increment, the AI/nav sim) is modeled. `System.gc()` is a no-op (D7).
- **D29 — collapsed `build_level` tail + map-entry enqueues (increment 12).** So the
  New-Game load task can COMPLETE (`set_state(6)`), `finish_build_level` (`a.c:(II)`
  after `a.o`) and `load_map_enqueue` port their modeled scalar effects (the progress
  steps to 100, the level-origin→region-music/camera zone `c.ad`, `pending_teleport`,
  `paused`) and collapse the ~13 deep builders to documented no-ops — the player
  spawn (`c.m71f`), the NPC/AI init (`c.m75e`), the render/HUD builders (`c.m/R/v/q/r`
  + `c.a(ZII)`/`c.a(IIIIZ)` — the latter RETIRED in increment 40-B as
  `rebuild_occupancy_region`, the terrain staging), the camera (`c.ad()`), the
  world nav (`a.l/m47b/p`), and
  the two post-build map-entry trigger scans (`c.a(2/18,…)`, which run inside
  `load_map`'s swallow-try). Same D6/D28 subsystem-collapse pattern: each targets
  unmodeled state or reaches the `c` sim not yet ported; nothing between the tail and
  `set_state(6)` reads their output, so collapsing them (rather than guessing, R10)
  lets the load finish. **PARTIALLY RESOLVED (increment 16):** the NPC/AI init
  `c.m75e` (`init_entities_after_load`) is now ported for its init columns + killed-spawn
  logic + `active_enemy_count`, wired into `build_npc_states`. So `active_enemy_count` is
  now driven correctly (a hostile-bearing map now takes the combat-music branch).
  **FURTHER RESOLVED (increment 22):** the per-creature MODEL init tail (`init_model_entity`
  — `set_model`/`set_model_frame`/`set_model_state`/the group channel writes/`set_anim`) is
  now ported, so a live `b.run` sets real creatures up as MODEL entities (`render_model`
  paints them). Only the equipment roll (`a.b(i)`) and the armed-creature weapon-range +
  `weapon_anim_select` (m76b) stay collapsed (the unmodeled `f113e`/`c.i` weapon+item tables,
  RNG-affecting). The remaining ~11 builders (player spawn `c.m71f`, render/HUD, camera,
  world nav, trigger scans) stay collapsed until their subsystem lands.
- **D30 — `move_entity` pending `symbols.toml` (increment 12).** The move driver
  `a.a:([III)I` is fully ported and has the reachable caller `player_move_tick`, but
  its `([III)I` descriptor does not resolve in the N70 baseline bytecode (the
  handygames build the jadx source is from and N70 differ here; the sibling
  `axis_move` `a.a:([IIII)I` and the rest of the chain do resolve and are named).
  Recorded as a behavioral home pending the cross-build signature resolution, rather
  than a `symbols.toml` entry that would fail `validate_symbols --check`.
- **D31 — RESOLVED (increment 14).** The eager `iArr2 = f112a[iArr[11]]` load and the
  `z6..z14`/`zJ` predicate block are restored in the live loop (`entity_predicates`,
  called by `dispatch_entity_behavior`), faithful to `c.w` — a corrupt col-11 def id
  AIOOBEs the tick exactly as Java does. Superseded by D33 (the move arm's routing).
- **D33 — RESOLVED (increment 15).** `acquire_target` (`c.b(IZ)`) sets the `col22`
  waypoint + `col20` AI link and the move gate is corrected to the real `z9 && (col13 &
  0x200) == 0` (the `0x4000` flag gates only the deferred inner re-eval, not the move) —
  so an idle creature acquires the player and pursues it (live + hermetic aggro
  headlines). Supersedes increment 14's narrowed `z9 && col13 & 0x4000` routing. New
  follow-on D34: the `0x4000` set lives in the deferred combat-saturated `z8` tree, so a
  pursuer steps toward its acquired waypoint without the (deferred) per-frame refinement.
- **D32 — RESOLVED (increment 17).** `handle_entity_death` (`c.c:(I)Z`) now ports the
  dead path: mark dead (`col13 & 2`) + hidden (`col3 & 0x8000`), the occupancy re-stamp
  (`c.b(.,true)`), the persistent `enemies_killed_mask` kill-bit, and the `active_enemy_count`
  (`c.f129e`) decrement for a non-`j` creature. The loot spawn (`m82a`), death sounds, and the
  trigger fires (`c.a(15,…)`/`c.a(4,n,…)`) are collapsed no-ops — the loot/sound/trigger
  subsystems are unmodeled and no ported observable consumes them; the skipped loot RNG draws
  are a recorded consequence (as in D29). See the Increment 17 ledger.
- **D34 — RESOLVED (increment 18).** The `z8` approach/reposition chain (`c.w`'s `!bl14`
  block, CFR 4906–4980) is ported: the `a.a` reachability probe (`reachable_within`) then the
  four arms — reachable ⇒ pursue the target's combat tile; unreachable + mobile + idle-anim ⇒
  give up and return home; unreachable + no waypoint ⇒ head for the target tile; unreachable +
  leashed ⇒ **SET `col13 & 0x4000`** (the committed-move flag) and reposition toward home
  (`col23`). The ported reposition arm is what sets the flag — closing D34. Boundaries kept: the
  reachable anim-driven approach sub-branch (`c.a([IZ)` frame gate + `c.f` facing, which always
  `continue`s) and the patrol re-eval `c.b(i)`=`m81b` reached only when a leashing creature
  still carries the patrol flag (`col13 & 0x40`).
- **D35 — the sprite attack-anim step is collapsed (increment 17).** `c.a:([IZ)Z` (the
  attack-frame advance over the unmodeled sprite-animation table `c.b`) is collapsed to
  "connects immediately", so a melee hit lands the tick after it is armed rather than after the
  animation plays. The D25/D28/D29 anim-subsystem collapse pattern; only the inter-hit frame
  timing diverges (not the cooldown, damage, or death). Unobserved by any ported observable.
- **D36 — the transient global `c.n` is modeled as its dormant false (increment 18).** The
  `col30` timed-flee countdown (pre-z8 block 2) reads the boolean `c.n` (`c.w` CFR 4800/4803),
  a "force-clear-flee" flag the update loop resets to false at its own end (CFR 5046) and that
  is otherwise set only by unported event handlers (CFR 8108/11838/11868 — level/death
  transitions). Within the ported paths it is always false, so it is modeled as the constant
  `false` (the same treatment as the godmode `c.v`). Block 2 therefore reduces to the pure
  flee-timer expiry; the `c.n`-forced immediate clear is deferred with those event handlers.
- **D37 — RESOLVED for the sprite path (increment 20); the model-path split-off is D39.**
  `render_world` (`c.d`) now ports the full visible-entity block: the viewport cull, the `a.f59a`
  grid walk that threads the visible entities into two depth-sorted lists (the `c.b`/`c.d` z-sort
  over [`entity_depth_key`] `a.c`), the two render passes, and the interleaved elevated-tile pass
  `render_tile` (`c.a:(IIILGraphics)V`, identity only — the flip orientations stay D38). The
  per-entity render `render_entity` (`c.a:([IZLGraphics)V`) selects a frame from the per-type
  sprite-descriptor caches (`f119w`/`f113e`/`f114p`/`r`/`h`/`u`/`f117c` = the ported `def_*`, which
  ARE modeled) and blits it through `draw_sprite_frame_world`, advancing a creature's animation via
  `c.g` (`m99g`). So a real gameplay map now paints its foreground SPRITE entities
  (objects/items/markers/exit-class rows) and raised terrain on top of the tiles. **What remains is
  D39:** the MODEL-path entities — the player (`0x10`) and creatures/NPCs (`0x20`) — render through
  `c.d([I,Graphics)` (the composed M3G/Mascot character), which is unmodeled; `render_entity`
  collapses that arm to a documented no-op, so the model characters do not paint yet.
- **D39 — RESOLVED (increment 21).** `render_model` (`c.d:([I,Graphics)V`) now paints the composed
  character reached from `render_entity`'s tail
  (`if (((flags & 0x10) != 0 || (flags & 0x20) != 0) && !bl) c.d(nArray, graphics);`): up to four
  layered parts from the decoded `.mdl` model (`load_model`/`m97c`), routed through the per-part
  animation channels and the region table, blitted at the entity's `col4`/`col5` world point. The
  player and creatures render as composed figures over the world (the headline paints a ~300px player
  character through the true `c.f` entry). The model anim STEPPER (`advance_model_anim` — the per-tick
  `iU` advance) **landed in increment 22**, so a moving character now cycles its walk animation. What
  remains split off: the mirrored part orientation (`b4 < 0`, the D23/D38 flip family) and the
  The mirrored orientation and per-frame model bbox `f191a`/`m96a` have since landed. The `n5 == -1` dev name-label fallback inside `render_entity`
  (`drawString(HG.a(desc[0]), …)`, the localization table + font) stays a boundary.
- **D40 — RESOLVED (G-195/load-model closure).** `load_model` now resolves a zero-length payload
  through the exact packed-first `load_png_asset` scratch contract and requires successful image
  decode; failure returns through the caught arm and leaves the whole model slot `None`, as Java.
  Cross-model `e(i2,i24)` sharing is live, and same-file slots clone the immutable one-owner Model
  where Java aliases its ten parallel arrays (R4).
- **D41 — the player auto-target acquisition is collapsed (increment 23).** The `c.Z`
  arm at CFR 4588–4617 (`if (c.a())`) maintains the player's `combat_target` (`ae`),
  `has_combat_target` (`g`), and `auto_target_suppressed` (`m`) through the combat-target
  sub-methods `c.b()` (acquire), `c.Q()`, `c.b(ae)`/`c.p(ae)` (validate the link), `c.l()`
  (weapon type) — the jadx `m72a`/`m73b`/`m74b`. Those are not cleanly decompiled (unseen
  bodies + the spell/weapon-type tables), so the whole arm is collapsed to a no-op: the
  player does not self-acquire a target. The ported fire path swings at whatever
  `combat_target` already holds (a real acquisition, once ported, feeds it). Consistent with
  the D29 collapse of unmodeled sub-systems; the tests inject the acquisition the fire path
  consumes.
- **D42 — the player-kill XP/quest grant is collapsed (increment 23).** `apply_hp_damage`
  (CFR 8695–8698) credits the player on a creature kill: `c.a(25, c.a(nArray)[12], true,
  false, w)` — the reward table `c.a([I)[I` and the stat-grant `c.a(25,…)` (the same
  subsystem front the HP-regen / level-up boundaries in `player_move_tick` still defer) are
  unmodeled, so the player's XP is not credited. The observable kill and the `update_npcs`
  despawn proceed; the skipped grant is a recorded consequence, as the D29/D32 loot/reward
  collapses. Was an inc-17 panic-boundary (unreached until the player attacks); now a
  documented no-op.
- **D38 — the flip/rotate tile orientations — RETIRED (increment 36-B).** Both tile
  painters — `render_tiles_to_buffer` (`c.c:(IIII)V`) and the elevated-tile `render_tile`
  (`c.a:(IIILGraphics)V`) — now paint ALL eight orientations. Orientations 1–7 pass a
  non-zero Nokia `DirectGraphics.drawImage` manipulation (8372/8192/180/16474/270/90/16654,
  the same FLIP_*/ROTATE_* family as D23's sprite blits). The reference switch is
  byte-for-byte identical in both methods, so they share one owner
  (`world_paint::blit_tile_oriented`): the MIRROR cases go through `draw_image_flipped`, the
  four ROTATIONS through the new `draw_image_transposed` with the clip dims swapped and the
  `(rev_u, rev_v)` pinned from the offset math (the inc-36-B table). Gated end-to-end in
  `tests/sprite_flip.rs` (`tile_orientations_match_independent_reindexes_of_the_identity_tile`
  + a red proof). Oriented tiles now render.
- **D43 — message-box + pause screen state as behavioral homes (increment 28).** The
  message-box screen adds `GameCanvas` homes not yet in `symbols.toml`:
  `message_box_body` (`c.c:[String`), `message_box_header` (`c.h:String`),
  `message_box_height` (`c.a:I`), `message_box_top` (`c.j:I`), `soft_key_left_action`
  (`c.L:I`) / `soft_key_right_action` (`c.aB:I`), and `cheat_code_accum` (`c.e:J`). Each is
  a real `(obf, descriptor)` `c` member with clear semantics from `show_message_box` /
  `paint_message_box` / the paused input arm, but the obf letters (`c`/`h`/`a`/`j`) are
  heavily shared; following the D21/D24/D26 precedent they get behavioral homes here and
  promote once a broader review pins them. The screen METHODS (high confidence) are in
  `symbols.toml`. The soft-key `f207A` field is the already-named `pause_key_armed`
  (`c.A:Z`) — it doubles as the message box's numeric-entry mode flag (one owner, R4).
- **D44 — the paused cheat matcher is collapsed (increment 28).** `check_cheat_code`
  (`c.d:()Z`) compares the paused accumulator (`cheat_code_accum`, `e`) against magic
  constants and applies the cheat effect — god-mode `v` toggle, HP/stat grants via
  `apply_stat_delta`, and a Nokia `DeviceControl.startVibra` buzz. The vibra is a host call
  (unmodeled) and the effects are a cheat-only path, so `c.d` is collapsed to **no match**
  (returns `false`): the paused input still ACCUMULATES the code (`(e << 4) + button`, ported
  faithfully) but applies no cheat. The D26/D29 subsystem-collapse pattern; god-mode staying
  dormant-false is consistent with D36. This is what lets the paused input arm run each tick
  without a boundary panic, so the pause screen works through the live loop.
- **D45 — the conversation choice Vector is a typed view (increment 29).** Java stores
  heterogeneous objects in the one `Vector` `HG.a`/`c.a` — a `String` per menu label, a
  `String[]` per dialogue choice. Rust cannot hold a heterogeneous `Vec`, so the `String[]`
  elements get a typed view `conversation_choices: Vec<Vec<String>>` and the `String` ones
  stay `info_lines`. The two are never live at once (a conversation vs a menu screen), so the
  split is observably safe; it is empty for a choiceless narration line (the headline path).
  Same necessity as D27's `EntityRef` (Rust cannot express the Java aliasing directly).
- **D46 — dialogue-cache fold (RETIRED by G-198).** The earlier implementation
  routed dialogue ids through eager `language_strings`. The exhaustive `c.o:()V`
  audit proved that non-equivalent on malformed unreferenced rows. Rust now owns
  the real per-ID raw `text_cache` and `text_encoding_mode`; `dialogue_text` performs
  the retail Latin-1/UTF-16LE/readUTF decode and preserves the `"lol :D"` miss.
- **D47 — the conversation backdrop (RETIRED increment 30).** `c.a:(Graphics,ZZZI)V` — the
  full-screen decorative frame the conversation paints behind its text (`c.u` calls
  `c.a(graphics,false,false,false,portrait)`) — was a documented no-op in increment 29
  (`paint_conversation_backdrop`). Increment 30 ported the method as `paint_screen_chrome`, so the
  R4 collapse is RETIRED: the conversation backdrop now renders through the ONE owner (the same
  method the inventory/character/settings screens use). `bl=false` (no gold panel); the dialogue
  text still paints on top, so the headline (the line glyphs) is unchanged (still green).
- **D49 — `screen_tabs_visible` is a behavioral home (increment 30).** `HG.d:Z` — whether the
  current screen shows a category-tab strip (read by `paint_screen_chrome` to draw the `160`
  dividers and offset the scroll region). A DISTINCT boolean field from the `HG.d:I` paint cursor
  `paint_last_drawn_row` (same obfuscated letter; Java `if (HG.d)` forces the boolean identity).
  Written by the unported tabbed-screen setup; `false` at `<clinit>`, so the base chrome renders
  untabbed. Behavioral home, not yet `symbols.toml` (the obf letter is shared).
- **D50 — the character-screen sub-chrome is RETIRED (title increment 39-B; remainder
  2026-08-31).** `paint_screen_chrome` paints the panel title through
  `paint_scroll_tab_header`. The supposed portrait `c.m(Graphics)` no-op was a
  descriptor-level misidentification: it is `paint_health_bar`, now called for header
  126 (G-181). The final `n==126 && hud_overlay_active && !in_conversation &&
  current_menu_id∈{19,20}` tail now draws its `7×34` item-slot outline and invokes the
  already-ported shifted mana bar. The whole caller is a strict per-node crosswalk;
  focused tests cover the health call and menu-gated mana tail.
- **D51 — the equip-effect scratch is call-local (increment 35-A).** `apply_item_stat_effect`
  (`c.c:([IZ)V`) fills the item's stat contributions into a seven-entry scratch buffer — the
  `c` static `int[7]` (jadx `f151h`) — which the bytecode CLEARS to `-1` at the top of every
  call before any read and never touches from anywhere else. It carries no cross-call state
  (it is a reused allocation, not a semantic global), so it is modelled as a local `[i32; 7]`
  rather than a `GameCanvas` field. This is not an R4 split of a live static (no reader is
  desynchronized — there is none), and it keeps `game.rs` off lane-a's merge path. The
  observable result (the `apply_stat_delta` calls) is byte-identical.
- **D48 — the dialogue CHOICE subsystem (RETIRED increment 32).** The choice-list mode
  (`conversation_choice_mode`/`c.B`) — the choice paint `c.s`, the choice-mode scroll/select arms
  of `c.U`, and the choice-append opcode 49 (`c.f`) — was a recorded boundary through increments
  29–31. **Increment 32 ports it in full:** `choice_append`/`choice_append_string` (opcode 49),
  `paint_conversation_choices` (`c.s`), the `c.U` `a(55)`/`a(60)` choice-mode arms, and opcode 51
  (`if az==n4 goto n5`, the choice branch). `az` (`c.az:I`, verified a single `int`) is the one
  owner the nav writes, the paint highlights, and opcode 51 reads (R4). A branching conversation
  now runs end to end (`tests/dialogue_choice.rs`). Opcode 55 (LP-training, which also reads `az`)
  stays a boundary.

## Verification (this increment)

- `.lng` decoder **oracle** (`tests/lng_oracle.rs`): the transliterated decoder
  agrees with `gothic_formats::lng` on every slot of every real `.lng` in the
  baseline EN jar (flag 0, Latin-1) and the RU jar (flag 2, UTF-8) — ≥1800 slots
  each. Two independent implementations agreeing on real bytes. Can-fail: proven
  red by a one-unit offset perturbation, plus an in-test rotation control.
- RMS save→load round-trips (`shell_serialization.rs`): `write_int_array` →
  `read_int_array` at the stream level and `flush_save_buffer` →
  `begin_load_buffer` through the record layer; the `-2` out-of-space path has a
  perturbation control.
- b/d task state transitions (`level_load_task.rs`, `background_ticker.rs`).
- Numeric helpers vs hand-computed Java values (`shell_random.rs`, `jrandom.rs`).

### Increment 2 verification

- MMAPI model (`gothic-me::media`): lifecycle-state integers, on-demand
  prefetch, rewind = `setMediaTime(0)` (one player, not a new process),
  `setLoopCount`-while-STARTED rejection, closed-player rejection.
- Sound-engine behavior (`shell_sound.rs`, 10 tests): bank file-existence
  filtering; on-demand allocate + play-once; the rewind flags emitting
  `SetMediaTime(0)` before/after `Start`; **single-channel arbitration** — a
  lower-priority request is ignored, a higher-priority one stops the incumbent
  then starts (asserting the `Stop`→`Start` host-op order); `advance_sound_chain`
  routing `chainNext`; the `request_sound` context gate; the radio-slot context
  register; pause→resume shifting expiry by the gap. Each has an in-test control;
  the arbitration control was additionally proven red by disabling the guard.
- **`d.run` end-to-end** (`tests/sound_ticker.rs`, 4 tests, under a
  `VirtualClock`): the queue-drain tick asks the host to play (asserting the
  emitted `Start`), the expiry tick stops the host and ends the channel
  (asserting `Stop` + cleared deadline). Controls: an aborted queue is not
  drained; a not-in-game tick ignores a due deadline.

## Gates to wire (I do not edit the Justfile — R14)

`xlat-test` (from increment 1) covers `gothic-game-xlat`'s unit + behavioral
tests; `cargo test --workspace` covers `gothic-me`'s `media` unit tests. No new
recipe is required — increment 3 adds only `tests/dpack_oracle.rs`, which
`cargo test -p gothic-game-xlat` (i.e. `xlat-test`) and the workspace `test`
already run. A dedicated recipe mirroring the `.lng` oracle would help visibility:

```make
# Strict transliteration unit + behavioral tests.
xlat-test:
    cargo test -p gothic-game-xlat

# The .lng decoder oracle vs the independent format parser (needs _originals).
xlat-lng-oracle:
    cargo test -p gothic-game-xlat --test lng_oracle

# The "d"-pack loader oracle vs gothic_formats::dpack (needs _originals).
xlat-dpack-oracle:
    cargo test -p gothic-game-xlat --test dpack_oracle
```

The unit tests need NO `_originals` (synthetic blobs), so `xlat-test`'s hermetic
core stays hermetic; the two oracle tests fail loudly if `_originals` is absent
(never skip). Can-fail proofs are the in-test controls plus the demonstrated
count-perturbation and distinct-map mismatch.

## Next increment

Increment 29 landed the TRIGGER-SCRIPT INTERPRETER (`run_script_action`, `c.g:([II)V`)
and the CONVERSATION screen. An armed trigger now executes its byte-script — the control
flow (wait/jumps/compare), the 5 script globals (33/34/35), the story flags (36/37/38 over
`progress_mask_d`), the trigger enable/disable (3/4/5), and the dialogue-start (53 speaker
name + 50 start-conversation). The scrolling conversation (`c.u`/`c.t` paint, the `c.Y` `U`
handler → `c.H` advance) shows a real `.lng` line and advances to the next. The remaining
opcodes (entity spawn/despawn, reward, inventory, quest, teleport, choices) are precise
`script_opcode_boundary`s. An R4 fix consolidated the split `triggers`/`trigger_table` onto
the one `c.t` owner.

**Increment 30 landed the inventory OPCODES + the character-screen CHROME.** The pure
item-table QUERY/TAKE opcodes (68 count-≥, 69 take, 70/71 equip checks, 72 stat) now read/write
the ONE inventory owner (`c.a:[[[I`); `paint_screen_chrome` (`c.a:(Graphics,ZZZI)V`) paints the
inventory/character/settings frame + the `"" + w[46]` gold count, retiring the inc-27 `w[46]`
boundary AND (R4) the inc-29 conversation-backdrop collapse (both are the one method). The
give/reward opcodes 64/65/66/67 and the deep `remove_item_slot` drop stay precise boundaries.

**Increment 31 landed the INVENTORY item LIST render/nav/USE** (step 1 below) and
**increment 32 landed the dialogue CHOICE list + the message-box dialogue opcode 2**
(step 2 below — D48 retired; opcode 41's travel-confirm and opcode 55 stay boundaries).

**Increment 33 LANDED the campaign-trigger opcodes** (step 3): the map-teleport 45 (+
the clock threaded through `dispatch_trigger` for its immediate leave-trigger run), the
facing 46 (+ the `a.e` door override, un-collapsing D28), the entity col-12 reset 48,
the reward/debit 64/65 (over the one `player_state` owner), and the quest table 80/81
(over the new one `quest_table` owner). A scripted trigger now rewards, quest-flags, and
CHANGES THE MAP on the real world (`tests/campaign_trigger.rs`). The entity
spawn/despawn/move sim (39/40/42/43/44/47/74), give/has-item 66/67, LP-training 54,
the quest-marker HUD 75, and the travel-confirm box 41 stay precise boundaries.

**Increment 34 LANDED the travel-confirm box** (opcode 41 + `menu_action` 100/101): a
script hits 41 → the confirm box opens and blocks the slot → OK resumes the deferred
script and fires the same map-teleport as opcode 45 → Cancel dismisses with no teleport
(`tests/travel_confirm.rs`). The `z`/`g` resume statics fold into the one
`travel_resume_slot` owner (`z` aliases `active_scripts[g]`, R4). NOTE the bytecode arms
soft keys **100/101** (not the recommendation's "100/102"): 102 is a separate sibling
confirm's OK arm and stays a boundary.

**Increment 35** should tackle one of:
1. **The entity SPAWN sim (39/43/…)** — port `entity_instance_row` (`c.b:(II)[I`, a pure
   per-category lookup over `q`/`i`/`n`/`l`/`y`/`x`/`d`/`f`) and the reposition
   `c.b:(III)V` (unlink/place/relink, reusing the ported link helpers), model the 1-D
   story-progress masks `M/t/s/O/K/p/J` as the spawn-suppression owner, and record the
   `HG` sound tail (`e`/`ad`) as a boundary — so a script can make an NPC appear.
2. **save/load** (the RMS payload round-trip through a real slot) or **the EQUIP/EXAMINE
   item actions** (`menu_action` 13/22/27/15 → `c.a:(IIZ)Z`/`c.a:(IIZ)V` + the
   item-detail screens, the inc-31 boundaries).
3. **Endings + a full-campaign acceptance test** — chain the ported opcodes across
   several real maps (teleport → arrive → reward → quest → next map) and assert the
   campaign reaches an end state, once the load task can pump a real map to completion
   (currently `finish_build_level`'s terrain builders are a boundary — **RESOLVED in
   increment 40-B**: the terrain staging `c.a:(IIIIZ)V` is ported; a real map builds
   to 100% with real terrain-collision data and the state-6 frame paints).

**Increment 34-B LANDED save/load** (option 3's first half): the whole-campaign RMS
round trip — `save_game` (`c.e`), `load_game` (`c.d`), `save_slot_exists` (`c.o`) over
the already-ported `HG` transport, with the wire field order resolved from the
bytecode. A real New-Game campaign now saves to a slot and restores byte-for-byte
into a fresh game (`tests/save_load.rs`), and a malformed record is rejected cleanly.

**Increment 35** should tackle one of: the **menu wiring** that reaches these methods
from the player (the load-menu row that calls `load_game`/`read_save_timestamps`, the
save-on-pause / autosave slot-3 call site — `HG.q`/`c` menu actions, so the human can
actually save and load); the still-open options **1** (travel-confirm box 41), **2**
(the entity spawn sim), or the EQUIP/EXAMINE half of option **3**. A cheap adjacent
cleanup: remove the dead, mislabeled `persistent_state` field (see the inc-34-B
finding above) so no future reader mistakes it for a save-wire owner.

The earlier plan, for reference (step 1 = inc-31, step 2 = inc-32):

1. **The INVENTORY item list + navigation** — the `menu_layout`/`build_menu_strings` id-19/20
   item-ROW builder (icons + names via `localized_text` + counts) over the one owner, the
   `paint_menu` measured/icon arms that render it, the `c.Y` category-nav arm
   (`current_menu_id` 19/21/23/24/25 — **first disambiguate the obfuscation-COLLIDED `HG.a`
   category scalar vs the `menus:[[S`/`current_menu_id:S` fields against the bytecode**, an R10
   blocker), and `menu_action`'s (`HG.q`) use/drop/examine/equip dispatch (14/15/27/13/22). This
   completes the "give items → open the inventory → the list paints → nav moves the selection →
   use/drop updates the one owner" headline through the real paint/input path. The associated
   D50 character sub-chrome was subsequently completed (tab header, health bar, item-slot/mana
   tail); the old "portrait" label was the G-181 callee misidentification.
2. **The dialogue CHOICE list (D48)** — the choice paint `c.s`, the `c.U` choice-mode
   scroll/select arms, the choice-append opcode 49 (`c.f`, `c.a(String)`), and the message-box
   dialogue opcodes 2/41 (with the `menu_action` 103/104/105 resume that re-arms a blocked
   slot). Completes the conversation UI.
3. **The remaining script opcodes / campaign triggers** — the entity spawn/despawn/move
   (39/40/42/43/44/47/48/74 over the `q`/`a.d` sim), the map-teleport 45 (thread the clock
   through `dispatch_trigger` for the immediate inline run), the facing 46 (`a.e`), the reward
   54/64/65 (shared with the D42 stat-grant front), the give/has-item 66/67 (the per-category
   instance tables + `a.d` link), and the quest table 75/80/81. Each retires a
   `script_opcode_boundary` as its subsystem lands.
4. **The info-plate LAYOUT builder `c.m:()V`** (`build_info_plate`, an inc-27 boundary), and
   **RANGED / armed player combat** (`c.Z`'s `w[45]`/`w[42]` arms) +
   **auto-target** (D41), after the screens. The HUD weapon icon itself was
   subsequently restored and exhaustively crosswalked in G-189.

Increment 23 landed PLAYER FIRING/COMBAT + the player walk anim: the tail of `c.Z`
(`player_move_tick`) now animates the player's own model and lands a melee swing on an NPC
(reusing the inc-17 damage method + the inc-21/22 model owners) — the player attacks and an
NPC can die, retiring the `player_move_tick` tail boundary. Increment 22 landed the model
WALK CYCLE + the model-entity INIT on the real build path; increment 21 retired D39
(`render_model` + `load_model` + `set_anim`); increment 20 retired the sprite path of D37;
increment 19 landed the tile world + player; increments 13–18 built the AI/NPC sim
(D31–D36); the menu paint is increment 6. The surviving fronts, **recommended order**
(increment 24):

- **The HUD + the interaction probe (`c.X()` + `c.c(x,y)`, the collapsed `c.Z` tail).** The
  equipment/anim-page selector `c.X()` (the `a[0]` item-model table) and the 3×3 object
  probe `c.c(x,y)` (sets `interaction_target_id`/`hud_action_id`) are the last two `c.Z`
  tail collapses; painting the HUD (health/target/action prompt) makes the world screen
  live. Sequence with the bitmap-atlas TEXT below.
- **The player auto-target acquisition (D41 — `m72a`/`m73b`/`m74b`).** The `c.Z` 4588–4617
  arm that self-acquires `combat_target`: the unseen `c.b()` (acquire scan), `c.Q()`,
  `c.b(ae)`/`c.p(ae)` (validate), `c.l()` (weapon type). Needs the combat-target sub-methods
  resolved (CFR + the spell/weapon-type tables) — then the player locks a target without the
  test injecting it. Closes D41.
- **RANGED / armed player combat (the `c.Z` boundaries).** The spell/ranged cast
  (`w[45] >= 0`: `c.j(w[45])` + `set_anim(12+facing)`) and the armed melee (`w[42] != -1`:
  the `c.a()` weapon descriptor `a[0][w[42]]`) — both need the weapon/spell/projectile
  tables (shared with the NPC ranged boundary). The player-kill XP grant (D42) rides the
  same stat-grant `c.a(25,…)` front as HP-regen/level-up.
- **The armed-creature model init (`weapon_anim_select`/m76b) + the equipment roll (`a.b`).** The
  two collapsed `c.e` tail arms (D29): they need the `c.i` weapon instances + `f113e`/item tables.
  Closes the last of the D29 model/equipment tail.
- **The raised-terrain elevation builder** so the elevated-tile pass (`render_tile`) renders real
  raised terrain instead of the neutralized stub (both in-world headlines force the terminator).
  **Landed via increment 40-B for the LIVE path:** the `b.run` enter-headline paints the real
  `build_vertical_runs` chains un-neutralized; only the two first-ingame gates (which bypass
  `build_level`) still force the terminator.
- **The flip/rotate blits — DONE except the sprite scale/shear (D38/D23 rotation half retired,
  inc-36-B).** The SPRITE mirror family (inc-35-B) and the sprite ROTATIONS 4..7, the oriented
  TILES (`render_tile` / `render_tiles_to_buffer` `by2`/`b3` 1–7, D38), and the model-part flip
  (`model.rs` `b4 < 0`) all now paint, pinned from the reference offset math and gated in
  `tests/sprite_flip.rs` + `model.rs`. What remains: ONLY the sprite scale/shear block
  (`draw_sprite` `i8|i9 != 0`) — a facing-indexed per-line shear whose sole caller
  (`c.a:(IIIIIIILGraphics)V`) is un-ported; port it when a caller lands. Gate any renderer change
  against browser pixels per docs/RENDERING_TESTS.md.
- **The AI/NPC sim — the last `z8`/`c.w` remnants.** The still-deferred boundaries the ported flow
  now reaches: the anim-driven approach sub-branch (`c.a([IZ)` frame gate + `c.f` facing — shares
  the sprite-anim table above) and the leash-arm patrol re-eval `c.b(i)`=`m81b`; the `c.m80g`
  SUCCESS path-commit + `f123b` patrol build; the **ranged/projectile** attack (armed
  `col14/col15 >= 0`: `c.k/c.l` weapon range/type, the projectile spawn `c.b(n, c.a(i[n5]))`,
  `col28` ammo — needs the weapon-def + projectile-entity tables); the def-flag-`0x200`
  panic item-drop loop (needs the `c.l` item tables + dropped-entity spawn); the
  `c.m77e`/`c.m80g` trigger-14 give-ups; the idle-wander sub-block; the trailing per-frame
  anim advance; and the `c.e` model/equipment tail. Verify shapes against the bytecode
  (R10/R8). Sequence with the `c.Z` player-sim tail (shared `c` setters).

- **The player-sim tail of `c.Z`** — the combat targeting (`m72a`/`m73b`/`m74b`), the
  walk animation (`m95f`), the camera (`c(int,int)`/`ad`), and the post-tile-cross
  trigger scans (`c.a(IIIIIZ)Z`) — retires the `player_move_tick` tail boundary and
  the D26 interaction/quick-menu arms of `c.Y`. Sequences with/after the AI sim (they
  share the `c` entity setters).
- **`finish_build_level`'s collapsed builders (D29)** — the player spawn (`c.m71f`),
  the render/HUD/particle/projectile/spell builders (`c.m/R/v/q/r`), the camera, and
  the world nav (`a.l/m47b/p`). Restoring each makes the constructed world fully
  live (a positioned player, live FX). Sequence per subsystem as they land.
- **The menu-action path (`menu_action` / `HG.q:(I)V`).** `select_menu_row` on an
  action row (101/105/106/109) and the soft keys already route into it. Porting its
  menu-only arms (close/back: cases 3/6/8/11) and recording New Game / Continue /
  settings as precise `set_state`/level-load boundaries lets the main menu *do*
  something. New Game (`case 1`) / Continue (`case 5`) then reach the level build.
- **The bitmap-atlas TEXT (retires D25 + the remaining D22 text-metrics
  boundaries).** The word-wrap `HG.a:(String,Font,I[,I])` and the atlas glyph
  renderer `c.a(String,…)`/`c.r` — paint the menu LABELS (currently deferred),
  unblocking the list/measured menu screens (save slots, settings, dialogue) and
  the `f44c` word-wrap. Gate against browser pixels per docs/RENDERING_TESTS.md.
- **The reference-gated sprite ROTATION/scale blits (finishes retiring D23).** The
  MIRROR half (`draw_sprite` transforms 1/2/3) is ported in inc-35-B and the
  mirrored menu-frame dividers now paint. Remaining: pin the Nokia `DirectGraphics`
  ROTATE_* (transforms 4..7) and scale pixel semantics against the reference, then
  paint the rotated/scaled sprites.

`try_load_map` (the procedural generator) and `map_exists` are their own larger
subsystems; sequence them after `c`'s core so their `c.*` callees already exist.

## 2026-08-31 — strict method-body audit closed

The bytecode-body denominator is exhausted: **515/515** bodies reviewed,
**515/515** strict per-node crosswalks, **0 pending**, and
**238,400/238,400** selected semantic Java/Rust AST nodes decided. The final
promotions were `pathfind_divert`, `player_move_tick`, and
`run_script_action`; the interpreter accounts for all 3,573 Java nodes and its
selected Rust helper targets.

The closure pass found and fixed G-204 (`c.C` / `melee_lock_target` missing its
`-1` class-initializer store) and G-205 (`render_world` checked
`!lockpick_open` where retail checks `!in_conversation`). It also corrected the
old `player_move_tick` coarse ledger ownership and the selected-slice coverage
denominator; neither ledger correction changed production behavior.

This closes the method-body axis, not the entire transliteration. The remaining
auditable inventories are **77/432** unmapped canonical declarations and
**65/661** reverse production Rust functions, plus the explicitly recorded
interaction-speaker and script-opcode 54/55 behavior boundaries.

## 2026-08-31 — final recorded interaction/training boundaries closed

The two explicit behavior boundaries named above are now gone. Script opcodes
54/55 implement the complete LP-training loop (tiering, affordable options,
item/gold and LP charging, refusal/done routing, restart PC, prompts 471/472),
and `start_conversation` resolves a world-interaction speaker through the target
entity descriptor rather than panicking.

The bytecode proof also rejected `training_speaker_an`: retail contains one
`c.an:I`, shared with `conversation_speaker`. Removing that canonical ghost and
adding the seven real Rust training owners changes the live declaration ledger
to **362/431**. Restoring the eight explicit class-initializer values and adding
the three extracted behavior helpers raises the fully decided semantic-node
ledger to **239,231/239,231**. The reverse inventory is now **598/662**, leaving
**64** production Rust functions to classify; canonical declarations leave
**69** to crosswalk/classify.

## 2026-08-31 — declaration and reverse-production inventories closed

The final two audit axes are exhausted. Canonical declarations are
**431/431**: live constants and the collapsed `.mdl` section owners have direct
AST crosswalks, while 40 declarations with no independent Rust owner are
hash-locked in nine explicit categories (call-local scratch, dead storage,
representation collapse, and host erasure). Candidate production functions are
**660/660 accounted**: 598 semantic body targets and 62 reviewed Java-runtime,
Java-ME host, ownership, or extracted-helper adapters; zero are partial or
unmapped.

This pass found two real holes. G-208 removed a second quickslot-name
implementation whose invalid-category arm disagreed with Java, consolidating
all callers on the audited function. G-209 restored the retail
`action_row_count_al = action_key_map.length` store that canonical Java had
omitted; Rust continues to derive that immutable count from the one map owner.
After the post-closure semantic classification sweep, the strict ledger is
**515/515 bodies**, **431/431 declarations**, **240,423/240,423 selected semantic
nodes**, and **663/663 reverse production functions accounted** (601 semantic
targets plus 62 reviewed adapters). The sweep restored retail font selection,
post-paint frame-counter ordering, and all gameplay vibration call sites.

## 2026-08-31 — runtime-defect deep audit

The native boot shortcut is replaced by one full `boot_engine` call and an executable
side-effect contract. Quest-table residency, rendered quest-row lookup, fresh-session
save visibility, and disk round-trip are independently pinned. Dialogue identity now
has a six-class descriptor matrix, with a sibling descriptor→model-slot test for
in-world characters. HUD tests cover portrait-adjacent health and the no-weapon fist.
The native audio sink uses a streaming resampler with pitch and callback-continuity
controls.

The declaration count is **428/428** after removing three additional split raw owners.
An inverse classfile-identity gate now proves those 428 mappings are unique and that its
four explicit call-local erasures account for all **432/432** original fields. Full
closure remains **515/515** bodies, **240,425/240,425** semantic nodes, and **663/663**
reverse production functions. The behavioral oracle inventory reports **15/15**
high-risk regressions and **23/24** exact differential-frame checkpoints. Its one
remaining pixel checkpoint is a naturally reached multi-NPC world frame; the executable
corpus substitute verifies all 193 model-bearing placements across all 144 retail maps
(48 identities, 6 model slots).
