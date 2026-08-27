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

| Source | Semantic | Pulls in |
| --- | --- | --- |
| `c.g:(I)V` | `set_state` | c state machine |
| `c.i:(I)V` | `boot_engine` | c engine boot |
| `a.a:(III)Z` | `try_load_map` | a world loader |
| `a.c:(III)V` | `load_map` | a world loader |
| `Thread.sleep` | `host_sleep_ms` | host capability |

The MMAPI sound stubs (`sound_state`, `stop_all_sounds`, `request_sound`,
`stop_sound`, `advance_sound_chain`, `play_or_defer_sound`, `pause_all_sounds`,
`stop_player`) were RETIRED in increment 2 — see the increment-2 ledger below.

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
- **D14 — unnamed sound statics.** Five HG members the sound engine uses are not
  in `symbols.toml`; they got behavioral names on `GameShell`
  (`audio_dealloc_mode` `a:Z`, `audio_no_restart_playing` `k:Z`,
  `audio_category_stop_rule` `m:Z`, `audio_alloc_retry` `w:I`, `audio_ready_retry`
  `k:I`). All are real `(obf, descriptor)` HG members; each defaults to its
  `<clinit>` value (false/0) so the shipped happy path is unaffected. Flagged for
  `symbols.toml` review (naming stays the ledger's authority — R10).
- **D15 — `w` never resets.** `allocate_audio_player`'s retry counter `w` is
  incremented on a failed allocation but never reset (a preserved latent quirk);
  transliterated faithfully. Unreached on the shipped bank (files exist).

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

`xlat-test` (from increment 1) now also covers `gothic-game-xlat`'s
`tests/sound_ticker.rs`; `cargo test --workspace` covers `gothic-me`'s new
`media` unit tests. No new recipe is required — `xlat-test` and the workspace
`test`/`check` already run everything. Keep from increment 1:

```make
# Strict transliteration unit + behavioral tests (now includes the sound ticker).
xlat-test:
    cargo test -p gothic-game-xlat

# The .lng decoder oracle vs the independent format parser (needs _originals).
xlat-lng-oracle:
    cargo test -p gothic-game-xlat --test lng_oracle
```

The sound tests need NO `_originals` (they synthesize the resource map), so
`xlat-test` stays a hermetic gate. Can-fail proofs are the in-test controls plus
the demonstrated guard-disable perturbation.

## Next increment

The sound engine is done. Per the Phase-2 order, class **`a`'s `"d"`-pack
loader**: `read_pack_header`, `read_map_section`, `read_packed_int_table` (the R8
per-operand-widening site — port straight from the numeric shape),
`read_entity_defs`, `build_entity_table`, `build_level`, plus `load_map` /
`try_load_map` / `map_exists`. That retires the `load_map`/`try_load_map` stubs
and lets a **full `b.run`** execute (its music tail already runs). `set_state` /
`boot_engine` follow with `c`'s state skeleton. Coordinate the `"d"`-pack section
shapes with lane `formats-dpack` (FORMATS.md).
