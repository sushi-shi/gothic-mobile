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
- **D16 — placement decode is a no-op boundary.** `read_placement_tables`
  (`a.b:(DIS)V`) and its ten sub-parsers decode per-map placement into `c.*`
  runtime tables and depend on the `c` simulation (`c.c(i)`, `c.h`, `HG.e`) and on
  resolving the collapsed `c`-field identities. `read_map_section` calls `a.b`
  then `return`s the tile table on the very next line, so `read_placement_tables`
  is modeled as a NO-OP: the returned tile grid is byte-identical to a full
  placement decode (verified by the oracle). The placement bytes are left
  unconsumed — harmless, since the method returns immediately. Deferred to
  increment 4.
- **D17 — `c`-simulation / generator boundaries.** `set_state`'s dispatch arms for
  states 1/2/5, `load_map`'s post-guard tail, `try_load_map` (the procedural
  generator), `map_exists`, `build_entity_table`, and `build_level` call deep into
  the `c` simulation. They are transliterated only as far as this increment's
  parse surface reaches (e.g. `load_map`'s faithful early-return guard,
  `set_state`'s faithful `game_state` write); the deep callees are recorded
  boundaries that panic if executed. The tested load path (`use_saved_spawn =
  false`, slot-12 low short ≤ 0, states 3/6) never reaches them, so a full `b.run`
  executes. Deferred to increment 4+.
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

Increment 4 ported class **`c`'s state-machine skeleton**: `set_state` /
`enter_state` (arms 1/2/5), `reset_key_release_state`, `load_master_data`, and
`boot_engine` (prefix + boundary). `stubs.rs` now holds only the host
`host_sleep_ms`. The remaining `c` boundaries all converge on two subsystems the
current boundaries name — pick per lane direction:

- **The level build (unblocks `load_map` + `enter_state`/`boot_engine` tails).**
  `a.q()` (reset), `c.o()`, `build_level` (`a.c:(II)V`) and its ~20 `c.*` builders,
  then `build_entity_table` (`a.o:()V`) with the combat helpers `a.b:([I)I` /
  `a.a:([III)V`; then the ten placement sub-parsers behind D16's no-op
  (`a.f/g/a/h/n/k/j`) — retire `read_placement_tables` once the collapsed
  `c`-field identities they fill are resolved (names reserved at low/medium).
- **The menu subsystem (unblocks `enter_state(5)` + `boot_engine`'s `HG.g` tail).**
  `HG.g` (the `/mi` promo + menu setup `HG.a:(II)I`/`HG.a:(IIIIII)V`),
  `set_menu_state` (`HG.m27g` → the menu-string builder `HG.m24a`, over `menus`),
  and `load_sprite_frame` (`c.l:(I)Z`, the sprite atlas). `c.ac` (`load_save_times`,
  needs a `ByteSource::read_long`) rides along once `boot_engine`'s tail is reached.
- **Render or input** (NAMING order 4b/4d) are independent chunks that do not
  depend on the above; sequence per the lane plan.

`try_load_map` (the procedural generator) and `map_exists` are their own larger
subsystems; sequence them after `c`'s core so their `c.*` callees already exist.
