# Converging onto the shared `j2me-*` crates

## Current immutable source (2026-08-30)

The active JVM and neutral canvas foundations now come from the public
[`j2me-preservation-kit`](https://github.com/sushi-shi/j2me-preservation-kit),
pinned to full commit `7aeba277a270eb58658d211bd3621b30956f6212`.

Nothing was discarded in that switch:

- `transliteration/crates/j2me-jvm` remains as the audited historical snapshot,
  explicitly excluded from the active workspace; `gothic_jvm` now aliases the
  pinned public `j2me-jvm` package.
- `crates/j2me-canvas` is now the game-specific `gothic-canvas` adapter. It uses
  the pinned public `j2me-canvas` for image allocation/storage while retaining
  Gothic's oracle-pinned truncating compositor and panicking constructor API.
- `transliteration/crates/j2me-me` is now named `gothic-me`, accurately marking
  the richer fonts/device/Nokia surface as a game adapter. Its portable JVM and
  canvas foundations resolve through the immutable public dependencies.

The older staged plan below is retained as the reasoning/history behind these
adapter boundaries.

Gothic 3: The Beginning was ported before the shared **`j2me-*`** crates existed.
Those crates now live in the j2me home template (`j2me/_template/`), distilled
from this port and its siblings, and are slated for publication on crates.io so
every J2ME port depends on **versioned, published** `j2me-*` crates.

This document records how this port converges onto them: the plan, the
interim-vs-crates.io strategy, the **divergences discovered** between Gothic's
bespoke crates and the template's shared crates, the **upstreaming log** of
behaviour the shared crate must gain (or reconcile) before the swap, and the
per-stage status.

## Strategy: interim (path-dep, vendored) → crates.io (versioned)

- **Interim (this phase).** Each shared crate is vendored into this repo as a
  workspace member carrying the shared **`j2me-*`** package name and
  publishable metadata, depended on by **path**. The bespoke `gothic-*` crate is
  deleted. `just check` stays green and no faithfulness gate regresses at every
  commit.
- **crates.io (later).** Each `path` dependency becomes a `version` dependency on
  the published crate. This is mechanical **only after** the divergences in the
  upstreaming log below are reconciled so the published crate and this port agree
  on API and semantics.

### The dependency-rename technique (why the source is untouched)

The manual Java/Rust crosswalk gate (`just port-method-audit-check`, locking
**429/515** bodies) hashes the **syn AST** of production Rust, and `j2me-ast-audit`'s
`visit_path` encodes the **full path token stream** — including the crate
segment. So `gothic_jvm::java_div(...)` written inline in a locked body hashes
the literal tokens `gothic_jvm :: java_div`. Renaming the crate **in source**
(`gothic_jvm` → `j2me_jvm`) would change those tokens, change the body hash, and
break the 429/515 locks en masse.

To converge the **crate** (its package name, its path-dep, deleting the bespoke
crate) **without touching a single production `.rs` byte**, each consumer renames
the dependency in *Cargo.toml* and keeps the local import alias:

```toml
# transliteration/crates/gothic-game-xlat/Cargo.toml
gothic_jvm = { package = "j2me-jvm", path = "../j2me-jvm" }
```

The package is `j2me-jvm`; the source still writes `gothic_jvm::…`, so the AST is
byte-identical and the crosswalk hashes never move. The eventual crates.io swap
is then `gothic_jvm = { package = "j2me-jvm", version = "0.1" }` — still a
Cargo.toml-only change. Dropping the `gothic_*` alias in favour of `j2me_*` in
source is a **separate, later** rewire that regenerates the affected crosswalk
hashes deliberately (a source change, not a dependency change); it is out of
scope for this structural phase.

## Divergence findings (Gothic bespoke vs. template shared)

The template crates were distilled from Gothic's, but the two have **diverged in
both API surface and semantics**. These are the reconciliations that a single
shared crate must absorb. The governing rule for this phase: **preserve Gothic's
observable behaviour** (do not adopt a template semantic that would move a
rendered pixel or a computed value); adopt/extend only where behaviour is
provably identical; **log** everything else here for upstreaming.

### j2me-jvm (`gothic-jvm` ≈ `j2me-jvm`) — identical semantics, different names

- Overlapping operations are **semantically identical**: Gothic's
  `java_div`/`java_rem`/`java_ldiv`/`java_lrem` (via `wrapping_div`/`wrapping_rem`)
  compute the same result as the template's `i32_div`/`i32_rem`/`i64_div`/`i64_rem`
  (explicit `MIN / -1` branch); Gothic's `ishl`/`ishr`/`iushr`/`lshl`
  (`wrapping_shl`/`wrapping_shr`, which already mask the count) equal the
  template's `i32_shl`/`i32_shr`/`i32_ushr`/`i64_shl` (explicit `& 31`/`& 63`).
- Naming diverges: `java_div` ↔ `i32_div`, `ishl` ↔ `i32_shl`, etc.
- Array access diverges in **form**: Gothic exposes the `jget!`/`jset!`
  **macros** (returning a value copy); the template exposes `array_ref`/`array_mut`
  **functions** (returning a reference).
- The template additionally has `JavaResult<T>`, `i32_add`/`i32_sub`/`i32_mul`
  and the `i64` family, `narrow_byte`/`narrow_short`/`narrow_char`,
  `array_2d_mut`, `new_i32_array`, and a `NegativeArraySize` `JavaError` variant.
- `Clock`/`WallClock`/`VirtualClock` are present and identical in both.

**Resolution (this phase):** the vendored `j2me-jvm` is the **union**. It keeps
Gothic's exact surface (so the aliased source and its tests are untouched, and
behaviour is identical) and **adds** the template's canonical arithmetic/shift/
narrow/array surface (the behaviour-safe part), with Gothic's names implemented
as thin delegators to the canonical ones where that is behaviour-neutral. The
one template item skipped is `new_i32_array`/`NegativeArraySize` (Gothic neither
uses nor verifies it; adding an unexercised error variant violates
"extend only when the baseline uses and verifies the surface" — REPOSITORY_STRUCTURE).

### j2me-canvas (`gothic-canvas` ≈ `j2me-canvas`) — DIFFERENT compositing (behavioural)

- `source_over` **rounding differs**. Gothic: straight integer source-over with
  **truncating** division (`out_r = (sr*sa + dr*inv) / 255`). Template:
  premultiplied with **`+127` rounding** and a `+ output_alpha/2` rounding term,
  plus an `output_alpha == 0 → 0` short-circuit. These produce **different pixel
  values** for partial-alpha compositing.
- `source_over` is **load-bearing** for Gothic's rendered frames: `gothic-me`'s
  blit calls it directly (`graphics.rs`), and the pixel-exact FreeJ2ME-Plus frame
  oracle is pinned to Gothic's result. Adopting the template's rounding would be
  a rendering regression.
- Constructors diverge: Gothic's `create_mutable`/`from_argb` **panic** on bad
  dimensions; the template returns `Result<_, ImageError>`.

**Resolution (this phase):** vendor `j2me-canvas` with **Gothic's `source_over`
and panicking constructors preserved verbatim** (behaviour unchanged, oracle
green). The rounding reconciliation and the `Result`-constructor migration are
**upstreaming items** — deciding which compositing is faithful and re-pinning the
frame oracle is a behavioural review, deferred (see Upstreaming log).

### j2me-me (`gothic-me` ≈ `j2me-me`) — Gothic is much richer (delicate)

- `gothic-me` carries faithful, game-depended device behaviour the neutral
  template core lacks: dedicated `font.rs` + `font_glyphs.rs` (Nokia bitmap font
  metrics/glyphs), `image.rs` (`createImage`/region decode), `device.rs`,
  `direct.rs` (Nokia `DirectGraphics`), and a larger `graphics.rs`. The template
  `j2me-me` has only `canvas`/`graphics`/`media`/`rms` neutral primitives and, by
  its own doc, expects the per-game oracle to pin key maps / fonts / images.
- Converging onto the template's neutral core means splitting `gothic-me` into a
  neutral core + a thin per-game device layer — a substantial refactor with real
  faithfulness risk (font glyphs, image regions, blit).

**Resolution (this phase):** structural rename only (see status). The deep
split (neutral core + thin game layer) is **Phase 4**, to be done under the live
frame oracle.

### Tooling

- **`j2me-ast-audit`** (Rust AST emitter). Gothic's and the template's have
  diverged in **node encoding** (Gothic's carries extra handling: G-12 statement-
  macro nodes, `RawAddr`, richer macro payloads). The crosswalk hashes are locked
  to Gothic's encoding, so adopting the template's content would break them. →
  **Renamed to `j2me-ast-audit`, content preserved.** Content reconciliation is
  an upstreaming item.
- **`JavaAstAuditDump.java`** (javac AST emitter). Same story: the Java-side node
  encoding feeds the crosswalk. → **Kept as Gothic's content**; reconcile with the
  template's `tools/ast/JavaAstAuditDump.java` upstream.
- **`validate_crosswalk.py`** (template, ~196 lines) vs. Gothic's
  **`validate_port_method_audit.py`** (~1482 lines). Gothic's is a mature
  **superset**: it locks 429/515 bodies + declaration crosswalks + 5-way
  perturbation self-test. Adopting the template's would destroy the gate's teeth.
  → **Kept Gothic's.** The generic `validate_crosswalk.py` must gain the missing
  teeth before it can replace it (upstreaming item).
- **`line_oracle.py`** (template) — a Python line-differential oracle engine.
  Gothic has **no** equivalent harness; its format cross-checks are Rust
  `*_oracle.rs` tests (`lng_oracle`, `dpack_oracle`, …) that the template's
  line oracle does **not** subsume. → **Not adopted** (not applicable to Gothic's
  oracle shape).

## Upstreaming log (what the shared crate must gain / reconcile)

Ordered so the crates.io swap becomes mechanical. Each is a change to the
**template/published** crate, not to this port.

1. **jvm naming.** Decide the canonical name set (`java_div` vs `i32_div`, `jget!`
   macro vs `array_ref` fn). Until then the published `j2me-jvm` must carry both,
   or this port rewires its call sites (regenerating the affected crosswalk
   hashes). The vendored `j2me-jvm` here already offers both surfaces.
2. **jvm `new_i32_array`/`NegativeArraySize`.** Add to the vendored crate when a
   Gothic body uses+verifies it (currently skipped).
3. **canvas `source_over`.** Reconcile Gothic's truncating vs the template's
   rounded compositing; whichever is chosen, re-pin the frame oracle and prove no
   new divergence. Then migrate constructors to the `Result` form.
4. **me neutral-core split (Phase 4).** Extract the neutral device primitives to
   match the template `j2me-me`; re-express Gothic's fonts/glyphs/image/direct as
   a thin per-game layer over it; verify under the live frame oracle.
5. **`j2me-ast-audit` node encoding** and **`JavaAstAuditDump.java`**: reconcile
   Gothic's richer encoding into the template (or vice versa), regenerating the
   crosswalk manifest deliberately.
6. **`validate_crosswalk.py`**: grow the generic validator to Gothic's teeth
   (429/515 body locks, declaration crosswalks, self-test) before it can replace
   `validate_port_method_audit.py`.

## Status

| Stage | Crate / tool | State |
| --- | --- | --- |
| 1 | `j2me-ast-audit` | **Converged** — renamed, content preserved, crosswalk 429/515 green + can-fail intact. |
| 2 | `j2me-jvm` | **Pinned public dependency** — consumers alias the preservation-kit package at full commit `7aeba277a270eb58658d211bd3621b30956f6212`; source + crosswalk hashes stay untouched. |
| 3 | `gothic-canvas` | **Game adapter over pinned public storage** — Gothic's `source_over`/panic API is preserved while allocation and pixel storage come from public `j2me-canvas`. |
| 4 | `gothic-me` | **Game adapter; deep split deferred** — Gothic's richer game-tuned runtime remains intact and now consumes the pinned public JVM/canvas foundations. |

Kept-as-Gothic (upstreaming, not converged): `validate_port_method_audit.py`,
`JavaAstAuditDump.java` content, `j2me-ast-audit` node encoding. Not applicable:
`line_oracle.py`.
