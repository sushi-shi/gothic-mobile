//! `c.w:()V` — `update_npcs`, the per-frame AI/NPC simulation (Phase 3, increment
//! 13: the DISPATCH SKELETON + one behavior slice).
//!
//! `update_npcs` (the single largest `c` method, ~6000 lines) runs every in-world
//! frame — `update_by_state` case 6 (`world_step`) calls it *before*
//! [`crate::world::player_move_tick`], which is why the in-world frame is not yet
//! fully runtime-live. Its structure is **not** a `switch`: it is a per-entity loop
//! over the runtime creature table `c.q` (`npc_entities`), each iteration guarded by
//! an active/alive check and then dispatching, on the entity's flag bits, into a
//! deep flag-gated behavior tree (aggro / target acquisition / line-of-sight range /
//! flee / patrol / attack / move). This increment ports the **iteration + guard
//! skeleton** and ONE self-contained behavior slice — the per-entity AI timer
//! advance that runs, faithfully, for every alive entity *before* the behavior tree
//! — and records the rest as precise boundaries.
//!
//! ## `c.w` top-level structure (mapped from the bytecode + jadx, not ported whole)
//!
//! ```text
//! for i6 in 0..q.length {                       // q = c.q = npc_entities
//!     iArr  = q[i6];                             // the 32-col entity row
//!     iArr2 = f112a[iArr[11]];                   // f112a = c.a = npc_defs; col 11 = def id
//!     i7    = q[i6][13];                         // col 13 = per-entity flag bits
//!     if (q[i6][3] & 0x10000) == 0 && !c(i6) {   // active (not hidden) AND not dead-despawning
//!         zJ = j(i6);                            // pure def-type test (col27 in {6..9}) — behavior-tree input
//!         z6..z14 = <flag / HP-ratio predicates> // behavior-tree inputs (col13, iArr2[13], HP <50%/<20%)
//!         // ---- the per-entity AI timer advance (THIS INCREMENT'S PORTED SLICE) ----
//!         if q[i6][21] >= 0 { q[i6][21]-- }                      // col 21: a countdown to -1
//!         s4 = hi16(q[i6][26]); i8 = lo16(q[i6][26]);            // col 26: packed (countdown, wraps)
//!         if s4 >= 0 && z8 {                                     // z8 = lo16(q[20]) as short >= 0
//!             i9 = s4 - 1; if i9 < 0 { i9 = 20; i8++ }
//!             q[i6][26] = pack(lo=i8, hi=i9)
//!         }
//!         // ---- the flag-gated per-entity behavior tree (BOUNDARY, skip-with-count) ----
//!         if (z6) { ... combat / target / attack ... } else { ... patrol / move / flee ... }  // ~6k lines
//!     }
//! }
//! ```
//!
//! The loop iterates the NPC table only — the player (`c.w:[I`, `player_state`) is a
//! separate record moved by `player_move_tick`, not here.
//!
//! ## What this increment ports vs. defers
//!
//! * **Ported (skeleton):** the per-entity loop, the `iArr[3] & 0x10000` hidden-skip
//!   guard, and the `!c(i6)` alive guard ([`handle_entity_death`], whose alive
//!   fast-path is ported and whose dead-despawn path is a boundary).
//! * **Ported (the one behavior arm):** [`update_entity_timers`] — the col-21
//!   countdown and the col-26 packed animation timer. Self-contained: reads/writes
//!   only the entity's own row (plus the `z8` gate off col 20). No unported callees.
//! * **Deferred boundary (skip-with-count):** [`dispatch_entity_behavior`] — the
//!   whole flag-gated behavior tree. Every alive entity reaches it and is COUNTED
//!   (`UpdateNpcsStats::deferred`), never silently dropped; increment 14 slices it
//!   (movement / pathfinding first — it reuses the already-ported collision chain
//!   `move_entity`/`tile_walkable`).
//! * **Deferred boundary (should-panic):** [`handle_entity_death`]'s dead path — the
//!   one-time despawn that drives `active_enemy_count` (`c.f129e`), spawns loot, and
//!   fires triggers. Unreached on a fresh new-game (every spawn is alive), proven by
//!   a hermetic dead-entity control.

use crate::game::Game;

/// A recorded boundary: a translated path whose deep callees pull in the `c`
/// simulation (increment 14+). Panics if executed, exactly like [`crate::stubs`].
macro_rules! boundary {
    ($name:literal) => {
        unimplemented!(concat!(
            "boundary: ",
            $name,
            " — deep `c` AI/behavior simulation (increment 14+); \
             the update_npcs iteration + guard skeleton and the per-entity \
             timer slice that front it are ported"
        ))
    };
}

/// Per-tick outcome of [`update_npcs`], a faithful decomposition of the `void`
/// Java method (like the `d.run` → `run_tick` split): the loop's observable frame
/// so a test can drive one tick and assert the ported slice ran and the deferred
/// behavior tree was reached (counted, not silent).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UpdateNpcsStats {
    /// Entities that passed the active+alive guard — their AI timers advanced.
    pub active: usize,
    /// Alive entities routed to the deferred behavior-tree boundary (skip-with-count).
    /// Equals [`active`](Self::active): every alive entity runs the timer prologue
    /// then reaches the deferred dispatch.
    pub deferred: usize,
}

/// `c.w:()V` — `update_npcs`. Iterates the runtime creature table `npc_entities`
/// (`c.q`); for each active (`col3 & 0x10000 == 0`), non-dead (`!c(i6)`) entity it
/// runs the ported per-entity AI timer advance, then the deferred behavior tree.
///
/// Numeric shape (R8): the ported slice is `[isub, iand, ishr, i2s, iand, i2s,
/// iinc, iinc, i2s, iand, i2s, ishl, iand, ior]` (col-21 decrement + col-26
/// extract/wrap/repack) — a prefix of `c.w`'s full bytecode shape after the
/// (deferred) z-predicate block. All ops are `int`; no widening past `i32`.
///
/// Deviation (D31): the eager `iArr2 = f112a[iArr[11]]` def-row load and the
/// `z6..z14`/`zJ` predicate block at the top of each iteration are deferred into the
/// behavior boundary (their only consumers), so the skeleton never indexes
/// `npc_defs` — an R10-favorable change (a corrupt def id can't AIOOBE the tick).
pub fn update_npcs(g: &mut Game) -> UpdateNpcsStats {
    let mut stats = UpdateNpcsStats::default();
    let mut i6 = 0usize;
    // for (int i6 = 0; i6 < q.length; i6++)  — q.length is read each iteration.
    while i6 < g.canvas.npc_entities.len() {
        // if ((q[i6][3] & 0x10000) == 0 && !c(i6))  — active (not hidden) AND alive.
        if (g.canvas.npc_entities[i6][3] & 0x10000) == 0 && !handle_entity_death(g, i6) {
            // ---- the ported behavior slice: the per-entity AI timer advance ----
            update_entity_timers(g, i6);
            stats.active += 1;
            // ---- the deferred flag-gated behavior tree (boundary, skip-with-count) ----
            dispatch_entity_behavior(g, i6);
            stats.deferred += 1;
        }
        i6 += 1;
    }
    stats
}

/// The ported behavior arm — `c.w`'s per-entity AI timer advance, run once per frame
/// for every alive entity before the behavior tree. Two independent timers on the
/// entity's own row:
///
/// * **col 21** — a plain countdown: `if (q[21] >= 0) q[21]--`. It floors at -1 (a
///   spent cooldown), so a freshly-spawned entity (`read_placement_creatures` seeds
///   col 21 = -1) does not advance until the behavior tree arms it.
/// * **col 26** — a packed `(hi16 = countdown, lo16 = wrap counter)` animation timer,
///   gated by `z8 = (short)(q[20] & 0xFFFF) >= 0` (a valid col-20 AI link). Each tick
///   the high half counts down; on underflow it wraps to 20 and bumps the low half.
///   A fresh entity (col 20 = 0 ⇒ z8 true, col 26 = 0) advances 0 → `0x0014_0001`
///   (hi = 20, lo = 1) on frame 1, then `0x0013_0001`, …
///
/// Self-contained (no unported callees); every operand is `int` (R8).
fn update_entity_timers(g: &mut Game, i6: usize) {
    let row = &mut g.canvas.npc_entities[i6];

    // z8 = ((short) (q[i6][20] & 0xFFFF)) >= 0   — the col-26 timer gate. [iand, i2s]
    let z8 = ((row[20] & 0xFFFF) as i16 as i32) >= 0;

    // if (q[i6][21] >= 0) q[i6][21]--;           — the col-21 countdown. [isub]
    if row[21] >= 0 {
        row[21] = row[21].wrapping_sub(1);
    }

    // short s4 = (short) ((q[i6][26] & 0xFFFF0000) >> 16);   [iand, ishr, i2s]
    let s4 = ((row[26] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    // int   i8 = (short) (q[i6][26] & 0xFFFF);               [iand, i2s]
    let mut i8 = (row[26] & 0xFFFF) as i16 as i32;
    if s4 >= 0 && z8 {
        // int i9 = s4 - 1;  if (i9 < 0) { i9 = 20; i8++; }   [iinc (s4--→i9), iinc (i8++)]
        let mut i9 = s4.wrapping_sub(1);
        if i9 < 0 {
            i9 = 20;
            i8 = i8.wrapping_add(1);
        }
        // q[i6][26] = (((short) i8) & 0xFFFF) | ((((short) i9) << 16) & 0xFFFF0000);
        //                                            [i2s, iand, i2s, ishl, iand, ior]
        row[26] = ((i8 as i16 as i32) & 0xFFFF)
            | ((i9 as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32));
    }
}

/// `c.c:(I)Z` — the per-entity death/despawn check the loop guard runs as `!c(i6)`.
///
/// Alive fast-path (ported): current HP — the low signed short of col 12 — greater
/// than 0 ⇒ the entity is alive, returns `false` (no side effects). Shape `[iand,
/// i2s]`, the prefix of `c.c`'s bytecode shape.
///
/// Dead path (boundary, increment 14): when HP has reached 0 the method runs the
/// entity's ONE-TIME despawn — the death animation (`m95f`), sound stop, occupancy
/// re-stamp (`b(.,true)`), the persistent enemies-killed bit (`f125s`), loot spawn
/// (`m82a`), a death sound (`HG.m`), the `active_enemy_count` (`c.f129e`) decrement
/// with its zero-count music/event trigger, and the trigger-event fire — then
/// returns `true` so the AI is skipped. On a fresh new-game every spawn is alive
/// (`read_placement_creatures` sets col 12 = `pack(maxHP, maxHP)` with maxHP > 0),
/// so this path is unreached on the live path; a hermetic dead-entity control proves
/// it is precise.
fn handle_entity_death(g: &mut Game, i2: usize) -> bool {
    // if (((short) (q[i2][12] & 0xFFFF)) > 0) return false;   — alive. [iand, i2s]
    if ((g.canvas.npc_entities[i2][12] & 0xFFFF) as i16 as i32) > 0 {
        return false;
    }
    boundary!(
        "c.c dead-despawn: m95f death anim / m82a loot / f125s kill-bit / \
         f129e-- (active_enemy_count) + zero-count music/event / trigger 4 — increment 14"
    )
}

/// `c.w`'s per-entity behavior tree — the ~6000-line flag-gated dispatch that runs
/// after [`update_entity_timers`]: on the entity flag bits (`col13`, the def flags
/// `npc_defs[col11][13]`), and the HP-ratio predicates, it selects aggro / target
/// acquisition (`a(i6, a.d[link])`, `b(.)` combat position, `msqrt` range) /
/// line-of-sight / flee / patrol / straight-line move-toward-target (reusing the
/// ported `move_entity` / `tile_walkable` collision chain) / melee attack (`m(i6)`)
/// / dialogue and scripted triggers / spawn. Deferred as a whole (skip-with-count):
/// the caller counts every alive entity that reaches it ([`UpdateNpcsStats::deferred`]),
/// so no entity is silently dropped. Increment 14 slices this — the straight-line
/// move-toward-target arm first (fewest unported dependencies).
fn dispatch_entity_behavior(_g: &mut Game, _i6: usize) {
    // Intentionally the deferred boundary body: counted by the caller, not simulated.
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;

    /// A minimal game with `n` freshly-spawned NPC rows (32 cols each), each alive
    /// with the given max HP packed into col 12 (lo|hi), col 21 = -1 (spent), col 20
    /// = 0 (z8 true), col 26 = 0 (fresh timer), col 3 = 0 (active).
    fn game_with_npcs(hps: &[i32]) -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.npc_entities = hps
            .iter()
            .map(|&hp| {
                let mut row = vec![0i32; 32];
                // col 12 = pack(lo = hp, hi = hp): (hp & 0xFFFF) | (hp << 16).
                row[12] =
                    (hp & 0xFFFF) | ((hp as i16 as i32).wrapping_shl(16) & (0xFFFF0000u32 as i32));
                row[21] = -1;
                row
            })
            .collect();
        g
    }

    #[test]
    fn one_tick_advances_the_col26_animation_timer() {
        let mut g = game_with_npcs(&[100]);
        // col 21 armed so the countdown is observable this frame.
        g.canvas.npc_entities[0][21] = 5;

        let s = update_npcs(&mut g);

        assert_eq!(s.active, 1, "the one alive entity advanced its timers");
        assert_eq!(s.deferred, 1, "and reached the deferred behavior boundary");
        // col 21 counted down 5 → 4.
        assert_eq!(g.canvas.npc_entities[0][21], 4);
        // col 26 wrapped 0 → (hi = 20, lo = 1).
        assert_eq!(g.canvas.npc_entities[0][26], 0x0014_0001);

        // A second tick: hi counts down 20 → 19, lo stays 1; col 21 4 → 3.
        update_npcs(&mut g);
        assert_eq!(g.canvas.npc_entities[0][26], 0x0013_0001);
        assert_eq!(g.canvas.npc_entities[0][21], 3);
    }

    #[test]
    fn col21_countdown_floors_at_a_spent_timer() {
        // A fresh entity keeps col 21 = -1: the `>= 0` guard stops the countdown.
        let mut g = game_with_npcs(&[100]);
        update_npcs(&mut g);
        assert_eq!(
            g.canvas.npc_entities[0][21], -1,
            "spent col-21 does not advance"
        );
    }

    #[test]
    fn z8_gate_suppresses_the_col26_timer() {
        // R3 control: col 20's low short < 0 makes z8 false, so col 26 does NOT
        // advance. (Neutering the z8 test — always advancing — makes this fail.)
        let mut g = game_with_npcs(&[100]);
        g.canvas.npc_entities[0][20] = -1; // (short)(-1 & 0xFFFF) = -1 < 0 ⇒ z8 false
        update_npcs(&mut g);
        assert_eq!(
            g.canvas.npc_entities[0][26], 0,
            "z8-false suppresses the col-26 timer"
        );
    }

    #[test]
    fn hidden_entity_is_skipped_entirely() {
        // col 3 bit 0x10000 (a killed/hidden spawn) — the guard skips the whole body.
        let mut g = game_with_npcs(&[100]);
        g.canvas.npc_entities[0][3] |= 0x10000;
        g.canvas.npc_entities[0][21] = 5;
        let s = update_npcs(&mut g);
        assert_eq!(s.active, 0, "a hidden entity is not processed");
        assert_eq!(s.deferred, 0);
        assert_eq!(
            g.canvas.npc_entities[0][21], 5,
            "its timers did not advance"
        );
        assert_eq!(g.canvas.npc_entities[0][26], 0);
    }

    #[test]
    fn every_alive_entity_reaches_the_deferred_boundary() {
        // Three alive entities: each runs the timer prologue AND is counted at the
        // deferred behavior boundary (skip-with-count — none silently dropped).
        let mut g = game_with_npcs(&[100, 50, 75]);
        let s = update_npcs(&mut g);
        assert_eq!(s.active, 3);
        assert_eq!(
            s.deferred, 3,
            "every alive entity reached the deferred dispatch"
        );
        for row in &g.canvas.npc_entities {
            assert_eq!(row[26], 0x0014_0001, "each entity's col-26 timer advanced");
        }
    }

    #[test]
    #[should_panic(expected = "dead-despawn")]
    fn a_dead_entity_reaches_the_death_boundary() {
        // R3 / boundary proof: current HP 0 ((short)0 <= 0) routes to the death
        // handler's dead-despawn boundary (should-panic), proving the alive/dead
        // split is real and the despawn path is a precise, reachable boundary.
        let mut g = game_with_npcs(&[100]);
        g.canvas.npc_entities[0][12] &= 0xFFFF0000u32 as i32; // low half (current HP) = 0
        update_npcs(&mut g);
    }
}
