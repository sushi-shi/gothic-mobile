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

## G-4 — `c.g:([II)V` `run_script_action`: opcode 81 decoded short+i24 instead of byte+i24 — a script-PC desync

**Node discrepancy.** The bytecode's operand-decode tableswitch sends opcode 81
(quest-objective COMPLETE) to its own target whose first read is `baload;
istore 6` — ONE byte for `n4` — followed by the 3-byte i24 for `n5`. The Rust
decode grouped `50 | 81` together and read a SHORT for `n4`, consuming five
operand bytes where the original consumes four.

**Why it is wrong.** The script PC desyncs by one byte after every opcode 81:
every subsequent opcode of any story script that completes a quest objective
misparses (silent corruption, not a crash).

**How it survived testing.** The unit test synthesized its opcode-81 script
bytes to the WRONG layout (`[81, 0, 3, …]` — a short) and passed. The
reference had been adapted to the candidate — the exact failure mode the
crosswalk's bytecode anchor exists to catch.

**Fix.** Opcode 81 gets its own decode arm (byte + i24) and the test now
encodes the real form (`[81, 3, 0, 0, 8]`).

**Lesson.** *Never trust a decode-table grouping without reading the switch
targets in the bytecode* — decompilers and porters both love to merge cases
that look similar, and an operand-width error is invisible to any test whose
fixtures were written from the port instead of from the original data. When a
VM's operand widths are ported, generate at least one fixture from a REAL
script blob, not from hand-rolled bytes.

**Batch-4 addendum — the ENDING hang, explained.** The campaign-ending
freeze on the pre-G-4 build ("the game loops forever once the ending sound
plays") is this bug's headline casualty. The finale script's chain is
`latch → 73 (sound) → 81 (objective complete) → 64 (reward) → 76
(info-overlay close) → finale dialogue → despawn → run-off-end`. The sound
(73) was the LAST opcode to decode correctly: the old 81 arm consumed five
bytes instead of four, so from 64 onward the interpreter read a stream
offset by one byte — and whatever those shifted bytes decoded to (a
backward jump keeps `run_script_action`'s inner loop from ever reaching a
wait or the end; a garbage wait count parks the slot forever), the ending
never completed while the sound it had just started kept audibly looping.
The G-4 realignment fixes the desync class. The one remaining LOUD blocker
on the chain — opcode 76, whose five member owners (the scripted input
lock, the info lines, the menu overlay triple) all landed with the batch-3
menu recovery — is now ported, retiring its boundary; the dialogue resume
(103/104/105) and the spawn/despawn arms were already live. The whole
ending-shaped chain is regression-gated by
`ending_shaped_script_runs_to_completion_and_retires`.

## G-5 — `c.g:([II)V`: the dispatch default is a silent one-byte no-op; the Rust catch-all panicked

**Node discrepancy.** The original dispatch `tableswitch`'s default target is
the loop tail: an opcode with no arm consumes its byte and does nothing. The
Rust `_ =>` arm called the `unimplemented!` boundary — conflating the five
real-but-unported opcodes (52/54/55/66/76, which SHOULD fail loud until
ported) with retail's silent no-op for junk opcodes.

**Fix.** The boundary panic now names exactly `52 | 54 | 55 | 66 | 76`;
`_ => {}` is the faithful retail no-op.

**Lesson.** In a switch-based VM, *the default arm is real behavior* — read it
off the exception table/switch targets, never assume "unknown = error". Keep
"unported subsystem" and "original no-op" as two distinct, separately named
categories.

## G-6 — one static `c.Q:I` split into two unsynchronized Rust owners (R4)

**Node discrepancy.** `javap -p c.class` shows exactly ONE scalar
`public static int Q` (jadx `f253Q`). Its writers/readers: trigger-script
opcode 75 (`Q = n4`, the quest-marker destination area), the HUD action bar
(`Q >= 0` + `HG.a(315 + Q)`), the `Y` input handler's `a(45)`/`a(65)`
pending-teleport arms, `build_level`'s tail and `<clinit>` (`Q = -1`). The
Rust held it as TWO fields — `hud_action_id` (opcode 75 + HUD) and
`pending_teleport` (input + build tail) — each documented as "distinct from"
the other.

**Why it is wrong.** Opcode 75's marker write never armed the teleport arms
(the quest-marker teleport was inert), and a map load reset only the teleport
half, leaving a stale HUD action id — two owners drifting through disjoint
write paths.

**Fix.** Merged into the single `hud_action_id` owner (the symbols.toml name);
the field doc now enumerates every role.

**Lesson.** *Obfuscated single-letter fields collide; disambiguate by
descriptor from `javap`, and count the fields.* When two behavioral homes for
"different" fields share an obf letter AND a descriptor, they are one field —
make the split impossible by resolving every `(obf, descriptor)` against the
class's real field table before inventing a second owner.

## G-7 — `finish_build_level`'s `c.r()` collapsed to a no-op while its port sat orphaned

**Node discrepancy.** The load tail calls `c.r()` —
`compute_conversation_region`, ported in `canvas.rs` — but the Rust
`finish_build_level` rendered that step as a `build_hud` no-op stub, and the
ported function had ZERO callers. Every live conversation ran with a 0x0
text region at (0,0) while a correct implementation sat unreachable.

**Fix.** The load tail now calls `compute_conversation_region`; the live
build test carries the boot-state `sprite_meta` the real path guarantees.

**Lesson.** *A correct orphan is still a defect* (the reachability rule):
whenever a body is ported, grep the collapsed/no-op stubs for its obf id — the
call site may already exist under a placeholder name. A per-function
reachability gate (as in the sibling project) turns this class of bug into a
red build.

---

## G-8 — `HG.a:(I)I` `load_language_table`: retail publishes the table BEFORE the decode loop; the port published only on success

**Node discrepancy.** Bytecode offsets 229-238: `language_strings[table] =
new String[count]` is aastored before the decode loop, and each
`decode_lng_string(i)` result is stored directly into the published table
(offsets 249-261). A mid-loop decode throw (a corrupt `.lng` offset entry)
therefore leaves the decoded prefix behind — nulls at the tail — and the
outer catch returns 0. The Rust built a local `Vec` and published only after
the loop: a malformed table left `None`.

**Why it matters.** `localized_text` renders retail's partial table as real
strings (null tail entries → `""`), and `refresh_language_tables` sees the
table as loaded. With `None`, a policy-1 table would be re-loaded (and re-fail
with -1) on the next refresh — a different boot outcome on the same bytes.

**Fix.** Incremental publication over the one owner; regression test
`a_malformed_lng_keeps_the_partially_decoded_table` proven red on the pre-fix
code.

**Lesson.** *Assignment order into globals is behavior.* When Java fills a
just-published array in place, a port that builds locally and publishes late
has changed every partial-failure outcome. Translate the store order, not the
end state.

## G-9 — `HG.a:(Ljava/lang/String;)I` `select_language`: a mode-3 null map is retail's uncaught NPE, not a skip

**Node discrepancy.** `for (i = 0; i < language_code_map.length && ...)` —
with a null map (reachable: `/ldf` declares mode 3, then its map read throws;
`load_language_descriptor` catches and returns -1 leaving the mode set and the
map null) retail throws an UNCAUGHT NPE out of `select_language`. The Rust
`if let Some(map)` skipped silently — a clamp (R10).

**Fix.** The map (and each entry) access is now `expect`-modeled as the crash
it is.

**Lesson.** *A silent `if let` over a value Java dereferences unconditionally
is a semantic change, not a nicety.* Model uncaught JVM exceptions as what
they are (a crash) — or you invent a recovery path retail never had, and later
layers get built on it.

## G-10 — `HG.r:(I)V` `allocate_audio_player`: the failure sweep's re-read comparand self-limits; the port hoisted it

**Node discrepancy.** On a failed allocation the sweep clears every channel
row whose file id matches — but the bytecode (offsets 382-388) RE-READS
`sound_channels[channel][1]` each iteration. Clearing the channel's own row
flips the comparand to -1, so rows AFTER it with the original file id are
left mapped (and the already-cleared -1 rows "match" harmlessly). The Rust
hoisted the comparand into a local and cleared every matching row.

**Why it matters.** With shared-file channels on both sides of the failing
one, retail leaves the later channels allocated (they keep playing through
their player); the port unmapped them — different channel state feeding every
later arbitration.

**Fix.** The comparison now re-reads the owner cell per iteration; regression
test `failed_alloc_clear_is_self_limiting_like_the_bytecode` proven red on
the pre-fix code.

**Lesson.** *A loop that mutates the table it scans is defined by its exact
read schedule.* Hoisting a "loop-invariant" global read is only safe when the
loop provably never writes it — in obfuscated code, check the bytecode's
getstatic/aaload placement before lifting anything out of a loop.

Bytecode-over-decompiler note (no G number — the PORT was right): the `/ldf`
mode-3 map count IS `(byte)`-cast (`i2b` at offset 80). CFR prints a bare
`int` read, which would accept 128..255 — trusting it would have introduced a
bug. The crosswalk's bytecode anchor cuts both ways.

## G-12 — the crosswalk's own emitter: statement-position macros were invisible to the node inventory

**Discrepancy (in the gate, not the game).** `j2me-ast-audit` (formerly
`gothic-ast-audit`) visited only
`Expr::Macro`; a macro in STATEMENT position (`input_boundary!(...)`,
`unimplemented!`, `panic!`) produced ZERO semantic nodes. The AST hash still
locked any drift, but the exhaustiveness denominator had a hole: a boundary
panic could sit inside a "fully crosswalked" body without ever demanding a
pairing decision.

**Fix.** `visit_stmt` now records `Stmt::Macro` with its full token payload.
No previously crosswalked body contained one (the gate stayed green
unchanged); the input arms' eleven boundary macros became visible nodes and
are now explicitly classified in the `c.Y` crosswalk.

**Lesson.** *Audit the auditor's node taxonomy against the language's actual
AST surface* — every syntactic position that can carry behavior (statement
macros, const blocks, attribute-gated items) must map to at least one node,
or exhaustiveness quietly excludes it. The sibling project's emitter shares
this hole.

**Back-port recipe for stalker** (`transliteration/tools/stalker-ast-audit/
src/main.rs`, `impl Visit for BodyNodes`): add

```rust
fn visit_stmt(&mut self, node: &'ast syn::Stmt) {
    if let syn::Stmt::Macro(statement) = node {
        self.push("MACRO", statement.mac.to_token_stream());
    }
    visit::visit_stmt(self, node);
}
```

then re-run `just port-method-audit-check`: any body whose node count grows
contains a previously invisible statement macro and needs its crosswalk
extended (the counts are ratcheted, so the gate itself lists them).

## G-13 — `c.a` (sprite draw): the guard ladder's crash surface was coalesced into silent no-ops

**Node discrepancy.** The bytecode's guard order is: regions-table null,
meta-table null, `sprite_meta[sprite*11+3]` page read (**before** the sprite
bounds check — an out-of-range or negative sprite id is an uncaught AIOOBE),
bounds, regions-row null, stride bounds, `sprite_frames[sprite][0]` null (a
missing frames row is an uncaught NPE/AIOOBE). The port had reordered this
into safe `get()` chains that silently painted nothing for every state
retail crashes on — and the sprite_flip test harness *exploited* the lenient
guard (an empty meta table "passed" where retail's null-check returns).

**Fix.** The exact bytecode ladder with faithful panics; the harness now
models the initialized atlas. Red-first test
`out_of_range_sprite_id_crashes_like_retail`.

**Lesson.** *Guard ladders are ordered crash surfaces, not interchangeable
predicate soup.* Translate them in bytecode order and let each read fail the
way retail fails — a "defensive" reordering silently invents tolerance, and
test harnesses then grow to depend on it.

## G-14 — `c.a` (sprite draw): the transform switch's default DRAWS; the port painted nothing

**Node discrepancy.** The transform `tableswitch (0..7)`'s default target
(bytecode offset 571/1099) is the `clipRect` + `drawImage` tail with the
offsets and manipulation still 0 — an unknown transform paints the ATLAS'S
TOP-LEFT CORNER through the frame-sized clip at the common destination. The
Rust `_ => return` painted nothing.

**Fix.** A faithful default arm (zero offsets, manip 0). Red-first test
`unknown_transform_paints_the_atlas_corner_like_retail` (pixel-verified
against the coordinate-encoding atlas).

**Lesson.** *A switch default that falls through to shared tail code is
behavior, not absence* — the same class as G-5, but on the RENDER path where
the divergence is visible garbage vs. an invisible sprite. When porting a
switch, trace the default's target offset before writing `_ => return`.

**The tile twin (same batch):** the shared tile blit's orientation switch has
the same drawing default — and its selector is a FOUR-bit map nibble, so
values 8..15 are real map data, making the divergence reachable from shipped
content. Fixed in `blit_tile_oriented` alongside `render_tile`'s guard-order
fix (the page check now precedes the coordinate math; the one remaining
lenient arm — a still-absent page row — is a RECORDED COMPENSATION for the
unported map-load marking, not a claim about retail). En route, the
`build_render_progress` no-op collapse was retired: `c.a:(ZII)V`
`load_flagged_sprites` is ported whole (compaction, page-order sort, the
progress ladder, frame-bit loads, index close), so the live build loads its
marked pages exactly as retail.

## G-15 — `symbols.toml`: one bytecode member, two accepted names — the ledger was not injective

**Node discrepancy.** The naming authority held 20 duplicate claims: two
entries mapping the same `(class, obfuscated name, descriptor)` member to
DIFFERENT canonical names (e.g. `c.b:([I)I` was both `occupancy_tile` and
`entity_combat_tile`; `c.j:[[I` was both `projectiles` and `table_j`).
Nothing validated injectivity, so both names looked equally authoritative and
downstream work picked whichever it found first.

**Fix.** `tools/java/validate_symbols.py` now tracks every
`(kind, obf, descriptor)` per class and fails on a second claim (proven red
with an injected duplicate). All 20 duplicates were adjudicated — the
Rust-used name kept, evidence text merged into the surviving entry — leaving
559 injective entries.

**Lesson.** *A naming ledger must be injective per member and a gate must
enforce it.* Every duplicate is a fork in the road: half the port walks one
name, half the other, and the two halves stop finding each other — which is
exactly how the G-16 duplicate owners were born. Add the duplicate-member
check on day one, not after the ledger has grown by accretion.

## G-16 — duplicate Rust owners for one original static (R4 splits the G-15 forks created)

**Node discrepancy.** Four of the G-15 name forks had matured into real R4
violations:

* `c.j`/`c.o`/`c.v` (`int[][]`) each had TWO Rust fields — the live
  `table_j`/`table_o`/`table_v` owners plus dormant
  `projectiles`/`particles`/`active_spells` duplicates with zero code
  references. Had the combat port started from the dormant trio, the build
  writes and the projectile/particle/spell reads would have used
  unsynchronized mirrors of one original static.
* `c.b:([I)I` was transliterated TWICE — `occupancy_tile` (2 callers) and
  `entity_combat_tile` (16 callers), byte-identical math — two audit surfaces
  for one bytecode body.

**Fix.** The dormant field trio deleted (their real roles folded into the
`table_j`/`table_o`/`table_v` doc comments: after the build those rows ARE
the live projectile/particle/spell records); `occupancy_tile` deleted and its
callers redirected to `entity_combat_tile`; the `gamecanvas-static-owner`
group re-locked without the ghosts.

**Lesson.** *Every duplicate name becomes a duplicate owner eventually.*
When a naming fork is found, don't just fix the ledger — grep the port for
BOTH names, because each may have accreted its own field or function by the
time the fork is noticed. The declaration-group inventory hashes are what
made the ghosts visible as `rust_only` residue rather than silent spares.

## G-17 — `menu_action` 23 vs 24: two `c.a(boolean)` OVERLOADS, one Rust callee

**Node discrepancy.** The action dispatcher's SELL confirm (case 23) calls
`c.a:(Z)V` — `give_transfer`, the sell/give commit — but the BUY confirm
(case 24) calls `c.a:(Z)Z` — a completely different method (the
container/shop take-or-buy commit, walking `container_contents` and paying
via `add_gold`), whose boolean result is popped. CFR renders BOTH call sites
as `c.a(true)`, and the port had merged them: `23 | 24 =>
give_transfer(g, true)` — a BUY would have silently run the SELL commit.
The ledger had no name for `c.a:(Z)Z` at all (it now carries
`take_or_buy_container_item`); case 19's two `c.a(false)` sites are the same
overload, caught in the canonical recovery.

**Fix.** Case 24 split into its own loud boundary (the buy commit's
subsystem — the case-19 shop arm that opens the box — is equally unported),
with the regression test
`menu_action_buy_confirm_is_a_loud_boundary_not_give_transfer`; the
canonical Java calls `take_or_buy_container_item(true)` and the overload is
named and evidenced in `symbols.toml`.

**Lesson.** *Obfuscated overloads are invisible in decompiled source* — `a(Z)V`,
`a(Z)Z`, and `a(Z)I` all print as `a(...)`, and a port that wires call sites
from CFR text alone will conflate them. Resolve EVERY call site to its exact
`invokestatic` descriptor before wiring it, and make the naming ledger carry
one entry per (name, descriptor) — an unnamed sibling overload is a wiring
bug waiting to happen. The same class as G-15's duplicate names, from the
opposite direction: there one member had two names; here two members shared
one.

**The canonical-tree instance (same sweep):** eight input-controller call
sites in the canonical `GameCanvas.java` invoked `rebuild_menu`
(`HG.a:(I)V`, the menu-14 content builder) where the bytecode's ten `HG.a`
call sites in `c` ALL resolve to `HG.a:(S)V` `build_menu_strings` —
`current_menu_id` is a `short`, so the mis-named call still compiled by
widening. Fixed to `build_menu_strings`; `menu_layout`'s recovery pinned the
`f:(I)I` (case 21, `build_dialogue_menu`) vs `f:(I)V` (case 24,
`build_item_detail_page`) split the same way. The canonical reconstruction
is subject to the same descriptor discipline as the port.

## G-18 — the stack-count separator is `"x "` — the port dropped the space

**Node discrepancy.** Both stack-count prefixes — the inventory item row
(`HG.a:(G,S,ZII)I`, constant `#461`) and the interaction tooltip
(`c.c:(II)V`, constant `#793`) — append the two-character string `"x "`
(x + SPACE): retail renders `5x Arrows`. The Rust used a bare `"x"` in both
places (`5xArrows`). Invisible in javap's comment column (`// String x`
prints identically for both pool entries — the trailing space is trimmed);
only decoding the raw CONSTANT_Utf8 length disambiguates (`HG`'s pool holds
BOTH `"x"` and `"x "`; the used one is `"x "`).

**Fix.** Both format strings carry the space; regression test
`probe_tooltip_stack_prefix_keeps_the_retail_space` locks the tooltip
prefix.

**Lesson.** *String constants must be verified from the raw constant pool,
not from javap's echo* — javap and some decompilers trim or fold
trailing/invisible characters, and a one-character text divergence is
exactly the kind of drift a pixel diff of a font-rendered label will not
catch either. When a class pool holds near-identical string constants,
resolve the ldc INDEX, not the printed text.

## G-19 — the ledger bound one overload's name and evidence to its sibling

**Node discrepancy.** `a.a:([IIII)I` (the OUTER `move_entity`: unlink, sweep,
diagonal split, relink) carried the name `axis_move` with evidence describing
the INNER per-axis mover — which is the sibling overload `a.a:([IIIII)I`
(one more `I` in the descriptor), itself absent from the ledger. Any future
canonical body written from the ledger would have called the wrong mover, and
the Rust names (`move_entity` calling `axis_move`) silently disagreed with
the naming authority.

**Fix.** `([IIII)I` renamed `move_entity` with outer-mover evidence;
`([IIIII)I` added as `axis_move` with the inner-mover evidence. Caught while
preparing `player_move_tick`'s canonical body (its `a.a(w, x, y, 4128)` call
resolves to the outer overload).

**Lesson.** *The G-17 descriptor discipline applies to the naming ledger
itself* — an evidence paragraph that describes behavior must be checked
against the descriptor it sits under, especially for overload families where
the descriptors differ by one character. When naming one member of an
overload family, name the siblings in the same pass so no evidence can drift
onto the wrong row.

## G-20 — `pick_object_at_tile`: the container branch was un-nested from the creature gate

**Node discrepancy.** In the bytecode, BOTH col-13 reads (`(d[i][13] & 2)`)
sit INSIDE the creature block — `if ((flags & 32) == 0) break block22;`
skips them for every non-creature row, and an 0x20 row that picks nothing
advances to the next list entry WITHOUT reaching the door check. The Rust
had hoisted the container pick out of the gate: it read `row[13]` for every
entity kind — and the placement tables' rows are 9/11 columns wide, so the
first live probe over a mixed tile list (an exit row at the player's tile)
crashed where retail never reads past the narrow rows' width; a wide
non-creature row with bit 2 coincidentally set would instead have picked
WRONGLY.

**Fix.** The creature pick, the container pick, and the picked-nothing
next-in-list advance are all inside the `0x20` gate, exactly as the
`block22`/`block23` structure; regression test
`pick_skips_a_narrow_non_creature_row_without_reading_col13`. Surfaced by
retiring `player_move_tick`'s tail collapse — the newly-live per-move probe
was the first caller to walk a real mixed list.

**Lesson.** *A decompiler's labeled-break ladder is a nesting tree, not a
sequence* — CFR renders `break block22`/`break block23` as flat code that
reads like consecutive ifs, and flattening it changes which rows a guard
protects. Reconstruct the block tree (which break exits what) before
porting, and test object-walks over MIXED entity kinds, not just the kind
the branch was written for.

## G-21 — the door pick called class `c`'s `(I[I)I` where retail calls class `a`'s

**Node discrepancy.** The chest-door arm (door type 8) calls
`a.a:(I[I)I` — `resolve_container_slot_base(idx, null)` — to find the
door's container slot. Class `c` carries a method with the IDENTICAL
descriptor (`c.a:(I[I)I`, `offense_by_type`), and the port had wired that
one: the pick probed an offense stat as if it were a container base (and
panicked on the null-model empty slice). CFR prints both call sites as
`a.a(...)`/`c.a(...)` — one character of class qualifier apart.

**Fix.** The arm calls the ported `resolve_container_slot_base` (whose door
branch reads `placement_exits[s][9]`). The unbuilt-`c.Q` reads in the two
container picks are RECORDED COMPENSATIONS (the `a.p` stock builder is
unported; an unbuilt table reads as "no contents", a built one is indexed
exactly as retail).

**Lesson.** *The G-17 descriptor discipline needs the CLASS too* — resolve
every call to `(owner class, name, descriptor)`, not descriptor alone.
Same-descriptor same-name methods on different classes are common in
obfuscated code, and a wrong-class wire type-checks perfectly.

## G-22 — `move_toward_target`'s blocked revert re-scanned for targets instead of unstamping

**Node discrepancy.** In `c.e:(I)V` (`move_toward_target`), the FAR-step
blocked-revert arm reads in CFR as `c.b(q[n], false)`. The bytecode (offset
1116) invokes `c.b:([IZ)V` — `register_in_occupancy_grid(q[n], false)`, the
occupancy unstamp. The port had wired the same-LETTER, different-descriptor
`c.b:(IZ)V` — `acquire_target(i2, false)` — so a creature whose step landed
on a blocked tile ran a full target re-acquisition (rewriting `col20`,
`col22`, and the `col26` anim timer, and possibly re-aiming mid-approach)
where retail merely lifted its occupancy stamp before re-linking and
diverting to the `m80g` re-path.

**Fix.** The arm calls `register_in_occupancy_grid(er, false)`
(`world.rs::move_toward_target`), comment-tagged G-22. The batch-5 patrol
port of the same method (the `col13 & 64` follower branch) landed in the
same slice and its arrival triggers use the SINGLE-res `col0` halves —
distinct from `m80g`'s `s/2` double-res halves — another place the same
trigger call takes different coordinate scales three lines apart.

**Lesson.** *The G-21 discipline applies to argument SHAPES too*: `b(q[n],
false)` and `b(n, false)` differ only in whether the first argument is the
row or its index — invisible in obfuscated CFR reading, decisive in the
bytecode descriptor. Every `X(<row-or-index>, bool)` call in a port must be
re-verified against the invoked descriptor, not the CFR argument spelling.

## G-23 — the canonical `placement_items` declaration was bound to the wrong raw field

**Node discrepancy.** The canonical GameCanvas declared `placement_items`
doc-tagged `c.l:[[I` — but the ledger (the naming authority) binds `c.l` to
`placement_objects` and reserves `placement_items` for `c.d:[[I`, and the
Rust owners agree (`c.f115l` → `placement_objects`, `c.f116d` →
`placement_items`). The one canonical use — the panic potion-drink arm's
`entity_descriptor(placement_items[t3])`, whose retail read is `c.a(c.l[n3])`
— therefore wore the wrong table's name, and the declaration group happily
paired the canonical `placement_items` (really c.l) to the RUST
`placement_items` (really c.d) by exact-name match: a cross-field bind.

**Fix.** The declaration is renamed `placement_objects` (its c.l tag kept),
a real `placement_items` (c.d) declaration added, and the potion arm reads
`placement_objects[t3]`. Surfaced while crosswalking the placement parsers
(`a.g` fills c.l sized `n + tally_j + 15`; `a.a(DIS)` fills c.d sized
`n + tally_n` — the parsers pin the identities beyond doubt).

**Lesson.** *Name-for-name group pairing is only as safe as each side's
binding to the RAW field.* A java-side one-sided adaptation (the potion arm
carried no Rust nodes) can smuggle a wrong-field name into the tree, and the
exact-name pair then "confirms" it against the other side's correct field.
When recovering a body whose nodes will be one-sided, resolve every field
reference against the ledger's (obf, descriptor) — not against a
neighboring doc comment.

## G-24 — `add_inventory_item`'s free-slot copy snapshotted the row before the unlink

**Node discrepancy.** Retail `c.c:(I[I)Z` passes the world item row as a live
`int[]` alias and, in the free-slot branch, calls the spatial-grid unlink
(`a.b:([I)V`) *before* the column copy-loop — and the unlink mutates the row
(clears the col-3 link bit `0x2`, sets col-1's low half to `0xFFFF`), so the
inventory copy inherits the *cleared* link bit. The first Rust port took one
snapshot clone at entry (the D27 `EntityRef` representation) and copied from
it, so the inventory row kept the stale `0x2` — a persistent wrong flag on
every picked-up item that had been placed in the world (i.e. nearly all of
them). Col 1's divergence was masked (the copy tail resets cols 2/1/0 to -1);
col 3's was not.

**Fix.** The free-slot branch re-clones the live row after the unlink and
copies from that; the other post-unlink reads (cols 2/4/6 for the trigger
args, the potion counters, and the quickslot key) were verified untouched by
the unlink and keep the entry snapshot.

**Lesson.** *A Java `int[]` parameter is an alias, and every callee between a
snapshot and a read is a potential writer through it.* When the D27
`EntityRef`+clone representation replaces an alias parameter, the review must
walk each interleaved call and re-derive, column by column, which reads may
see mutations — the snapshot is only correct for columns no callee writes.
Caught during the entry pairing for this body: pairing the copy-loop nodes
forced the question of *which* row state the loop reads.

## G-25 — script opcode 66 called the direction helper where retail collects the item

**Node discrepancy.** The `c` class holds TWO `c(int, int[])` statics — `c.c:(I[I)Z`
(`add_inventory_item`, the inventory intake) and `c.c:(I[I)V` (`marker_direction`,
the normalized marker-direction write) — and CFR/jadx render both call sites as
`c(i2, iArr)`. The canonical opcode-66 (GIVE ITEM) arm had recovered its collect
path as `marker_direction(op1, given)`; the baseline bytecode at the arm
(`c.g:([II)V` offset 3686) is `invokestatic c:(I[I)Z; pop` — retail runs the
add_inventory_item intake and discards the result. The wrong callee would have
computed a direction vector into a scratch array and never collected the item.

**Fix.** The canonical arm calls `add_inventory_item(op1, given)`; the
`marker_direction` stub keeps its (verified distinct) identity with its bytecode
behavior documented; the Rust ports the arm (`resolve_instance` →
`inventory_has_room` gate → the hidden-bit clear → the popped intake, else the
227/230 box + `place_entity` at the player).

**Lesson.** *G-17 was not a one-off: every same-letter overload pair the
decompilers conflate is a standing hazard, and a "recovered" one-sided arm is
still unverified until its `invokestatic` descriptors are read from the
bytecode.* When a canonical call's target has a same-name sibling, resolving the
descriptor at the call site (javap, not the decompile) is mandatory before the
arm is trusted — especially for arms recorded as boundaries, whose calls no test
exercises yet.

## G-26 — a ghost second declaration of `c.h:Z`: `hint_flag_h` never existed

**Node discrepancy.** The canonical GameCanvas carried BOTH `quickslot_use_open`
(`c.h:Z`, the N-3-resolved quickslot USE overlay flag) and a `hint_flag_h`
"death-cleared interaction-hint flag (behavioral name, low)" doc-tagged the
SAME `c.h:Z` — but `javap -p` shows exactly one `public static boolean h`. The
recovered death branch in `player_move_tick` wore the ghost name
(`hint_flag_h = false`) where the bytecode clears the real flag — retail closes
the quickslot USE overlay when the player dies. The phantom declaration also
inflated the declaration-group's java inventory as a spurious `java_unpaired`
row.

**Fix.** The `hint_flag_h` declaration is deleted; the death branch clears
`quickslot_use_open`; the group and every touching method re-locked.

**Lesson.** *The G-23/G-25 rule extends to fields recovered at different
times: when a NEW identity claims an (obf, descriptor), grep the canonical for
an OLD behavioral declaration of the same pair before adding a second one.*
Same-pair duplicates typecheck fine (distinct Java names) and the group
validator sees only a harmless unpaired row — a positive duplicate check
(`javap` count vs canonical count per (obf, descriptor)) is what caught this.

## G-27 — a second ghost pair: `entity_center_y` duplicated `a.c:([I)I` (= entity_depth_key)

The G-26 pattern struck again one batch later: the canonical World carried both
`entity_depth_key` (the ledger identity of `a.c:([I)I`, the z-sort key) and an
older behavioral stub `entity_center_y` doc-tagged the SAME pair — `javap -p a`
shows one `c(int[])`. The recovered armed-melee enchant arms anchored their
effect spawns on the ghost (`entity_center_y(target) + 1`); the bytecode
expression is the depth key + 1 — exactly the anchor the effect-follow steppers
use, which is what exposed the duplicate. Ghost deleted, callers re-pointed,
`compute_and_apply_damage`'s java hash re-locked. The G-26 lesson's positive
duplicate check (javap count per (obf, descriptor)) found this one; a sweep of
the remaining stubs for same-pair duplicates is now part of closing each
subsystem.

## G-28 — `load_map`'s map-transition arm called an already-ported `save_game(3)` through a mislabeled boundary

`a.c` (load_map)'s transition arm — taken whenever `c.w[11] != map` — reads in
the bytecode as `iconst_3; invokestatic c.e:(I)Z; pop`: the slot-3 map-change
AUTOSAVE (`save_game`, result discarded), preceded by the map-14 `w[0] =
2031633` spawn override. The Rust carried it as
`load_map_enter_loading_state`, a boundary whose message claimed it "enters
the loading state (the c state machine)" — a Phase-2 misreading of `c.e`
(same obf letter as `move_toward_target c.e:(I)V`, an R10 miss). The callee
had been fully ported in `campaign_save.rs` for several batches, so retail's
map-change autosave silently did not exist in the Rust: leaving for another
map and dying there would retail-resume at the transition, but the Rust had
no slot-3 record. The tested New-Game path never fired the arm (its `w[11]`
is preset to the target map), which kept the gate suite green around the gap.
Fixed by threading the clock into `load_map` and calling
`save_game(g, 3, clock)`; the `full_run_reaches_the_loader` gate graduated
from a should-panic into a positive proof (the autosave stamp + state 6).

**Lesson:** a boundary's MESSAGE is a claim that needs the same descriptor
discipline as a port — before trusting "unmodeled", resolve the obf call
target against the ledger; a same-letter overload can hide an already-ported
callee behind a stale label. Sweep the remaining boundary messages for call
targets that the ledger now names.

## G-29 — the boot engine-build boundary starved `init_sprite_atlas` of its caller

The G-28 sweep found its sibling immediately: `boot_engine`'s case-1 arm —
`S(); s(); HG.l(); l(159);` — stayed a boundary whose doc claimed `c.S` is
"the renderer/world init" that "reaches the c simulation". The ledger names
`c.S:()V` `init_sprite_atlas`, FULLY ported in `sprite.rs` (the /i header
read, the 32767 catch fallback, the persistent-sprite preload pass) — and
orphaned: nothing called it, the exact correct-orphan defect the rules name.
`c.s:()V` (`alloc_model_slots`) is the nine 8-slot model-array alloc that
collapses into the one `models` owner (R4); `HG.l` (`init_audio`) and
`l(159)` were ported long ago. `engine_build` is now the four-call sequence,
`init_sprite_atlas` has its production caller, and the two boot gates
graduated from should-panic to positive proofs of the engine build's
observables (the catch-fallback buffer, the model slots, the failed-soft
sprite-159 warm).

**Lesson:** the G-28 sweep generalizes — every boundary message naming obf
letters is worth one `sym.py` pass; and an orphan port plus a boundary in the
same subsystem is usually ONE defect (the boundary is standing where the
orphan's caller belongs).

## G-30 — jadx inverts guards inside the deeply-nested z8 tree (three instances)

Batch 8's ports kept hitting the same decompiler hazard in `c.w`'s update
tree: jadx renders a guard with the OPPOSITE polarity from the bytecode.
Three confirmed instances: (1) the z8 approach-anim guard's first term —
jadx `(def[13] & 1) != 0` where the bytecode is `iand; ifne <away>` (flag
SET jumps to the pursue, so the arm requires the flag CLEAR — the Rust
`!big_guard` was right and jadx wrong); (2) the panic-response gate — jadx
`(def[13] & 512) == 0` guarding the block where the bytecode `iand; ifeq
889` runs the block when 0x200 is SET; (3) the panic carried-slot compare —
jadx `kind != 2` where the bytecode `iconst_2; if_icmpne <skip>` requires
kind == 2. Each inversion, taken at face value, would have ported a
behavior that never fires in retail (an immobile-only approach anim, a
never-drinking panic response). The first instance also compounded with the
stale boundary label into the batch-7 "panic drop" misreading — the block
is retail's panic HEAL.

**Lesson:** in the deep duplicated-branch regions (jadx's `iArr1111…`
artifact zone), NEVER port a guard from the pseudo-Java. Read the
`iand/if_icmpne/ifeq/ifne` chain in `javap` for every term — the jump
TARGET (into the arm vs. away to the else) is the only trustworthy
polarity; the reviewed Rust predicates built this way have each time been
vindicated against the jadx text.

## G-31 — `a.c:[[I` was ledgered `model_page_counts`; it is the wilderness TEMPLATE-count table

The generator port collided with an established ledger row: `a.c:[[I`
(jadx `f68c`) carried the name `model_page_counts` ("the per-class page
counts whose double sum sizes the composed-model page arenas") — but its
only consumers are `ensure_templates_and_alloc` (the double sum sizes the
`"d"`-pack ≥ 53 TEMPLATE preload) and `stitch_templates` (the per-family
template-column walk). Nothing model-page-related reads it; the name was a
speculation from before the generator was readable. Renamed to
`template_counts` on all three sides (ledger, canonical, the Rust const),
with the `NEE` note. The same sweep caught the batch-9 author repeating
the G-26 class in the other direction: four freshly-invented rows
(`gen_tile_lut` family, `try_load_map`, `map_exists`) duplicated existing
`(obf, descriptor)` pairs (`autotile_variants` family) — the symbols gate
caught it; the established autotile names won and the Rust consts adopted
them.

**Lesson:** the ledger check must run in BOTH directions before naming: a
`sym.py` query for the pair (G-26) AND a semantic read of any existing
name against the new consumer evidence — an established row can be the
wrong one, and the port that finally reads the consumers is the moment to
audit it.

## G-32 — `entity_display_name` dropped the affix separator: the constant is `" "`, not `""`

The strict Rust `entity_display_name` (`a.a:([I)Ljava/lang/String;`)
concatenated the `def_g` prefix/suffix words directly onto the base name —
its doc even asserted "the two concat separators are the empty string (the
obfuscated constant)". The constant pool proves otherwise: both `ldc_w #288`
sites resolve to Utf8 `#559` = `b' '`, a single SPACE. The error came from
reading javap's comment column (`// String ` with a trailing space renders
identically to an empty string) instead of the pool bytes; jadx printed the
literal correctly (`.append(" ")`). Every affixed item name ("Sharp Sword",
not "SharpSword") was wrong in the port. Fixed in `shell_menu.rs` (both
concats), canonical Java authored with the spaces. The sibling builder
`build_quickslot_name` (`c.f:()V`) already had the spaces — the two sites
disagreeing should itself have been a flag.

**Lesson:** javap's `// String ...` comments are typography, not evidence —
whitespace-only and whitespace-adjacent string constants MUST be verified
against the constant-pool bytes (or jadx, which is reliable for literals
even where its control flow is not, G-30). When two ports of near-identical
retail logic disagree on a literal, audit both against the pool before
trusting either.

## G-33 — `c.t:([I)I` was ledgered `entity_tile_y`; it is the 3-D vector magnitude

The ledger row for `c.t:([I)I` carried `entity_tile_y` ("the tile Y of an
entity from its fixed-point position", confidence medium) — but the method
body is unmistakably the 3-D companion of `vec_magnitude` (`c.r:([I)I`):
the two forward to each other on `length > 2` / `length <= 2` (a retail
mutual recursion), and the body is the identical LUT-sqrt shape with a
three-square `long` sum, a `>> 10` overflow pre-scale, and a `<< 5` root
re-scale (vs `>> 8` / `<< 4` in the 2-D case). No consumer ever read it as
a tile coordinate — the name was pure speculation. Renamed
`vec_magnitude_3d`; the Rust `vec_magnitude` was widened to `&[i32]` and
the pair ported with the retail length dispatch so the mutual recursion
survives structurally (no live vector exceeds length 2).

**Lesson:** the same class as G-31 — a medium-confidence ledger name with
zero consumers is unverified until something reads it; recovering the one
method that references it is the audit moment. Mutual-recursion pairs are
strong identity evidence: name them together.

## G-34 — `reconcile_category2_stacks` consumed the ammo budget only on underflow

The strict Rust `reconcile_category2_stacks` (`c.t:()V`) placed the
`budget = 0; touched = true` pair INSIDE the underflow guard on both the
type-26 and type-27 arms. The bytecode places them at the guard's
fall-through target (`97: ifge 132` — offsets 132-135 run on BOTH paths):
after ANY matching slot the budget half is consumed and its touched flag
raised. The divergence: with two under-budget stacks of the same type,
retail grants the budget to the FIRST slot only and strips the second as
excess; the port granted the full budget to every slot, and the un-set
touched flags let the tail re-zero a half that retail leaves written.
jadx rendered the fall-through correctly; the port's error came from
misreading the `if` extent during transcription. Fixed in canvas.rs; the
canonical Java was authored directly from the verified control flow.

**Lesson:** on a guard whose then-block has no terminal jump, ALWAYS check
where the `ifxx` target lands relative to the block's trailing stores —
stores between the branch target and the join belong to both paths. The
shape `ifge X ... X: stores` is a fall-through join, not an else.

## N-1 — naming misalignments the declaration groups surfaced (recorded, locked as renames)

The inventory-locked groups compare canonical-Java names (from
`symbols.toml`, the naming authority) with the pre-existing Rust field names
and surfaced five mismatches, each now a locked `rename` in its group:
`progress_mask_D`→`progress_mask_d`, `triggers`→`trigger_table`,
`level_origin_id`→`level_origin`, `tile_grid_height`→`dim1`,
`tile_grid_width`→`dim0`. Not behavioral — but every future port should run
this comparison mechanically, because two names for one member is how R4
splits (G-6) start.

## N-2 — two behavioral placeholder names proven wrong by their consumers

* `HG.h:I` was declared in the canonical as `settings_page_h` ("the settings
  screen's page", low confidence). Its only writers/readers are
  `build_quest_menu` (titles from `244 + (h - 1)`, filters `quest_table` col-0
  low == h) and the menu-25 LEFT/RIGHT handler cycling it 1..2 — it is the
  quest screen's ACTIVE/COMPLETED tab. Renamed `quest_tab` and given its
  authoritative symbols.toml entry (it had none — the mislabel lived only in
  the canonical).
* `a.p:()V`/`a.b:()V` were doc-tagged "world path/nav builders" (behavioral,
  low). Their bodies build the `c.Q` container stock (the merchant/chest
  four-slot rolls and the chest-door tile sweeps) — named
  `build_container_stock`/`build_door_stock` in batch 5/6.

Lesson (extends G-23): a low-confidence behavioral name is a HYPOTHESIS —
re-test it the moment a consumer is crosswalked, and promote or replace it in
symbols.toml so the placeholder cannot ossify.

---

## N-3 — the three modal-overlay labels were wrong: lockpick + the two quickslot overlays

The routing flags and handlers had carried behavioral placeholder names from the
increment that ported `process_input_actions`' modal chain: "quick-item menu"
(`c.j:Z` / `c.B:()V`), "info/stats overlay" (`c.r:Z` / `c.y:()V`), and
"map/quest overlay" (`c.h:Z` / `c.ae:()V`). Reading the handler bodies proved
all three wrong:

- `c.B()` walks a bit pattern with a pick counter, opens the door on
  completion, and shows the out-of-picks box — the **LOCKPICK minigame** input
  (its state is `interact_target_h`'s); `c.j` is `lockpick_open`.
- `c.y()` binds `(inventory_category, selected_item_ref)` into the navigated
  `w[31+slot]` and dedupes — the **quickslot ASSIGN** overlay
  (`quickslot_assign_open`, raised by `menu_action(15)`).
- `c.ae()` uses the active slot via `use_inventory_item(active category/index)`
  — the **quickslot USE** overlay (`quickslot_use_open`, raised by the world
  `a(95)` arm).

All six renamed on both sides plus the painter (`paint_lockpick_overlay` nee
paint_quick_item_overlay), `c.z:Z` `quickslot_digit_pick` declared, and the two
quickslot handlers ported (the lockpick pair stays a boundary with its
subsystem). The N-2 lesson again, from the flag side: *a modal flag's name is a
hypothesis until its HANDLER body is read — the open-site alone (menu 15 "info",
a(95) "map") suggested screens that do not exist.*

## Verified clean (crosswalked, no divergence — recorded so the review is durable)

* `c.o:(I)Z` `save_slot_exists`, the nine `HG` RMS/stream primitives
  (`m`/`e`/`h`/`b`/`a([I)`/`c`/`a(I)[B`/`a(I[B)I`/`d`) — the whole save
  transport layer matches node for node (adaptations A-2/A-3 below).
* `c.a:(II)I` `item_count`, `c.b:(I[I)Z` `inventory_has_room`,
  `c.a:(II)V` `take_item` — the inventory query/take trio matches, including
  category 2's first-match stack semantics and the silent under-count return.
* The MMAPI sound engine — all 20 `HG` sound bodies and the whole ticker
  class `d` — matches node for node except G-10; the priority arbitration,
  context gating, group draws (self-in for `request_sound`, self-out with
  reroll for `advance_sound_chain`), and the stop family's quirks (`> 0`
  channel guard, the channel-indexed player null) are all verified.
* The localization system (7 bodies) matches except G-8/G-9.
* The input machine — `c.Y` whole (2228 nodes), the key-edge bodies, and the
  paint entry + message box (spinner span substitution included) — matches;
  classes `b` and `d` are recovered WHOLE and match.
* Observation: the `a(45)`/`a(50)`/`a(65)` teleport/menu-open arms' callees
  are now all ported — those input boundaries are retire-able one-liners.
* `a.c:(II)V` `build_level` — the driver's order, progress ladder (with its
  doubled stores), grid preset, occupancy staging over the array dims, and the
  region-music switch all match (G-6/G-7 were found in its tail's callees).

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

---

# Frame-oracle findings

A second, independent oracle now exists beside the AST crosswalk: the **live
java-me frame oracle** (`just java-me-frames`, `docs/ORACLE.md`). It drives the
original bytecode under FreeJ2ME-Plus and this transliteration through the *same*
route scripts and compares the resulting frames pixel-for-pixel (Gothic 3 is pure
2D, so every differing pixel is a real behavioural difference). It catches
integration/frame-level divergences the per-body crosswalk cannot: cumulative
state, boot-path and screen-flow differences, and exact composited pixels.

These findings are numbered in the same `G-` series but are surfaced by the frame
oracle rather than the crosswalk, and — unlike G-1..G-34 — they are **open**: the
divergent code lives in `gothic-game-xlat`, owned by the transliteration lane, so
they are logged here with the root cause located for that lane to fix. The oracle
records each in `tools/transliteration/java-me/agreement.toml` so a fix shows up
as an improvement that must be reviewed and re-ratcheted.

## G-35 — the main-menu list is drawn over the logo header (the "Help" row is obscured, not missing) — RESOLVED (2026-08-29)

**What the oracle shows.** On the settled main menu the emulator draws the five
rows — Start / Settings / Help / About / Quit — as a clean list in the LOWER half
of the screen, below the framed Gothic-3 logo. The port drew the same five rows
starting near the TOP of the screen, on top of the logo, so the upper rows overlapped
the logo art and "Help" was visually lost in it (route `00-boot`/`01-main-menu`,
~8000 px differ over a 240×320 frame).

**Root cause (verified — the original branch hypothesis was WRONG).** It is a
vertical-layout divergence, NOT a missing row, and NOT a wrong `menu_layout` branch.
The `menu_layout` transliteration (`HG.a:(S)Z`, `shell_menu.rs`) is byte-faithful:
its predicate is `menus[0][2]==6 && menus[0][3]==1` then `current_menu_id==0`
(bytecode offsets 17/23 vs 208/211 of `HG.a(short)`). The real `/a` main-menu row 0
is `[403, 31, 101, -1]`, so `menus[0][2]==101` (not 6) — the predicate is FALSE and
BOTH runtimes take the main-menu arm `A = 20 + sprite_meta[1750] + sprite_meta[1486]`.

The divergence was a **boot-ORDER bug in the host shim** (`apps/gothic-linux/src/host.rs`,
`boot_menu`), not in the transliteration. The real boot warms the logo-frame sprites in
`engine_build` (`boot_engine`'s case-1 `l(159)` + the atlas init) BEFORE state 5 enters
and calls `set_menu_state(0)`, so `menu_layout` reads the LOADED sprite dimensions —
`sprite_meta[1750]` = sprite-159 (logo-frame) height 75, giving `A = 20 + 75 + 10 = 105`
(list below the logo). The port's `boot_menu` called `set_menu_state(0)` FIRST and loaded
the preload sprites AFTER, so `menu_layout` read the raw `/a` placeholder `sprite_meta[1750] = -1`,
giving `A = 20 + (-1) + 10 = 29` (list high over the logo). Because the main menu never
rebuilds on DOWN/UP navigation (`build_menu_strings` runs only on menu transitions, not
per-paint), the stale y=29 persisted. The main menu is not re-laid-out once built, so the
sprites MUST be loaded before it is built — exactly as the real state sequence does.

**Fix.** Move the preload-sprite loop in `boot_menu` to run BEFORE `set_menu_state(0)`,
matching the real order (`engine_build`'s `l(159)` precedes state-5's `set_menu_state(0)`).

**Oracle evidence.** Port `menu_layout_y` 29 → 105 (host probe). Differing pixels vs the
FreeJ2ME-Plus reference: `00-boot/main-menu-start` 8016 → 1603; `01-main-menu/menu-row-0-start`
8016 → 1603; `01-main-menu/menu-row-1-settings` 7857 → 2421; `02-new-game/menu-start` 8016 → 1603.
The residual (~1600 px) is the substituted LCDUI font (glyph shapes + a small per-row
line-height offset), the expected text residual — the layout, logo, frame and highlight bar
now register. Ratchet re-recorded in `java-me/agreement.toml`.

**Why it matters / lesson.** A frame that "drops a row" is not evidence a row was
dropped: the model here is complete and the divergence was pure geometry. And a
byte-faithful layout method can still lay out wrong if its DATA inputs are stale —
here a sprite dimension that is `-1` until its sprite is loaded. When a layout is
computed once and cached (no per-frame rebuild), the ORDER in which its inputs are
populated relative to the build is the bug surface. The crosswalk's own hypothesis
(a wrong branch / wrong predicate) was falsified by parsing `/a` and probing the
port: always read the real master-data row and the live inputs before blaming the branch.

## G-36 — New Game skips the opening narrative and enters the world directly — RESOLVED (2026-08-29)

**What the oracle shows.** Activating the default "Start" row (FIRE) begins a New
Game on both runtimes, but the original bytecode first plays an OPENING NARRATIVE
— a framed text page ("Xardas!... Xardas!! Help me!!!") under a "Ghost" speaker
portrait — before the playable world. The port's New-Game path entered the tile
world immediately and never showed that narrative (route `02-new-game`).

**Root cause (verified — TWO defects, both in the transliteration lane).** The
narrative is not a separate state: it is a scripted CONVERSATION the first map
plays on load, and the port already had every part to show it (the trigger-script
interpreter, `start_conversation`, `paint_conversation`). Two collapsed steps kept
it from ever firing:

1. **The map-entry trigger dispatch was a no-op.** `load_map`'s tail runs
   `c.a(2,0,0,0,0,true)` then `c.a(18,n2,n3,0,0,false)` (recovered bytecode, `a`'s
   load method offsets 143/153) — [`dispatch_trigger`] for the type-2 MAP-ENTRY
   triggers (immediate-run) and the type-18 inside-area triggers. The port collapsed
   both to an empty `load_map_enqueue` on the premise "nothing before `set_state(6)`
   reads their effect" — false under a running loop: the type-2 dispatch (`bl=true`)
   arms *and inline-runs* the map's opening cut-scene script (map 13, trigger row
   `[2,1,0,0,0,0,0]` → blob 0), whose opcode-50 opens the conversation the state-6
   `world_step`/`run_scripts` then paints. Ported faithfully.

2. **The DIALOGUE string tables were never loaded.** With the trigger firing, the
   line still painted the `"lol :D"` missing-slot sentinel: `dialogue_text` resolves
   `language_strings[table][index]` (table `(id>>16)&0xFF`; the opening line is
   `0x301C9` → table 3 DIALOGUE_MISC, index 457), but only MAIN was ever loaded, and
   the DIALOGUE tables' load policy (2, not 4) blocks `localized_text`'s lazy reload.
   The recovered `c.o` (`prefetch_dialogue_texts`, then modeled as the
   `rebuild_blob_events` no-op) is exactly the map-load step that stages the dialogue
   text. G-36 initially repaired this by loading DIALOGUE tables 1/2/3; G-198 later
   restored retail's selective raw-cache implementation. The line resolves to
   "Xardas!... Xardas!! Help me!!!".
   The host boot also registers every shipped `.lng`, not just MAIN.

**Oracle evidence.** `02-new-game/newgame-opening` moved from `port-unreachable`
(the port showed the world, the emulator the narrative) to **COMPARED, 4369 px**
differ vs the FreeJ2ME-Plus reference. Both runtimes now paint the identical framed
narrative — the Xardas text, the divider, the "Ghost" speaker + portrait register;
the residual is the substituted LCDUI font plus the speaker-portrait sprite and a
one-pixel divider offset. The route's `port=unreachable` was removed and the label
is wired live; ratchet recorded in `java-me/agreement.toml`. The opening is a
MULTI-LINE scripted dialogue (advanced one line per FIRE, then the world becomes
walkable — proven by the updated `new_game_walks_live_and_the_world_advances` smoke).

**Why it matters / lesson.** The crosswalk proves each ported *body* faithful; it
cannot prove the *sequence of states* the game moves through is complete. Here the
missing screen was not a missing method but two DELIBERATE collapses (a trigger
dispatch and a text-prefetch) each justified by "nothing downstream reads this" —
true for the unit, false once a real loop runs on. When a load-time side effect is
collapsed, the question is not "does this method's return matter" but "does anything
the game runs AFTER this depend on the state it would have set". A frame oracle
driven through real input is what catches the second kind.

**Follow-on:** the speaker portrait difference was logged as **G-37** and is now
resolved; `newgame-opening` improved from 4369 to **3171** differing pixels.

## G-37 — missing conversation portraits: `load_sprite_frame` omitted the original alias fallback — RESOLVED (2026-08-31)

**What the oracle showed.** `newgame-opening`, `narrative-ghost`, and
`narrative-buthomar` agreed on the framed text and speaker name but the port drew no
small face at bottom-left. Xardas drew, leaving only the normal font/one-pixel
residual. The shared `paint_screen_chrome` was already trying to blit the correct
speaker sprite slot; the slot simply was not resident.

**Root cause.** The still-pending `c.c:(II)Z` `load_sprite_frame` translation stopped
after the primary page's try/catch. Retail continues after a failed primary load:
it reads sprite metadata field 10, recursively loads that alias, shares the alias
image and region table, copies all eleven metadata shorts, restores the target's
model/alias fields, clears failed bit 0, and returns true. Speaker slot 115 (Ghost)
has missing primary page 502 and alias 114. The port latched the failed bit and
returned false, so the later chrome blit correctly no-op'd an unloaded portrait.

**Fix and proof.** `sprite::load_sprite_frame` now carries the entire alias tail.
`failed_primary_sprite_load_falls_back_to_its_alias` proves image/regions are shared,
the target model and alias survive, and the failed bit is cleared; the no-alias
control remains false/failed. While crosswalking the whole loader, two adjacent
exception holes were also fixed: synthesized-grid division uses `java_div`, and a
negative `count*7` from either grid or signed `.off` count enters the loader catch as
Java's ArithmeticException/NegativeArraySizeException would (G-183).

The body is no longer pending: all **926 Java AST nodes** are exhaustively paired
against the loader plus its four Rust helpers. Two-pass oracle capture is stable
across all 18 labels. The seven portrait-bearing shots all improved, with no other
shot changing: `newgame-opening`/`narrative-ghost` 4369→3171,
`narrative-buthomar` 5505→4307, `narrative-xardas` 3417→3257, and the three
dialogue-choice shots each by 160 pixels. Every reviewed diff shows the expected
face restored; the remaining pixels are the already-recorded system-font/layout
residuals.

## G-38 — a fresh in-game menu offered "Load manual save"/"Load autosave" that do not exist — RESOLVED (2026-08-29)

**What the oracle shows.** Route `05-ingame-menu` drives New Game → the opening
narrative → the tutorial choice ("get along alone") into the WALKABLE world, then
SOFT2 opens the in-game system menu. The emulator shows FIVE rows — Continue / Close
/ Save game / Settings / Help — because a fresh game has no saves; the port showed
SEVEN, wrongly inserting a "Load manual save" / "Load autosave" pair. The extra rows
also shifted every row below them, so the highlight-navigation shots diverged
downstream (`menu-settings-row` 9899 → 6532 px after the fix).

**Root cause (verified against the bytecode).** The in-game/load menus build their
continue/load rows in `set_menu_entry` (`HG.a:([SISS)V`): a save-slot timestamp that
is `>= 0` emits a real "Load …" row (label 373/374), a `-1` slot emits a type-4
FILLER (blank). The two timestamps are `c.d:J` = `save_time_slot3` (autosave) and
`c.a:J` = `save_time_slot2` (manual). `c.<clinit>` seeds BOTH to `-1L` — `javap -c`
on the baseline: `ldc2_w -1L; putstatic d:J` / `putstatic a:J` at offsets 2627/2633.
The port's `class_init_c` (the `GameCanvas.<clinit>` transliteration) **omitted these
two sentinels**, and the canonical Java field declarations omitted the `= -1L`
initializer too, so both defaulted to the Rust/Java `long` zero. `0 >= 0` reads as
"a save exists", so a fresh New Game showed both Load rows. (New Game does NOT stamp
a timestamp — the slot-3 map-change autosave, G-28, only fires on a real map
*transition*, which New Game's preset `w[11]` skips — so the emulator's slots stay
-1.)

**Fix.** Seed `save_time_slot3 = -1` / `save_time_slot2 = -1` in `class_init_c` (and
the paired `= -1L` initializers on the canonical `GameCanvas` fields, so the
three-AST `<clinit>` crosswalk pairs the two bytecode `putstatic -1L` nodes on all
three sides). Red-first regression test
`save_slot_timestamps_start_unset_so_a_fresh_game_offers_no_load_rows` (class_init.rs)
— it, and the pre-existing `deferred_op_runs_boot_engine` "did not run" sentinel,
were both proven to depend on the -1 value.

**Oracle evidence.** `05-ingame-menu/menu-open` 4628 → 4298 px; `menu-settings-row`
9899 → 6532 px (the highlight now lands on the same 5-row layout); both runtimes now
paint the identical five-row menu (residual = the substituted LCDUI font only).
Ratchet recorded in `java-me/agreement.toml`; the crosswalk holds at 429/515.

**Lesson.** A missing `<clinit>` constant-store is invisible to the happy path (the
field is only *read* as a >=0/-1 predicate, and the buggy zero happens to be a valid
`long`), so nothing crashed and the unit tests that touched it had simply baked in
the wrong default. It took a route that reached the live in-game menu to expose it.
When transliterating a `<clinit>`, enumerate the `putstatic` constant-stores from the
bytecode — a numeric sentinel omitted on all three sides is internally consistent and
still wrong; and audit unit tests for a hard-coded default that is really a sentinel.

## G-39 — opening the Settings screen PANICKED: a sprite_meta RATIO transliterated as one out-of-bounds raw index — RESOLVED (2026-08-30)

**What the playtest shows.** Entering Settings (from the in-game system menu, or the
main menu) hard-crashed the port with an index-out-of-bounds panic before any Settings
frame painted. A human playtester hit it immediately.

**Root cause (verified against the bytecode).** The Settings screen paints type-102
context/settings-toggle rows through `paint_radio_row` (`HG.a:(Graphics,String,I,Z,I)I`).
The toggle-icon indent is a RATIO of two `c.b` (`sprite_meta`) reads — `javap -c` on the
baseline `HG`:

```
34: getstatic c.b:[S ; 37: sipush 1717 ; 40: saload   ; c.b[1717]
41: getstatic c.b:[S ; 44: sipush 1721 ; 47: saload   ; c.b[1721]
48: idiv                                              ; c.b[1717] / c.b[1721]
49: istore 9
```

`1717` and `1721` are **raw `c.b` indices** (156*11+1 and 156*11+5 — the sprite-156
width / frame-width). The port had a helper `sm(g, i, k) = sprite_meta[i*11 + k]` for
the `(sprite, field)` reads that dominate this file, and mis-transliterated the two
raw indices as `sm(g, 1717, 1721)` = `sprite_meta[1717*11 + 1721]` = `sprite_meta[20608]`
(len 3003) — a guaranteed panic. The canonical Java was **correct**
(`GameCanvas.sprite_meta[1717] / GameCanvas.sprite_meta[1721]`), so this was a
Rust-only slip. `paint_shortcut_row` (its batch-6 neighbor, same author, same shape)
carried the identical mistake at `sm(g, 1650, 1655)` and `sm(g, 1651, 1656)` — both
faithfully `c.b[1650]/c.b[1655]` and `c.b[1651]/c.b[1656]` idivs. A grep of the whole
paint path found no third instance (the signature is `sm(g, >1000, >1000)`).

**Why the crosswalk missed it (the real defect).** Both bodies WERE `[[body]]` entries
in `method-audit.toml`, but each used a single COARSE whole-body operation (java nodes
`0..N ↔` rust nodes `0..M` under one blanket label). The blanket asserts coverage, not
node-for-node correspondence, so a wrong sub-expression inside the blanket passed. The
audit even *described* the "1717/1721 ratio" in its `reason` while the Rust computed an
out-of-bounds index.

**Fix.** (1) The Rust now computes the faithful ratios —
`java_div(sm(g,156,1), sm(g,156,5))` and, for the shortcut row,
`java_div(sm(g,150,0), sm(g,150,5))` / `java_div(sm(g,150,1), sm(g,150,6))`. (2) BOTH
bodies were **re-crosswalked FINE-GRAINED**: the single blanket operation was replaced
by one operation per statement (21 for `paint_radio_row`, 23 for `paint_shortcut_row`),
each pairing the Java statement's nodes with the Rust nodes that implement it, so the
ratio is now verified as a division and not merely re-hash-locked. Two adaptations were
made explicit in the process (the port hoists the repeated `menu_layout_x/w` reads into
locals; and `indent`'s bytecode `+ 0` no-op is elided). The crosswalk holds at 429/515.

**Oracle evidence.** New route `07-settings` drives New Game → the opening → the tutorial
choice → the walkable world → SOFT2 → DOWN×3 → FIRE, opening the in-game Settings screen.
Before the fix the port PANICKED at that FIRE; after it, both runtimes paint the settled
toggle list (Sound: "No sound" / "Background music"; "Extended controls": "On" / "Off";
"back"), each type-102 row carrying its sprite-156 checkbox. Ratchet recorded in
`java-me/agreement.toml` (`07-settings/settings-open`).

**Lesson.** A helper that packs `(sprite, field)` into one index is a trap for the raw
indices scattered through the same file — always decode `N` as `sprite N/11, field N%11`
and check the bytecode for an `idiv` before assuming a lone `saload`. And a crosswalk
that pairs a whole body under ONE operation verifies coverage, not correctness: a body
with real arithmetic must be crosswalked at statement granularity, or a wrong operand
hides inside the blanket. Every coarse single-operation `[[body]]` on an arithmetic
method is now suspect and should be split.

## G-40 — the player character was INVISIBLE in-world: models never loaded and the model-bind was collapsed — RESOLVED (2026-08-30)

**What the playtest / emulator shows.** After New Game the port painted the tile world,
the torch, and the HUD portrait, but drew NO player character in the room. Captured
against FreeJ2ME-Plus on the same in-world route, the emulator draws the hero standing in
the room (plus a quest-item "Q" marker and a weapon HUD icon the port still lacks); the
port drew an empty room.

**Root cause (three layers, host + transliteration).** The player and every NPC are
COMPOSED characters painted by `render_model` (`c.d(int[],Graphics)`), which early-returns
unless (a) the eight model slots are allocated, (b) the entity is bound to a slot whose
`.mdl` is loaded, and (c) the slot resource exists. All three failed:

1. **The `.mdl` files were never staged.** `load_model` (`m97c`) reads the model via
   `getResourceAsStream("/100.mdl")`, but the host loaded only `/a`,`/i`,`/c`,`d`,`.lng`,
   `.mid` into `resources` — never the shipped `100.mdl`..`107.mdl`. So every
   `load_model` returned on the null stream and the slot stayed `None`.
2. **The model slots were never allocated.** `alloc_model_slots` (`c.s`, the fresh
   `models = vec![None; 8]`) runs only inside `engine_build`, which the host boots past
   (it warms the atlas/palette by hand). So `g.canvas.models` stayed empty.
3. **The player's model-BIND was collapsed (D28).** `teleport_player` (`c.f`/`m71f`, the
   spawn) dropped its whole `c.d/e/i(w,0)` + equipment/anim block on "nothing downstream
   reads the model columns" — false for the RENDER. The `c.d(w,0)` there is
   `set_model(player, 0)`: it lazy-loads `100.mdl` into slot 0 and stamps the slot into
   the player row's `iQ`. Without it `model_iq` returned -1 and `render_model` bailed. The
   identical collapse sits in `init_entities_after_load` (`c.e`/`m75e`) for every NPC.

**Fix.** (1) Load `100.mdl`..`107.mdl` into `resources` at boot; (2) call
`alloc_model_slots` in `boot_shared` (mirroring `engine_build`'s `c.s()`); (3) un-collapse
the player model-bind in `teleport_player` — `set_model(w, 0)` + `set_ie(w, 0)` (`c.d`/
`c.e`), so the hero has a loaded model and a valid idle pose. Verified: the port now draws
the player in the same room position the emulator does. Neither `teleport_player` nor
`init_entities_after_load` is crosswalked, so no audit changed. `set_ie` was made
`pub(crate)`.

**Follow-on closure (2026-08-31).** The equipment rolls (`c.i`/`h`/`j`/`m93a`), walk
animation selection, and per-NPC model bind in `init_entities_after_load` are now fully
ported and exhaustively crosswalked. Combat-map NPCs materialize their equipment, bind
their composed model, and select the weapon-derived spawn pose in retail order; G-193
records the final missed call edge.

**Why it matters / lesson.** Same shape as G-36: a load-time side effect ("bind the
model") collapsed under "nothing reads this" is true for the unit and false once the real
frame renders. And a host that hand-picks which jar members to stage will silently starve
any consumer of a member it forgot — the `.mdl` gap was invisible until a composed
character actually had to paint. Stage what `engine_build` stages, and run its `c.s()`.

## G-41 — opening a CHEST panicked: an NPC-only column read eagerly on an 11-column container row — RESOLVED (2026-08-30)

**What the playtest shows.** Opening a container (chest) hard-crashed the port with an
index-out-of-bounds panic (`len 11, index 13`). Talking to an NPC worked; only the
container path crashed.

**Root cause (verified against the bytecode).** `build_dialogue_menu` (`HG.f:(I)I`, the
menu-21 container/trade/loot builder) computes two title flags:

```
z2 (trading)        = (flags & 32) != 0 && (q[ai][13] & 2) == 0
z3 (looting_corpse) = (flags & 32) != 0 && (q[ai][13] & 2) != 0
```

`q[ai][13]` is the creature "alive/corpse" bit — meaningful only when `(flags & 32)` (the
creature bit) is set. `javap -c` on `HG.f` SHORT-CIRCUITS it: the `q[ai][13]` load sits
AFTER the `ifeq` on `(flags & 32)` (offsets 170→179 for z2, 200→209 for z3), so on a
container (`flags & 32 == 0`) col 13 is never touched. A container/placement row is only
11 columns and has no col 13. The port computed `let target13 = entity_row(...)[13];`
**eagerly**, before the guard — so opening a chest indexed past the 11-column row and
panicked. It never showed for dialogue because an NPC row is ≥14 columns.

**Why the crosswalk missed it (same class as G-39).** `build_dialogue_menu` was a
`[[body]]` under ONE coarse blanket operation (539 Java nodes ↔ 712 Rust nodes). The
blanket asserts coverage, not correspondence, so the eager-vs-guarded read passed.

**Fix.** Inline the `q[ai][13]` read into each `&&` so Rust's short-circuit skips it on
the container path — faithful to the bytecode. A grep of `build_dialogue_menu` and the
menu/container builders found no other fixed-column (`≥ 11`) read on a container path.
Then **re-crosswalked FINE-GRAINED**: the 539-node blanket became 15 statement-level
operations (setup; the item-chain head; z2; z3; the header sprite; the three title
branches; the loop header; the present-item build; the chain-advance + seed; the blank
row; the cursor advance; the empty-door title; the fallback + return) plus one Java-only
adaptation (the loop's `menus[i2] = rows` self-assign). Crosswalk holds 429/515; the
`set_ie` hash was refreshed for its new `pub(crate)`.

**Verification.** New unit test `opening_a_container_never_indexes_the_npc_only_col_13`
drives the container branch on an 11-column chest row and asserts it builds the (empty)
loot list and returns — it panics on the pre-fix eager read, passes after.

**Lesson.** Java `&&`/`||` are control flow, not just boolean algebra: a decompiled
`a && arr[i]` only reads `arr[i]` when `a` holds, and hoisting it to a local changes WHICH
inputs are touched — a crash surface whenever the guarded operand is a
structure-shape-dependent access. Transliterate short-circuits as short-circuits, and
never precompute a guarded array read. And — again — a coarse single-operation `[[body]]`
hides a wrong read: arithmetic OR shape-dependent bodies need statement-level crosswalks.

---

## 2026-08-30 — Per-node crosswalk migration (schema-2 burn-down)

The coarse whole-body `operation` that once blanketed 365/429 bodies is being
retired for per-node coverage. `tools/transliteration/validate_port_method_audit.py`
now enforces four per-node teeth on any body marked `crosswalk = "per-node"`
(and evaluates them advisory-only for the rest, feeding
`just port-method-audit-coverage`): exhaustive per-node coverage,
coarse-blanket rejection (`policy.blanket_max_span = 48`), operator-realization
parity (a javac `DIVIDE`/`REMAINDER`/shift and their compound-assignment forms
must be realized on the paired Rust nodes), and literal/index parity. The
generic reference implementation + its can-fail fixtures live at
`tools/ast/` (`just crosswalk-selftest-check`). See the migration doc at
`docs/CROSSWALK_MIGRATION.md`.

**Honest re-score.** Of 429 crosswalked bodies, 92 pass all four teeth and are
marked `crosswalk = "per-node"` (ratchet floor `crosswalk_migrated_body_count`);
337 still carry a coarse blanket; 86 remain pending. The floor may only rise.

**Two safe normalizations the teeth apply** (they keep the tooth sharp for real
bugs — `13 != 10` still fires — while removing pervasive false positives):
`_norm32` unifies the signed/unsigned 32-bit image of one word (Java
`0xFF000000` = `-16777216` == Rust `4278190080`), and a leading unary minus is
folded on both sides (Rust spells every negative literal `UNARY(-) + LITERAL(v)`
where javac folds `-1` into one `INT_LITERAL`).

### Corpus-wide wrong-column audit (the build_dialogue_menu / G-41 class) — CLEAN

Every crosswalked body was swept for the highest-confidence wrong-column
signature: a Rust `arr[LITERAL]` reading a column literal that appears **nowhere**
in the canonical Java's literals. Every flag resolved to a faithful
representation — nested `entities[tid][col]` access (the outer index literal sits
far from the `ARRAY_ACCESS` node), a computed offset (`weapon[6 + i3]`), or a
helper-delegated column read — with **no** genuine divergence. In particular the
col-13 menu-builder family is confirmed correctly guarded: `build_item_info_menu`
and `build_entity_info_menu` read `target[13] & 2` only behind the
`(target[3] & 32) == 0 || …` short-circuit (never the eager hoist that G-41
fixed in `build_dialogue_menu`). The two known bugs (G-39 arithmetic ratio, G-41
col-13 eager read) stay fixed; this tranche surfaced no new `G-` divergence.

## A-4 — `door_mask_read`: Java re-reads `player_state[11]`, Rust hoists it (CSE)

Java evaluates `GameCanvas.player_state[11]` twice (the `== -1` guard and the
`level_bitmask_n[…]` index); Rust reads it once into `area` and reuses it. The
second Java read — including its literal `11` — is a Java-only
representation-adapter (common-subexpression elimination), not a divergence.

## A-5 — `damage_max`: the dead `bias = 0 * base` no-op the port elides

The canonical keeps the bytecode's `bias = 0 * base; base += bias` (a real `imul`
+ add that is provably a no-op: `0 * base == 0`, `base + 0 == base`); the Rust
omits both. A Java-only faithful-noop adaptation (its literal `0` included).

## A-6 — `iabs`: one Java method, two byte-identical Rust twins

`iabs` (world AI) and `abs_i` (npc movement) are byte-identical
`wrapping_neg`-preserving copies of the one Java body (R10). Target 0 is paired
node-for-node; target 1 is a Rust-only representation adaptation (its literals
would otherwise double the multiset).

## A-7 — `init_quickslot_layout`: the array length hides in a macro token

`new short[16]` becomes Rust `vec![0i16; 16]`; the length `16` sits inside the
`vec!` macro token, which the syn literal scanner does not descend into. Paired
under `op.literal_note` (the value is present, just not a visible `LITERAL` node).

## A-8 — `clear_placement_table`: index-loop lowered to `iter_mut()`

Java's `for (int i = 0; i < table.length; ++i)` counter/bound/increment (its
init literal `0` included) is replaced by Rust's `table.iter_mut()`; the counter
machinery is a Java-only adaptation, and the two `row[col] = -1` clears pair 1:1.

## A-9 — operator misses are helper-extracted shifts, not `>>`→`/` substitutions

Across the coarse set, every javac `<<`/`>>` an `op` flags as unrealized is a
shift the port moved into a named accessor/reader (e.g. packed-coordinate unpack
in `zsort_link`), not an arithmetic substitution — a corpus check found **zero**
ops where the Rust side substitutes `*`/`/` for a Java shift (which would break
signed `>>`). These resolve on migration via the accessor pairing or a
`shape_note`.

## G-42 — activating a shop/container row panicked: the SAME NPC-only col-13 read, hoisted into a `let`, in `menu_action` — RESOLVED (2026-08-30)

The chest fix (G-41) removed the eager `q[ai][13]` read from `build_dialogue_menu`,
but the identical hoist survived in **two more sites** inside `menu_action`
(`shell_menu.rs`):

- **case 19** (shop/container ROW ACTIVATION, line ~2428) — the crash the user hit
  in-game: `index out of bounds: the len is 11 but the index is 13`.
- **case 22** (SELL / GIVE, line ~2318) — the same latent bug, one merchant
  interaction away.

Both carried the decompiler's hoist:

```rust
let tflags = entity_row(g, …)[3];
let t13 = entity_row(g, …)[13];        // eager — panics on an 11-col container row
if (tflags & 32) != 0 && (t13 & 2) == 0 { … }
```

Java's `&&` short-circuits and the bytecode loads `a.d[c.ai][13]` only AFTER the
`(flags & 32) != 0` ifeq, so a container/loot row (11 columns, flag bit 32 clear)
never reads col 13. Fixed by inlining the read back into the short-circuit — the
same shape `build_dialogue_menu` already uses at line 582:

```rust
let tflags = entity_row(g, …)[3];
if (tflags & 32) != 0 && (entity_row(g, …)[13] & 2) == 0 { … }
```

**Why the G-41 corpus audit reported CLEAN yet missed this (the real lesson):** that
audit scanned for `arr[LITERAL]` reads *inside* a guard expression, but here the
read is hoisted one line up into a `let t13 = …[13];` binding — the guard then
reads the local `t13`, so a guard-expression scan sees no `[13]`. And `menu_action`
is one of the coarse, not-yet-per-node-crosswalked bodies, so the schema-2 coverage
tooth — which checks *every* node, `let`-hoisted array reads included, against the
bytecode — had not run on it. The durable fix is the ongoing drive: complete the
per-node crosswalk of `menu_action` (and every remaining coarse body) so a
`let`-hoisted NPC-only read against a container row cannot pass unflagged. A
guard-expression grep is not a substitute for per-node coverage. Regression test:
`menu_action_on_a_container_never_indexes_the_npc_only_col_13`.

## G-43 — walking onto a creature-container panicked: the c.Q slot came from the entity row's own col 17 (can be -1) instead of resolve_container_slot_base — RESOLVED (2026-08-30)

`pick_object_at_tile`'s creature-container branch (`world.rs`) computed its `c.Q`
slot as `(row[17] & 0xFFFF) as i16 as i32` — the ENTITY row's own col 17 — then
indexed `container_contents[i4]`. But `entities[idx][17]` can be `0xFFFF` (a
creature whose container slot is unbuilt; `World` sets col 17 to -1 when the slot
tag isn't 5), and `as i16` turns `0xFFFF` into `-1`, so `c.Q[-1 as usize]` panicked
(`len is 2 but the index is 18446744073709551615`) as the player walked onto the
tile.

Retail resolves the slot through `a.a:(I[I)I` `resolve_container_slot_base(idx,
null)`, whose 0x20 branch reads `npc_entities[source][17] & 0xFFFF` — the DEF/source
row's built slot, where `source = entities[idx][2] >> 16` — NOT the entity row's own
col 17. The chest-DOOR pick one block down (0x1000) already used this resolver
(G-21 — same bug class, same panic); the creature-container (0x20) branch kept the
old direct read from before `resolve_container_slot_base` was ported. Fixed by
calling the resolver, matching G-21 and retail.

Like G-41/G-42, this is a PENDING (never-crosswalked) body — `pick_object_at_tile`
has no method-audit entry at all, so the per-node teeth never ran on it. Regression
test: `pick_object_at_tile_resolves_a_creature_container_slot_not_the_entity_col_17`.
The recurring lesson holds: these container/col-index panics hide in the big
un-migrated bodies; the per-node crosswalk drive reaching them is the durable fix.

## G-160 — the G-43 "fix" was itself a divergence: the creature-container pick reads the entity's OWN col 17, not the resolver — RESOLVED (2026-08-30)

Recovering the faithful named Java for `pick_object_at_tile` (`c.a:(II)[I`) from the
baseline bytecode — the step G-43 was blocked on ("no method-audit entry at all") —
disassembles the creature-container branch (flags `0x20`, `col13 & 2` set) as a DIRECT
column read, with NO call to `a.a:(I[I)I`:

```
416: … iload_3; aaload; bipush 13; iaload; iconst_2; iand; ifeq 839   // if (a.d[idx][13] & 2) == 0 -> next
429: getstatic a.d; iload_3; aaload; bipush 17; iaload; ldc 65535; iand; i2s; istore 4   // i4 = (short)(a.d[idx][17] & 0xFFFF)
444: getstatic Q; iload 4; iaload; ldc -65536; iand; bipush 16; ishr; i2s; dup; istore 5; ifle 839   // i5 = (short)((c.Q[i4] & 0xFFFF0000) >> 16); if i5 <= 0 -> next
```

Retail reads `a.d[idx][17]` — the ENTITY row's own col 17 — directly. It does NOT call
`resolve_container_slot_base`; the only `invokestatic #400 a.a:(I[I)I` in the whole method
is in the chest-DOOR type-8 branch (offset 579), which G-21 correctly identified. G-43
then applied that same resolver to the CREATURE-container branch, believing "retail
resolves the slot through `resolve_container_slot_base(idx, null)`." That is a different
slot: the resolver's `0x20` arm returns `npc_entities[source][17] & 0xFFFF` with
`source = entities[idx][2] >> 16` (the DEF/source row), whereas the bytecode here indexes
the entity's OWN col 17. G-43 traded a faithful read for a value-changing one to dodge a
`c.Q[-1]` panic.

The panic G-43 observed is real, but its cause is upstream, not this read: a live
creature-container (`col13 & 2` set) whose own col 17 is left `-1` (`0xFFFF`) by the world
build is an INCONSISTENT entity — the "has contents" flag set while the slot is unbuilt.
The faithful behavior is to read col 17 (`(short)(row[17] & 0xFFFF)`); if that is `-1` it is
a *faithful latent crash* (`c.Q[-1]` / Java AIOOBE) at exactly the retail access, in the
same spirit as this method's already-embraced type-8 door null-array crash. The place to
prevent it is `build_level` populating col 17 whenever `col13 & 2` is set, not a read that
silently substitutes the source-def's slot.

Fixed by restoring the faithful direct read in `world.rs`
(`let i4 = (row[17] & 0xFFFF) as i16 as i32;`) so the Java and Rust agree with the
bytecode, enabling the per-node crosswalk. The regression test is rewritten as
`pick_object_at_tile_reads_the_creature_containers_own_col_17_not_the_resolver`: the
creature's own col 17 points at a STOCKED `c.Q` slot while the resolver's source-def slot
is EMPTY, so a successful pick proves the col-17 read (and would fail were the resolver
used). Lesson: a panic-driven "fix" that changes WHICH datum is read, rather than why the
datum is bad, can pass tests while diverging from retail; only recovering the faithful
named Java and crosswalking it against the bytecode catches it. G-21 (door) and G-160
(creature) are the SAME opcode neighbourhood but genuinely different reads — do not
generalize one branch's resolver onto the other.

## G-161 — the upstream cause of the G-160 crash: `handle_entity_death`'s loot-spawn `c.a(n)` (m82a) is an unported collapse — RESOLVED (2026-08-30)

G-160 established the `pick_object_at_tile` col-17 read is faithful and the `c.Q[-1]`
panic comes from an entity being INCONSISTENT: `col13 & 2` (has-contents / lootable) set
while its own col 17 is left `-1`. This finding pins the exact producer.

`handle_entity_death` (`npc.rs`, the `!c(i6)` dead-path in `update_npcs`) on a creature's
death does — faithfully — `q[n][13] |= 2` (mark the corpse lootable/passive, npc.rs:343)
and latch the kill bit, and then calls **`c.a(n)` (jadx `m82a`) — the loot spawn — which
is a RECORDED COLLAPSE (npc.rs:359-360, "the loot/item tables are unmodeled")**. In
retail, `c.a(n)` is what stocks the corpse's container: it assigns the dead creature's
own col 17 to a freshly-built `c.Q` slot (and fills it from the loot tables). Because the
port sets the `col13 & 2` lootable flag but SKIPS `c.a(n)`, the corpse reaches
`pick_object_at_tile`'s `0x20` creature-container branch with `col17 == -1` and an empty
`c.Q` → the faithful `c.Q[-1]` panic the user hit walking onto a dead creature.

**The fix is to recover + port `c.a(n)`/m82a** (a pending body — reverse its bytecode,
recover the named Java, transliterate the loot-table stock into `container_contents` +
the corpse's col-17 slot), NOT to guard the read (that repeats the G-43 mistake). Until
then the crash can recur on any lootable corpse. This is the top gameplay-reachable item
for the Java-recovery track. Regression coverage should assert that after
`handle_entity_death` on a container-kind creature, `pick_object_at_tile` on its tile does
not panic and returns the stocked corpse.

**Resolved.** `c.a:(I)V` (jadx `m82a`) is recovered as the full faithful named Java
`GameCanvas.spawn_death_loot` and ported into `world.rs::spawn_death_loot`, wired live in
`handle_entity_death` where the collapse comment stood. The bytecode disassembles as:
reserve the next `c.Q` (`container_contents`) slot `i3 = a.c` (seed head `-1` / count `0`
via the four `Q[i3]` stores that net to `0x0000FFFF`; advance the `a.c`/`tally_c` cursor),
prepend the creature's carried gear onto that slot's item chain (cols 14/15/16 category
picks, cols 17/18 equipped refs, col 19 object, col 28 gold), then stamp the slot into
the corpse's OWN col-17 low half (`q[n][17] |= i3 & 0xFFFF`) and the item count into the
slot's high half (`Q[i3] |= (count << 16) & 0xFFFF0000`). The crash-fixing behaviour is
the slot reservation + col-17 stamp: `pick_object_at_tile` now reads a valid slot and
`Q[slot] hi` instead of `c.Q[-1]`. Regression: the hermetic
`npc::tests::death_reserves_a_container_slot_so_picking_the_corpse_does_not_panic` runs
`handle_entity_death` on a dead creature and asserts col-17 references the reserved slot,
that `pick_object_at_tile` does NOT panic, and that a stocked slot returns the corpse; the
real-world `boss_death_arms_and_completes_the_campaign_ending` +
`live_player_attacks_and_kills_an_npc_on_the_real_world` drive the same live path. The
later G-162 regressions drive every item-linking arm as well.

## G-162 — `spawn_death_loot` item-linking was collapsed behind missing equipment materialization — RESOLVED (2026-08-31)

The original partial fix reserved a corpse container but deliberately left its count at
zero because `init_entities_after_load` had not materialized the creature's raw equipment
references. That dependency is now restored: the equipment roll claims and stamps the
category/object/item instance rows before combat, so death-time code sees the same state
retail does.

`spawn_death_loot` now implements the complete retail body. Its col-14/15/16 arms prepend
worn gear, cols 17/18 link carried object/item references, col 19 links counted objects,
and col 28 materializes gold; it preserves the original affix/RNG gates, linked-list head
updates, item count, and corpse col-17 stamp. The former Java-side nodes 66–957 are now
paired with Rust rather than classified as an adaptation.

Focused regressions cover worn gear, carried references and gold, and kind-5 carried
items (`spawn_death_loot_links_worn_gear_into_the_corpse`,
`spawn_death_loot_links_carried_refs_objects_and_gold`, and
`spawn_death_loot_resolves_kind_five_carried_items`). The live boss-death path therefore
opens a stocked corpse without either the old `container_contents[-1]` failure or the
intermediate `def_e[-1]` failure.

## G-100 — `c.b:(I)V` `commit_patrol_path`: the named Java drops the bytecode's `i2s` on the waypoint `wx` (the Rust port is faithful)

**Node discrepancy.** The canonical named Java
(`java/src/main/java/defpackage/GameCanvas.java`, `commit_patrol_path`) reads the
patrol waypoint's x column as an *unsigned* low half:

```java
int wx = creature_aux[index][i] & 0xFFFF;          // 0 .. 65535
```

but the baseline bytecode (`c.b:(I)V`, verified via `javap` of the
handygames_en_v10 `c.class`) narrows it to a **short**:

```
84: iload 4;  86: iaload;  87: ldc_w 65535;  90: iand;  91: i2s;  92: istore 5   // wx = (short)(... & 0xFFFF)
```

The `i2s` at offset 91 sign-narrows the masked value: for a low half `>= 0x8000`
the bytecode yields a negative `wx`, the source's `& 0xFFFF` a large positive one.
The sibling mover `c.e` (`move_toward_target`) reads the *same* creature_aux
waypoint x **with** the cast — `(short)(creature_aux[index][t] & 0xFFFF)` — so the
`commit_patrol_path` source is the outlier that dropped it. The waypoint y
(`wy`, offsets 94..111) also carries an `i2s` the source writes as `(int)`, but
there the preceding arithmetic `>> 16` of the `& 0xFFFF0000` word already lands in
`-32768..32767`, so its `i2s` is a value-preserving no-op — only `wx` is affected.

**Where the port stands.** The Rust `commit_patrol_path`
(`transliteration/crates/gothic-game-xlat/src/world.rs`) is **already faithful to
the bytecode**:

```rust
let i5 = (wp & 0xFFFF) as i16 as i32; // waypoint x  — matches the i2s
```

So this is a defect in the *reviewed named-Java specification*, not in the Rust
port. It is latent (a legit tile column is well under `0x8000`, so `wx == i5` for
all reachable patrol data), which is why no oracle caught it and why the per-node
crosswalk teeth (which check shifts/divides/literals, not cast width) do not fire.

**Fix.** Belongs to the Java-recovery track, not this Rust crosswalk lane
(`GameCanvas.java` is outside the world/gen/model/sprite `.rs` scope): correct the
named Java to `int wx = (short) (creature_aux[index][i] & 0xFFFF);` (and, for
exactness, `wy = (short) ...`), re-derive `java_ast_sha256`, then the body can be
migrated to `crosswalk = "per-node"`. It is deliberately left COARSE until then so
a per-node crosswalk is not certified against a spec that diverges from the
authority. No `.rs` change is warranted — the port is correct.

**CLOSED (java-recovery-4).** The named Java now reads
`int wx = (short) (creature_aux[index][i] & 0xFFFF);` and
`int j = wy = (short) ((creature_aux[index][i] & 0xFFFF0000) >> 16);`, matching the
`i2s` at bytecode offsets 91 and 109. `java_ast_sha256` re-derived
(`76ac6f68…`; node count 221 → 224 as the two `(short)` casts add their
TYPE_CAST/PRIMITIVE nodes) and the body migrated to `crosswalk = "per-node"` (18
operations; 9 one-sided adaptations for the CSE'd occupancy index, the
compound-assignment folds, the guard-sense inversion, and the `dim0` hoist). No
`.rs` change was needed — the port was already faithful.

**Lesson (for future ports).** The crosswalk pairs *named Java AST* against *Rust
AST*; a cast-width discrepancy between the named Java and the bytecode (`i2s`
present in the class file, absent from the reconstructed source) is invisible to
the pairing because a `(short)`/`as i16` narrowing is neither an operator the
tooth realizes nor a literal it compares. When a masked read feeds an array index
or loop bound, disassemble the `iand` neighbourhood and confirm whether an `i2s`
(or `i2b`) follows before trusting the reconstructed cast — the same `& 0xFFFF`
means different things with and without the narrowing.

## G-180 — the gameplay-HUD bottom caps were force-loading sprite 136 every frame: an added `load_sprite_frame_default(136)` guard the bytecode never carries — RESOLVED (2026-08-30)

Recovering the faithful named Java for `paint_gameplay_hud` (`c.c:(Graphics)V`)
from the baseline bytecode shows the two bottom sprite-136 caps drawn
UNCONDITIONALLY: after `paint_status_bars`, the modal dispatch, `paint_target_plate`
and the whole-screen `setClip`, the tail is just

```
a(b[1606] >> 1, l, 136, 2, graphics);   // draw_sprite_frame
a(aC - (b[1606] >> 1), l, 136, 1, graphics);
return;
```

There is no `load_sprite_frame_default(136)` (`l:(I)Z`) invocation anywhere in the
body — retail relies on `draw_sprite_frame` safely no-opping an unloaded sprite
(the `c[n3] == null` guard ladder, G-13). The Rust port
(`world_paint::paint_gameplay_hud`) had wrapped BOTH caps in
`if load_sprite_frame_default(g, 136) { … }`. That guard is a G-43-class defensive
addition: it not only gates the draw on a condition retail does not test, it also
FORCE-LOADS sprite 136 (a resource read + `sprite_frames[136]` allocation, and a
possible failed-flag latch) on every HUD frame — a side effect the retail method
never performs. Two sibling paints confirm the contrast: `render_overworld` (`c.q`)
DOES carry `if (l(134)) b(…,134,…)` in its bytecode, and `paint_status_bars`/
`paint_health_bar` carry their `l(146)`/`l(139)` guards — those loads are faithful;
`paint_gameplay_hud`'s was invented.

Fixed by dropping the wrapper and drawing the two caps directly (draw_sprite
no-ops an unloaded 136, exactly as retail). Red-first regression test
`gameplay_hud_bottom_caps_draw_without_force_loading_136` asserts that, with sprite
136 unloaded, the HUD leaves `sprite_frames[136] == None` (the pre-fix guard
allocated it via the forced load). The body is now a per-node crosswalk; the CSE
hoist of `sprite_meta[1606] >> 1` into the `cap_off` local (realized once as `ishr`)
is documented on the second-cap operation.

**Lesson.** A `load_*`/`ensure_*` call wrapping a draw is worth disassembling the
caller for: if the bytecode draws unconditionally, the guard is not just dead
control flow — it injects a resource-loading side effect on the hot paint path and
silently diverges whenever the sprite is momentarily unloaded. The faithful port
trusts the blit's own null-guard rather than pre-loading.

## G-181 — character health was absent because a pending caller misidentified `c.m(Graphics)` as a portrait painter — RESOLVED (2026-08-31)

The health-bar method itself (`c.m:(Graphics)V`, `paint_health_bar`) was already an
exhaustive per-node match. The omission lived one level up in still-pending
`paint_screen_chrome` (`c.a:(Graphics,ZZZI)V`): its `if (header == 126)
c.m(graphics)` call had been replaced by a fake `paint_character_portrait` no-op.
The original descriptor and callee body prove that call is the red HP bar beside
the character portrait, not another portrait renderer.

The caller now invokes `paint_health_bar`; its final character-menu `7x34` item-slot
outline and shifted mana-bar call are ported too, retiring D50 completely. The
883-node Java body is now a strict per-node crosswalk rather than pending.
`character_screen_chrome_paints_the_portrait_adjacent_health_bar` proves the
126-only HP call, and `active_character_menu_paints_the_item_slot_and_shifted_mana_bar`
proves the menu-19 tail plus an off-menu control.

**Answer to the audit question:** this was not a hole *inside an exhaustively
matched health-bar body*. It was missed because the caller had not yet been
matched/verified. After promoting the caller, both the call edge and callee are
covered.

## G-182 — the Quit menu action set the MIDlet destroy flag, but the native loop ignored it — RESOLVED (2026-08-31)

`HG.q:(I)V` action 2 was already faithful: it moves to game state 4 and calls the
translated `destroyApp`, represented by `app_destroy_requested = true`. The defect
was outside that matched game method, at the native-host seam. `gothic-linux` kept
requesting redraws without consuming the flag, so choosing Quit appeared to do
nothing.

`GameHost::exit_requested` now exposes the signal, and the winit redraw handler
calls `event_loop.exit()` immediately after rendering the final requested frame.
`main_menu_quit_raises_the_native_host_exit_request` drives the real main menu from
Start through Quit, fires it, and asserts both the native exit request and retail
state 4. This is a host-adapter omission, not evidence that `menu_action` was
unmatched incorrectly.

## G-183 — malformed sprite-region resources bypassed Java's caught arithmetic/allocation failures — RESOLVED (2026-08-31)

The full `load_sprite_frame` crosswalk exposed two failure-shape differences next
to G-37. Synthesized grid-region division used `.unwrap()`, panicking instead of
returning `JavaError::Arithmetic` into the loader's catch. A negative signed `.off`
count (or wrapped grid count) used a non-negative allocation shortcut rather than
Java's `NegativeArraySizeException`, likewise changing whether alias fallback ran.

Both helpers now return `JavaResult`, use `java_div`, and explicitly reject a
negative `count*7`; the outer loader catch clears partial state, latches the failed
bit, and tries the alias exactly as retail. Focused tests pin the negative `.off`
count and divide-by-zero cases. This was found while exhausting a formerly pending
body, reinforcing why leaf-method coverage alone is insufficient.

## G-184 — the overworld renderer dropped its no-menu quickslot and message-box tail — RESOLVED (2026-08-31)

`c.q:(Graphics)V` (`render_overworld`) was live but still pending review. Its Rust
body painted the tile buffer, player sprite, and info plate, then returned. Retail
continues under `!HG.f39l`: either quickslot modal calls
`paint_status_bars(graphics, 0)` followed by `paint_quickslot_bar(graphics)`, and an
active message box paints last. The top-level `paint` method does not compensate
when `hud_overlay_active` is false, so this was an observable missing UI path.

The complete `c.q` body is now a strict per-node crosswalk and both tails are
restored. `overworld_no_menu_tail_paints_the_quickslot_overlay` uses the real asset
pack, paints the same overworld with the modal off/on, and requires a nonzero pixel
delta through `render_overworld` itself. This is another omission in a formerly
pending caller, not a failure of the already-matched quickslot leaf painter.

## G-185 — the loading-screen palette fallback caught two reads retail leaves unguarded — RESOLVED (2026-08-31)

While crosswalking top-level `c.f:(Graphics)V` (`render_frame`), the Rust helper
used its white-fallback palette accessor for all four loading-screen colors.
Bytecode scopes the `catch (Exception)` only around the conditional `F[27]` /
`F[8]` background read. The later `F[3]` (splash text) and `F[5]` (plain text) reads
sit outside the try and therefore retain ordinary array-failure behavior.

Those two reads now index `color_palette` directly; only 27/8 keep the white
fallback. The recovered `render_frame`, `render_splash`, and `render_overworld`
bodies are all exhaustive per-node crosswalks, and the stale monitor description
was corrected from a world lock to the actual `load_task.load_lock`.

## G-186 — an absent tile cache silently skipped the frame instead of preserving retail's null failure — RESOLVED (2026-08-31)

The live `c.p:(Graphics)V` (`blit_tile_buffer`) happy path already produced the
four toroidal cache placements, but its Rust entry returned immediately when
`tile_buffer` was absent. Retail calls `getWidth`/`getHeight` on that image before
the first placement, so violating the boot-time allocation invariant throws
rather than turning the whole world background into a silent no-op.

The complete body and extracted `blit_cache` helper are now an exhaustive
per-node crosswalk. Rust resolves the cache with `expect`, preserving retail's
failure boundary; `blit_tile_buffer_without_its_allocated_cache_reaches_the_retail_null_failure`
pins the negative path. The normal boot path is unchanged because
`alloc_camera_tile_buffer` installs the image before state-6 painting.

## G-187 — the combat-target reticle was still an explicit paint no-op — RESOLVED (2026-08-31)

`c.e:(Graphics)V` (`hud_target_reticle`) was live in the world HUD call chain but
still pending and deliberately reduced to reading `combat_target` without drawing.
Retail converts the locked target's fixed-point position to world pixels, reads
its current Mascot frame bounds, and draws sprite 151 at all four corners with
transforms 0, 2, 3, and 1. A locked target is a normal gameplay state, so the
former no-op visibly removed its targeting brackets.

The prerequisite `mascot_frame_anchor` and all required transforms were already
ported. The four draws are now restored and the complete 130-node Java body is a
strict per-node crosswalk. `combat_target_reticle_paints_all_four_mascot_bounds_corners`
requires four non-overlapping 16×16 brackets and proves the `combat_target == -1`
control paints none. The adjacent pending `c.o(Graphics)` interaction marker was
also exhaustively crosswalked and confirmed faithful, demonstrating that pending
status itself is not being treated as evidence of a bug.

## G-188 — the reachable interaction-tooltip painter was still a deliberate no-op — RESOLVED (2026-08-31)

`c.j:(Graphics)V` (`hud_interaction_prompt`) read the consolidated probe key and
tooltip but deliberately emitted no pixels. Retail computes a bottom-clamped panel
from sprite-meta slots 1518/1386/1387/1607 and the signed font-1 height, fills it
with palette 8, draws its ten-line palette-5/6/7 bevel, and renders the tooltip in
scroll region 6/font 1. The probe and prompt-layout writers were already live, so
this was reachable decoration rather than a dormant boundary.

The full painter is restored and all 276 Java nodes are crosswalked. Rust retains
the Java `&&` short circuit: an inactive probe never touches the String, while an
active probe with a missing String now fails like retail's `length()` call rather
than silently returning. `interaction_prompt_paints_its_bevel_and_load_bearing_tooltip`
contrasts real text with equal-length spaces and tests empty/dormant controls;
`interaction_prompt_with_active_probe_preserves_retail_null_failure` pins the
negative path.

## G-189 — the status-bar caller omitted the equipment icon and changed sprite-load side effects — RESOLVED (2026-08-31)

`c.b:(Graphics,I)V` (`paint_status_bars`) was still pending even though its
health- and mana-bar callees were matched. The Rust body drew the frame and both
bars but deliberately skipped retail's right-panel selector: melee classes use
sprite 140, ranged classes choose sprites 143/142/141 from their remaining ammo,
the fallback uses 139, and an equipped spell selects 145 or 144 from its
descriptor. Armed characters therefore lost the portrait-adjacent equipment
icon even when all required atlas frames were available.

The same collapsed body added `load_sprite_frame_default` guards before four
frame draws. Retail draws those frames directly and reaches its health/mana leaf
loaders later, so the guards changed first-frame pixels as well as request and
failure metadata. The complete selector and original call order are restored and
all 294 Java nodes are crosswalked. The regression
`status_bars_paint_the_weapon_icon_without_force_loading_the_frame_cap` pins a
class-0 icon while proving that the draw did not request unloaded sprite 146.

## G-190 — the reviewed entity renderer collapsed a live overlay and both of its leaves — RESOLVED (2026-08-31)

`render_entity` was already reviewed, but its three trailing overlay calls had
been grouped into one documented no-op boundary. Exhausting the first leaf,
`c.c:([I,Graphics)V`, showed that flag `0x800` is a complete visible line-overlay
path rather than inert decoration. Column 14 selects either a four-colour
tapered line or a two-colour doubled line; columns 4–8 hold two fixed-point
endpoints plus their independently packed signed heights.

The dispatcher and both leaf painters (`c.a/b:(IIIII,Graphics)V`) are now live
and strict per-node crosswalks. Their projection, camera subtraction, palette
order, Java integer division, weighted 26/6–28/4–30/2 taper, and minor-axis
one-pixel thickening are all pinned. The caller-level regression
`render_entity_paints_both_endpoint_line_overlay_styles` requires every style
colour and proves the pre-existing hidden-entity guard suppresses the overlay.
The separate `0x4000` and `0x40000` overlay bodies remain pending and are not
claimed by this promotion.

## G-120 — the a(109) submenu shortcut tested `current_menu_id == 19` instead of `== 21` — RESOLVED (2026-08-30)

Surfaced while migrating `process_input_actions` (`c.Y`) to a per-node crosswalk:
the literal-parity tooth pinned op 51 (the `a(109)` shortcut body) as `literal 19 !=
21` — the Java AST tested `current_menu_id == 21`, the Rust `== 19`. The baseline
bytecode is decisive (`c.Y@1178`):

```
1178: getstatic HG.a:S      // current_menu_id (HG.a:S == f40a)
1181: bipush   21
1183: if_icmpne 1194        // if (current_menu_id != 21) skip
1186: bipush   19
1188: invokestatic HG.g     // set_menu_state(19)
1191: goto 2694
1194: getstatic HG.v:I      // menu_flags
1197: iconst_1
1198: iand
1199: ifeq 2694
1202: bipush   21
1204: invokestatic HG.g     // set_menu_state(21)
```

The shortcut fires on the CONTAINER/SHOP screen (menu 21) and toggles to the
INVENTORY (menu 19); off that screen, with a HUD flag set, it opens the container
(menu 21). The canonical named Java (`GameCanvas.java:4199`-ish) already had the
correct `== 21`; only the Rust port (`input::menu_input_arm`) had inverted it to
`== 19`, so on the container screen the first arm never matched and the fallback
`else if (menu_flags & 1) != 0` re-opened menu 21 (a no-op self-navigation) —
the inventory toggle was unreachable.

Fixed in `menu_input_arm` (`== 19` → `== 21`); red-first regression test
`menu_109_shortcut_on_container_toggles_to_inventory_g120` drives `a(109)` on menu
21 and asserts `set_menu_state(19)` (and the control: off-screen -> 21). The
`menu_input_arm` `ast_sha256` was re-locked to the corrected body.

**Lesson.** A guarded dispatch whose two arms differ only by a menu-id constant is
exactly where a transliteration typo hides: both arms compile, both call a real
function, and the wrong one is a benign-looking self-navigation. The per-node
literal-parity tooth catches it the moment the Java `21` is paired against the
Rust `19`.

## G-191 — a negative packed-atlas buffer size bypassed retail's fallback — RESOLVED (2026-08-31)

The pending `c.S:()V` (`init_sprite_atlas`) audit found that Rust read the `/i`
header's signed short and allocated `vec![0; buf_len.max(0)]`. Retail executes
`new byte[readShort()]` inside `catch (Exception)`: a negative short raises
`NegativeArraySizeException`, and the catch installs a 32,767-byte decode
buffer. Clamping instead produced an empty buffer, causing every later packed
sprite load to fail its uninitialized-buffer guard.

Rust now returns the modeled `NegativeArraySizeException` into the existing
Result catch before allocation, selecting the same 32,767-byte fallback. The
complete initializer is a strict 262-Java-node/325-Rust-node crosswalk
(including `SPRITE_SLOTS`), and
`negative_atlas_buffer_size_uses_the_retail_fallback` pins both the buffer size
and final closed index handle. The shipped `/i` header is positive, so this was
a real malformed-resource semantic hole, not the observed portrait failure.

## G-192 — the live player equipment-pose update was omitted — RESOLVED (2026-08-31)

The pending `c.X:()V` (`update_player_pose`) body was still absent, and
`player_move_tick` retained only a collapse comment where retail calls it every
tick. Consequently the player's composed model did not follow the equipped
weapon class and state; active spells also failed to force the casting page.
This was reachable gameplay state, not a dormant helper.

The full selector now uses retail's fixed slot-0 `F187A` map, including the
class-1 attachment-state gate, spell override, independent frame/state clamps,
and conditional setters in their original order. The call is restored before
the interaction probe, and all 272 Java / 391 Rust nodes are strictly
crosswalked. `update_player_pose_tracks_weapon_and_spell_pages` pins an equipped
class-2 weapon, the casting override, and the return to the unarmed page.

## G-193 — armed NPCs skipped their weapon-derived spawn pose — RESOLVED (2026-08-31)

The complete pending `c.e:()V` (`init_entities_after_load`) audit found that its
Rust model/equipment tail restored the materialized weapon's range but omitted
the immediately following retail `weapon_anim_select` call. The selector itself
was already exhaustive and live during attack commits; only this post-load call
edge was missing. Armed NPCs therefore began on the generic model page/state
until another combat transition corrected them.

The spawn path now resolves the materialized instance's descriptor and calls the
selector before choosing the initial walk/idle part. The full 608-node Java body
is paired with 569 caller nodes, all 260 nodes of the extracted model initializer,
and the three-node high-mask constant. The strengthened
`equipment_roll_materializes_the_worn_weapon` regression now requires retail's
class-2 frame/state as well as the already-tested instance and range restoration.

## G-194 — packed loose-resource reads and malformed record side effects were missing — RESOLVED (2026-08-31)

The pending `c.b:(II)Z` (`read_packed_sprite`) still had an explicit boundary for
`dest_sprite == -1`, even though retail uses that branch to stage packed PNG and
`.off` bytes for the model/standalone resource loader. It now allocates the signed
PNG length, performs the ordinary possibly-short read, discards the off table's
leading count byte, and stores its remaining `off_len-1` bytes in the two original
persistent scratch fields. This retires the boundary needed by the next pending
`load_png_asset` body.

Exhausting all 309 Java nodes exposed three adjacent malformed-input differences.
An allocated `byte[0]` had been conflated with Java `null`; Rust now uses positive
capacity as the zero-length allocation tag. A truncated header must retain the
already-read `image_read_len` even when the third short throws. A truncated embedded
off table must leave its allocated, partially-filled region row visible after the
method catches EOF. Focused tests pin all three states, plus negative loose lengths
and successful PNG/off staging. The body is now a strict crosswalk over 671 Rust
nodes across the reader and its five extracted helpers.

## G-195 — the packed-first standalone PNG loader was still absent — RESOLVED (2026-08-31)

`c.n:(I)Z` (`load_png_asset`) was a recorded render boundary even though the pending
model and large-image loaders depend on its scratch-buffer contract. The complete
body now clears both scratches, prefers `read_packed_sprite(-1,id)`, formats `/NNN`,
loads all standalone `.png` bytes, discards the optional `.off` count byte, and
stages the remainder.

The exception result is intentionally unusual and now pinned: if PNG loading has
succeeded but the `.off` read fails (an empty `.off` is the smallest case), retail
clears both arrays yet still returns true because its `loaded` local was already set.
A missing `.off` instead returns true with the PNG intact, while a missing PNG returns
false. Three focused tests cover packed precedence, path padding/off staging, and the
failure-after-success behavior. All 212 Java nodes are strictly paired with the
231-node loader and 33-node path helper.

## G-196 — `.mdl` channel bounds incorrectly tolerated EOF — RESOLVED (2026-08-31)

The exhaustive `c.c:(I)V` (`load_model`) pass found that section 6 has different
read semantics from the surrounding length-prefixed blobs. Retail allocates its
channel-bound byte row and fills it with a loop of `DataInputStream.readByte()`;
every missing byte throws `EOFException` into the method's catch. Rust had routed
the whole row through `read_bytes_ordinary`, which models `InputStream.read(...)`:
a short read is deliberately ignored and leaves a zero-filled suffix. A truncated
bound table could therefore publish a model Java rejects.

Rust now checks the signed allocation length, then performs one strict `read_i8`
per bound. `truncated_channel_bound_table_preserves_read_byte_failure` reaches this
exact section with a one-byte declaration and no payload and requires `parse_model`
to fail. Ordinary short-read behavior remains limited to the Java sites that really
call `read(byte[],off,len)`.

## G-197 — negative shared `.mdl` payload lengths were rejected before Java's skip — RESOLVED (2026-08-31)

The same node pass exposed an over-eager Rust guard immediately after reading each
image entry: it rejected any negative `image_length` or `region_length`. Retail does
not validate either there. In particular, when `share_model_page` succeeds it calls
`InputStream.skip(image_length)` first; a non-positive count skips zero bytes, then
the region allocation decides success or failure. The early Rust return changed both
cursor ordering and the valid shared-page outcome for a negative payload length.

The eager guard is gone. Each actual allocation now owns its Java negative-size
failure, while `ByteSource.skip` retains the specified non-positive no-op behavior.
`negative_shared_payload_length_skips_nothing_like_input_stream` constructs a
one-page `.mdl` entry with length `-1`, supplies a matching resident page, and proves
that the page is shared with an empty region table. Together with G-196, this closes
the strict 1,604-Java-node / 1,630-Rust-node `load_model` crosswalk, including all
helpers and the model-slot constant.

## G-198 — eager dialogue-table decoding was not equivalent to retail's selective raw cache — RESOLVED (2026-08-31)

The exhaustive `c.o:()V` (`prefetch_dialogue_texts`) pass disproved its existing
D28 adaptation. Retail scans every placement-script opcode, collects only the
packed text ids used by opcodes 2/49/50/53, stable-sorts them by low-16 string
index, then copies only those raw `.lng` slices into `text_cache`. Rust instead
loaded and decoded all three dialogue tables eagerly.

Those paths agree for valid shipped files, but not generally: an unrelated
malformed string can abort eager table decoding before a later referenced line,
where retail never decodes the malformed row and successfully caches the line it
does reference. The shortcut also erased the single `text_encoding_mode` selector,
ordinary short-read/zero-tail behavior, per-map cache clear, and precise unload
clear.

Rust now owns the real `HashMap<i32, Vec<i8>>` cache and encoding byte. The full
opcode-width scan, 24-bit id assembly, insertion ordering, header/offset reads,
slice guards, skip/read semantics, raw decoder, and `c.aa:()V` clear are live.
`dialogue_prefetch_caches_only_referenced_raw_strings` places a malformed
modified-UTF row before a referenced valid row and proves only the valid row is
cached and decoded. The strict crosswalk accounts for all 969 Java nodes and 626
Rust nodes across the method plus its two factored helpers.

## G-199 — category-3 pure removal incorrectly ran equip cleanup — RESOLVED (2026-08-31)

The exhaustive `c.a:(IIIZZ)I` (`remove_item_slot`) pass found a switch-scope
difference hidden by the earlier behavioral port. Retail places category 3's
`w[43]` low/high and `w[44]` equip cleanup inside the case's `!bl` block. Cases
0 and 1 deliberately keep their cleanup outside it. Rust had normalized all
three categories and therefore cleared category-3 equip slots during
`take_item`'s `bl=true` pure-removal path.

The category-3 cleanup is now nested under `!bl` exactly as in retail.
`category_three_pure_removal_preserves_retail_equip_slots` proves that the
inventory row is vacated while both packed `w[43]` and standalone `w[44]`
remain unchanged.

## G-200 — placed drops did not refresh the interaction target — RESOLVED (2026-08-31)

The same body still carried a historical collapse for its terminal
`c.c:(II)V` call. That was once documented against an unlanded interaction
subsystem, but `probe_interaction` subsequently became a complete strict
crosswalk and the call site was never revisited. Retail re-probes the player's
tile after every `bl2=true` placed drop, after applying any overlap hide/cull
flags; Rust stopped immediately before it.

`remove_item_slot` now invokes the live probe with the signed low/high shorts
of `w[0]`. The real-content `drop_materializes_the_item_into_the_world_at_the_player`
gate clears the surrounding 3×3 list, drops a real weapon, and requires the
new master entity to become `interaction_target_id` immediately.

## G-201 — materialization published the master alias too late on stamp failure — RESOLVED (2026-08-31)

Retail performs `System.arraycopy`, assigns `a.d[master] = instance[row]`, and
only then writes col 2, col 1, and the category flag through that alias. The
factored Rust helper previously completed every row stamp before publishing its
`EntityRef` in `World.entities`. Normal shipped rows reach the same final state,
but a malformed short row failing during a later stamp leaves the master alias
published in Java and stale in Rust.

The helper now releases the copy borrow, rebinds `World.entities[master]`
immediately, then performs the remaining stamps through the same typed row.
Together G-199/G-200/G-201 close the 1,344-Java-node / 1,048-Rust-node strict
crosswalk for `remove_item_slot` and its two extracted helpers.

## G-202 — model image variants skipped retail's clamp and null-slot channel stamp — RESOLVED (2026-08-31)

The final pending body, `c.d:([I,Graphics)V` / `render_model`, clamps a selected
image variant back to zero when it exceeds that page's variant count. It then
tests the slot twice, calling `set_model_channel_a(entity, channel, variant)`
between the two probes when the first is null. Rust previously indexed the
unclamped variant through checked `get` and returned on `None`, skipping both
behaviors. The channel write is observable even though it cannot itself load an
image, and later attachment layers read the updated packed channel.

Rust now performs the same clamp, first probe, channel write, reload, and second
probe. `render_model_clamps_an_over_high_image_variant_to_zero` proves fallback
variant zero paints; `render_model_null_variant_stamps_the_group_a_channel_before_returning`
proves the intervening write occurs before the terminal null return.

## G-203 — malformed model entity rows escaped the renderer's Java catch — RESOLVED (2026-08-31)

Retail wraps the entire model renderer in `catch (Exception)`. The Rust port
used safe model-table lookups, but its unconditional entity columns and packed
channel helpers still indexed the row directly, so a truncated synthetic or
corrupt row could panic instead of ending the render after any earlier layers.

The renderer now preflights unconditional columns 3 through 8 and checks the
specific backing word (column 9 or 10) before every live channel read/write.
Out-of-range channels retain the already-crosswalked read-zero/write-no-op
behavior. The 25-node `model_channel_word_present` helper is owned by the same
strict crosswalk, and `render_model_short_entity_row_returns_like_the_java_catch`
pins the no-panic/no-paint result.

## G-204 — the melee-lock target started at NPC row zero instead of the `-1` sentinel — RESOLVED (2026-08-31)

The final strict `c.<clinit>` crosswalk found that canonical Java and retail
bytecode explicitly initialize `c.C` (`melee_lock_target`) to `-1`. Rust's
`Game::default` gives integer fields zero, and `class_init_c` omitted the
overriding store. A freshly initialized game could therefore present row zero as
an already-locked swing target to any path that observes the lock before normal
combat acquisition/resetting writes it.

`class_init_c` now writes the original `-1` sentinel alongside the other player
simulation sentinels. `b_and_d_start_at_their_sentinels` calls the complete class
initializer chain and pins the value. The initializer's per-node crosswalk owns
the exact Java assignment and Rust store.

## G-205 — the world-render guard tested the lockpick modal instead of conversation state — RESOLVED (2026-08-31)

The strict `c.d:(Graphics)V` (`render_world`) pass found a wrong-field
translation in its extracted `world_render_guard`. Retail's guard requires no
active conversation (`!in_conversation`) before building and painting the world
depth lists. Rust instead required `!lockpick_open`. It could suppress the world
behind the lockpick overlay while continuing to render it behind a conversation,
reversing the two distinct modal owners.

The guard now tests `in_conversation` exactly. The two-sided
`world_render_guard_suppresses_conversation_but_not_lockpick` regression proves a
lockpick-open/conversation-closed state still admits the world and the inverse
state suppresses it.

## G-206 — LP-training opcodes were still a runtime boundary, and canonical Java invented a second `c.an:I` — RESOLVED (2026-08-31)

The strict body ledger previously classified all 546 Java AST nodes of script
opcodes 54/55 one-sided against `script_opcode_boundary`. Any shipped route that
reached a trainer therefore panicked instead of opening the learning menu.
Retail derives a tier from the selected stat, offers the affordable 1/5/10 LP
steps, and opcode 55 charges the chosen stat/LP/item-or-gold cost before routing
back to opcode 54 or to a refusal/done PC.

The field audit exposed a second problem in the readable specification. Both
training's prompt calls and the conversation painter access bytecode field
`c.an:I`; `javap -p c` proves the class has exactly one such field. Canonical
Java nevertheless declared both `conversation_speaker` and
`training_speaker_an`, making the declaration denominator itself one too large.
It also omitted retail's explicit class-initializer stores for the training
state (`v=-1, aq=0, av=-1, at=-1, ah=0, m=0, ac=1, w=false`).

Rust now implements the two arms in `script_training_menu` and
`script_training_commit`, uses the one `conversation_speaker` owner, and seeds
all eight fields in `class_init_c`; canonical Java carries the same exact
initializers and no ghost field. The end-to-end regression executes the real
script driver through 54 → blocked conversation → 55 → 54 and verifies the
stat gain, LP debit, shared speaker, and prompt 472. The declarations move from
355/432 to 362/431 rather than masking the ghost with another Rust field.

## G-207 — interaction-started dialogue panicked before resolving its speaker name — RESOLVED (2026-08-31)

`start_conversation` had exhaustively recorded but not implemented the branch
used when `pick_object_kind == 1`, a target is selected, and no speaker name
was preset. Retail indexes `World.entities[interaction_target_id]`, resolves the
entity descriptor, and copies descriptor column zero when non-null. Rust called
a diverging `conversation_interaction_speaker_boundary` instead.

The extracted `resolve_interaction_conversation_speaker` now performs the exact
lookup over the `EntityRef` alias view. It deliberately retains direct indexing
so stale target and malformed descriptor failures remain observable, while a
descriptor-less entity leaves the name unset for the original default-to-zero
tail. A focused regression opens a real conversation from an NPC descriptor
and proves both the derived name id and speaker/source owner.

## G-208 — two quickslot-name implementations disagreed on Java's invalid-category failure — RESOLVED (2026-08-31)

The reverse production-Rust inventory found a second, unmapped implementation
of `c.f:()V` / `build_quickslot_name` in `shell_menu.rs`. Menu action 15 called
that newer copy, while the quickslot input handlers called the older audited
copy in `canvas.rs`. Their normal 0..=4 category paths agreed, but the older
copy returned localized text id zero from its wildcard arm. Retail leaves the
definition-table alias null for an unmatched category and fails at the
subsequent dereference; the duplicate therefore created a path-dependent
leniency outside the common happy path.

The duplicate is removed, every caller uses the one `canvas.rs` owner, and its
wildcard arm explicitly preserves the retail null-table failure. The strict
body AST was ratcheted from 314 to 315 Rust nodes, and the caller hash was
updated without weakening any canonical-node coverage.

## G-209 — canonical Java omitted retail's action-row-count initializer — RESOLVED (2026-08-31)

The final declaration pass refused to classify `action_row_count_al` merely as
a derived view because the readable Java showed no assignment. Retail bytecode
does: `c.<clinit>` loads `c.d:[[B`, takes `arraylength`, and executes
`putstatic c.al:I` immediately before allocating the per-action state array.
Without that source assignment, the canonical Java specification left the
field at zero even though several input bodies loop to `al`.

Canonical Java now declares
`action_row_count_al = action_key_map.length`. The class-initializer crosswalk
owns those two added javac nodes and maps them to Rust's
`action_row_count(g)`, which derives the same map length at each read instead of
storing a second owner. The declaration itself is individually crosswalked and
the GameCanvas declaration-inventory hash is ratcheted.

## G-210 — the host replaced all three retail-selected fonts with one default — RESOLVED (2026-08-31)

The structural audit had classified `GameShell.load_fonts` as erased platform setup,
but the method decodes observable game configuration from the bare `f` resource: three
face/size/style flag words used by layout and paint. The native host instead installed
the same default font in every slot.

`shell_text::load_fonts` now preserves the three defaults, reads the signed count and
flags, applies retail's face/size/style precedence, and keeps partial successful writes
when the caught load fails. The host stages `f` and calls this loader. Two regressions
pin exact flag decoding and the caught missing/short/overlong behavior.

## G-211 — `frame_counter` advanced before the tick instead of after paint — RESOLVED (2026-08-31)

The loop counter had been treated as host cadence even though marker animation, ring
transforms, periodic NPC evaluation, and HP regeneration consume it. The Linux host
incremented it before `main_loop_tick`; retail increments after `serviceRepaints`, making
the translated game one frame ahead at every consumer.

The increment and 100000-to-zero wrap now live at the end of `main_loop_tick`, after the
composed paint. The host-side pre-increment is removed, and unit plus live-loop tests pin
the ordering and wrap.

## G-212 — every gameplay vibration call was classified away despite an existing device model — RESOLVED (2026-08-31)

The Java-ME layer already modeled Nokia `DeviceControl` as state plus typed host
operations, but none of the eleven game calls reached it. Nine matched cheats, player
critical hits, and the once-only death branch evaluated their context-3 gate and then
dropped `startVibra` as a host effect.

`GameShell` now owns one `DeviceControl`; all eleven call sites emit strength 50 with the
retail 500ms or 1000ms duration. Only Java's caught-exception/printStackTrace scaffolding
is erased because the typed valid-argument operation is infallible. Focused tests cover
the enabled/disabled cheat and critical-hit gates and the death latch's exactly-once
1000ms request.

## Exhaustive declaration and reverse-candidate closure (2026-08-31)

The audit now accounts for every canonical value declaration and every
production function in the candidate crate. The declaration side is
**431/431**: direct owner pairs, individually crosswalked constants/structural
owners, and nine hash-locked canonical-only classification entries covering 40
intentional erasures. After the post-closure semantic sweep, the reverse side is
**663/663**: 601 fully semantic functions plus 62 wholly reviewed adapter/helper
functions in 14 hash-locked entries, with zero partial or unmapped functions. The
method-body ledger remains **515/515** strict and **240,423/240,423** selected
semantic nodes decided.

## Strict method-body audit closure (2026-08-31)

All **515/515** baseline bodies, including constructors and class initializers,
are strict per-node semantic crosswalks with **0 pending** and
**238,400/238,400** selected Java/Rust AST nodes individually decided. The final
`run_script_action` pass accounts for all 3,573 Java nodes plus every selected
Rust interpreter/helper node and found no additional production defect.

Two audit-ledger corrections were required but did not change game behavior.
`player_move_tick`'s old coarse entry assigned Java nodes 275–296 to Nokia
vibration even though the bytecode's vibration slice is nodes 73–104; the strict
map restores ownership of 275–296 to the implemented newer-save selection. The
coverage denominator also now counts the selected semantic nodes of shared Rust
targets: `write_node_parent` owns its 40-node slice of `write_node`, while the
remaining nodes stay with the Java `write_node` body that actually crosswalks
them. This removes the false 183-node undecided residue without weakening any
hash lock or per-node tooth.

## G-213 — native host reconstructed boot from leaves and skipped caller effects — RESOLVED (2026-08-31)

The translated boot leaf methods were individually matched, but the native host did
not call `boot_engine`. It manually invoked a convenient subset, so effects owned by
the caller vanished: QUESTS was not marked wanted before language selection, boot
strings and `/mi` were skipped, and slot-2/3 timestamps were not peeked before menu
construction. That explains both blank quest rows and saved games that existed on disk
but were not offered after relaunch.

The host now stages all five language resources and calls `boot_engine(game, 1)` as one
unit after restoring RMS. Its direct state-5 jump retains one explicit readiness adapter:
all atlas-present frame-0 images are materialized before menu layout reads their decoded
dimensions. `BootContractSnapshot` and `tests/boot_contract.rs` assert the complete
observable boot/adaptation list over the real JAR. A separate menu-25 regression proves
a resident table-4 quest string reaches the displayed row, while `save_persistence`
proves a fresh host exposes Continue and restores the complete campaign.

The generalized rule is now executable: class init, engine boot, the level-load task,
the serial input queue, and `main_loop_tick` remain whole translated entry points. Host
code owns only device adaptation around them, never an alternate list of game callees.

## G-214 — declaration closure was not an inverse raw-field identity proof — RESOLVED (2026-08-31)

The 431-field Java/Rust declaration gate proved every *canonical Java* declaration had
one Rust representation. It did not prove that two canonical declarations could not
name the same original `(owner, obf, descriptor)`. If readable Java invented a second
field and Rust mirrored it, both sides agreed and the gate stayed green. The named-Java
alpha-equivalence gate could detect cross-body splits only in its 122 exact bodies, so
unused or non-exact-body aliases escaped.

That is how `interaction_mode_b` became a second copy of `pick_object_kind` for the one
retail `c.b:I`. The copies diverged, making generic TALK fall back to the wrong speaker
name (often “Admiral's lucky charm”) and collapsing portrait selection. The generalized
audit found two more split owners: `attract_timer_ms` vs `slide_timer_ms` for `c.f:J`,
and `animated_page_column_b` vs `map_category` for `a.b:I`. All three duplicates are
removed and every caller now uses the single retail owner.

`validate_field_identities.py` now reads the original classfile field inventory and
requires exactly one immediate raw identity on every canonical field declaration. The
mapping must be injective and, together with four reviewed call-local scratch erasures,
surjective: **428/428 canonical mappings + 4/4 erasures = 432/432 original fields**.
Negative controls inject a duplicate ghost and omit an original; both fail. No other
field ghost remains in the current canonical/Rust state. Earlier ghosts
`training_speaker_an` and `interact_substate` are covered by the same exhaustive rule.

The dialogue regression now drives all six retail NPC flag/name cases through the real
world TALK arm. The model regression additionally walks all 144 retail maps: all 193
model-bearing placements, 48 descriptor identities, and 6 model slots must pass through
the `row[11]` owner chain and bind the bytecode-selected in-world slot without collapse.

## G-215 — device callbacks discarded resampler tail and raised pitch — RESOLVED (2026-08-31)

The native audio callback generated `ceil(frames * 44100/output_rate) + 2` source
samples, interpolated only the requested output, then discarded unused source tail.
Every callback therefore advanced the synthesizer too far. At 48 kHz with 128-frame
callbacks, A4 measured about 449 Hz and discontinuous boundaries caused crackle.

`OutputResampler` now retains fractional phase and source lookahead across callbacks,
resetting only when the transport generation changes. Regressions measure A4 at 440 Hz,
prove one large callback and arbitrarily partitioned callbacks yield the same waveform,
and recreate the removed algorithm as a caused-by control that remains above 446 Hz.
