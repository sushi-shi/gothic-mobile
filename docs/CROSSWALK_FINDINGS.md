# AST-crosswalk findings

The three-AST crosswalk (`just port-method-audit-check`) forces every executable
node of a reviewed body — baseline bytecode, canonical named Java, and the Rust
transliteration — into an explicit pairing or a categorized one-sided
adaptation. This file is the durable log of what that exhaustiveness surfaced:
every bug, with the exact node discrepancy, why it is wrong, the fix, and a
generalized lesson for future J2ME→Rust ports (feed these into the shared
playbook's bug taxonomy). Adaptations that are *not* bugs but erase or reshape
nodes are logged too, so the next reader knows they were seen and judged.

Conventions: findings are `G-<n>` (genuine divergences), adaptations `A-<n>`
(reviewed, deliberate). Each finding names the obfuscated member and the
canonical name from `java/reconstruction/symbols.toml`.

---

## G-1 — `c.e:(I)Z` `save_game`: unchecked `w[11]` panics where Java's catch returns false

**Node discrepancy.** Java: `if (player_state[11] == -1)` is an `iaload` inside
the method's whole-body `try { … } catch (Exception) { …; return false; }`
(exception table `0..215 -> 218`). A short or unpositioned `player_state`
throws `ArrayIndexOutOfBoundsException` into that catch and the save reports
`false`. Rust: `g.canvas.player_state[11]` — a direct `Index` node with no
`JavaError` path — **panicked** instead.

**Why it is reachable.** `load_game` (`c.d`) restores whatever array lengths
the RMS record carries, with no clamp (correct, R10). A malformed or hostile
record therefore installs a short `player_state`; the next save must refuse
(`false`), not crash the process.

**Fix.** Checked access returning
`JavaError::ArrayIndexOutOfBounds` into the same caught arm
(`transliteration/crates/gothic-game-xlat/src/campaign_save.rs`), with the
red-first regression test
`save_on_short_tables_is_rejected_without_panicking` in
`tests/save_load.rs` (proven to panic before the fix).

**Lesson (for future ports).** In a J2ME body, *the try/catch boundary is part
of the method's semantics and every array access inside it is a guarded
operation*. When transliterating, enumerate the throwing ops from the
**bytecode** (`iaload`/`aaload`/`baload`/`arraylength`/`invoke*` on possibly
null refs), not from the happy path: each one needs a checked path to the same
catch. A port that checks only the accesses the *author remembered* will pass
every happy-path oracle and still crash on the first malformed save.

## G-2 — `c.e:(I)Z` `save_game`: unchecked `a[i3][i4]` / `s[i5]` loop loads panic where Java's catch returns false

**Node discrepancy.** Java: the `6x15` inventory loop's
`write_int_array(inventory[category][item])` and the 19-row quest loop's
`write_int_array(quest_table[category])` are `aaload`s inside the same
whole-body catch as G-1. Rust: `g.canvas.inventory[i3][i4].clone()` and
`g.canvas.quest_table[i5].clone()` — direct `Index` nodes, panic on a short
table.

**Why it is wrong.** Same reachability as G-1: the loop bounds are the
constants 6/15/19 while the table lengths are load-controlled data; Java
tolerates the mismatch by catching, the port must too.

**Fix + lesson.** As G-1 (same commit, same regression test). Additional
lesson: *fixed-bound loops over data-length arrays are a divergence hotspot* —
the loop constant comes from the code, the array length from persisted data,
and only the exception boundary reconciles them.

## G-3 — `c.e:(I)Z` doc comment asserted a single throwing op; the crosswalk disproved it

**Discrepancy.** The Rust body's documentation claimed "The only op that can
throw is the spawn fix-up's `b[0][3]`/`b[0][4]` access". The bytecode's
exception range covers the *whole* body, and G-1/G-2 are counterexamples that
were sitting behind that comment.

**Fix.** Comment rewritten to enumerate the real throw sites.

**Lesson.** A prose claim about exception behavior in a transliteration is a
*review artifact, not evidence*. The crosswalk's rule — every node paired, the
catch's coverage read off the exception table — is what actually verifies it.
Write the claim after the node walk, not before.

---

## Reviewed adaptations (not bugs, but they erase or reshape nodes)

### A-1 — `c.d:(I)Z` `load_game`: `new int[6][15][]` null rows become empty Vecs

Java's fresh jagged arrays hold `null` rows until each wire read fills them; a
failed load leaves the unfilled rows `null`. The Rust owners
(`Vec<Vec<Vec<i32>>>`) cannot hold null, so unfilled rows are empty Vecs. The
difference is observable only *after* a failed (returned `false`) load, and
every later Java use of a null row would NPE where Rust sees `len == 0`.
Accepted as the project-wide "no null arrays" representation; the crosswalk
records it per body instead of letting it pass silently.

### A-2 — `HG` stream pairs collapse to one owner plus a unit marker

Java holds four handles (`ByteArrayOutputStream`+`DataOutputStream`,
`ByteArrayInputStream`+`DataInputStream`); the Rust shell owns one
`ByteSink`/`ByteSource` plus `save_out`/`load_in` unit markers so the
null-ness of every handle stays observable (`begin_save_buffer`'s
create-once-else-reset branches survive node for node).

### A-3 — RMS `closeRecordStore` and its try/catch erase against the in-memory store model

The transliteration's `RecordStore` model (`rms.rs`) has no open/close state
and its `open(create=true)` cannot fail, so Java's close calls, the
close-guarding `store != null` checks, and the `RecordStoreNotFoundException`
/ `Exception` handlers around them erase. The *ordering* facts that survive
those erasures are preserved and crosswalked explicitly: `write_save_record`'s
placeholder-cleanup (`delete_save_slot`) still runs only after the store
interaction completes, and `read_save_record` still returns bytes even when
the close would have failed. If a real MIDP RMS backend ever replaces the
model, these erased nodes are the checklist of behavior to restore.
