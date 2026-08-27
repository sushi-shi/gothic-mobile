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

Each panics if executed (the ported `b.run`/`d.run` are not exercised until these
land). They pull in the big `c` simulation or the MMAPI sound engine.

| Source | Semantic | Pulls in |
| --- | --- | --- |
| `c.g:(I)V` | `set_state` | c state machine |
| `c.i:(I)V` | `boot_engine` | c engine boot |
| `a.a:(III)Z` | `try_load_map` | a world loader |
| `a.c:(III)V` | `load_map` | a world loader |
| `HG.b:(I)I` | `sound_state` | MMAPI sound engine |
| `HG.k:()V` | `stop_all_sounds` | MMAPI sound engine |
| `HG.m:(I)V` | `request_sound` | MMAPI sound engine |
| `HG.s:(I)V` | `stop_sound` | MMAPI sound engine |
| `HG.a:(I)Z` | `advance_sound_chain` | MMAPI sound engine |
| `HG.u:(I)V` | `play_or_defer_sound` | MMAPI sound engine |
| `HG.p:()V` | `pause_all_sounds` | MMAPI sound engine |
| `HG.t:(I)V` | `stop_player` | MMAPI `Player` |
| `Thread.sleep` | `host_sleep_ms` | host capability |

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

## Gates to wire (I do not edit the Justfile — R14)

Add to the `Justfile`:

```make
# Strict transliteration unit + behavioral tests.
xlat-test:
    cargo test -p gothic-game-xlat

# The .lng decoder oracle vs the independent format parser (needs _originals).
xlat-lng-oracle:
    cargo test -p gothic-game-xlat --test lng_oracle
```

and add both to `check`. The can-fail proof for the oracle is the internal
rotation control (`lng_oracle_negative_control_rotation_breaks_agreement`) plus the
manual one-unit perturbation demonstrated during development. A GATES.md row is
added below.

## Next increment

Per the Phase-2 order, the **HG sound engine** (`build_sound_bank`, `init_audio`,
`allocate_audio_player`, `start_sound`, `stop_player`, `request_sound`,
`sound_state`, `pause/resume_all_sounds`, `advance_sound_chain`) — this retires
most of the recorded stubs and lets `b.run`/`d.run` be executed end-to-end. It
needs `gothic-me` to grow the MMAPI `Player` (single-channel state, R9). Then
class `a`'s `"d"`-pack loader (`read_map_section`, `read_packed_int_table` — the
R8 per-operand-widening site — `build_entity_table`, `build_level`), which
retires `set_state`/`load_map`/`try_load_map`.
